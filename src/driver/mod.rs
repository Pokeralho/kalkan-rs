//! Camada de comunicação com o display.

#[cfg(windows)]
pub mod lcd_comm;
#[cfg(target_os = "linux")]
mod port_linux;
#[cfg(windows)]
mod port_windows;
pub mod serial;

use crossbeam_channel::Receiver;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;
use std::time::Duration;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;
pub const PIXELS: usize = WIDTH * HEIGHT;
/// 320 * 240 * 2 bytes (RGB565 big-endian).
pub const FRAME_BYTES: usize = PIXELS * 2;

pub type Frame565 = Box<[u8; FRAME_BYTES]>;

pub fn blank_frame() -> Frame565 {
    vec![0u8; FRAME_BYTES]
        .into_boxed_slice()
        .try_into()
        .expect("tamanho de frame")
}

/// Triple buffer: o renderizador publica frames sem nunca bloquear esperando
/// o USB, e o driver sempre consome o frame mais recente.
///
/// * `back`  – pertence ao produtor (renderizador)
/// * `mid`   – frame pronto mais recente (troca sob mutex, apenas swap de ponteiro)
/// * `front` – pertence ao consumidor (thread do driver)
pub struct TripleBuffer {
    mid: Mutex<(Frame565, bool)>,
    cv: Condvar,
}

impl TripleBuffer {
    pub fn new() -> Self {
        Self {
            mid: Mutex::new((blank_frame(), false)),
            cv: Condvar::new(),
        }
    }

    /// Publica `back` e devolve um buffer livre para o próximo frame.
    pub fn publish(&self, back: &mut Frame565) {
        let mut g = self.mid.lock().unwrap();
        std::mem::swap(&mut g.0, back);
        g.1 = true;
        drop(g);
        self.cv.notify_one();
    }

    /// Troca `front` pelo frame mais recente se houver um novo.
    /// Espera até `timeout`. Retorna `true` se um novo frame chegou.
    pub fn take(&self, front: &mut Frame565, timeout: Duration) -> bool {
        let g = self.mid.lock().unwrap();
        let (mut g, _) = self
            .cv
            .wait_timeout_while(g, timeout, |s| !s.1)
            .unwrap();
        if g.1 {
            std::mem::swap(&mut g.0, front);
            g.1 = false;
            true
        } else {
            false
        }
    }

    /// Acorda o consumidor (ex.: para processar um comando).
    pub fn poke(&self) {
        self.cv.notify_one();
    }
}

impl Default for TripleBuffer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DriverCmd {
    Brightness(u32),
    /// 0..=3
    Rotation(u32),
    Shutdown,
}

/// Um pouco acima do normal: o display continua fluido com o PC em 100% de uso
/// (jogos), sem gastar mais CPU. No Linux exigiria root, então não faz nada.
pub fn raise_thread_priority() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
}

/// Tempo de CPU (kernel + usuário) consumido pela thread atual.
pub fn thread_cpu_time() -> Duration {
    let (k, u) = thread_cpu_split();
    k + u
}

