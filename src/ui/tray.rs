//! Ícone na bandeja com menu de temas, brilho, rotação e modo silencioso.
//! Roda na thread principal: loop de mensagens Win32 no Windows, loop do GTK
//! (AppIndicator/StatusNotifier) no Linux.

use crate::config::Config;
use crate::driver::{DriverStatus, LinkState};
use crate::driver::DriverCmd;
use crate::renderer::engine::RenderCmd;
use anyhow::Result;
use crossbeam_channel::Sender;
use std::collections::HashMap;
use crate::telemetry::{self, TelemetryHub};
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
#[cfg(windows)]
use windows::core::{w, HSTRING};
#[cfg(windows)]
use windows::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostQuitMessage, SetTimer, TranslateMessage, MSG, SW_SHOWNORMAL, WM_HOTKEY, WM_TIMER,
};

enum Action {
    Theme(String),
    Brightness(u32),
    Fps(u32),
    Rotation(u32),
    Silent,
    Music,
    Autostart,
    FlipV,
    FlipH,
    Reload,
    Studio,
    OpenThemes,
    OpenConfig,
    OpenLog,
    Quit,
}

/// Abre o Kalkan Studio (usado também na primeira execução).
pub fn open_studio() {
    Tray::launch_studio();
}

struct Tray {
    cfg: Config,
    render: Sender<RenderCmd>,
    driver: Sender<DriverCmd>,
    status: Arc<DriverStatus>,
    hub: Arc<TelemetryHub>,
    /// Primeira linha do menu: situação do display em linguagem comum.
    status_item: MenuItem,
    shown_state: LinkState,
    /// Último brilho mandado ao painel (muda sozinho no horário de descanso).
    sent_brightness: u32,
    actions: HashMap<MenuId, Action>,
    theme_items: Vec<(String, CheckMenuItem)>,
    themes_menu: Submenu,
    cfg_mtime: Option<std::time::SystemTime>,
    bright_items: Vec<(u32, CheckMenuItem)>,
    fps_items: Vec<(u32, CheckMenuItem)>,
    rot_items: Vec<(u32, CheckMenuItem)>,
    silent_item: CheckMenuItem,
    music_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
    flip_v: CheckMenuItem,
    flip_h: CheckMenuItem,
    icon: TrayIcon,
    last_tip: String,
    /// Atalhos registrados: (id, tema ou @next/@previous).
    hotkeys: Vec<(i32, String)>,
}

/// Ícone 32x32 gerado em código: anel ciano/magenta sobre fundo escuro, com
/// uma bolinha vermelha no canto quando o display não está funcionando.
fn make_icon(alert: bool) -> Icon {
    const S: usize = 32;
    let mut rgba = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32 + 0.5 - 16.0, y as f32 + 0.5 - 16.0);
            let d = (fx * fx + fy * fy).sqrt();
            let i = (y * S + x) * 4;
            let body = (15.5 - d).clamp(0.0, 1.0);
            let ring = (2.6 - (d - 11.0).abs()).clamp(0.0, 1.0);
            let t = (fx.atan2(fy) / std::f32::consts::PI + 1.0) / 2.0;
            let (r, g, b) = (
                (20.0 + ring * (255.0 * t)) as u8,
                (20.0 + ring * (230.0 * (1.0 - t))) as u8,
                (30.0 + ring * 225.0) as u8,
            );
            rgba[i..i + 4].copy_from_slice(&[r, g, b, (body * 255.0) as u8]);
            let dot = ((fx - 9.0).powi(2) + (fy - 9.0).powi(2)).sqrt();
            if alert && dot < 7.0 {
                rgba[i..i + 4].copy_from_slice(if dot < 5.5 { &[248, 60, 60, 255] } else { &[10, 10, 17, 255] });
            }
        }
    }
    Icon::from_rgba(rgba, S as u32, S as u32).expect("ícone")
}

