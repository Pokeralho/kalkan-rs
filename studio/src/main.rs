//! Kalkan Studio — editor visual de temas.
//!
//! O canvas do editor é renderizado pelo MESMO motor que alimenta o display
//! (`kalkan_rs::renderer`), com telemetria real: o que você vê é exatamente o
//! que o painel mostrará. Salvar grava o `theme.toml`; o serviço `kalkan-rs`
//! recarrega na hora (hot-reload) e aplica mudanças do `config.toml`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod share;

use kalkan_rs::config::Config;
use kalkan_rs::renderer::canvas::{rgb565_to_u32, u32_to_rgb565, Canvas};
use kalkan_rs::renderer::engine::{Theme, ThemeFile};
use kalkan_rs::renderer::widgets::WidgetDefs;
use kalkan_rs::telemetry::{self, TelemetryHub, HISTORY_KEYS};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::ipc::Response;
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

/// Ordem por tipo usada pelo motor ao empatar em `z` (fundo → frente).
const TYPES: &[&str] = &["shape", "rect", "image", "sparkline", "album_art", "cores", "bar", "radial_gauge", "lyrics", "text"];

/// Id especial que aponta para a pasta da tela de inicialização.
const SPLASH_ID: &str = "@splash";

const NUMERIC_KEYS: &[&str] = &[
    "cpu_usage", "cpu_temp", "cpu_power", "cpu_clock", "cpu_clock_ghz", "cpu_cores", "cpu_core_0",
    "gpu_usage", "gpu_temp", "gpu_hotspot", "gpu_clock", "gpu_power", "gpu_fan_pct", "gpu_fan_rpm",
    "gpu_vram_used", "gpu_vram_total", "gpu_vram_used_gb", "gpu_vram_total_gb", "gpu_vram_pct",
    "ram_used", "ram_total", "ram_used_gb", "ram_total_gb", "ram_pct", "swap_used", "swap_pct",
    "disk_pct", "disk_used_gb", "disk_total_gb", "disk_read_mb", "disk_write_mb",
    "net_down_kb", "net_up_kb", "net_down_mb", "net_up_mb",
    "weather_temp", "weather_humidity", "weather_wind", "media_playing", "media_active",
    "media_position", "media_duration", "media_remaining", "media_progress", "lyrics_available", "album_art_available",
];
const TEXT_KEYS: &[&str] = &[
    "cpu_name", "gpu_name", "net_down", "net_up", "disk_read", "disk_write",
    "media_title", "media_artist", "media_album", "media_state", "media_icon", "weather_desc",
    "media_position_str", "media_duration_str", "media_remaining_str", "lyrics_line", "lyrics_next", "lyrics_prev",
];

struct Studio {
    cfg: Config,
    theme_id: Option<String>,
    theme: Option<Theme>,
    doc: Option<ThemeFile>,
    canvas: Canvas,
    last_overlay: Instant,
}

struct AppState {
    studio: Mutex<Studio>,
    hub: Arc<TelemetryHub>,
}

// ───────────────────── documento JSON ⇄ ThemeFile ─────────────────────

/// Converte o tema para o documento do editor: lista única de camadas
/// (`type` + propriedades), na ordem de desenho.
fn to_doc(file: &ThemeFile) -> CmdResult<Value> {
    let widgets = serde_json::to_value(&file.widgets).map_err(err)?;
    let mut layers: Vec<(i64, usize, Value)> = Vec::new();
    for (ti, t) in TYPES.iter().enumerate() {
        if let Some(Value::Array(items)) = widgets.get(*t) {
            for it in items {
                let mut obj = it.as_object().cloned().unwrap_or_default();
                let z = obj.get("z").and_then(Value::as_i64).unwrap_or(0);
                obj.insert("type".into(), json!(t));
                layers.push((z, ti, Value::Object(obj)));
            }
        }
    }
    // Ordenação estável: z, depois a ordem de tipos do motor.
    layers.sort_by_key(|(z, ti, _)| (*z, *ti));
    Ok(json!({
        "meta": file.meta,
        "palette": file.palette,
        "background": file.background,
        "layers": layers.into_iter().map(|(_, _, v)| v).collect::<Vec<_>>(),
    }))
}

