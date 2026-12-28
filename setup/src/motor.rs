//! O trabalho por trás da janela. Quem copia, registra e remove é o instalador NSIS (`packaging/windows/kalkan-rs.nsi`),
//! que `pacote.ps1` coloca no fim deste executável; aqui ele é conferido e roda sem janela própria.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

/// Os últimos bytes do instalador: marca, tamanho do motor, tamanho do programa instalado e SHA-256 do motor.
const MARCA: &[u8; 8] = b"KRSETUP1";
const RODAPE: u64 = 8 + 8 + 8 + 32;
/// A janela de remoção, dentro da pasta do programa.
pub const REMOVEDOR: &str = "remover.exe";

#[derive(Debug, Clone, PartialEq)]
pub enum Falha {
    /// Download cortado ou alterado.
    Danificado,
    /// Bytes que faltam no disco.
    Espaco(u64),
    /// A pasta escolhida não aceita arquivos.
    Pasta,
    /// O Studio está aberto e pode ter um tema não salvo.
    Studio,
    /// O Windows não deixou gravar ou apagar.
    Arquivos,
}

pub struct Carga {
    arquivo: File,
    tamanho: u64,
    pub instalado: u64,
    sha256: [u8; 32],
}

impl Carga {
    pub fn abrir(exe: &Path) -> io::Result<Self> {
        let ruim = || io::Error::from(io::ErrorKind::InvalidData);
        let mut arquivo = File::open(exe)?;
        let fim = arquivo.metadata()?.len().checked_sub(RODAPE).ok_or_else(ruim)?;
        arquivo.seek(SeekFrom::Start(fim))?;
        let mut r = [0u8; RODAPE as usize];
        arquivo.read_exact(&mut r)?;
        let n = |i: usize| u64::from_le_bytes(r[i..i + 8].try_into().unwrap());
        let inicio = fim.checked_sub(n(8)).filter(|_| &r[..8] == MARCA).ok_or_else(ruim)?;
        arquivo.seek(SeekFrom::Start(inicio))?;
        Ok(Self { arquivo, tamanho: n(8), instalado: n(16), sha256: r[24..].try_into().unwrap() })
    }

    /// Confere enquanto copia. `Ok(false)`: não é o que foi publicado.
    fn salvar(mut self, para: &Path) -> io::Result<bool> {
        let (mut saida, mut sha, mut falta, mut buf) = (File::options().write(true).create_new(true).open(para)?, Sha256::new(), self.tamanho, vec![0u8; 1 << 18]);
        while falta > 0 {
            let n = falta.min(buf.len() as u64) as usize;
            self.arquivo.read_exact(&mut buf[..n])?;
            sha.update(&buf[..n]);
            saida.write_all(&buf[..n])?;
            falta -= n as u64;
        }
        saida.sync_all()?;
        Ok(sha.finalize()[..] == self.sha256)
    }
}

/// Pasta temporária só desta execução.
fn temporaria() -> io::Result<PathBuf> {
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let d = std::env::temp_dir().join(format!("kalkan-rs-setup-{}-{t}", std::process::id()));
    std::fs::create_dir(&d)?;
    Ok(d)
}

