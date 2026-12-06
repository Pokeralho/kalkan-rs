//! Driver nativo (Linux): fala o protocolo do display direto pela porta serial
//! CDC-ACM (`/dev/ttyACM*`), sem a `LcdComm.dll`. O protocolo foi obtido por
//! engenharia reversa da DLL e está documentado em `docs/PROTOCOL.md`.

use super::{Panel, FRAME_BYTES};
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VID: &str = "1b80";
const PID: &str = "b550";

/// Procura a porta `/dev/ttyACM*` cujo dispositivo USB tem o VID/PID do display.
pub fn find_port() -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir("/sys/class/tty")
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("ttyACM"))
        .filter(|e| {
            // .../ttyACMx/device → interface USB; o diretório pai tem idVendor/idProduct.
            let Ok(dev) = std::fs::canonicalize(e.path().join("device")) else { return false };
            let Some(usb) = dev.parent() else { return false };
            let rd = |f: &str| std::fs::read_to_string(usb.join(f)).map(|s| s.trim().to_lowercase()).unwrap_or_default();
            rd("idVendor") == VID && rd("idProduct") == PID
        })
        .map(|e| Path::new("/dev").join(e.file_name()))
        .collect();
    found.sort();
    found.into_iter().next()
}

struct Port {
    fd: OwnedFd,
}

impl Port {
    fn open(path: &Path) -> std::io::Result<Self> {
        let c = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC | libc::O_NONBLOCK) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        unsafe {
            // Modo raw 8N1 (a taxa é ignorada pelo CDC-ACM, mas precisa ser válida).
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd.as_raw_fd(), &mut t) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::cfmakeraw(&mut t);
            t.c_cflag |= libc::CLOCAL | libc::CREAD;
            t.c_cc[libc::VMIN] = 0;
            t.c_cc[libc::VTIME] = 0;
            libc::cfsetispeed(&mut t, libc::B115200);
            libc::cfsetospeed(&mut t, libc::B115200);
            if libc::tcsetattr(fd.as_raw_fd(), libc::TCSANOW, &t) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::tcflush(fd.as_raw_fd(), libc::TCIOFLUSH);
        }
        Ok(Self { fd })
    }

    fn poll(&self, events: i16, timeout: Duration) -> bool {
        let mut p = libc::pollfd { fd: self.fd.as_raw_fd(), events, revents: 0 };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        let r = unsafe { libc::poll(&mut p, 1, ms) };
        r > 0 && (p.revents & events) != 0 && (p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) == 0
    }

    fn write_all(&self, mut buf: &[u8], timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while !buf.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.poll(libc::POLLOUT, left) {
                return false;
            }
            let n = unsafe { libc::write(self.fd.as_raw_fd(), buf.as_ptr() as *const _, buf.len()) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return false;
            }
            buf = &buf[n as usize..];
        }
        true
    }

    fn read_exact(&self, buf: &mut [u8], timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut got = 0;
        while got < buf.len() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.poll(libc::POLLIN, left) {
                return false;
            }
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf[got..].as_mut_ptr() as *mut _, buf.len() - got) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return false;
            }
            if n == 0 {
                continue;
            }
            got += n as usize;
        }
        true
    }

    fn flush_input(&self) {
        unsafe {
            libc::tcflush(self.fd.as_raw_fd(), libc::TCIFLUSH);
        }
    }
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

pub struct SerialPanel {
    port: Option<Port>,
    path: Option<PathBuf>,
    warned_permission: bool,
}

impl SerialPanel {
    pub fn new() -> Self {
        Self { port: None, path: None, warned_permission: false }
    }

    fn handshake(port: &Port) -> Result<String, &'static str> {
        port.flush_input();
        let ms = |v| Duration::from_millis(v);
        let mut v0 = packet(b"\x01HWCX-TECH-VRFY0");
        v0[0] = 0x01;
        let mut v1 = packet(b"\x01HWCX-TECH-VRFY1");
        v1[0] = 0x01;
        if !port.write_all(&v0, ms(500)) || !port.write_all(&v1, ms(500)) {
            return Err("falha ao enviar identificação");
        }
        if !port.write_all(&challenge_packet(), ms(500)) {
            return Err("falha ao enviar desafio");
        }
        let mut reply = [0u8; 17];
        if !port.read_exact(&mut reply, ms(800)) {
            return Err("sem resposta ao desafio");
        }
        if &reply[..9] != b"HWCXTECH-" {
            return Err("resposta inesperada (dispositivo desconhecido)");
        }
        let res: String = reply[9..].iter().take_while(|c| c.is_ascii_alphanumeric()).map(|&c| c as char).collect();
        // Leitura do UUID/parâmetros (não usados, mas fazem parte da sequência).
        if !port.write_all(&packet(&[0x10, 0x00]), ms(500)) {
            return Err("falha ao pedir UUID");
        }
        let mut uuid = [0u8; 32];
        if !port.read_exact(&mut uuid, ms(800)) {
            return Err("sem UUID");
        }
        Ok(res)
    }

    fn command(&mut self, head: &[u8]) {
        if let Some(p) = &self.port {
            if !p.write_all(&packet(head), Duration::from_millis(2000)) {
                log::warn!("display: falha ao enviar comando");
            }
        }
    }
}

impl Default for SerialPanel {
    fn default() -> Self {
        Self::new()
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
            log::debug!("display {VID}:{PID} não encontrado em /dev/ttyACM*");
            return false;
        };
        let port = match Port::open(&path) {
            Ok(p) => p,
            Err(e) => {
                if e.kind() == std::io::ErrorKind::PermissionDenied && !self.warned_permission {
                    self.warned_permission = true;
                    log::error!(
                        "sem permissão para abrir {} — instale a regra udev (packaging/linux/70-kalkan-rs.rules) ou entre no grupo dono da porta",
                        path.display()
                    );
                } else {
                    log::debug!("abrindo {}: {e}", path.display());
                }
                return false;
            }
        };
        match Self::handshake(&port) {
            Ok(res) => {
                log::info!("handshake ok em {} (painel {res})", path.display());
                self.port = Some(port);
                self.path = Some(path);
                true
            }
            Err(e) => {
                log::warn!("handshake em {}: {e}", path.display());
                false
            }
        }
    }

    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool {
        let Some(p) = &self.port else { return false };
        let mut offset = 0usize;
        let mut first = 1u8;
        while offset < FRAME_BYTES {
            // Pergunta quanto espaço livre o buffer do aparelho tem (até 1 s).
            let start = Instant::now();
            let space = loop {
                if !p.write_all(&packet(&[0x05, first]), Duration::from_millis(2000)) {
                    return false;
                }
                let mut s = [0u8; 2];
                if p.read_exact(&mut s, Duration::from_millis(200)) {
                    let v = u16::from_le_bytes(s) as usize;
                    if v >= 512 {
                        break v;
                    }
                }
                if start.elapsed() > Duration::from_secs(1) {
                    return false;
                }
            };
            let n = ((space / 512) * 512).min(FRAME_BYTES - offset);
            if !p.write_all(&frame[offset..offset + n], Duration::from_secs(5)) {
                return false;
            }
            offset += n;
            first = 0;
        }
        true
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
}