/// Converte o documento do editor de volta, usando `z = índice` para que a
/// ordem das camadas seja exatamente a da lista.
fn from_doc(doc: &Value, for_save: bool) -> CmdResult<ThemeFile> {
    let mut grouped: Map<String, Value> = Map::new();
    for t in TYPES {
        grouped.insert(t.to_string(), Value::Array(vec![]));
    }
    if let Some(layers) = doc.get("layers").and_then(Value::as_array) {
        for (i, l) in layers.iter().enumerate() {
            let mut obj = l.as_object().cloned().ok_or("camada inválida")?;
            let t = obj.remove("type").and_then(|v| v.as_str().map(str::to_string)).ok_or("camada sem tipo")?;
            // Campos exclusivos do editor (nome, oculto, travado) não vão para o TOML.
            let hidden = obj.remove("_hidden").and_then(|v| v.as_bool()).unwrap_or(false);
            obj.retain(|k, _| !k.starts_with('_'));
            // Camadas ocultas não aparecem no preview, mas são preservadas ao salvar.
            if hidden && !for_save {
                continue;
            }
            obj.insert("z".into(), json!(i));
            match grouped.get_mut(&t) {
                Some(Value::Array(a)) => a.push(Value::Object(obj)),
                _ => return Err(format!("tipo de camada desconhecido: {t}")),
            }
        }
    }
    let widgets: WidgetDefs = serde_json::from_value(Value::Object(grouped)).map_err(err)?;
    Ok(ThemeFile {
        meta: serde_json::from_value(doc.get("meta").cloned().unwrap_or(json!({}))).map_err(err)?,
        background: serde_json::from_value(doc.get("background").cloned().unwrap_or(json!({}))).map_err(err)?,
        palette: serde_json::from_value(doc.get("palette").cloned().unwrap_or(json!({}))).map_err(err)?,
        widgets,
    })
}

/// Serializa para TOML legível com um cabeçalho.
fn to_toml(file: &ThemeFile) -> CmdResult<String> {
    let body = toml::to_string_pretty(file).map_err(err)?;
    Ok(format!(
        "# Gerado pelo Kalkan Studio — pode ser editado à mão (hot-reload).\n# Ordem de desenho = campo `z`.\n\n{body}"
    ))
}

fn theme_dir(cfg: &Config, id: &str) -> CmdResult<PathBuf> {
    if id == SPLASH_ID {
        return Ok(cfg.splash_path());
    }
    if id.is_empty() || id.contains(['/', '\\', ':']) || id.starts_with('.') {
        return Err("nome de tema inválido".into());
    }
    Ok(cfg.themes_path().join(id))
}

/// Pasta livre para um tema novo, a partir do nome escolhido.
fn free_theme_dir(cfg: &Config, name: &str) -> CmdResult<(String, PathBuf)> {
    let base = slug(name);
    let mut id = base.clone();
    let mut n = 2;
    while cfg.themes_path().join(&id).exists() {
        id = format!("{base}_{n}");
        n += 1;
    }
    let dir = theme_dir(cfg, &id)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    Ok((id, dir))
}

/// Nome livre na pasta do tema: `bg.png` diferente do que já existe vira `bg_2.png`.
fn free_file(dir: &Path, name: &str, same: impl Fn(&Path) -> bool) -> PathBuf {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut dst = dir.join(name);
    let mut n = 2;
    while dst.exists() && !same(&dst) {
        dst = dir.join(format!("{stem}_{n}.{ext}"));
        n += 1;
    }
    dst
}

fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "tema".into() } else { s }
}

// ───────────────────────────── comandos ─────────────────────────────

#[tauri::command]
fn app_info(state: State<AppState>) -> Value {
    let s = state.studio.lock().unwrap();
    json!({
        "themes_dir": s.cfg.themes_path(),
        "numeric_keys": NUMERIC_KEYS,
        "text_keys": TEXT_KEYS,
        "history_keys": HISTORY_KEYS,
        "daemon_running": daemon_running(),
    })
}

