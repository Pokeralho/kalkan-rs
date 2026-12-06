//! Camada de comunicação com o display.

#[cfg(windows)]
pub mod lcd_comm;
#[cfg(target_os = "linux")]
pub mod serial_linux;

use crossbeam_channel::Receiver;
use std::sync::atomic::{AtomicBool, Ordering};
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
    fn play_frame(&mut self, frame: &[u8; FRAME_BYTES]) -> bool;
    fn set_brightness(&mut self, value: u32);
    /// 0=0°, 1=90°, 2=180°, 3=270°
    fn set_degree(&mut self, degree: u32);
}

/// Windows: `LcdComm.dll` do software oficial.
#[cfg(windows)]
fn open_panel(dll_path: Option<&std::path::Path>) -> Option<Box<dyn Panel>> {
    match lcd_comm::LcdComm::load(dll_path) {
        Ok(l) => Some(Box::new(l)),
        Err(e) => {
            log::error!("driver indisponível: {e:#}. Rodando sem hardware.");
            None
        }
    }
}

/// Linux: protocolo serial nativo (sem DLL).
#[cfg(target_os = "linux")]
fn open_panel(_dll_path: Option<&std::path::Path>) -> Option<Box<dyn Panel>> {
    Some(Box::new(serial_linux::SerialPanel::new()))
}

/// Status compartilhado com a UI.
#[derive(Default)]
pub struct DriverStatus {
    pub connected: AtomicBool,
}

/// Loop da thread do driver: consome frames do triple buffer, aplica comandos,
/// reenvia keep-alive e reconecta automaticamente após desconexão do cabo.
pub fn run_driver_thread(
    dll_path: Option<std::path::PathBuf>,
    frames: Arc<TripleBuffer>,
    cmds: Receiver<DriverCmd>,
    status: Arc<DriverStatus>,
    mut brightness: u32,
    mut rotation: u32,
) {
    let mut lcd = open_panel(dll_path.as_deref());
    if let Some(p) = &lcd {
        log::info!("driver do display: {}", p.describe());
    }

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
    const RETRY: Duration = Duration::from_secs(2);

    loop {
        // Comandos pendentes
        while let Ok(cmd) = cmds.try_recv() {
            match cmd {
                DriverCmd::Shutdown => {
                    if let (Some(l), true) = (&mut lcd, connected) {
                        // Deixa a tela preta ao sair.
                        l.play_frame(&blank_frame());
                    }
                    return;
                }
                DriverCmd::Brightness(b) => {
                    brightness = b;
                    if let (Some(l), true) = (&mut lcd, connected) {
                        l.set_brightness(b);
                    }
                }
                DriverCmd::Rotation(r) => {
                    rotation = r;
                    if let (Some(l), true) = (&mut lcd, connected) {
                        l.set_degree(r);
                    }
                }
            }
        }

        let Some(l) = &mut lcd else {
            // Sem hardware: apenas drena os frames para não acumular.
            frames.take(&mut front, Duration::from_millis(500));
            continue;
        };

        if !connected {
            if last_attempt.elapsed() >= RETRY {
                last_attempt = Instant::now();
                if l.connect() {
                    log::info!("display conectado");
                    connected = true;
                    failures = 0;
                    l.set_brightness(brightness);
                    l.set_degree(rotation);
                    status.connected.store(true, Ordering::Relaxed);
                    if have_frame {
                        l.play_frame(&front);
                    }
                } else {
                    log::debug!("display não encontrado; nova tentativa em {RETRY:?}");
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
        last_sent.copy_from_slice(&front[..]);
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
            stat_cpu = cpu;
            skipped = 0;
            (stat_frames, stat_time, stat_since) = (0, Duration::ZERO, Instant::now());
        }
        if ok {
            failures = 0;
        } else {
            failures += 1;
            if failures >= 3 {
                log::warn!("display parou de responder; tentando reconectar");
                connected = false;
                status.connected.store(false, Ordering::Relaxed);
                last_attempt = Instant::now() - RETRY;
            }
        }
    }
}