/// Restos de janelas de remoção, que não conseguem apagar a si mesmas. As que estão abertas ficam.
pub fn limpar_restos() {
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("kalkan-rs-setup-") {
            let exe = e.path().join(REMOVEDOR);
            if exe.exists() && std::fs::remove_file(&exe).is_ok() {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

fn registro(chave: PCWSTR, valor: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = std::mem::size_of_val(&buf) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, chave, valor, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
}

pub struct Instalado {
    pub versao: String,
    pub pasta: PathBuf,
    pub com_windows: bool,
    pub atalho: bool,
}
pub fn instalado() -> Option<Instalado> {
    const CHAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kalkan-RS");
    let pasta = PathBuf::from(registro(CHAVE, w!("InstallLocation"))?);
    let desktop = registro(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders"), w!("Desktop"));
    Some(Instalado {
        versao: registro(CHAVE, w!("DisplayVersion")).unwrap_or_default(),
        com_windows: registro(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Kalkan-RS")).is_some(),
        atalho: desktop.is_some_and(|d| Path::new(&d).join("Kalkan Studio.lnk").exists()),
        pasta,
    })
}

pub fn pasta_padrao() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Programs").join("Kalkan-RS")
}

/// O programa fica em uma pasta só dele: em uma que já tem outras coisas, cria a sua.
pub fn pasta_propria(escolhida: PathBuf) -> PathBuf {
    let sua = escolhida.join("kalkan-rs.exe").exists() || std::fs::read_dir(&escolhida).map_or(true, |mut d| d.next().is_none());
    if sua && escolhida.parent().is_some() {
        escolhida
    } else {
        escolhida.join("Kalkan-RS")
    }
}

/// Andamento de 0 a 1, em milésimos.
#[derive(Default)]
pub struct Andamento(AtomicU32);
impl Andamento {
    fn em(&self, v: f32) {
        self.0.fetch_max((v.clamp(0.0, 1.0) * 1000.0) as u32, Relaxed);
    }
    pub fn valor(&self) -> f32 {
        self.0.load(Relaxed) as f32 / 1000.0
    }
}

pub struct Pedido {
    pub pasta: PathBuf,
    pub com_windows: bool,
    pub atalho: bool,
}

fn em_uso(f: &Path) -> bool {
    f.exists() && File::options().write(true).open(f).is_err()
}

fn livre(pasta: &Path) -> Option<u64> {
    let existe = pasta.ancestors().find(|p| p.is_dir())?;
    let mut n = 0;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&HSTRING::from(existe), Some(&mut n), None, None) }.ok().map(|()| n)
}

/// Bytes que um processo já gravou.
fn gravados(p: &std::process::Child) -> u64 {
    use windows::Win32::System::Threading::{GetProcessIoCounters, IO_COUNTERS};
    let mut c = IO_COUNTERS::default();
    let _ = unsafe { GetProcessIoCounters(HANDLE(p.as_raw_handle()), &mut c) };
    c.WriteTransferCount
}

/// Roda o motor até o fim e informa quanto já gravou.
fn rodar(mut c: Command, mut visto: impl FnMut(u64)) -> io::Result<i32> {
    let mut p = c.spawn()?;
    loop {
        if let Some(s) = p.try_wait()? {
            return Ok(s.code().unwrap_or(2));
        }
        visto(gravados(&p));
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn descompactar() -> Result<(PathBuf, u64), Falha> {
    let carga = std::env::current_exe().and_then(|e| Carga::abrir(&e)).map_err(|_| Falha::Danificado)?;
    let instalado = carga.instalado;
    let motor = temporaria().map_err(|_| Falha::Arquivos)?.join("motor.exe");
    match carga.salvar(&motor) {
        Ok(true) => Ok((motor, instalado)),
        r => {
            limpar(&motor);
            Err(if r.is_ok() { Falha::Danificado } else { Falha::Arquivos })
        }
    }
}
fn limpar(motor: &Path) {
    let _ = std::fs::remove_file(motor);
    let _ = motor.parent().map(std::fs::remove_dir);
}

pub fn instalar(p: &Pedido, a: &Andamento) -> Result<(), Falha> {
    let (motor, tamanho) = descompactar()?;
    a.em(0.08);
    let r = copiar(&motor, tamanho, p, a);
    limpar(&motor);
    r
}
fn copiar(motor: &Path, tamanho: u64, p: &Pedido, a: &Andamento) -> Result<(), Falha> {
    if let Some(falta) = livre(&p.pasta).and_then(|l| (tamanho + (20 << 20)).checked_sub(l)).filter(|f| *f > 0) {
        return Err(Falha::Espaco(falta));
    }
    if em_uso(&p.pasta.join("kalkan-studio.exe")) {
        return Err(Falha::Studio);
    }
    // O motor sem janela não diz o motivo: a pasta é testada antes.
    let teste = p.pasta.join(".kalkan-rs-teste");
    std::fs::create_dir_all(&p.pasta).and_then(|()| std::fs::write(&teste, "")).map_err(|_| Falha::Pasta)?;
    let _ = std::fs::remove_file(&teste);
    let mut c = Command::new(motor);
    // /D= tem de ser o último e sem aspas, mesmo com espaços.
    c.raw_arg(format!(
        "/S {} {} /D={}",
        if p.com_windows { "/AUTOSTART" } else { "/NOAUTOSTART" },
        if p.atalho { "/DESKTOP" } else { "/NODESKTOP" },
        p.pasta.display()
    ));
    match rodar(c, |n| a.em(0.08 + 0.87 * (n as f32 / tamanho.max(1) as f32).min(1.0))) {
        Ok(0) if p.pasta.join("kalkan-rs.exe").exists() => {
            a.em(1.0);
            Ok(())
        }
        _ => Err(Falha::Arquivos),
    }
}

/// Outras cópias abertas do serviço (a do zip, por exemplo): só uma pode usar o display.
pub fn outras_copias(pasta: &Path) -> Vec<(u32, PathBuf)> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut v = vec![];
    #[cfg(debug_assertions)]
    if std::env::var_os("KALKAN_SETUP_TESTE").is_some() {
        return v;
    }
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ha = Process32FirstW(s, &mut e).is_ok();
        while ha {
            let nome = String::from_utf16_lossy(&e.szExeFile);
            if nome.trim_end_matches('\0').eq_ignore_ascii_case("kalkan-rs.exe") {
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let mut buf = [0u16; 1024];
                    let mut n = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                        let exe = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
                        if !mesma(exe.parent().unwrap_or(&exe), pasta) {
                            v.push((e.th32ProcessID, exe));
                        }
                    }
                    let _ = CloseHandle(h);
                }
            }
            ha = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
fn mesma(a: &Path, b: &Path) -> bool {
    a.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).eq(b.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()))
}
fn encerrar(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            let _ = TerminateProcess(h, 0);
            WaitForSingleObject(h, 5000);
            let _ = CloseHandle(h);
        }
    }
}

