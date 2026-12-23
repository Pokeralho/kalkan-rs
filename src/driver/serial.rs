//! Driver nativo: fala o protocolo do display direto pela porta serial CDC-ACM
//! (`COMx` no Windows, `/dev/ttyACM*` no Linux), sem a `LcdComm.dll`. O protocolo
//! foi obtido por engenharia reversa da DLL e está em `docs/PROTOCOL.md`.
//! O acesso à porta fica em `port_windows.rs` / `port_linux.rs`.

use super::{LinkState, Panel, FRAME_BYTES};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use super::port_linux::{find_port, Port};
#[cfg(windows)]
use super::port_windows::{find_port, Port};

pub const VID: &str = "1b80";
pub const PID: &str = "b550";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoFail {
    /// Não respondeu a tempo; a porta continua válida.
    Timeout,
    /// A porta deixou de existir (cabo solto, suspensão).
    Gone,
}

/// Canal de bytes até o display (porta real ou aparelho simulado nos testes).
pub trait Transport {
    fn write_all(&mut self, buf: &[u8], timeout: Duration) -> Result<(), IoFail>;
    fn read_exact(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), IoFail>;
    fn flush_input(&mut self);
}

/// Gerador simples para o desafio do handshake (não precisa ser criptográfico).
fn random_bytes(out: &mut [u8]) {
    let mut x = Instant::now().elapsed().as_nanos() as u64
        ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
        ^ (std::process::id() as u64) << 32;
    for b in out {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
}

/// Pacote de desafio: byte 0 = 1, bytes 1–15 aleatórios com campos derivados e checksum.
pub fn challenge_packet() -> [u8; 16] {
    let mut b = [0u8; 16];
    b[0] = 0x01;
    random_bytes(&mut b[1..16]);
    b[4] = b[2].wrapping_add(b[3]) ^ b[1];
    b[8] = b[5].wrapping_add(b[6]) ^ b[7];
    b[9] = !b[10];
    let sum = b[1..=10].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[11] = sum.wrapping_neg();
    b
}

fn packet(head: &[u8]) -> [u8; 16] {
    let mut p = [0u8; 16];
    p[..head.len()].copy_from_slice(head);
    p
}

/// Situação da porta agora, sem trocar dados com o aparelho.
pub fn probe() -> (Option<PathBuf>, LinkState) {
    let Some(p) = find_port() else { return (None, LinkState::NotFound) };
    let state = match Port::open(&p) {
        Ok(_) => LinkState::NoAnswer,
        Err(e) if e.kind() != std::io::ErrorKind::PermissionDenied => LinkState::NoAnswer,
        Err(_) if cfg!(windows) => LinkState::Busy,
        Err(_) => LinkState::NoPermission,
    };
    (Some(p), state)
}

/// Identificação + desafio + UUID. Devolve a resolução informada pelo painel.
fn handshake(port: &mut impl Transport) -> Result<String, &'static str> {
    port.flush_input();
    let ms = Duration::from_millis;
    // Os literais já têm 16 bytes, com o primeiro valendo 0x01.
    if port.write_all(b"\x01HWCX-TECH-VRFY0", ms(500)).is_err() || port.write_all(b"\x01HWCX-TECH-VRFY1", ms(500)).is_err() {
        return Err("falha ao enviar identificação");
    }
    if port.write_all(&challenge_packet(), ms(500)).is_err() {
        return Err("falha ao enviar desafio");
    }
    let mut reply = [0u8; 17];
    if port.read_exact(&mut reply, ms(800)).is_err() {
        return Err("sem resposta ao desafio");
    }
    if &reply[..9] != b"HWCXTECH-" {
        return Err("resposta inesperada (dispositivo desconhecido)");
    }
    let res: String = reply[9..].iter().take_while(|c| c.is_ascii_digit() || **c == b'x').map(|&c| c as char).collect();
    // Leitura do UUID/parâmetros (não usados, mas fazem parte da sequência).
    if port.write_all(&packet(&[0x10, 0x00]), ms(500)).is_err() {
        return Err("falha ao pedir UUID");
    }
    let mut uuid = [0u8; 32];
    if port.read_exact(&mut uuid, ms(800)).is_err() {
        return Err("sem UUID");
    }
    Ok(res)
}

/// Ritmo do envio, aprendido com o aparelho, e contadores para o log.
#[derive(Default)]
struct Pacer {
    /// Maior espaço livre já anunciado (≈ tamanho do buffer do display).
    capacity: usize,
    /// Pausa entre um bloco e a consulta seguinte.
    gap: Duration,
    frames: u32,
    queries: u32,
    blocks: u32,
}

