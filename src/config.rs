//! Configuração global persistida em `config.toml` ao lado do executável.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Limite do hardware (30 fps).
pub const MAX_FPS_LIMIT: u32 = 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Nome da pasta do tema ativo dentro de `themes_dir`.
    pub active_theme: String,
    /// Brilho do painel (0..=100).
    pub brightness: u32,
    /// Rotação do painel: 0, 90, 180 ou 270 graus.
    pub rotation: u32,
    /// Espelha a imagem verticalmente (painel montado de cabeça para baixo).
    pub flip_vertical: bool,
    /// Espelha a imagem horizontalmente.
    pub flip_horizontal: bool,
    /// Modo silencioso: tela preta, brilho 0, renderização pausada.
    pub silent: bool,
    /// FPS máximo enviado ao display (1..=30, padrão 24). O custo de CPU do
    /// envio é proporcional aos quadros transferidos pelo USB.
    pub max_fps: u32,
    /// Pasta dos temas (relativa ao executável ou absoluta).
    pub themes_dir: PathBuf,
    /// Pasta de fontes compartilhadas.
    pub fonts_dir: PathBuf,
    /// Driver do display: "auto" (o nativo, com a LcdComm.dll de reserva),
    /// "native" ou "dll". No Linux é sempre o nativo.
    pub driver: String,
    /// Caminho explícito da LcdComm.dll (opcional).
    pub dll_path: Option<PathBuf>,
    /// Orçamento (MB) para cache de frames de GIF/WebP/APNG na RAM.
    /// Animações maiores são decodificadas em streaming.
    pub anim_cache_mb: u32,
    /// Ponto de montagem do disco monitorado.
    pub disk_mount: String,
    /// Backend de GPU: "auto" (D3DKMT, leve), "nvml" (+watts/fan%, ~19 MB) ou "pdh".
    pub gpu_backend: String,
    /// Gatilhos que trocam o tema (processo, condição, atalho de teclado).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub triggers: Vec<crate::triggers::TriggerDef>,
    /// Inicia o serviço junto com o Windows (registro do usuário, sem admin).
    pub autostart: bool,
    /// Tela de inicialização exibida ao ligar (é um tema comum, editável no Studio).
    pub splash: bool,
    /// Duração da tela de inicialização em milissegundos.
    pub splash_ms: u32,
    /// Pasta do tema da tela de inicialização.
    pub splash_dir: PathBuf,
    /// Busca letras sincronizadas (LRCLIB) da música tocando. Envia título/artista.
    pub lyrics: bool,
    /// Troca para `music_theme` enquanto uma música toca.
    pub music_mode: bool,
    pub music_theme: String,
    /// Segundos pausado até voltar ao tema normal.
    pub music_return_s: u32,
    /// Coordenadas para o clima (Open-Meteo). Ausentes = clima desativado.
    pub weather_lat: Option<f64>,
    pub weather_lon: Option<f64>,
    /// Nome da cidade escolhida no Studio (só para exibição).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub weather_city: String,
    /// Horário de descanso: usa `night_brightness` entre `night_from` e `night_to`.
    pub night_mode: bool,
    /// `HH:MM`, hora local. Pode atravessar a meia-noite.
    pub night_from: String,
    pub night_to: String,
    /// Brilho no horário de descanso (0 = tela apagada).
    pub night_brightness: u32,
}

/// `HH:MM` → minutos desde a meia-noite.
fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_theme: "dark_hub".into(),
            brightness: 80,
            rotation: 0,
            flip_vertical: true,
            flip_horizontal: true,
            silent: false,
            max_fps: 24,
            themes_dir: PathBuf::from("assets/themes"),
            fonts_dir: PathBuf::from("assets/fonts"),
            driver: "auto".into(),
            dll_path: None,
            anim_cache_mb: 12,
            disk_mount: if cfg!(windows) { "C:\\".into() } else { "/".into() },
            gpu_backend: "auto".into(),
            autostart: false,
            triggers: Vec::new(),
            lyrics: true,
            music_mode: true,
            music_theme: "now_playing".into(),
            music_return_s: 8,
            splash: true,
            splash_ms: 2600,
            splash_dir: PathBuf::from("assets/splash"),
            weather_lat: None,
            weather_lon: None,
            weather_city: String::new(),
            night_mode: false,
            night_from: "23:00".into(),
            night_to: "07:00".into(),
            night_brightness: 10,
        }
    }
}

