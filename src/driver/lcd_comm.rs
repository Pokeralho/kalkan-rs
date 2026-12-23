//! Wrapper seguro para `LcdComm.dll` (GAMDIAS / KALKAN) carregada em runtime.
//!
//! Assinaturas (x64, `stdcall` == ABI "system"):
//! ```c
//! void     SetUsbID(const uint32_t* pUsbList, uint32_t length);
//! void     UsbDeviceEvent(void);
//! void     GetDevices(uint8_t* pDeviceList);              // 128 bytes
//! bool     PlayOneRGBFrame(uint8_t index, const uint8_t* pRGB, uint32_t size);
//! uint32_t SetDeviceBrightness(uint32_t index, uint32_t brightness);
//! uint32_t SetDeviceDegree(uint32_t index, uint32_t degree);
//! ```

use super::FRAME_BYTES;
use anyhow::{anyhow, Context, Result};
use libloading::{Library, Symbol};
use std::path::{Path, PathBuf};

/// VID 0x1B80 / PID 0xB550 combinados.
pub const USB_ID: u32 = 0x1B80_B550;
pub const DEFAULT_DLL: &str = r"C:\Program Files\KALKAN\LcdComm.dll";

type FnSetUsbId = unsafe extern "system" fn(*const u32, u32);
type FnVoid = unsafe extern "system" fn();
type FnGetDevices = unsafe extern "system" fn(*mut u8);
// `bool` em C++/MSVC ocupa 1 byte; lido como u8 para nunca gerar UB.
type FnPlayFrame = unsafe extern "system" fn(u8, *const u8, u32) -> u8;
type FnSetU32 = unsafe extern "system" fn(u32, u32) -> u32;

pub struct LcdComm {
    set_usb_id: FnSetUsbId,
    usb_device_event: FnVoid,
    get_devices: FnGetDevices,
    play_one_rgb_frame: FnPlayFrame,
    set_device_brightness: FnSetU32,
    set_device_degree: FnSetU32,
    // Mantém a DLL carregada enquanto os ponteiros acima existirem.
    _lib: Library,
    pub path: PathBuf,
}

// Os ponteiros de função são apenas endereços dentro da DLL carregada;
// o objeto inteiro vive e é usado numa única thread (a do driver).
unsafe impl Send for LcdComm {}

impl LcdComm {
    /// Procura a DLL: caminho explícito → caminho padrão → pasta do executável → diretório atual.
    pub fn load(explicit: Option<&Path>) -> Result<Self> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(p) = explicit {
            candidates.push(p.to_path_buf());
        }
        candidates.push(PathBuf::from(DEFAULT_DLL));
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            candidates.push(dir.join("LcdComm.dll"));
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("LcdComm.dll"));
        }

        let mut last_err = anyhow!("LcdComm.dll não encontrada");
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            match unsafe { Self::load_from(&path) } {
                Ok(l) => return Ok(l),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    unsafe fn load_from(path: &Path) -> Result<Self> {
        // A DLL pode depender de outras DLLs da mesma pasta: carregamos com o
        // diretório dela na ordem de busca.
        let lib = {
            use libloading::os::windows::{Library as WinLib, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR};
            WinLib::load_with_flags(path, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS)
                .map(Library::from)
                .with_context(|| format!("carregando {}", path.display()))?
        };

        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                let s: Symbol<$ty> = lib
                    .get(concat!($name, "\0").as_bytes())
                    .with_context(|| format!("símbolo {} ausente", $name))?;
                *s
            }};
        }

        Ok(Self {
            set_usb_id: sym!("SetUsbID", FnSetUsbId),
            usb_device_event: sym!("UsbDeviceEvent", FnVoid),
            get_devices: sym!("GetDevices", FnGetDevices),
            play_one_rgb_frame: sym!("PlayOneRGBFrame", FnPlayFrame),
            set_device_brightness: sym!("SetDeviceBrightness", FnSetU32),
            set_device_degree: sym!("SetDeviceDegree", FnSetU32),
            _lib: lib,
            path: path.to_path_buf(),
        })
    }

    /// Registra o VID/PID, abre o dispositivo e verifica se ele respondeu.
    pub fn connect(&self) -> bool {
        let ids = [USB_ID];
        let mut list = [0u8; 128];
        unsafe {
            (self.set_usb_id)(ids.as_ptr(), ids.len() as u32);
            (self.usb_device_event)();
            (self.get_devices)(list.as_mut_ptr());
        }
        list[0] > 0
    }

    pub fn play_frame(&self, frame: &[u8; FRAME_BYTES]) -> bool {
        unsafe { (self.play_one_rgb_frame)(0, frame.as_ptr(), FRAME_BYTES as u32) != 0 }
    }

    pub fn set_brightness(&self, value: u32) -> u32 {
        unsafe { (self.set_device_brightness)(0, value.min(100)) }
    }

    /// `degree`: 0=0°, 1=90°, 2=180°, 3=270°
    pub fn set_degree(&self, degree: u32) -> u32 {
        unsafe { (self.set_device_degree)(0, degree % 4) }
    }
}

impl super::Panel for LcdComm {
    fn describe(&self) -> String {
        format!("LcdComm.dll ({})", self.path.display())
    }
    fn connect(&mut self) -> bool {
        LcdComm::connect(self)
    }
    fn problem(&self) -> super::LinkState {
        // A DLL só diz "sem aparelho"; a lista de portas do sistema distingue os casos.
        super::serial::probe().1
    }
    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool {
        LcdComm::play_frame(self, frame)
    }
    fn set_brightness(&mut self, value: u32) {
        LcdComm::set_brightness(self, value);
    }
    fn set_degree(&mut self, degree: u32) {
        LcdComm::set_degree(self, degree);
    }
}