/// Tempo de CPU da thread atual separado em (kernel, usuário).
#[cfg(windows)]
pub fn thread_cpu_split() -> (Duration, Duration) {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe {
        if GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u).is_err() {
            return (Duration::ZERO, Duration::ZERO);
        }
    }
    let t = |f: FILETIME| Duration::from_nanos((((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) * 100);
    (t(k), t(u))
}

/// Tempo de CPU da thread atual separado em (kernel, usuário).
#[cfg(target_os = "linux")]
pub fn thread_cpu_split() -> (Duration, Duration) {
    // /proc/thread-self/stat: campos 14 (utime) e 15 (stime), em ticks.
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/stat") else { return (Duration::ZERO, Duration::ZERO) };
    let rest = s.rsplit_once(')').map(|(_, r)| r).unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let tick = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let get = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / tick;
    // Após o ')', o campo 3 (state) é o índice 0: utime=14 → 11, stime=15 → 12.
    (Duration::from_secs_f64(get(12)), Duration::from_secs_f64(get(11)))
}

/// Um painel físico capaz de receber quadros RGB565.
pub trait Panel: Send {
    fn describe(&self) -> String;
    /// Abre/reabre a conexão (handshake incluído). `true` se o display respondeu.
    fn connect(&mut self) -> bool;
    /// Motivo da última falha de `connect`.
    fn problem(&self) -> LinkState;
    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool;
    /// `false` = a ligação caiu de vez; reconecta sem esperar novas falhas.
    fn alive(&self) -> bool {
        true
    }
    /// Detalhes do envio desde a última chamada, para o log.
    fn take_stats(&mut self) -> Option<String> {
        None
    }
    fn set_brightness(&mut self, value: u32);
    /// 0=0°, 1=90°, 2=180°, 3=270°
    fn set_degree(&mut self, degree: u32);
}

/// Escolhe o driver: `native` (protocolo serial próprio), `dll` (`LcdComm.dll` do
/// software oficial) ou `auto` (o nativo, com a DLL de reserva se ela existir).
fn open_panel(kind: &str, dll_path: Option<&std::path::Path>) -> Box<dyn Panel> {
    #[cfg(windows)]
    match kind {
        "native" => {}
        "dll" => match lcd_comm::LcdComm::load(dll_path) {
            Ok(l) => return Box::new(l),
            Err(e) => log::warn!("{e:#}; usando o driver nativo"),
        },
        _ => return Box::new(AutoPanel { native: serial::SerialPanel::new(), dll_path: dll_path.map(Into::into), dll: None, silent: 0 }),
    }
    let _ = (kind, dll_path);
    Box::new(serial::SerialPanel::new())
}

/// Driver nativo; se o aparelho não responder a ele, passa a usar a DLL instalada.
#[cfg(windows)]
struct AutoPanel {
    native: serial::SerialPanel,
    dll_path: Option<std::path::PathBuf>,
    /// Uma vez em uso, continua: a DLL mantém a porta aberta por conta própria.
    dll: Option<lcd_comm::LcdComm>,
    /// Tentativas seguidas em que o aparelho estava lá e não respondeu.
    silent: u32,
}

#[cfg(windows)]
impl AutoPanel {
    fn cur(&mut self) -> &mut dyn Panel {
        match &mut self.dll {
            Some(d) => d,
            None => &mut self.native,
        }
    }
}

#[cfg(windows)]
impl Panel for AutoPanel {
    fn describe(&self) -> String {
        self.dll.as_ref().map(|d| d.describe()).unwrap_or_else(|| self.native.describe())
    }
    fn connect(&mut self) -> bool {
        if self.cur().connect() {
            self.silent = 0;
            return true;
        }
        // Cabo solto ou porta ocupada não se resolvem trocando de driver.
        if self.dll.is_some() || self.native.problem() != LinkState::NoAnswer {
            self.silent = 0;
            return false;
        }
        self.silent += 1;
        if self.silent < 5 {
            return false;
        }
        // Daqui em diante fica com a DLL: ela tem threads próprias e descarregá-la
        // com o processo aberto não é seguro.
        self.silent = 0;
        let Ok(dll) = lcd_comm::LcdComm::load(self.dll_path.as_deref()) else { return false };
        log::info!("o driver nativo não teve resposta; usando a LcdComm.dll");
        self.dll.insert(dll).connect()
    }
    fn problem(&self) -> LinkState {
        self.dll.as_ref().map(|d| d.problem()).unwrap_or_else(|| self.native.problem())
    }
    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool {
        self.cur().play_frame(frame)
    }
    fn alive(&self) -> bool {
        self.dll.is_some() || self.native.alive()
    }
    fn take_stats(&mut self) -> Option<String> {
        self.cur().take_stats()
    }
    fn set_brightness(&mut self, value: u32) {
        self.cur().set_brightness(value);
    }
    fn set_degree(&mut self, degree: u32) {
        self.cur().set_degree(degree);
    }
}

/// Situação da ligação com o display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LinkState {
    Connecting,
    Connected,
    /// Nenhum aparelho com o VID/PID do display no USB.
    NotFound,
    /// Porta aberta por outro programa.
    Busy,
    /// Linux: falta a regra udev.
    NoPermission,
    /// O aparelho está lá, mas não respondeu.
    NoAnswer,
}

impl LinkState {
    const ALL: [Self; 6] = [Self::Connecting, Self::Connected, Self::NotFound, Self::Busy, Self::NoPermission, Self::NoAnswer];