/// Fontes instaladas e as da pasta do tema aberto: arquivo e nome legível.
#[tauri::command(async)]
fn list_fonts(state: State<AppState>) -> Vec<Value> {
    let mut dirs = {
        let s = state.studio.lock().unwrap();
        let theme = s.theme_id.as_deref().and_then(|id| theme_dir(&s.cfg, id).ok());
        theme.into_iter().chain([s.cfg.fonts_path()]).collect::<Vec<_>>()
    };
    if let Some(w) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(w).join("Fonts"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(l).join("Microsoft\\Windows\\Fonts"));
    }
    let mut v: Vec<(String, String)> = dirs
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| {
            let l = n.to_ascii_lowercase();
            l.ends_with(".ttf") || l.ends_with(".otf")
        })
        .map(|(n, p)| (font_name(&p).unwrap_or_else(|| n.clone()), n))
        .collect();
    v.sort_by_key(|(name, _)| name.to_lowercase());
    v.dedup();
    v.into_iter().map(|(name, file)| json!({ "file": file, "name": name })).collect()
}

/// Nome completo ("Segoe UI Bold") da tabela `name`, sem ler o arquivo inteiro.
fn font_name(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut read = |at: u64, len: usize| {
        let mut b = vec![0u8; len];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    let u16_at = |b: &[u8], i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |b: &[u8], i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let tables = u16_at(&read(0, 12)?, 4)? as usize;
    let dir = read(12, tables * 16)?;
    let rec = dir.chunks_exact(16).find(|r| &r[..4] == b"name")?;
    let (at, len) = (u32_at(rec, 8)?, u32_at(rec, 12)?);
    let t = read(at as u64, len.min(1 << 20) as usize)?;
    let (count, strings) = (u16_at(&t, 2)? as usize, u16_at(&t, 4)? as usize);
    let mut best = None;
    for i in 0..count {
        let r = t.get(6 + i * 12..18 + i * 12)?;
        // Plataforma Windows (UTF-16), nome completo; inglês tem preferência.
        if u16_at(r, 0)? != 3 || u16_at(r, 6)? != 4 {
            continue;
        }
        let english = u16_at(r, 4)? == 0x409;
        if best.is_some() && !english {
            continue;
        }
        let start = strings + u16_at(r, 10)? as usize;
        let raw = t.get(start..start + u16_at(r, 8)? as usize)?;
        best = Some(String::from_utf16_lossy(&raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()));
    }
    best.filter(|n| !n.trim().is_empty())
}

#[tauri::command]
fn list_themes(state: State<AppState>) -> Value {
    let mut s = state.studio.lock().unwrap();
    // A bandeja também troca o tema ativo.
    if let Ok(c) = Config::try_load() {
        s.cfg = c;
    }
    let items: Vec<Value> = s
        .cfg
        .list_themes()
        .into_iter()
        .map(|id| {
            let name = s.cfg.theme_name(&id);
            json!({ "id": id, "name": name, "active": id == s.cfg.active_theme })
        })
        .collect();
    let mut items = items;
    if s.cfg.splash_path().join("theme.toml").is_file() {
        items.push(json!({ "id": SPLASH_ID, "name": "Tela de inicialização", "active": false, "splash": true }));
    }
    json!(items)
}

#[tauri::command]
fn open_theme(state: State<AppState>, id: String) -> CmdResult<Value> {
    let mut s = state.studio.lock().unwrap();
    let dir = theme_dir(&s.cfg, &id)?;
    let file = Theme::read_file(&dir).map_err(err)?;
    let theme = Theme::from_file(&file, &dir, &s.cfg.fonts_path(), 64 << 20).map_err(err)?;
    let doc = to_doc(&file)?;
    state.hub.want_apps(theme.uses_apps());
    s.theme = Some(theme);
    s.doc = Some(file);
    s.theme_id = Some(id);
    Ok(doc)
}

/// Aplica o documento atual ao motor (sem gravar em disco).
#[tauri::command]
fn update_doc(state: State<AppState>, doc: Value) -> CmdResult<()> {
    let file = from_doc(&doc, false)?;
    let mut s = state.studio.lock().unwrap();
    let theme = s.theme.as_mut().ok_or("nenhum tema aberto")?;
    theme.apply(&file).map_err(err)?;
    state.hub.want_apps(theme.uses_apps());
    s.doc = Some(file);
    Ok(())
}

/// Renderiza um quadro. Formato binário:
/// `u32 n` + `n × (f32 z, f32 x, f32 y, f32 w, f32 h)` + `320×240 RGBA`.
#[tauri::command]
fn render(state: State<AppState>) -> CmdResult<Response> {
    let snap = state.hub.get();
    let mut guard = state.studio.lock().unwrap();
    let s = &mut *guard;
    let theme = s.theme.as_mut().ok_or("nenhum tema aberto")?;
    let now = Instant::now();
    theme.bg.advance(now);
    let dt = now.duration_since(s.last_overlay).as_secs_f32().min(0.5);
    s.last_overlay = now;
    theme.update_overlay(&snap, dt);
    theme.compose(&mut s.canvas);

    let zs: Vec<i32> = theme.widgets.iter().map(|w| w.z()).collect();
    let bounds = theme.widget_bounds();
    let mut out = Vec::with_capacity(4 + bounds.len() * 20 + 320 * 240 * 4);
    out.extend_from_slice(&(bounds.len() as u32).to_le_bytes());
    for (z, b) in zs.iter().zip(&bounds) {
        out.extend_from_slice(&(*z as f32).to_le_bytes());
        for v in b {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    // Passa pelo RGB565 para mostrar as cores exatamente como o painel exibe.
    for &p in &s.canvas.pixels {
        let c = rgb565_to_u32(u32_to_rgb565(p));
        out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
    }
    Ok(Response::new(out))
}

#[tauri::command]
fn save_theme(state: State<AppState>, doc: Value) -> CmdResult<String> {
    let file = from_doc(&doc, true)?;
    let s = state.studio.lock().unwrap();
    let id = s.theme_id.clone().ok_or("nenhum tema aberto")?;
    let dir = theme_dir(&s.cfg, &id)?;
    let path = dir.join("theme.toml");
    if path.is_file() {
        let _ = std::fs::copy(&path, dir.join("theme.toml.bak"));
    }
    std::fs::write(&path, to_toml(&file)?).map_err(err)?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn create_theme(state: State<AppState>, name: String, from: Option<String>) -> CmdResult<String> {
    let s = state.studio.lock().unwrap();
    let (id, dir) = free_theme_dir(&s.cfg, &name)?;
    let mut file = match &from {
        Some(src) => {
            let sdir = theme_dir(&s.cfg, src)?;
            // Copia também imagens/vídeos/fontes do tema de origem.
            for e in std::fs::read_dir(&sdir).map_err(err)?.flatten() {
                let p = e.path();
                if p.is_file() && p.file_name().is_some_and(|f| f != "theme.toml" && f != "theme.toml.bak") {
                    let _ = std::fs::copy(&p, dir.join(e.file_name()));
                }
            }
            Theme::read_file(&sdir).map_err(err)?
        }
        None => {
            let mut f = ThemeFile::default();
            f.background.kind = "solid".into();
            f.background.color = "#000000".into();
            f
        }
    };
    file.meta.name = name.trim().to_string();
    std::fs::write(dir.join("theme.toml"), to_toml(&file)?).map_err(err)?;
    Ok(id)
}

/// Copia um arquivo (imagem, vídeo, fonte) para a pasta do tema aberto.
#[tauri::command]
fn import_asset(state: State<AppState>, path: String) -> CmdResult<String> {
    let s = state.studio.lock().unwrap();
    let id = s.theme_id.clone().ok_or("nenhum tema aberto")?;
    let dir = theme_dir(&s.cfg, &id)?;
    let src = Path::new(&path);
    let name = src.file_name().ok_or("arquivo inválido")?.to_string_lossy().to_string();
    if src.parent() == Some(dir.as_path()) {
        return Ok(name);
    }
    let bytes = std::fs::read(src).map_err(err)?;
    store_asset(&dir, &name, &bytes)
}

fn store_asset(dir: &Path, name: &str, bytes: &[u8]) -> CmdResult<String> {
    if !share::is_media(name) {
        return Err("formato não suportado: use uma imagem, GIF, vídeo ou fonte".into());
    }
    let dst = free_file(dir, name, |p| {
        p.metadata().is_ok_and(|m| m.len() == bytes.len() as u64) && std::fs::read(p).is_ok_and(|b| b == bytes)
    });
    std::fs::write(&dst, bytes).map_err(err)?;
    Ok(dst.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

/// Arquivo arrastado para a janela: conteúdo no corpo, nome no cabeçalho `x-name` (hex UTF-8).
#[tauri::command]
fn import_dropped(state: State<AppState>, request: tauri::ipc::Request) -> CmdResult<String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("conteúdo inválido".into()) };
    let hex = request.headers().get("x-name").and_then(|v| v.to_str().ok()).unwrap_or_default();
    let raw: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    let name = String::from_utf8(raw).map_err(err)?;
    let name = name.rsplit(['/', '\\', ':']).next().unwrap_or_default();
    let s = state.studio.lock().unwrap();
    let id = s.theme_id.clone().ok_or("nenhum tema aberto")?;
    store_asset(&theme_dir(&s.cfg, &id)?, name, bytes)
}

/// Miniatura 320×240 RGBA de um tema, com a telemetria real.
#[tauri::command(async)]
fn theme_thumb(state: State<AppState>, id: String) -> CmdResult<Response> {
    let cfg = state.studio.lock().unwrap().cfg.clone();
    let mut theme = Theme::load(&theme_dir(&cfg, &id)?, &cfg.fonts_path(), 16 << 20).map_err(err)?;
    // Tempo para vídeos abrirem e transições (entrada, capa do álbum) terminarem.
    theme.update_overlay(&state.hub.get(), 10.0);
    let start = Instant::now();
    while start.elapsed().as_millis() < 900 {
        theme.bg.advance(Instant::now());
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let mut snap = (*state.hub.get()).clone();
    if !snap.media_active {
        // Sem música tocando, o tema de música ficaria vazio na miniatura.
        snap.media_title = "Nome da música".into();
        snap.media_artist = "Artista".into();
        (snap.media_active, snap.media_playing) = (true, true);
        (snap.media_position, snap.media_duration) = (Some(83.0), Some(214.0));
    }
    theme.update_overlay(&snap, 10.0);
    let mut canvas = Canvas::new();
    theme.compose(&mut canvas);
    Ok(Response::new(canvas.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]).collect::<Vec<u8>>()))
}

/// Tira o tema da lista. A pasta vai para `.lixeira`, de onde pode ser recuperada.
#[tauri::command]
fn delete_theme(state: State<AppState>, id: String) -> CmdResult<()> {
    let mut s = state.studio.lock().unwrap();
    let cfg = Config::load();
    if id == SPLASH_ID || id == cfg.active_theme {
        return Err("este tema está em uso no display; escolha outro antes de excluir".into());
    }
    if id == cfg.music_theme || cfg.triggers.iter().any(|t| t.theme == id) {
        return Err("este tema é usado pela música ou por um gatilho; troque-o em Ajustes antes de excluir".into());
    }
    let dir = theme_dir(&cfg, &id)?;
    let trash = cfg.themes_path().join(".lixeira");
    std::fs::create_dir_all(&trash).map_err(err)?;
    let mut dst = trash.join(&id);
    let mut n = 2;
    while dst.exists() {
        dst = trash.join(format!("{id}_{n}"));
        n += 1;
    }
    if s.theme_id.as_deref() == Some(&id) {
        // Solta os arquivos de mídia antes de mover a pasta.
        (s.theme, s.doc, s.theme_id) = (None, None, None);
    }
    std::fs::rename(&dir, &dst).map_err(err)
}

#[tauri::command(async)]
fn export_theme(state: State<AppState>, id: String, path: String) -> CmdResult<()> {
    let dir = theme_dir(&state.studio.lock().unwrap().cfg, &id)?;
    share::export(&dir, Path::new(&path)).map_err(err)
}

#[tauri::command(async)]
fn import_theme(state: State<AppState>, path: String) -> CmdResult<String> {
    let cfg = state.studio.lock().unwrap().cfg.clone();
    let src = Path::new(&path);
    let (id, dir) = free_theme_dir(&cfg, &src.file_stem().unwrap_or_default().to_string_lossy())?;
    share::import(src, &dir).map_err(|e| {
        // A pasta acabou de ser criada por nós.
        let _ = std::fs::remove_dir_all(&dir);
        err(e)
    })?;
    Ok(id)
}

/// Programas com janela aberta, para os gatilhos.
#[tauri::command(async)]
fn list_apps() -> Vec<Value> {
    kalkan_rs::triggers::windowed_apps()
        .into_iter()
        .filter(|(e, _)| !e.to_lowercase().starts_with("kalkan-"))
        .map(|(exe, title)| json!({ "exe": exe, "title": title }))
        .collect()
}

#[tauri::command(async)]
fn list_disks() -> Vec<String> {
    let d = sysinfo::Disks::new_with_refreshed_list();
    d.iter().map(|d| d.mount_point().display().to_string()).collect()
}

/// Busca de cidade para o clima; só roda quando o usuário clica em Buscar.
#[tauri::command(async)]
fn search_city(name: String) -> CmdResult<Vec<telemetry::weather::Place>> {
    telemetry::weather::search_city(&name).map_err(err)
}

/// Reinicia o relógio `t` das animações (para rever entradas/fades).
#[tauri::command]
fn restart_animations(state: State<AppState>) {
    if let Some(t) = state.studio.lock().unwrap().theme.as_mut() {
        t.restart_animations();
    }
}

#[tauri::command]
fn telemetry(state: State<AppState>) -> Value {
    let snap = state.hub.get();
    let mut m = Map::new();
    for k in NUMERIC_KEYS {
        m.insert(k.to_string(), snap.metric(k).map(|v| json!((v * 100.0).round() / 100.0)).unwrap_or(Value::Null));
    }
    for k in TEXT_KEYS {
        m.insert(k.to_string(), snap.text(k).map(Value::String).unwrap_or(Value::Null));
    }
    Value::Object(m)
}

#[tauri::command]
fn get_config() -> Value {
    serde_json::to_value(Config::load()).unwrap_or_default()
}

/// Altera só os campos de `patch` no config.toml atual, sem desfazer o que a
/// bandeja mudou enquanto o Studio estava aberto. O serviço aplica em ~1 s.
#[tauri::command]
fn patch_config(state: State<AppState>, patch: Map<String, Value>) -> CmdResult<()> {
    let mut v = serde_json::to_value(Config::load()).map_err(err)?;
    let obj = v.as_object_mut().ok_or("config inválido")?;
    obj.extend(patch);
    let c: Config = serde_json::from_value(v).map_err(err)?;
    c.save();
    state.hub.set_options(telemetry::Options::from_config(&c));
    state.studio.lock().unwrap().cfg = c;
    Ok(())
}

#[tauri::command]
fn activate_theme(state: State<AppState>, id: String) -> CmdResult<()> {
    if id == SPLASH_ID {
        return Err("a tela de inicialização é exibida automaticamente ao ligar; não pode ser o tema ativo".into());
    }
    let mut c = Config::load();
    theme_dir(&c, &id)?;
    c.active_theme = id;
    c.save();
    state.studio.lock().unwrap().cfg = c;
    Ok(())
}

/// Linux: o serviço mantém uma trava (flock) em $XDG_RUNTIME_DIR/kalkan-rs.lock.
#[cfg(target_os = "linux")]
fn daemon_running() -> bool {
    use std::os::fd::AsRawFd;
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let Ok(f) = std::fs::OpenOptions::new().read(true).open(dir.join("kalkan-rs.lock")) else { return false };
    let free = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    if free {
        unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_UN) };
    }
    !free
}

#[cfg(windows)]
fn daemon_running() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Global\\KalkanRS-SingleInstance")) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

#[tauri::command]
fn start_daemon() -> CmdResult<bool> {
    if daemon_running() {
        return Ok(true);
    }
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(if cfg!(windows) { "kalkan-rs.exe" } else { "kalkan-rs" })))
        .filter(|p| p.is_file())
        .ok_or("kalkan-rs não encontrado ao lado do Studio")?;
    std::process::Command::new(exe).current_dir(Config::base_dir()).spawn().map_err(err)?;
    Ok(true)
}

