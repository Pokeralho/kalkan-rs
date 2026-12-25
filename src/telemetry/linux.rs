//! Coletores de telemetria do Linux: hwmon, RAPL, NVML/amdgpu e /proc/diskstats.

use super::Snapshot;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

fn read_f64(p: &Path) -> Option<f64> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

/// Diretórios /sys/class/hwmon/* com o `name` dado.
fn hwmon_by_name(names: &[&str]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir("/sys/class/hwmon")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| fs::read_to_string(p.join("name")).is_ok_and(|n| names.contains(&n.trim())))
        .collect();
    v.sort();
    v
}

/// Entrada `tempN_input` cujo `tempN_label` contém algum dos rótulos (na ordem de preferência).
fn temp_input_by_label(dir: &Path, labels: &[&str]) -> Option<PathBuf> {
    for want in labels {
        for i in 1..=32 {
            let lab = fs::read_to_string(dir.join(format!("temp{i}_label"))).unwrap_or_default();
            if lab.trim().eq_ignore_ascii_case(want) || lab.contains(want) {
                let p = dir.join(format!("temp{i}_input"));
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

// ───────────────────────────── CPU ─────────────────────────────

pub struct CpuCollector {
    sys: System,
    temp: Option<PathBuf>,
    rapl: Option<(PathBuf, f64, f64, Instant)>, // (arquivo, máximo, última leitura µJ, instante)
}

impl CpuCollector {
    pub fn new() -> Self {
        let sys = System::new_with_specifics(RefreshKind::new().with_cpu(CpuRefreshKind::new().with_cpu_usage().with_frequency()));
        // AMD: k10temp (Tctl/Tdie) ou zenpower; Intel: coretemp (Package id 0).
        let temp = hwmon_by_name(&["k10temp", "zenpower"])
            .iter()
            .find_map(|d| temp_input_by_label(d, &["Tdie", "Tctl"]).or_else(|| Some(d.join("temp1_input")).filter(|p| p.exists())))
            .or_else(|| hwmon_by_name(&["coretemp"]).iter().find_map(|d| temp_input_by_label(d, &["Package id 0", "Package"])))
            .or_else(|| hwmon_by_name(&["cpu_thermal", "acpitz"]).first().map(|d| d.join("temp1_input")));
        if let Some(t) = &temp {
            log::info!("temperatura da CPU: {}", t.display());
        }
        // Energia do pacote (RAPL). Em kernels recentes só o root lê; aí fica sem watts.
        let rapl = ["/sys/class/powercap/intel-rapl:0", "/sys/class/powercap/amd-rapl:0"].iter().find_map(|d| {
            let d = Path::new(d);
            let e = read_f64(&d.join("energy_uj"))?;
            let max = read_f64(&d.join("max_energy_range_uj")).unwrap_or(f64::MAX);
            Some((d.join("energy_uj"), max, e, Instant::now()))
        });
        Self { sys, temp, rapl }
    }

    /// Só o uso, total e por núcleo.
    pub fn update_usage(&mut self, s: &mut Snapshot) {
        self.sys.refresh_cpu_usage();
        s.cpu_cores.clear();
        s.cpu_cores.extend(self.sys.cpus().iter().map(|c| c.cpu_usage()));
        s.cpu_usage = Some(self.sys.global_cpu_usage() as f64);
    }

    pub fn update(&mut self, s: &mut Snapshot) {
        self.sys.refresh_cpu_specifics(CpuRefreshKind::new().with_cpu_usage().with_frequency());
        let cpus = self.sys.cpus();
        if s.cpu_name.is_empty() {
            s.cpu_name = cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        }
        s.cpu_cores.clear();
        s.cpu_cores.extend(cpus.iter().map(|c| c.cpu_usage()));
        s.cpu_usage = Some(self.sys.global_cpu_usage() as f64);
        // Clock efetivo: média das frequências atuais dos núcleos.
        let freqs: Vec<f64> = cpus.iter().map(|c| c.frequency() as f64).filter(|f| *f > 0.0).collect();
        s.cpu_clock = (!freqs.is_empty()).then(|| freqs.iter().sum::<f64>() / freqs.len() as f64);
        s.cpu_temp = self.temp.as_ref().and_then(|p| read_f64(p)).map(|m| m / 1000.0);
        if let Some((path, max, last, at)) = &mut self.rapl {
            if let Some(e) = read_f64(path) {
                let dt = at.elapsed().as_secs_f64().max(1e-3);
                let delta = if e >= *last { e - *last } else { e + (*max - *last) };
                s.cpu_power = Some(delta / 1e6 / dt);
                *last = e;
                *at = Instant::now();
            }
        }
    }
}

// ───────────────────────────── GPU ─────────────────────────────

struct AmdGpu {
    dev: PathBuf,
    hwmon: Option<PathBuf>,
}

enum Backend {
    Nvml(Nvml),
    Amd(AmdGpu),
    None,
}

pub struct GpuCollector {
    backend: Backend,
    name: String,
}

impl GpuCollector {
    pub fn new(backend_pref: &str) -> Self {
        let nvml = (backend_pref != "pdh")
            .then(|| Nvml::init().ok())
            .flatten()
            .filter(|n| n.device_count().unwrap_or(0) > 0);
        if let Some(n) = nvml {
            let name = n.device_by_index(0).and_then(|d| d.name()).unwrap_or_else(|_| "NVIDIA GPU".into());
            log::info!("GPU via NVML: {name}");
            return Self { backend: Backend::Nvml(n), name };
        }
        // amdgpu: /sys/class/drm/cardN/device com vendor 0x1002.
        let amd = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().map(|e| e.path().join("device")).find(|d| {
            fs::read_to_string(d.join("vendor")).is_ok_and(|v| v.trim() == "0x1002") && d.join("gpu_busy_percent").exists()
        });
        if let Some(dev) = amd {
            let hwmon = fs::read_dir(dev.join("hwmon")).into_iter().flatten().flatten().map(|e| e.path()).next();
            log::info!("GPU via amdgpu: {}", dev.display());
            return Self { backend: Backend::Amd(AmdGpu { dev, hwmon }), name: "AMD Radeon".into() };
        }
        log::info!("GPU: nenhuma fonte de telemetria (NVML/amdgpu) disponível");
        Self { backend: Backend::None, name: String::new() }
    }

    pub fn update(&mut self, s: &mut Snapshot) {
        if s.gpu_name.is_empty() {
            s.gpu_name = self.name.clone();
        }
        match &self.backend {
            Backend::Nvml(nvml) => {
                if let Ok(d) = nvml.device_by_index(0) {
                    s.gpu_temp = d.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f64);
                    s.gpu_usage = d.utilization_rates().ok().map(|u| u.gpu as f64);
                    if let Ok(m) = d.memory_info() {
                        s.gpu_vram_used = Some(m.used as f64 / 1048576.0);
                        s.gpu_vram_total = Some(m.total as f64 / 1048576.0);
                    }
                    s.gpu_fan_pct = d.fan_speed(0).ok().map(|f| f as f64);
                    s.gpu_power = d.power_usage().ok().map(|mw| mw as f64 / 1000.0);
                    s.gpu_clock = d.clock_info(Clock::Graphics).ok().map(|c| c as f64);
                }
            }
            Backend::Amd(a) => {
                s.gpu_usage = read_f64(&a.dev.join("gpu_busy_percent"));
                s.gpu_vram_used = read_f64(&a.dev.join("mem_info_vram_used")).map(|b| b / 1048576.0);
                s.gpu_vram_total = read_f64(&a.dev.join("mem_info_vram_total")).map(|b| b / 1048576.0);
                if let Some(h) = &a.hwmon {
                    s.gpu_temp = temp_input_by_label(h, &["edge"]).and_then(|p| read_f64(&p)).map(|m| m / 1000.0);
                    s.gpu_hotspot = temp_input_by_label(h, &["junction"]).and_then(|p| read_f64(&p)).map(|m| m / 1000.0);
                    s.gpu_power = read_f64(&h.join("power1_average"))
                        .or_else(|| read_f64(&h.join("power1_input")))
                        .map(|uw| uw / 1e6);
                    s.gpu_fan_rpm = read_f64(&h.join("fan1_input"));
                    s.gpu_clock = read_f64(&h.join("freq1_input")).map(|hz| hz / 1e6);
                }
            }
            Backend::None => {}
        }
    }
}

// ───────────────────────────── Memória e disco ─────────────────────────────

pub struct MemoryCollector {
    sys: System,
    disks: Disks,
    mount: String,
    last: Option<(u64, u64, Instant)>,
    tick: u32,
}

/// Setores lidos/escritos somados dos discos inteiros (sem partições, loop, ram, zram).
fn diskstats() -> Option<(u64, u64)> {
    let s = fs::read_to_string("/proc/diskstats").ok()?;
    let mut r = 0u64;
    let mut w = 0u64;
    for line in s.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 10 {
            continue;
        }
        let name = f[2];
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") || name.starts_with("dm-") {
            continue;
        }
        // Só dispositivos inteiros (têm /sys/block/<nome>).
        if !Path::new("/sys/block").join(name).exists() {
            continue;
        }
        r += f[5].parse::<u64>().unwrap_or(0);
        w += f[9].parse::<u64>().unwrap_or(0);
    }
    Some((r, w))
}

impl MemoryCollector {
    pub fn new(mount: String) -> Self {
        // O padrão do config é "C:\" (Windows); no Linux, a raiz.
        let mount = if mount.contains(':') { "/".into() } else { mount };
        Self {
            sys: System::new_with_specifics(RefreshKind::new().with_memory(MemoryRefreshKind::everything())),
            disks: Disks::new_with_refreshed_list(),
            mount,
            last: None,
            tick: 0,
        }
    }

    pub fn set_mount(&mut self, mount: String) {
        self.mount = if mount.contains(':') { "/".into() } else { mount };
        self.tick = 0;
    }

    pub fn update(&mut self, s: &mut Snapshot) {
        const MB: f64 = 1024.0 * 1024.0;
        const GB: f64 = MB * 1024.0;
        self.sys.refresh_memory();
        s.ram_total = Some(self.sys.total_memory() as f64 / MB);
        s.ram_used = Some(self.sys.used_memory() as f64 / MB);
        s.swap_total = Some(self.sys.total_swap() as f64 / MB);
        s.swap_used = Some(self.sys.used_swap() as f64 / MB);

        if self.tick % 10 == 0 {
            self.disks.refresh();
            if let Some(d) = self.disks.iter().find(|d| d.mount_point().to_string_lossy() == self.mount) {
                let total = d.total_space() as f64;
                s.disk_total_gb = Some(total / GB);
                s.disk_used_gb = Some((total - d.available_space() as f64) / GB);
            }
        }
        self.tick = self.tick.wrapping_add(1);

        if let Some((r, w)) = diskstats() {
            if let Some((lr, lw, at)) = self.last {
                let dt = at.elapsed().as_secs_f64().max(1e-3);
                s.disk_read = Some(r.saturating_sub(lr) as f64 * 512.0 / dt);
                s.disk_write = Some(w.saturating_sub(lw) as f64 * 512.0 / dt);
            }
            self.last = Some((r, w, Instant::now()));
        }
    }
}