impl Config {
    /// Diretório base: pasta do executável, ou o diretório atual quando os
    /// assets estiverem lá (útil durante `cargo run`).
    pub fn base_dir() -> PathBuf {
        let cwd = std::env::current_dir().unwrap_or_default();
        if cwd.join("assets").is_dir() {
            return cwd;
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or(cwd)
    }

    pub fn path() -> PathBuf {
        Self::base_dir().join("config.toml")
    }

    /// Lê o config sem recorrer aos padrões (`Err` = ausente ou com erro de sintaxe).
    /// Insiste um pouco: um editor ou antivírus pode estar com o arquivo naquele instante.
    pub fn try_load() -> anyhow::Result<Self> {
        Self::try_load_from(&Self::path())
    }

    fn try_load_from(path: &Path) -> anyhow::Result<Self> {
        let read = || Self::parse(&std::fs::read_to_string(path)?);
        let mut r = read();
        for _ in 0..4 {
            if r.is_ok() || !path.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            r = read();
        }
        r
    }

    fn parse(s: &str) -> anyhow::Result<Self> {
        // Tolera BOM UTF-8 (alguns editores e o PowerShell 5.1 o adicionam).
        let mut c: Config = toml::from_str(s.trim_start_matches('\u{feff}'))?;
        c.sanitize();
        Ok(c)
    }

    pub fn load() -> Self {
        let path = Self::path();
        if !path.exists() {
            let c = Self::default();
            c.save();
            return c;
        }
        Self::try_load().unwrap_or_else(|e| {
            log::warn!("config.toml inválido ({e}); usando os padrões");
            Self::default()
        })
    }

    pub fn save(&self) {
        self.save_to(&Self::path());
    }

    fn save_to(&self, path: &Path) {
        // Arquivo editado à mão e com erro: guarda uma cópia antes de gravar por cima.
        if path.exists() && Self::try_load_from(path).is_err() {
            let bak = path.with_extension("toml.invalido");
            let _ = std::fs::copy(path, &bak);
            log::warn!("config.toml com erro substituído; cópia em {}", bak.display());
        }
        match toml::to_string_pretty(self) {
            Ok(s) => {
                // Grava ao lado e renomeia: o serviço e o Studio leem este arquivo a
                // todo momento e nunca podem ver uma versão pela metade.
                let tmp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
                let mut r = std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, path));
                for _ in 0..4 {
                    if r.is_ok() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    r = std::fs::rename(&tmp, path);
                }
                if let Err(e) = r {
                    let _ = std::fs::remove_file(&tmp);
                    log::warn!("falha ao salvar config: {e}");
                }
            }
            Err(e) => log::warn!("falha ao serializar config: {e}"),
        }
    }

    fn sanitize(&mut self) {
        self.brightness = self.brightness.min(100);
        self.rotation = (self.rotation / 90 % 4) * 90;
        self.max_fps = self.max_fps.clamp(1, MAX_FPS_LIMIT);
        self.night_brightness = self.night_brightness.min(100);
    }

    /// `minute` (desde a meia-noite) cai no horário de descanso?
    fn is_night(&self, minute: u32) -> bool {
        match (self.night_mode, parse_hhmm(&self.night_from), parse_hhmm(&self.night_to)) {
            (true, Some(a), Some(b)) if a <= b => (a..b).contains(&minute),
            (true, Some(a), Some(b)) => minute >= a || minute < b,
            _ => false,
        }
    }

    /// Brilho que o painel deve ter agora (modo silencioso e horário de descanso).
    pub fn effective_brightness(&self) -> u32 {
        use chrono::Timelike;
        let t = chrono::Local::now();
        if self.silent {
            0
        } else if self.is_night(t.hour() * 60 + t.minute()) {
            self.night_brightness.min(self.brightness)
        } else {
            self.brightness
        }
    }

    /// Nome de exibição de um tema (cai para o nome da pasta).
    pub fn theme_name(&self, id: &str) -> String {
        crate::renderer::engine::Theme::read_file(&self.themes_path().join(id))
            .ok()
            .map(|f| f.meta.name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| id.to_string())
    }

    fn resolve(p: &Path) -> PathBuf {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            Self::base_dir().join(p)
        }
    }

    pub fn themes_path(&self) -> PathBuf {
        Self::resolve(&self.themes_dir)
    }

    pub fn fonts_path(&self) -> PathBuf {
        Self::resolve(&self.fonts_dir)
    }

    /// Parâmetros do modo música para o renderizador.
    pub fn music_settings(&self) -> Option<(PathBuf, std::time::Duration)> {
        self.music_mode
            .then(|| (self.themes_path().join(&self.music_theme), std::time::Duration::from_secs(self.music_return_s.clamp(1, 600) as u64)))
    }

    pub fn splash_path(&self) -> PathBuf {
        Self::resolve(&self.splash_dir)
    }

    pub fn theme_dir(&self) -> PathBuf {
        self.themes_path().join(&self.active_theme)
    }

    /// Lista as pastas de tema que possuem `theme.toml`.
    pub fn list_themes(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.themes_path())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("theme.toml").is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        v.sort();
        v
    }

    /// Índice de rotação esperado pela DLL (0..=3).
    pub fn rotation_index(&self) -> u32 {
        self.rotation / 90 % 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_window_crosses_midnight() {
        let mut c = Config { night_mode: true, ..Default::default() };
        assert!(c.is_night(23 * 60) && c.is_night(0) && c.is_night(7 * 60 - 1));
        assert!(!c.is_night(7 * 60) && !c.is_night(12 * 60));
        (c.night_from, c.night_to) = ("13:00".into(), "14:30".into());
        assert!(c.is_night(13 * 60) && !c.is_night(14 * 60 + 30) && !c.is_night(0));
        c.night_to = "25:00".into();
        assert!(!c.is_night(13 * 60), "horário inválido desliga a regra");
    }

    #[test]
    fn save_keeps_a_copy_of_a_broken_file() {
        let d = std::env::temp_dir().join(format!("kalkan-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("config.toml");
        std::fs::write(&p, "brightness = = 5").unwrap();
        Config { brightness: 42, ..Default::default() }.save_to(&p);
        assert_eq!(Config::try_load_from(&p).unwrap().brightness, 42);
        assert_eq!(std::fs::read_to_string(d.join("config.toml.invalido")).unwrap(), "brightness = = 5");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "sem temporários esquecidos");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn invalid_config_is_an_error_not_defaults() {
        assert!(Config::parse("brightness = ").is_err());
        assert_eq!(Config::parse("\u{feff}brightness = 300").unwrap().brightness, 100);
    }
}