#[tauri::command]
fn daemon_status() -> Value {
    let running = daemon_running();
    let status: Value = std::fs::read_to_string(kalkan_rs::driver::status_path())
        .ok()
        .filter(|_| running)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    json!({ "running": running, "state": status["state"], "message": status["message"] })
}

/// Studio já aberto? Traz a janela dele para a frente.
#[cfg(windows)]
fn focus_existing() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE};
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\KalkanStudio-SingleInstance"));
        if GetLastError() != ERROR_ALREADY_EXISTS {
            // O handle fica aberto até o fim do processo de propósito.
            std::mem::forget(h);
            return false;
        }
        if let Ok(win) = FindWindowW(None, w!("Kalkan Studio")) {
            let _ = ShowWindow(win, SW_RESTORE);
            let _ = SetForegroundWindow(win);
        }
        true
    }
}

fn main() {
    #[cfg(windows)]
    if focus_existing() {
        return;
    }
    // Linux + NVIDIA: o renderizador DMABUF do WebKitGTK costuma abrir a janela em
    // branco (ou fechar) no Wayland. Desligá-lo é o contorno padrão dos apps Tauri.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() && std::path::Path::new("/proc/driver/nvidia").exists() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let cfg = Config::load();
    let hub = Arc::new(TelemetryHub::default());
    telemetry::spawn(hub.clone(), telemetry::Options::from_config(&cfg));

    let state = AppState {
        studio: Mutex::new(Studio {
            cfg,
            theme_id: None,
            theme: None,
            doc: None,
            canvas: Canvas::new(),
            last_overlay: Instant::now(),
        }),
        hub,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_fonts,
            list_themes,
            open_theme,
            update_doc,
            render,
            save_theme,
            create_theme,
            import_asset,
            telemetry,
            restart_animations,
            get_config,
            patch_config,
            import_dropped,
            theme_thumb,
            delete_theme,
            export_theme,
            import_theme,
            list_apps,
            list_disks,
            search_city,
            activate_theme,
            start_daemon,
            daemon_status,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o Kalkan Studio");
}

#[cfg(test)]
mod tests {
    use super::font_name;

    /// Um arquivo solto na pasta do tema pode não ser fonte, ou estar cortado.
    #[test]
    fn fonte_invalida_nao_derruba_a_lista() {
        let p = std::env::temp_dir().join(format!("kalkan-fonte-{}.ttf", std::process::id()));
        // Uma tabela `name` com um registro que aponta para fora do arquivo.
        let mut f = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        f.extend(b"name\0\0\0\0\0\0\0\x1c\0\0\0\x12");
        f.extend([0, 0, 0, 1, 0, 18, 0, 3, 0, 1, 4, 9, 0, 4, 0xff, 0xff, 0xff, 0xff]);
        for len in [0, 5, 12, 20, 28, 40, f.len()] {
            std::fs::write(&p, &f[..len]).unwrap();
            assert_eq!(font_name(&p), None, "{len} bytes");
        }
        let _ = std::fs::remove_file(&p);
    }
}