impl Pacer {
    /// Ajusta a pausa antes da próxima consulta. Cada bloco custa três
    /// transferências USB (consulta, resposta e dados), não importa o tamanho:
    /// o ideal é perguntar quando o buffer já esvaziou pela metade. A faixa foi
    /// medida no aparelho: pausas maiores poupam pouca CPU e atrasam o quadro.
    fn learn(&mut self, space: usize) {
        self.capacity = self.capacity.max(space);
        if space < self.capacity * 35 / 100 {
            self.gap = (self.gap + Duration::from_micros(100)).min(Duration::from_millis(4));
        } else if space > self.capacity * 60 / 100 {
            self.gap = self.gap * 3 / 4;
        }
    }
}

/// Pergunta quanto espaço livre há no buffer do aparelho.
fn query_space(p: &mut impl Transport, first: u8, deadline: Instant) -> Result<usize, IoFail> {
    loop {
        p.write_all(&packet(&[0x05, first]), Duration::from_millis(500))?;
        let mut s = [0u8; 2];
        match p.read_exact(&mut s, Duration::from_millis(200)) {
            Ok(()) => return Ok(u16::from_le_bytes(s) as usize),
            Err(IoFail::Timeout) if Instant::now() < deadline => {
                // A resposta atrasada não pode ser lida como a da próxima consulta.
                let _ = p.read_exact(&mut [0u8; 64], Duration::from_millis(20));
                p.flush_input();
            }
            Err(e) => return Err(e),
        }
    }
}

fn send_frame(p: &mut impl Transport, frame: &[u8; FRAME_BYTES], pace: &mut Pacer) -> Result<(), IoFail> {
    let mut offset = 0usize;
    while offset < FRAME_BYTES {
        // No fim do quadro não pausa: ali a espera só atrasaria a entrega.
        if offset > 0 && FRAME_BYTES - offset > 16 * 1024 && pace.gap >= Duration::from_micros(200) {
            std::thread::sleep(pace.gap);
        }
        let deadline = Instant::now() + Duration::from_secs(1);
        // Espaço >= 512 é um convite: o aparelho passa a esperar os dados, e uma
        // segunda consulta poderia ser lida como imagem. Só repete abaixo disso.
        let space = loop {
            let v = query_space(p, (offset == 0) as u8, deadline)?;
            pace.queries += 1;
            if v >= 512 {
                break v;
            }
            if Instant::now() >= deadline {
                return Err(IoFail::Timeout);
            }
            std::thread::sleep(Duration::from_micros(500));
        };
        if offset > 0 {
            pace.learn(space);
        }
        let n = (space / 512 * 512).min(FRAME_BYTES - offset);
        p.write_all(&frame[offset..offset + n], Duration::from_secs(2))?;
        pace.blocks += 1;
        offset += n;
    }
    pace.frames += 1;
    Ok(())
}

#[derive(Default)]
pub struct SerialPanel {
    port: Option<Port>,
    path: Option<PathBuf>,
    problem: Option<LinkState>,
    pace: Pacer,
}

impl SerialPanel {
    pub fn new() -> Self {
        Self::default()
    }

    fn command(&mut self, head: &[u8]) {
        if let Some(p) = &mut self.port {
            if let Err(e) = p.write_all(&packet(head), Duration::from_millis(500)) {
                log::warn!("display: falha ao enviar comando ({e:?})");
                if e == IoFail::Gone {
                    self.port = None;
                }
            }
        }
    }

    /// Guarda o motivo da falha; só registra no log quando ele muda.
    fn fail(&mut self, state: LinkState, detail: String) -> bool {
        if self.problem != Some(state) {
            log::warn!("{detail}");
            self.problem = Some(state);
        }
        false
    }
}

impl Panel for SerialPanel {
    fn describe(&self) -> String {
        match &self.path {
            Some(p) => format!("serial nativa ({})", p.display()),
            None => "serial nativa".into(),
        }
    }

    fn connect(&mut self) -> bool {
        self.port = None;
        let Some(path) = find_port() else {
            return self.fail(LinkState::NotFound, format!("display {VID}:{PID} não encontrado no USB"));
        };
        let mut port = match Port::open(&path) {
            Ok(p) => p,
            Err(e) => {
                let denied = e.kind() == std::io::ErrorKind::PermissionDenied;
                return if denied && cfg!(target_os = "linux") {
                    self.fail(
                        LinkState::NoPermission,
                        format!(
                            "sem permissão para abrir {}: instale a regra udev (packaging/linux/70-kalkan-rs.rules) ou entre no grupo dono da porta",
                            path.display()
                        ),
                    )
                } else if denied {
                    self.fail(LinkState::Busy, format!("{} está em uso por outro programa", path.display()))
                } else {
                    self.fail(LinkState::NoAnswer, format!("abrindo {}: {e}", path.display()))
                };
            }
        };
        match handshake(&mut port) {
            Ok(res) => {
                log::info!("handshake ok em {} (painel {res})", path.display());
                self.port = Some(port);
                self.path = Some(path);
                self.problem = None;
                true
            }
            Err(e) => self.fail(LinkState::NoAnswer, format!("handshake em {}: {e}", path.display())),
        }
    }