impl Tray {
    fn new(cfg: Config, render: Sender<RenderCmd>, driver: Sender<DriverCmd>, status: Arc<DriverStatus>, hub: Arc<TelemetryHub>) -> Result<Self> {
        let mut actions = HashMap::new();
        let menu = Menu::new();

        // Temas
        let themes_menu = Submenu::new("Temas", true);
        let mut theme_items = Vec::new();
        for t in cfg.list_themes() {
            let it = CheckMenuItem::new(cfg.theme_name(&t), true, t == cfg.active_theme, None);
            actions.insert(it.id().clone(), Action::Theme(t.clone()));
            themes_menu.append(&it)?;
            theme_items.push((t, it));
        }
        if theme_items.is_empty() {
            themes_menu.append(&MenuItem::new("(nenhum tema encontrado)", false, None))?;
        }

        // Brilho
        let bright_menu = Submenu::new("Brilho", true);
        let mut bright_items = Vec::new();
        for b in [10u32, 25, 50, 75, 100] {
            let it = CheckMenuItem::new(format!("{b}%"), true, b == cfg.brightness, None);
            actions.insert(it.id().clone(), Action::Brightness(b));
            bright_menu.append(&it)?;
            bright_items.push((b, it));
        }

        // FPS
        let fps_menu = Submenu::new("Fluidez das animações", true);
        let mut fps_items = Vec::new();
        for f in [10u32, 15, 20, 24, 30] {
            let label = match f {
                10 => "Econômica (10 fps)".to_string(),
                24 => "Padrão (24 fps)".to_string(),
                30 => "Máxima (30 fps)".to_string(),
                _ => format!("{f} fps"),
            };
            let it = CheckMenuItem::new(label, true, f == cfg.max_fps, None);
            actions.insert(it.id().clone(), Action::Fps(f));
            fps_menu.append(&it)?;
            fps_items.push((f, it));
        }

        // Rotação
        let rot_menu = Submenu::new("Posição da imagem", true);
        let mut rot_items = Vec::new();
        for r in [0u32, 90, 180, 270] {
            let it = CheckMenuItem::new(if r == 0 { "Normal".to_string() } else { format!("Girar {r}°") }, true, r == cfg.rotation, None);
            actions.insert(it.id().clone(), Action::Rotation(r));
            rot_menu.append(&it)?;
            rot_items.push((r, it));
        }

        let flip_v = CheckMenuItem::new("Virar na vertical", true, cfg.flip_vertical, None);
        actions.insert(flip_v.id().clone(), Action::FlipV);
        let flip_h = CheckMenuItem::new("Virar na horizontal", true, cfg.flip_horizontal, None);
        actions.insert(flip_h.id().clone(), Action::FlipH);
        rot_menu.append_items(&[&PredefinedMenuItem::separator(), &flip_v, &flip_h])?;
        let autostart_item = CheckMenuItem::new(if cfg!(windows) { "Iniciar com o Windows" } else { "Iniciar com o sistema" }, true, cfg.autostart, None);
        actions.insert(autostart_item.id().clone(), Action::Autostart);
        let music_item = CheckMenuItem::new("Mostrar a música tocando", true, cfg.music_mode, None);
        actions.insert(music_item.id().clone(), Action::Music);
        let silent_item = CheckMenuItem::new("Apagar a tela", true, cfg.silent, None);
        actions.insert(silent_item.id().clone(), Action::Silent);
        let studio = MenuItem::new("Personalizar (Kalkan Studio)…", true, None);
        actions.insert(studio.id().clone(), Action::Studio);
        let reload = MenuItem::new("Recarregar tema", true, None);
        actions.insert(reload.id().clone(), Action::Reload);
        let open_themes = MenuItem::new("Abrir pasta de temas", true, None);
        actions.insert(open_themes.id().clone(), Action::OpenThemes);
        let open_cfg = MenuItem::new("Editar config.toml (avançado)", true, None);
        actions.insert(open_cfg.id().clone(), Action::OpenConfig);
        let open_log = MenuItem::new("Abrir registro (log)", true, None);
        actions.insert(open_log.id().clone(), Action::OpenLog);
        let quit = MenuItem::new("Sair", true, None);
        actions.insert(quit.id().clone(), Action::Quit);

        let shown_state = status.get();
        let status_item = MenuItem::new(shown_state.label(), false, None);
        let advanced = Submenu::new("Avançado", true);
        advanced.append_items(&[&fps_menu, &reload, &open_themes, &open_cfg, &open_log])?;

        menu.append_items(&[
            &status_item,
            &PredefinedMenuItem::separator(),
            &studio,
            &PredefinedMenuItem::separator(),
            &themes_menu,
            &bright_menu,
            &rot_menu,
            &music_item,
            &silent_item,
            &autostart_item,
            &PredefinedMenuItem::separator(),
            &advanced,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Kalkan-RS")
            .with_icon(make_icon(false))
            .build()?;

        Ok(Self {
            cfg_mtime: config_mtime(),
            themes_menu,
            hub,
            status_item,
            shown_state,
            sent_brightness: cfg.effective_brightness(),
            cfg,
            render,
            driver,
            status,
            actions,
            theme_items,
            bright_items,
            fps_items,
            rot_items,
            silent_item,
            music_item,
            autostart_item,
            flip_v,
            flip_h,
            icon,
            last_tip: String::new(),
            hotkeys: Vec::new(),
        })
    }

    fn sync_checks(&self) {
        for (t, it) in &self.theme_items {
            it.set_checked(*t == self.cfg.active_theme);
        }
        for (b, it) in &self.bright_items {
            it.set_checked(*b == self.cfg.brightness);
        }
        for (f, it) in &self.fps_items {
            it.set_checked(*f == self.cfg.max_fps);
        }
        for (r, it) in &self.rot_items {
            it.set_checked(*r == self.cfg.rotation);
        }
        self.silent_item.set_checked(self.cfg.silent);
        self.music_item.set_checked(self.cfg.music_mode);
        self.autostart_item.set_checked(self.cfg.autostart);
        self.flip_v.set_checked(self.cfg.flip_vertical);
        self.flip_h.set_checked(self.cfg.flip_horizontal);
    }

    fn update_tooltip(&mut self) {
        let state = self.status.get();
        if state != self.shown_state {
            self.shown_state = state;
            self.status_item.set_text(state.label());
            // "Procurando" é passageiro: não alarma.
            let alert = !matches!(state, LinkState::Connected | LinkState::Connecting);
            let _ = self.icon.set_icon(Some(make_icon(alert)));
        }
        let theme = self.theme_items.iter().find(|(t, _)| *t == self.cfg.active_theme);
        let tip = format!(
            "Kalkan-RS: {}\n{}",
            if self.cfg.silent { "tela apagada".to_string() } else { theme.map(|(_, it)| it.text()).unwrap_or_default() },
            state.label()
        );
        if tip != self.last_tip {
            let _ = self.icon.set_tooltip(Some(&tip));
            self.last_tip = tip;
        }
    }

    #[cfg(target_os = "linux")]
    fn open(path: &std::path::Path) {
        if let Err(e) = std::process::Command::new("xdg-open").arg(path).spawn() {
            log::warn!("xdg-open: {e}");
        }
    }

    #[cfg(windows)]
    fn open(path: &std::path::Path) {
        unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_os_str()), None, None, SW_SHOWNORMAL);
        }
    }

    /// Aplica mudanças feitas no config.toml por outro processo (Kalkan Studio).
    fn poll_external_config(&mut self) {
        let m = config_mtime();
        if m == self.cfg_mtime {
            return;
        }
        self.cfg_mtime = m;
        // Arquivo no meio de uma edição manual: mantém o que está valendo.
        let new = match Config::try_load() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("config.toml com erro, mantendo as opções atuais: {e:#}");
                return;
            }
        };
        self.hub.set_options(telemetry::Options::from_config(&new));
        let old = std::mem::replace(&mut self.cfg, new);
        let c = &self.cfg;
        if c.active_theme != old.active_theme {
            let _ = self.render.send(RenderCmd::SwitchTheme(c.theme_dir()));
        }
        if c.silent != old.silent {
            let _ = self.render.send(RenderCmd::Silent(c.silent));
        }
        if (c.music_mode, &c.music_theme, c.music_return_s) != (old.music_mode, &old.music_theme, old.music_return_s) {
            let _ = self.render.send(RenderCmd::Music(c.music_settings()));
        }
        let triggers_changed = c.triggers != old.triggers;
        if triggers_changed {
            let _ = self.render.send(RenderCmd::Triggers(c.triggers.clone()));
        }
        if c.autostart != old.autostart {
            crate::autostart::sync(c.autostart);
        }
        if c.max_fps != old.max_fps {
            let _ = self.render.send(RenderCmd::MaxFps(c.max_fps));
        }
        if c.rotation != old.rotation {
            let _ = self.driver.send(DriverCmd::Rotation(c.rotation_index()));
        }
        if (c.flip_horizontal, c.flip_vertical) != (old.flip_horizontal, old.flip_vertical) {
            let o = crate::renderer::canvas::Orientation { flip_x: c.flip_horizontal, flip_y: c.flip_vertical };
            let _ = self.render.send(RenderCmd::Orientation(o));
        }
        if triggers_changed {
            self.register_hotkeys();
        }
        log::info!("config.toml alterado externamente; aplicado");
        self.apply_brightness();
        self.refresh_theme_list();
        self.sync_checks();
        self.update_tooltip();
    }

    /// Manda o brilho ao painel se ele mudou (escolha do usuário ou horário de descanso).
    fn apply_brightness(&mut self) {
        let b = self.cfg.effective_brightness();
        if b != self.sent_brightness {
            self.sent_brightness = b;
            let _ = self.driver.send(DriverCmd::Brightness(b));
        }
    }

    /// Tarefas de 1 em 1 segundo.
    fn tick(&mut self) {
        self.poll_external_config();
        self.apply_brightness();
        self.update_tooltip();
    }

    /// Acrescenta/remove temas criados ou apagados no disco.
    fn refresh_theme_list(&mut self) {
        let list = self.cfg.list_themes();
        self.theme_items.retain(|(t, it)| {
            let keep = list.contains(t);
            if !keep {
                let _ = self.themes_menu.remove(it);
            }
            keep
        });
        for t in list {
            if !self.theme_items.iter().any(|(x, _)| *x == t) {
                let it = CheckMenuItem::new(self.cfg.theme_name(&t), true, t == self.cfg.active_theme, None);
                self.actions.insert(it.id().clone(), Action::Theme(t.clone()));
                let _ = self.themes_menu.append(&it);
                self.theme_items.push((t, it));
            }
        }
    }

    fn launch_studio() {
        let name = if cfg!(windows) { "kalkan-studio.exe" } else { "kalkan-studio" };
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name)));
        match exe.filter(|p| p.is_file()) {
            Some(p) => {
                if let Err(e) = std::process::Command::new(&p).current_dir(Config::base_dir()).spawn() {
                    log::error!("falha ao abrir o Studio: {e}");
                }
            }
            None => log::error!("{name} não encontrado ao lado do kalkan-rs"),
        }
    }

    /// Linux: não há API padrão de atalho global no Wayland. Os atalhos são
    /// configurados no ambiente gráfico chamando `kalkan-rs --next-theme` etc.
    #[cfg(target_os = "linux")]
    fn register_hotkeys(&mut self) {
        if self.cfg.triggers.iter().any(|t| t.kind == "hotkey" && !t.disabled) {
            log::info!(
                "gatilhos de atalho: no Linux, crie o atalho no seu ambiente (KDE/GNOME/Hyprland) com o comando \
                 `kalkan-rs --set-theme <tema>` ou `kalkan-rs --next-theme`"
            );
        }
    }

    /// (Re)registra os atalhos globais dos gatilhos `hotkey`.
    #[cfg(windows)]
    fn register_hotkeys(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
        unsafe {
            for (id, _) in self.hotkeys.drain(..) {
                let _ = UnregisterHotKey(None, id);
            }
        }
        let defs: Vec<_> = self.cfg.triggers.iter().filter(|t| t.kind == "hotkey" && !t.disabled).cloned().collect();
        for (i, t) in defs.iter().enumerate() {
            let Some((mods, vk)) = crate::triggers::parse_hotkey(&t.key) else {
                log::warn!("atalho inválido: '{}'", t.key);
                continue;
            };
            let id = 0x4B00 + i as i32;
            match unsafe { RegisterHotKey(None, id, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, vk) } {
                Ok(()) => {
                    log::info!("atalho {} → {}", t.key, t.theme);
                    self.hotkeys.push((id, t.theme.clone()));
                }
                // Outro programa já usa a combinação.
                Err(e) => log::warn!("atalho {} indisponível: {e}", t.key),
            }
        }
    }

    #[cfg_attr(target_os = "linux", allow(dead_code))]
    fn on_hotkey(&mut self, id: i32) {
        self.poll_external_config();
        let Some(target) = self.hotkeys.iter().find(|(i, _)| *i == id).map(|(_, t)| t.clone()) else { return };
        let themes = self.cfg.list_themes();
        let name = match target.as_str() {
            "@next" | "@previous" if !themes.is_empty() => {
                let cur = themes.iter().position(|t| *t == self.cfg.active_theme).unwrap_or(0);
                let n = themes.len();
                let i = if target == "@next" { (cur + 1) % n } else { (cur + n - 1) % n };
                themes[i].clone()
            }
            t if themes.iter().any(|x| x == t) => t.to_string(),
            t => {
                log::warn!("atalho: tema '{t}' não existe");
                return;
            }
        };
        self.switch_theme(&name);
    }

    /// Troca o tema ativo (bandeja, atalhos) e salva no config.
    fn switch_theme(&mut self, name: &str) {
        self.cfg.active_theme = name.to_string();
        let _ = self.render.send(RenderCmd::SwitchTheme(self.cfg.theme_dir()));
        self.cfg.save();
        self.cfg_mtime = config_mtime();
        self.sync_checks();
        self.update_tooltip();
    }

    /// Processa um clique de menu. Retorna `false` para encerrar.
    fn handle(&mut self, id: &MenuId) -> bool {
        // Uma mudança do Studio no último segundo não pode ser desfeita pelo `save` abaixo.
        self.poll_external_config();
        let Some(action) = self.actions.get(id) else { return true };
        match action {
            Action::Theme(t) => {
                self.cfg.active_theme = t.clone();
                let _ = self.render.send(RenderCmd::SwitchTheme(self.cfg.theme_dir()));
            }
            Action::Brightness(b) => {
                self.cfg.brightness = *b;
            }
            Action::Fps(f) => {
                self.cfg.max_fps = *f;
                let _ = self.render.send(RenderCmd::MaxFps(*f));
            }
            Action::Rotation(r) => {
                self.cfg.rotation = *r;
                let _ = self.driver.send(DriverCmd::Rotation(self.cfg.rotation_index()));
            }
            Action::Silent => {
                self.cfg.silent = !self.cfg.silent;
                let _ = self.render.send(RenderCmd::Silent(self.cfg.silent));
            }
            Action::Autostart => {
                self.cfg.autostart = !self.cfg.autostart;
                crate::autostart::sync(self.cfg.autostart);
            }
            Action::Music => {
                self.cfg.music_mode = !self.cfg.music_mode;
                let _ = self.render.send(RenderCmd::Music(self.cfg.music_settings()));
            }
            Action::FlipV | Action::FlipH => {
                if matches!(action, Action::FlipV) {
                    self.cfg.flip_vertical = !self.cfg.flip_vertical;
                } else {
                    self.cfg.flip_horizontal = !self.cfg.flip_horizontal;
                }
                let o = crate::renderer::canvas::Orientation {
                    flip_x: self.cfg.flip_horizontal,
                    flip_y: self.cfg.flip_vertical,
                };
                let _ = self.render.send(RenderCmd::Orientation(o));
            }
            Action::Reload => {
                let _ = self.render.send(RenderCmd::Reload);
                self.refresh_theme_list();
            }
            Action::Studio => {
                Self::launch_studio();
                return true;
            }
            Action::OpenThemes => {
                Self::open(&self.cfg.themes_path());
                return true;
            }
            Action::OpenConfig => {
                Self::open(&Config::path());
                return true;
            }
            Action::OpenLog => {
                Self::open(&Config::base_dir().join("kalkan-rs.log"));
                return true;
            }
            Action::Quit => return false,
        }
        self.cfg.save();
        self.cfg_mtime = config_mtime();
        self.apply_brightness();
        self.sync_checks();
        self.update_tooltip();
        true
    }
}

