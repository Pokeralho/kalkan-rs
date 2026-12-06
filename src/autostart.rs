//! "Iniciar com o Windows": entrada em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! Vale só para o usuário atual e não precisa de administrador.
//! Linux: arquivo `.desktop` em `~/.config/autostart` (padrão XDG).

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE: PCWSTR = w!("Kalkan-RS");

    /// Comando registrado atualmente (se houver).
    pub fn registered_command() -> Option<String> {
        unsafe {
            let mut size = 0u32;
            if RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, None, Some(&mut size)).is_err() || size == 0 {
                return None;
            }
            let mut buf = vec![0u16; size as usize / 2 + 1];
            RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                VALUE,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
            .ok()
            .ok()?;
            Some(String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string())
        }
    }

    /// Comando que deve estar registrado para o executável atual.
    pub fn command_for(exe: &Path) -> String {
        format!("\"{}\"", exe.display())
    }

    fn current_exe() -> Option<PathBuf> {
        std::env::current_exe().ok()
    }

    /// Liga/desliga. Ao ligar, aponta para o executável em uso (corrige caminhos antigos).
    pub fn set(enabled: bool) -> windows::core::Result<()> {
        unsafe {
            if enabled {
                let Some(exe) = current_exe() else { return Ok(()) };
                let cmd = HSTRING::from(command_for(&exe));
                let bytes = (cmd.len() + 1) * 2;
                RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, REG_SZ.0, Some(cmd.as_ptr() as *const _), bytes as u32).ok()
            } else {
                let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE);
                // Já não existir não é erro.
                if r.is_ok() || r.0 == 2 {
                    Ok(())
                } else {
                    r.ok()
                }
            }
        }
    }

    /// Garante que o registro reflita a configuração (e o caminho atual do executável).
    pub fn sync(enabled: bool) {
        let want = current_exe().map(|e| command_for(&e));
        let have = registered_command();
        let ok = match (enabled, &have) {
            (true, Some(h)) => Some(h) == want.as_ref(),
            (false, None) => true,
            _ => false,
        };
        if !ok {
            match set(enabled) {
                Ok(()) => log::info!("iniciar com o Windows: {}", if enabled { "ligado" } else { "desligado" }),
                Err(e) => log::warn!("não foi possível alterar a inicialização com o Windows: {e}"),
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::{Path, PathBuf};

    fn desktop_file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("autostart").join("kalkan-rs.desktop"))
    }

    /// Comando registrado atualmente (linha `Exec=`), se houver.
    pub fn registered_command() -> Option<String> {
        let s = std::fs::read_to_string(desktop_file()?).ok()?;
        s.lines().find_map(|l| l.strip_prefix("Exec=")).map(|c| c.trim().to_string())
    }

    pub fn command_for(exe: &Path) -> String {
        format!("\"{}\"", exe.display())
    }

    pub fn set(enabled: bool) -> std::io::Result<()> {
        let Some(file) = desktop_file() else { return Ok(()) };
        if !enabled {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let exe = std::env::current_exe()?;
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::write(
            &file,
            format!(
                "[Desktop Entry]\nType=Application\nName=Kalkan-RS\nComment=Painel do display do Kalkan Aura LCD 240\nExec={}\nPath={}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                command_for(&exe),
                dir.display()
            ),
        )
    }

    /// Garante que a entrada reflita a configuração (e o caminho atual do executável).
    pub fn sync(enabled: bool) {
        let want = std::env::current_exe().ok().map(|e| command_for(&e));
        let have = registered_command();
        let ok = match (enabled, &have) {
            (true, Some(h)) => Some(h) == want.as_ref(),
            (false, None) => true,
            _ => false,
        };
        if !ok {
            match set(enabled) {
                Ok(()) => log::info!("iniciar com o sistema: {}", if enabled { "ligado" } else { "desligado" }),
                Err(e) => log::warn!("não foi possível alterar a inicialização automática: {e}"),
            }
        }
    }
}

pub use imp::{registered_command, sync};