    fn problem(&self) -> LinkState {
        self.problem.unwrap_or(LinkState::Connecting)
    }

    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool {
        let Some(p) = &mut self.port else { return false };
        match send_frame(p, frame, &mut self.pace) {
            Ok(()) => true,
            Err(e) => {
                // No meio de um quadro o aparelho pode estar esperando o resto da
                // imagem: recomeçar com outro handshake é a única forma segura.
                log::debug!("quadro interrompido: {e:?}");
                self.port = None;
                false
            }
        }
    }

    fn alive(&self) -> bool {
        self.port.is_some()
    }

    fn take_stats(&mut self) -> Option<String> {
        let p = std::mem::take(&mut self.pace);
        (self.pace.capacity, self.pace.gap) = (p.capacity, p.gap);
        let n = p.frames.max(1) as f32;
        Some(format!("buffer {} bytes, pausa {:.1?}, {:.1} consultas e {:.1} blocos por quadro", p.capacity, p.gap, p.queries as f32 / n, p.blocks as f32 / n))
    }

    fn set_brightness(&mut self, value: u32) {
        self.command(&[0x08, 0xFF, value.min(100) as u8]);
    }

    fn set_degree(&mut self, degree: u32) {
        self.command(&[0x08, (degree % 4) as u8, 0xFF]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_checksums() {
        for _ in 0..50 {
            let b = challenge_packet();
            assert_eq!(b[0], 1);
            assert_eq!(b[4], b[2].wrapping_add(b[3]) ^ b[1]);
            assert_eq!(b[8], b[5].wrapping_add(b[6]) ^ b[7]);
            assert_eq!(b[9], !b[10]);
            let sum = b[1..=11].iter().fold(0u8, |a, &x| a.wrapping_add(x));
            assert_eq!(sum, 0, "b[11] zera a soma de b[1..=11]");
        }
    }

    /// Aparelho simulado: segue `docs/PROTOCOL.md` do lado do display.
    struct FakeDevice {
        /// Espaço livre devolvido a cada consulta, em rodízio.
        spaces: Vec<u16>,
        asked: usize,
        expect: usize,
        out: Vec<u8>,
        frame: Vec<u8>,
        firsts: Vec<u8>,
        magic: &'static [u8; 17],
    }

    impl FakeDevice {
        fn new(spaces: Vec<u16>) -> Self {
            Self { spaces, asked: 0, expect: 0, out: vec![], frame: vec![], firsts: vec![], magic: b"HWCXTECH-320x240\0" }
        }
    }

    impl Transport for FakeDevice {
        fn write_all(&mut self, buf: &[u8], _: Duration) -> Result<(), IoFail> {
            if self.expect > 0 {
                assert_eq!(buf.len(), self.expect.min(FRAME_BYTES - self.frame.len()), "bloco do tamanho anunciado");
                assert_eq!(buf.len() % 512, 0);
                self.frame.extend_from_slice(buf);
                self.expect = 0;
                return Ok(());
            }
            assert_eq!(buf.len(), 16, "comandos têm 16 bytes");
            match buf[0] {
                0x01 if &buf[1..15] == b"HWCX-TECH-VRFY" => {}
                0x01 => {
                    assert_eq!(buf[1..=11].iter().fold(0u8, |a, &x| a.wrapping_add(x)), 0);
                    self.out.extend_from_slice(self.magic);
                }
                0x10 => self.out.extend_from_slice(&[7; 32]),
                0x05 => {
                    let s = self.spaces[self.asked % self.spaces.len()];
                    self.asked += 1;
                    self.firsts.push(buf[1]);
                    self.out.extend_from_slice(&s.to_le_bytes());
                    self.expect = s as usize / 512 * 512;
                }
                c => panic!("comando inesperado {c:#x}"),
            }
            Ok(())
        }
        fn read_exact(&mut self, buf: &mut [u8], _: Duration) -> Result<(), IoFail> {
            if self.out.len() < buf.len() {
                return Err(IoFail::Timeout);
            }
            buf.copy_from_slice(&self.out[..buf.len()]);
            self.out.drain(..buf.len());
            Ok(())
        }
        fn flush_input(&mut self) {
            self.out.clear();
        }
    }

    #[test]
    fn handshake_with_device() {
        let mut d = FakeDevice::new(vec![]);
        assert_eq!(handshake(&mut d).as_deref(), Ok("320x240"));
        assert!(d.out.is_empty(), "toda a resposta foi consumida");
        d.magic = b"OUTRACOISA-000000";
        assert!(handshake(&mut d).is_err());
    }

    #[test]
    fn frame_respects_device_buffer() {
        let mut frame = [0u8; FRAME_BYTES];
        frame.iter_mut().enumerate().for_each(|(i, b)| *b = (i * 7 / 3) as u8);
        // Buffer cheio (0 e 100 bytes), quebrado (1300) e folgado.
        let mut d = FakeDevice::new(vec![0, 100, 1300, 4096, 65535]);
        assert_eq!(send_frame(&mut d, &frame, &mut Pacer::default()), Ok(()));
        assert!(d.frame == frame, "o quadro chega íntegro e em ordem");
        assert_eq!(d.firsts[..3], [1, 1, 1], "repete a primeira consulta até haver espaço");
        assert!(d.firsts[3..].iter().all(|f| *f == 0));
    }

    /// Buffer que esvazia com o tempo, como o do aparelho, e que pode falhar.
    struct Draining {
        cap: usize,
        rate: f64, // bytes/s
        used: f64,
        last: Instant,
        out: Vec<u8>,
        expect: bool,
        got: usize,
        lose: u32,
        unplug_at: usize,
    }

    impl Draining {
        fn new() -> Self {
            Self { cap: 16384, rate: 20e6, used: 0.0, last: Instant::now(), out: vec![], expect: false, got: 0, lose: 0, unplug_at: usize::MAX }
        }
    }

    impl Transport for Draining {
        fn write_all(&mut self, buf: &[u8], _: Duration) -> Result<(), IoFail> {
            if self.got >= self.unplug_at {
                return Err(IoFail::Gone);
            }
            self.used = (self.used - self.last.elapsed().as_secs_f64() * self.rate).max(0.0);
            self.last = Instant::now();
            if buf.len() == 16 && buf[0] == 0x05 {
                if self.lose > 0 {
                    self.lose -= 1;
                    return Ok(());
                }
                assert!(!self.expect, "consulta no lugar dos dados anunciados");
                let free = self.cap - self.used.ceil() as usize;
                self.out.extend_from_slice(&(free as u16).to_le_bytes());
                self.expect = free >= 512;
            } else {
                assert!(self.expect, "dados sem consulta");
                self.used += buf.len() as f64;
                assert!(self.used <= self.cap as f64, "estourou o buffer do aparelho");
                self.got += buf.len();
                self.expect = false;
            }
            Ok(())
        }
        fn read_exact(&mut self, buf: &mut [u8], _: Duration) -> Result<(), IoFail> {
            if self.out.len() < buf.len() {
                return Err(IoFail::Timeout);
            }
            buf.copy_from_slice(&self.out[..buf.len()]);
            self.out.drain(..buf.len());
            Ok(())
        }
        fn flush_input(&mut self) {
            self.out.clear();
        }
    }

    #[test]
    fn pause_follows_free_space() {
        let mut p = Pacer { capacity: 10_000, ..Default::default() };
        p.learn(1_000); // quase cheio: espera mais
        let up = p.gap;
        assert!(up > Duration::ZERO);
        p.learn(5_000); // na faixa: mantém
        assert_eq!(p.gap, up);
        p.learn(9_000); // quase vazio: espera menos
        assert!(p.gap < up);
        for _ in 0..1000 {
            p.learn(0);
        }
        assert_eq!(p.gap, Duration::from_millis(4));
    }

    #[test]
    fn frames_fit_a_draining_buffer() {
        let (mut d, mut pace) = (Draining::new(), Pacer::default());
        for _ in 0..20 {
            send_frame(&mut d, &[0; FRAME_BYTES], &mut pace).unwrap();
        }
        assert_eq!(d.got, 20 * FRAME_BYTES);
        assert_eq!(pace.frames, 20);
    }

    #[test]
    fn recovers_from_lost_reply_and_detects_unplug() {
        let mut d = Draining::new();
        d.lose = 2;
        assert_eq!(send_frame(&mut d, &[0; FRAME_BYTES], &mut Pacer::default()), Ok(()));
        d.got = 0;
        d.unplug_at = 40_000;
        assert_eq!(send_frame(&mut d, &[0; FRAME_BYTES], &mut Pacer::default()), Err(IoFail::Gone));
    }
}