fn config_mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(Config::path()).and_then(|m| m.modified()).ok()
}

/// Bloqueia a thread principal no loop de mensagens até o usuário escolher "Sair".
/// Linux: loop do GTK (o tray-icon usa AppIndicator/StatusNotifierItem).
#[cfg(target_os = "linux")]
pub fn run(cfg: Config, render: Sender<RenderCmd>, driver: Sender<DriverCmd>, status: Arc<DriverStatus>, hub: Arc<TelemetryHub>) -> Result<Config> {
    use std::cell::RefCell;
    use std::rc::Rc;
    gtk::init()?;
    let tray = Rc::new(RefCell::new(Tray::new(cfg, render, driver, status, hub)?));
    tray.borrow_mut().update_tooltip();
    tray.borrow_mut().register_hotkeys();
    let t = tray.clone();
    let mut ticks = 0u32;
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        let mut tr = t.borrow_mut();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if !tr.handle(&ev.id) {
                gtk::main_quit();
                return gtk::glib::ControlFlow::Break;
            }
        }
        ticks += 1;
        if ticks % 10 == 0 {
            tr.tick();
        }
        gtk::glib::ControlFlow::Continue
    });
    gtk::main();
    let cfg = tray.borrow().cfg.clone();
    Ok(cfg)
}

#[cfg(windows)]
pub fn run(cfg: Config, render: Sender<RenderCmd>, driver: Sender<DriverCmd>, status: Arc<DriverStatus>, hub: Arc<TelemetryHub>) -> Result<Config> {
    let mut tray = Tray::new(cfg, render, driver, status, hub)?;
    tray.update_tooltip();
    tray.register_hotkeys();
    unsafe {
        // Timer da thread para atualizar o tooltip (status de conexão).
        SetTimer(None, 0, 1000, None);
        let mut msg = MSG::default();
        'outer: while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                tray.on_hotkey(msg.wParam.0 as i32);
            }
            if msg.message == WM_TIMER {
                tray.tick();
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if !tray.handle(&ev.id) {
                    PostQuitMessage(0);
                    break 'outer;
                }
            }
        }
    }
    Ok(tray.cfg)
}
