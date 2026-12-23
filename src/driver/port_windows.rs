//! Porta serial CDC-ACM no Windows (`COMx`, driver `usbser.sys` do sistema).

use super::serial::{IoFail, Transport, PID, VID};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::Communication::{
    PurgeComm, SetCommState, SetCommTimeouts, SetupComm, COMMTIMEOUTS, DCB, NOPARITY, ONESTOPBIT, PURGE_RXABORT, PURGE_RXCLEAR,
    PURGE_TXABORT, PURGE_TXCLEAR,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE,
    RRF_RT_REG_SZ,
};

struct Key(HKEY);

impl Key {
    fn open(path: &str) -> Option<Self> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(path), 0, KEY_READ, &mut k) }.is_ok().then_some(Self(k))
    }

    fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let r = unsafe { RegEnumKeyExW(self.0, out.len() as u32, PWSTR(buf.as_mut_ptr()), &mut len, None, PWSTR::null(), None, None) };
            if r.is_err() {
                return out;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
    }

    /// Valores de texto da chave.
    fn strings(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut nlen = name.len() as u32;
            let mut data = [0u16; 128];
            let mut dlen = std::mem::size_of_val(&data) as u32;
            let mut ty = REG_VALUE_TYPE::default().0;
            let r = unsafe {
                RegEnumValueW(self.0, i, PWSTR(name.as_mut_ptr()), &mut nlen, None, Some(&mut ty), Some(data.as_mut_ptr() as *mut u8), Some(&mut dlen))
            };
            if r.is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&data[..dlen as usize / 2]).trim_end_matches('\0').to_string());
        }
        out
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn port_name(path: &str) -> Option<String> {
    let mut buf = [0u16; 64];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(path),
            w!("PortName"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..size as usize / 2]).trim_end_matches('\0').to_string())
}

/// Procura a porta COM do display pelo VID/PID, entre as conectadas agora.
/// O registro guarda também aparelhos antigos, por isso o cruzamento com
/// `SERIALCOMM`, que só lista as portas presentes.
pub fn find_port() -> Option<PathBuf> {
    let present = Key::open(r"HARDWARE\DEVICEMAP\SERIALCOMM")?.strings();
    let usb = r"SYSTEM\CurrentControlSet\Enum\USB";
    let prefix = format!("vid_{VID}&pid_{PID}");
    Key::open(usb)?
        .subkeys()
        .into_iter()
        .filter(|d| d.to_lowercase().starts_with(&prefix))
        .flat_map(|d| {
            let dev = format!(r"{usb}\{d}");
            let instances = Key::open(&dev).map(|k| k.subkeys()).unwrap_or_default();
            instances.into_iter().map(move |i| format!(r"{dev}\{i}\Device Parameters")).collect::<Vec<_>>()
        })
        .filter_map(|p| port_name(&p))
        .find(|n| present.iter().any(|p| p.eq_ignore_ascii_case(n)))
        .map(PathBuf::from)
}

pub struct Port {
    h: HANDLE,
}

// O handle é usado por uma única thread por vez (a do driver).
unsafe impl Send for Port {}

impl Drop for Port {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.h) };
    }
}

impl Port {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let name = HSTRING::from(format!(r"\\.\{}", path.display()));
        let win = |e: windows::core::Error| {
            // HRESULT_FROM_WIN32 → código Win32, para `ErrorKind` funcionar.
            std::io::Error::from_raw_os_error(e.code().0 & 0xFFFF)
        };
        unsafe {
            let h = CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .map_err(win)?;
            let port = Self { h };
            SetupComm(h, 1024, 1024).map_err(win)?;
            // 8N1; a taxa é ignorada pelo CDC-ACM, mas precisa ser válida.
            // Bits: fBinary (0), fDtrControl=ENABLE (4), fRtsControl=ENABLE (12).
            let dcb = DCB {
                DCBlength: std::mem::size_of::<DCB>() as u32,
                BaudRate: 115_200,
                _bitfield: 1 | (1 << 4) | (1 << 12),
                ByteSize: 8,
                Parity: NOPARITY,
                StopBits: ONESTOPBIT,
                ..Default::default()
            };
            SetCommState(h, &dcb).map_err(win)?;
            // Leitura: volta assim que chegar algum byte, ou após 50 ms sem nada.
            let t = COMMTIMEOUTS {
                ReadIntervalTimeout: u32::MAX,
                ReadTotalTimeoutMultiplier: u32::MAX,
                ReadTotalTimeoutConstant: 50,
                WriteTotalTimeoutMultiplier: 0,
                WriteTotalTimeoutConstant: 2000,
            };
            SetCommTimeouts(h, &t).map_err(win)?;
            PurgeComm(h, PURGE_RXABORT | PURGE_RXCLEAR | PURGE_TXABORT | PURGE_TXCLEAR).map_err(win)?;
            Ok(port)
        }
    }
}

impl Transport for Port {
    fn write_all(&mut self, mut buf: &[u8], timeout: Duration) -> Result<(), IoFail> {
        let deadline = Instant::now() + timeout;
        while !buf.is_empty() {
            let mut n = 0u32;
            if unsafe { WriteFile(self.h, Some(buf), Some(&mut n), None) }.is_err() {
                return Err(IoFail::Gone);
            }
            buf = &buf[n as usize..];
            if !buf.is_empty() && Instant::now() >= deadline {
                return Err(IoFail::Timeout);
            }
        }
        Ok(())
    }

    fn read_exact(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), IoFail> {
        let deadline = Instant::now() + timeout;
        let mut got = 0;
        while got < buf.len() {
            let mut n = 0u32;
            if unsafe { ReadFile(self.h, Some(&mut buf[got..]), Some(&mut n), None) }.is_err() {
                return Err(IoFail::Gone);
            }
            got += n as usize;
            if got < buf.len() && Instant::now() >= deadline {
                return Err(IoFail::Timeout);
            }
        }
        Ok(())
    }

    fn flush_input(&mut self) {
        let _ = unsafe { PurgeComm(self.h, PURGE_RXCLEAR) };
    }
}