/// Abre o serviço instalado, no lugar de outra cópia, e espera ele falar com o display.
/// Devolve a situação (`connected`, `busy`...), a mesma que o Studio lê.
pub fn iniciar(pasta: &Path) -> Option<String> {
    #[cfg(debug_assertions)]
    if std::env::var_os("KALKAN_SETUP_TESTE").is_some() {
        return None;
    }
    let status = pasta.join("status.json");
    let _ = std::fs::remove_file(&status);
    for (pid, _) in outras_copias(pasta) {
        encerrar(pid);
    }
    // Com outra cópia ainda aberta, o serviço só abriria o Studio e sairia.
    if !outras_copias(pasta).is_empty() {
        return Some("busy".into());
    }
    abrir(pasta, "kalkan-rs.exe").ok()?;
    let ate = Instant::now() + Duration::from_secs(12);
    let mut ultimo = None;
    while Instant::now() < ate {
        std::thread::sleep(Duration::from_millis(200));
        let lido = std::fs::read(&status).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if let Some(s) = lido.as_ref().and_then(|v| v["state"].as_str()) {
            if s != "connecting" {
                return Some(s.into());
            }
            ultimo = Some(s.to_string());
        }
    }
    ultimo
}
pub fn abrir(pasta: &Path, exe: &str) -> io::Result<()> {
    const DETACHED_PROCESS: u32 = 8;
    Command::new(pasta.join(exe)).current_dir(pasta).creation_flags(DETACHED_PROCESS).spawn().map(|_| ())
}

/// Windows não apaga um programa aberto: a janela de remoção continua em uma cópia fora da pasta.
/// `true`: a cópia assumiu.
pub fn sair_da_pasta(pasta: &Path) -> bool {
    let ir = || -> io::Result<()> {
        let d = temporaria()?;
        let copia = d.join(REMOVEDOR);
        std::fs::copy(std::env::current_exe()?, &copia)?;
        Command::new(copia).arg("--remover").arg(pasta).current_dir(d).spawn().map(|_| ())
    };
    ir().is_ok()
}