    /// Identificador estável, gravado no arquivo de status.
    pub fn id(self) -> &'static str {
        match self {
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::NotFound => "not_found",
            Self::Busy => "busy",
            Self::NoPermission => "no_permission",
            Self::NoAnswer => "no_answer",
        }
    }

    /// Frase curta para a bandeja.
    pub fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Procurando o display…",
            Self::Connected => "Display conectado",
            Self::NotFound => "Display não encontrado: confira o cabo USB",
            Self::Busy => "Display em uso por outro programa: feche o software oficial",
            Self::NoPermission => "Sem permissão para usar o display",
            Self::NoAnswer => "O display não respondeu: reconecte o cabo USB",
        }
    }
}

/// Status compartilhado com a UI.
#[derive(Default)]
pub struct DriverStatus {
    state: AtomicU8,
}

impl DriverStatus {
    pub fn get(&self) -> LinkState {
        LinkState::ALL[self.state.load(Ordering::Relaxed) as usize]
    }

    /// Publica a situação e a grava em `status.json`, lido pelo Kalkan Studio.
    fn set(&self, s: LinkState, driver: &str) {
        self.state.store(s as u8, Ordering::Relaxed);
        let json = serde_json::json!({ "state": s.id(), "message": s.label(), "driver": driver });
        if let Err(e) = std::fs::write(status_path(), json.to_string()) {
            log::debug!("status.json: {e}");
        }
    }
}

pub fn status_path() -> std::path::PathBuf {
    crate::config::Config::base_dir().join("status.json")
}

/// Mede um driver no aparelho real: `secs` segundos a `fps` quadros por segundo
/// (0 = o mais rápido possível). Exige o display livre.
pub fn bench(kind: &str, fps: u32, secs: u64) -> anyhow::Result<String> {
    let mut p = open_panel(kind, None);
    let t0 = Instant::now();
    while !p.connect() {
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(5), "{}", p.problem().label());
        std::thread::sleep(Duration::from_millis(200));
    }
    let connect = t0.elapsed();
    let mut frame = blank_frame();
    let mut times = Vec::new();
    let (start, cpu0, mut failed) = (Instant::now(), process_cpu(t0), 0);
    while start.elapsed() < Duration::from_secs(secs) {
        // Degradê em movimento: todo quadro é diferente do anterior.
        let n = times.len();
        for (i, px) in frame.chunks_exact_mut(2).enumerate() {
            let v = (((i % WIDTH + n * 2) / 10 % 32) as u16) << 11 | (((i / WIDTH + n) / 4 % 64) as u16) << 5;
            px.copy_from_slice(&v.to_be_bytes());
        }
        let t = Instant::now();
        failed += !p.play_frame(&frame) as u32;
        times.push(t.elapsed());
        if fps > 0 {
            let next = start + Duration::from_secs_f64(times.len() as f64 / fps as f64);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }
    let el = start.elapsed().as_secs_f64();
    let cpu1 = process_cpu(t0);
    let cpu = (cpu1.0 - cpu0.0) / (cpu1.1 - cpu0.1) * 100.0;
    p.play_frame(&blank_frame());
    let n = times.len();
    times.sort();
    Ok(format!(
        "{}: conexão {connect:.0?} | {:.1} fps | quadro: mediana {:.1?}, p99 {:.1?} | CPU do processo {cpu:.2}% de um núcleo | {failed} falhas{}",
        p.describe(),
        n as f64 / el,
        times[n / 2],
        times[n * 99 / 100],
        p.take_stats().map(|s| format!(" | {s}")).unwrap_or_default()
    ))
}

/// CPU gasta pelo processo inteiro (a DLL trabalha também em threads próprias) e
/// o relógio na mesma unidade. No Windows conta ciclos: o tempo de CPU comum é
/// amostrado a cada ~15 ms e erra com threads que acordam por microssegundos.
fn process_cpu(start: Instant) -> (f64, f64) {
    #[cfg(all(windows, target_arch = "x86_64"))]
    unsafe {
        use windows::Win32::System::{Threading::GetCurrentProcess, WindowsProgramming::QueryProcessCycleTime};
        let _ = start;
        let mut c = 0u64;
        let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut c);
        (c as f64, std::arch::x86_64::_rdtsc() as f64)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    (thread_cpu_time().as_secs_f64(), start.elapsed().as_secs_f64())
}

