//! Porta serial CDC-ACM no Linux (`/dev/ttyACM*`), via termios + `poll()`.

use super::serial::{IoFail, Transport, PID, VID};
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

pub struct Port {
    fd: OwnedFd,
}

impl Port {
    pub fn open(path: &Path) -> std::io::Result<Self> {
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

    fn poll(&self, events: i16, timeout: Duration) -> Result<(), IoFail> {
        let mut p = libc::pollfd { fd: self.fd.as_raw_fd(), events, revents: 0 };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        let r = unsafe { libc::poll(&mut p, 1, ms) };
        if r > 0 && (p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            return Err(IoFail::Gone);
        }
        if r > 0 && (p.revents & events) != 0 { Ok(()) } else { Err(IoFail::Timeout) }
    }
}

impl Transport for Port {
    fn write_all(&mut self, mut buf: &[u8], timeout: Duration) -> Result<(), IoFail> {
        let deadline = Instant::now() + timeout;
        while !buf.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(IoFail::Timeout);
            }
            self.poll(libc::POLLOUT, left)?;
            let n = unsafe { libc::write(self.fd.as_raw_fd(), buf.as_ptr() as *const _, buf.len()) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(IoFail::Gone);
            }
            buf = &buf[n as usize..];
        }
        Ok(())
    }

    fn read_exact(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), IoFail> {
        let deadline = Instant::now() + timeout;
        let mut got = 0;
        while got < buf.len() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(IoFail::Timeout);
            }
            self.poll(libc::POLLIN, left)?;
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf[got..].as_mut_ptr() as *mut _, buf.len() - got) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(IoFail::Gone);
            }
            // 0 = nada disponível ainda; porta removida aparece como POLLHUP/POLLERR.
            if n == 0 {
                continue;
            }
            got += n as usize;
        }
        Ok(())
    }

    fn flush_input(&mut self) {
        unsafe {
            libc::tcflush(self.fd.as_raw_fd(), libc::TCIFLUSH);
        }
    }
}