pub fn remover(pasta: &Path, guardar: bool, a: &Andamento) -> Result<(), Falha> {
    if em_uso(&pasta.join("kalkan-studio.exe")) {
        return Err(Falha::Studio);
    }
    let motor = temporaria().map_err(|_| Falha::Arquivos)?.join("motor.exe");
    std::fs::copy(pasta.join("uninstall.exe"), &motor).map_err(|_| Falha::Arquivos)?;
    a.em(0.2);
    let mut c = Command::new(&motor);
    // _?= tem de ser o último e sem aspas: o motor trabalha onde está e só termina no fim.
    c.raw_arg(format!("/S {} _?={}", if guardar { "" } else { "/APAGARDADOS" }, pasta.display()));
    let r = rodar(c, |_| a.em(0.6));
    limpar(&motor);
    match r {
        Ok(0) if !pasta.join("kalkan-rs.exe").exists() => {
            a.em(1.0);
            Ok(())
        }
        _ => Err(Falha::Arquivos),
    }
}
/// Sem como desenhar a janela, o NSIS usa a dele.
pub fn remover_simples(pasta: &Path) -> i32 {
    Command::new(pasta.join("uninstall.exe")).spawn().map_or(2, |_| 0)
}

/// Entrega os argumentos ao motor como vieram (`/S`, `/D=`...) e devolve a resposta dele.
pub fn repassar(argumentos: &str) -> i32 {
    let Ok((motor, _)) = descompactar() else { return 2 };
    let mut c = Command::new(&motor);
    c.raw_arg(argumentos);
    let r = rodar(c, |_| ()).unwrap_or(2);
    limpar(&motor);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pacote(nome: &str, motor: &[u8], sha: [u8; 32], corte: usize) -> PathBuf {
        let mut b = b"MZ janela".to_vec();
        b.extend_from_slice(motor);
        b.extend_from_slice(MARCA);
        b.extend_from_slice(&(motor.len() as u64).to_le_bytes());
        b.extend_from_slice(&780u64.to_le_bytes());
        b.extend_from_slice(&sha);
        b.truncate(b.len() - corte);
        let f = std::env::temp_dir().join(format!("krs-teste-{}-{nome}", std::process::id()));
        std::fs::write(&f, b).unwrap();
        f
    }

    #[test]
    fn so_o_motor_inteiro_sai() {
        let motor = vec![7u8; (1 << 18) * 3 + 9];
        let sha: [u8; 32] = Sha256::digest(&motor).into();
        let (bom, cortado, outro) = (pacote("bom", &motor, sha, 0), pacote("cortado", &motor, sha, 5), pacote("outro", &motor, [sha[0].wrapping_add(1); 32], 0));
        let saida = bom.with_extension("saida");
        let c = Carga::abrir(&bom).unwrap();
        assert_eq!(c.instalado, 780);
        assert!(c.salvar(&saida).unwrap() && std::fs::read(&saida).unwrap() == motor);
        std::fs::remove_file(&saida).unwrap();
        assert!(Carga::abrir(&cortado).is_err());
        assert!(!Carga::abrir(&outro).unwrap().salvar(&saida).unwrap());
        for f in [bom, cortado, outro, saida] {
            std::fs::remove_file(f).unwrap();
        }
    }

    #[test]
    fn nao_se_mistura_com_outros_arquivos() {
        let d = std::env::temp_dir().join(format!("krs-pasta-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(pasta_propria(d.clone()), d, "vazia");
        assert_eq!(pasta_propria(d.join("nova")), d.join("nova"), "ainda não existe");
        std::fs::write(d.join("foto.jpg"), "").unwrap();
        assert_eq!(pasta_propria(d.clone()), d.join("Kalkan-RS"));
        std::fs::write(d.join("kalkan-rs.exe"), "").unwrap();
        assert_eq!(pasta_propria(d.clone()), d, "já é a do programa");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn acha_e_fecha_outra_copia() {
        let d = std::env::temp_dir().join(format!("krs-copia-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("kalkan-rs.exe");
        std::fs::copy(Path::new(&std::env::var("SystemRoot").unwrap()).join("System32\\ping.exe"), &exe).unwrap();
        let mut p = Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let aberta = |pasta: &Path| outras_copias(pasta).iter().any(|c| c.0 == p.id());
        assert!(aberta(Path::new(r"C:\outra")));
        assert!(!aberta(&d), "a da própria pasta não conta");
        assert!(em_uso(&exe));
        encerrar(p.id());
        assert!(p.try_wait().unwrap().is_some());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn o_andamento_nunca_volta() {
        let a = Andamento::default();
        for v in [0.1, 0.7, 0.3] {
            a.em(v);
        }
        assert_eq!(a.valor(), 0.7);
        assert!(mesma(Path::new(r"C:\Programas\Kalkan-RS"), Path::new(r"c:\programas\kalkan-rs\")));
    }
}