/// Loop da thread do driver: consome frames do triple buffer, aplica comandos,
/// reenvia keep-alive e reconecta automaticamente após desconexão do cabo.
pub fn run_driver_thread(
    kind: String,
    dll_path: Option<std::path::PathBuf>,
    frames: Arc<TripleBuffer>,
    cmds: Receiver<DriverCmd>,
    status: Arc<DriverStatus>,
    mut brightness: u32,
    mut rotation: u32,
) {
    let mut l = open_panel(&kind, dll_path.as_deref());
    log::info!("driver do display: {}", l.describe());
    status.set(LinkState::Connecting, &l.describe());

    let mut front: Frame565 = blank_frame();
    let mut have_frame = false;
    let mut connected = false;
    let mut failures = 0u32;
    let mut last_attempt = Instant::now() - Duration::from_secs(60);
    let mut last_send = Instant::now();
    let (mut stat_frames, mut stat_time, mut stat_since) = (0u32, Duration::ZERO, Instant::now());
    let mut stat_cpu = thread_cpu_split();
    let mut last_sent: Frame565 = blank_frame();
    let mut skipped = 0u32;
    const KEEPALIVE: Duration = Duration::from_millis(1000);
    const RETRY: Duration = Duration::from_secs(1);

    loop {
        // Comandos pendentes
        while let Ok(cmd) = cmds.try_recv() {
            match cmd {
                DriverCmd::Shutdown => {
                    if connected {
                        // Deixa a tela preta ao sair.
                        l.play_frame(&blank_frame());
                    }
                    let _ = std::fs::remove_file(status_path());
                    return;
                }
                DriverCmd::Brightness(b) => {
                    brightness = b;
                    log::debug!("brilho do display: {b}%");
                    if connected {
                        l.set_brightness(b);
                    }
                }
                DriverCmd::Rotation(r) => {
                    rotation = r;
                    if connected {
                        l.set_degree(r);
                    }
                }
            }
        }

        if !connected {
            if last_attempt.elapsed() >= RETRY {
                last_attempt = Instant::now();
                if l.connect() {
                    log::info!("display conectado");
                    connected = true;
                    failures = 0;
                    l.set_brightness(brightness);
                    l.set_degree(rotation);
                    status.set(LinkState::Connected, &l.describe());
                    if have_frame && l.play_frame(&front) {
                        last_sent.copy_from_slice(&front[..]);
                    }
                } else {
                    let p = l.problem();
                    if p != status.get() {
                        log::info!("{} (nova tentativa a cada {RETRY:?})", p.label());
                        status.set(p, &l.describe());
                    }
                }
            }
            if !connected {
                // Mantém o frame mais recente para enviar assim que reconectar.
                if frames.take(&mut front, Duration::from_millis(250)) {
                    have_frame = true;
                }
                continue;
            }
        }

        let wait = KEEPALIVE.saturating_sub(last_send.elapsed());
        let mut fresh = frames.take(&mut front, wait);
        // Quadro idêntico ao último enviado: não gasta USB (o custo de CPU do
        // envio é quase todo do driver usbser.sys, proporcional aos bytes).
        if fresh && have_frame && front[..] == last_sent[..] {
            fresh = false;
            skipped += 1;
        }
        have_frame |= fresh;
        if !(fresh || (have_frame && last_send.elapsed() >= KEEPALIVE)) {
            continue;
        }

        last_send = Instant::now();
        let ok = l.play_frame(&front);
        if ok {
            last_sent.copy_from_slice(&front[..]);
        }
        stat_time += last_send.elapsed();
        stat_frames += 1;
        if stat_since.elapsed() >= Duration::from_secs(10) {
            let cpu = thread_cpu_split();
            let el = stat_since.elapsed().as_secs_f64();
            log::debug!(
                "driver: {:.1} fps ({skipped} repetidos ignorados), envio médio {:?}, CPU da thread: kernel {:.2}% + usuário {:.2}% de um núcleo",
                stat_frames as f64 / el,
                stat_time / stat_frames.max(1),
                (cpu.0 - stat_cpu.0).as_secs_f64() / el * 100.0,
                (cpu.1 - stat_cpu.1).as_secs_f64() / el * 100.0
            );
            if let Some(s) = l.take_stats() {
                log::debug!("driver: {s}");
            }
            stat_cpu = cpu;
            skipped = 0;
            (stat_frames, stat_time, stat_since) = (0, Duration::ZERO, Instant::now());
        }
        if ok {
            failures = 0;
        } else {
            failures += 1;
            if failures >= 3 || !l.alive() {
                log::warn!("display parou de responder; tentando reconectar");
                connected = false;
                status.set(LinkState::Connecting, &l.describe());
                last_attempt = Instant::now() - RETRY;
            }
        }
    }
}
