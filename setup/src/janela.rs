use crate::motor::{self, Andamento, Falha, Instalado, Pedido};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Id, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, ViewportCommand, WidgetInfo};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};

const VERSAO: &str = env!("CARGO_PKG_VERSION");
const TITULO: &str = "Instalador do Kalkan-RS";
const TAMANHO: [f32; 2] = [960.0, 640.0];

const FUNDO: Color32 = Color32::from_rgb(9, 11, 12);
const PAINEL: Color32 = Color32::from_rgb(19, 25, 27);
const LINHA: Color32 = Color32::from_rgb(38, 48, 51);
const TINTA: Color32 = Color32::from_rgb(238, 245, 246);
const SUAVE: Color32 = Color32::from_rgb(180, 194, 198);
const APAGADO: Color32 = Color32::from_rgb(143, 160, 165);
const GELO: Color32 = Color32::from_rgb(143, 230, 242);
const ESCURO: Color32 = Color32::from_rgb(6, 24, 27);
const VERDE: Color32 = Color32::from_rgb(74, 222, 128);
const AMBAR: Color32 = Color32::from_rgb(255, 196, 107);
const VERMELHO: Color32 = Color32::from_rgb(255, 107, 94);

/// O que o programa responde: 0 feito, 1 fechado antes, 2 falhou.
static RESPOSTA: AtomicI32 = AtomicI32::new(1);

type Foto = Option<(String, PathBuf)>;

pub fn principal() -> i32 {
    use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS};
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("/S")) {
        return motor::repassar(&crus());
    }
    // `--foto <tela> <arquivo.png>`: desenha uma tela sem instalar nada (conferir o visual)
    #[cfg(debug_assertions)]
    let foto: Foto = (args.len() == 3 && args[0] == "--foto").then(|| (args[1].clone(), PathBuf::from(&args[2])));
    #[cfg(not(debug_assertions))]
    let foto: Foto = None;

    let exe = std::env::current_exe().unwrap_or_default();
    let mut remover = (args.len() == 2 && args[0] == "--remover").then(|| PathBuf::from(&args[1]));
    if foto.is_none() && remover.is_none() && exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(motor::REMOVEDOR)) {
        let pasta = exe.parent().unwrap_or(Path::new("")).to_path_buf();
        if motor::sair_da_pasta(&pasta) {
            return 0;
        }
        return motor::remover_simples(&pasta);
    }
    if foto.as_ref().is_some_and(|f| f.0.starts_with("remov")) {
        remover = Some(motor::pasta_padrao());
    }
    if foto.is_none() {
        if !unica() {
            return 1;
        }
        motor::limpar_restos();
    }
    let sem_janela = {
        let remover = remover.clone();
        move || match &remover {
            Some(p) => motor::remover_simples(p),
            None => motor::repassar(""),
        }
    };
    let Some(fontes) = fontes() else { return sem_janela() };
    let mut vp = egui::ViewportBuilder::default().with_title(TITULO).with_inner_size(TAMANHO).with_decorations(false).with_resizable(false).with_maximize_button(false);
    if let Ok(i) = eframe::icon_data::from_png_bytes(include_bytes!("../../studio/icons/icon.png")) {
        vp = vp.with_icon(i);
    }
    if foto.is_some() {
        vp = vp.with_active(false).with_taskbar(false).with_position([-30_000.0, -30_000.0]);
    }
    let opcoes = eframe::NativeOptions { viewport: vp, centered: foto.is_none(), ..Default::default() };
    match eframe::run_native(TITULO, opcoes, Box::new(move |cc| Ok(Box::new(Janela::nova(cc, fontes, remover, foto))))) {
        Ok(()) => RESPOSTA.load(Relaxed),
        // Sem OpenGL (máquina virtual, sem driver de vídeo): o motor tem uma janela simples.
        Err(_) => sem_janela(),
    }
}

/// A linha de comando depois do nome do programa, sem mexer nas aspas.
fn crus() -> String {
    let linha = unsafe { windows::Win32::System::Environment::GetCommandLineW().to_string() }.unwrap_or_default();
    let resto = match linha.strip_prefix('"') {
        Some(r) => r.split_once('"').map_or("", |x| x.1),
        None => linha.split_once(char::is_whitespace).map_or("", |x| x.1),
    };
    resto.trim().to_string()
}

/// Um instalador por vez; o segundo traz o primeiro para a frente.
fn unica() -> bool {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE};
    unsafe {
        // Nunca fechado: dura o mesmo que o programa.
        let m = windows::Win32::System::Threading::CreateMutexW(None, false, w!("Local\\KalkanRS-Setup"));
        let primeira = m.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS;
        if !primeira {
            if let Ok(h) = FindWindowW(None, &HSTRING::from(TITULO)) {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
        }
        primeira
    }
}

fn fontes() -> Option<egui::FontDefinitions> {
    let dir = PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts");
    let mut f = egui::FontDefinitions::empty();
    for (nome, arquivo, familia) in [("texto", "segoeui.ttf", FontFamily::Proportional), ("forte", "seguisb.ttf", forte())] {
        f.font_data.insert(nome.into(), Arc::new(egui::FontData::from_owned(std::fs::read(dir.join(arquivo)).ok()?)));
        f.families.insert(familia, vec![nome.into()]);
    }
    f.families.insert(FontFamily::Monospace, vec!["texto".into()]);
    Some(f)
}
fn forte() -> FontFamily {
    FontFamily::Name("forte".into())
}
fn fonte(t: f32) -> FontId {
    FontId::proportional(t)
}
fn negrito(t: f32) -> FontId {
    FontId::new(t, forte())
}

/// Texto no meio de `y` pelo desenho das letras: a Segoe UI reserva mais espaço em cima do que embaixo.
fn escrever(p: &egui::Painter, em: Pos2, lado: Align2, texto: &str, f: FontId, cor: Color32) -> Rect {
    let sobe = (f.size * 0.11).round();
    p.text(em - vec2(0.0, sobe), lado, texto, f, cor)
}

fn em_portugues() -> bool {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x16 }
}
/// "Mostrar animações no Windows".
fn animacoes() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut on = windows::Win32::Foundation::BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut windows::Win32::Foundation::BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}
fn abrir_link(url: &str) {
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
}
fn escolher_pasta(titulo: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = d.SetTitle(&HSTRING::from(titulo));
        d.Show(windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow()).ok()?;
        let nome = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let p = nome.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(nome.0 as *const _));
        p
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Tela {
    Instalar,
    /// Há outra cópia aberta, nesta pasta.
    Ocupado(String),
    Instalando,
    /// Situação do display; `None` enquanto ele é procurado.
    Pronto(Option<String>),
    Remover,
    Removendo,
    Removido,
    Falhou(Falha),
}

enum Aviso {
    Trabalho(Result<(), Falha>),
    Display(Option<String>),
}

struct Janela {
    pt: bool,
    movimento: bool,
    tela: Tela,
    /// Quando a tela atual chegou.
    desde: f64,
    antes: Option<Instalado>,
    pasta: PathBuf,
    removendo: bool,
    com_windows: bool,
    atalho: bool,
    guardar: bool,
    tamanho: u64,
    andamento: Arc<Andamento>,
    envia: mpsc::Sender<Aviso>,
    recebe: mpsc::Receiver<Aviso>,
    /// O trabalho acabou, mas a gota ainda está enchendo.
    feito: bool,
    /// Nível mostrado, 0 a 1.
    nivel: f32,
    licenca: bool,
    anel: TextureHandle,
    gota: TextureHandle,
    temas: Vec<TextureHandle>,
    foto: Foto,
    fotografou: bool,
}

impl Janela {
    fn nova(cc: &eframe::CreationContext, fontes: egui::FontDefinitions, remover: Option<PathBuf>, foto: Foto) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(fontes);
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = FUNDO;
            s.visuals.window_fill = PAINEL;
            s.visuals.window_stroke = Stroke::new(1.0, LINHA);
            s.visuals.override_text_color = Some(SUAVE);
            s.interaction.selectable_labels = false;
        });
        cantos(cc);
        let suave = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let marca = |nome: &str, png: &[u8]| {
            let i = image::load_from_memory(png).expect("marca").into_luma8();
            let cor = i.pixels().map(|p| Color32::from_white_alpha(p[0])).collect();
            ctx.load_texture(nome, egui::ColorImage::new([i.width() as usize, i.height() as usize], cor), suave)
        };
        let tema = |png: &[u8]| {
            let i = image::load_from_memory(png).expect("tema").into_rgba8();
            ctx.load_texture("tema", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), suave)
        };
        let antes = motor::instalado();
        let (envia, recebe) = mpsc::channel();
        let removendo = remover.is_some();
        let mut s = Self {
            pt: em_portugues() && std::env::var_os("KALKAN_EN").is_none(),
            movimento: animacoes(),
            tela: if removendo { Tela::Remover } else { Tela::Instalar },
            desde: 0.0,
            pasta: remover.or_else(|| antes.as_ref().map(|a| a.pasta.clone())).unwrap_or_else(motor::pasta_padrao),
            removendo,
            // Ligado na primeira vez; numa atualização, como a pessoa deixou.
            com_windows: antes.as_ref().map_or(true, |a| a.com_windows),
            atalho: antes.as_ref().map_or(true, |a| a.atalho),
            guardar: true,
            tamanho: std::env::current_exe().and_then(|e| motor::Carga::abrir(&e)).map_or(0, |c| c.instalado),
            antes,
            andamento: Default::default(),
            envia,
            recebe,
            feito: false,
            nivel: if removendo { 1.0 } else { 0.0 },
            licenca: false,
            anel: marca("anel", include_bytes!("../anel.png")),
            gota: marca("gota", include_bytes!("../gota.png")),
            temas: [&include_bytes!("../../docs/img/theme_orbita.png")[..], include_bytes!("../../docs/img/theme_now_playing.png"), include_bytes!("../../docs/img/theme_nivel.png"), include_bytes!("../../docs/img/theme_graficos.png")].into_iter().map(tema).collect(),
            foto,
            fotografou: false,
        };
        // Testes de ponta a ponta: instala nesta pasta e não mexe na cópia que está aberta.
        #[cfg(debug_assertions)]
        if let Some(p) = std::env::var_os("KALKAN_SETUP_TESTE").filter(|_| !s.removendo) {
            s.pasta = p.into();
        }
        if let Some((tela, _)) = s.foto.clone() {
            s.antes = (tela == "atualizar").then(|| Instalado { versao: "0.8.0".into(), pasta: motor::pasta_padrao(), com_windows: true, atalho: true });
            s.tamanho = 12 << 20;
            s.pasta = motor::pasta_padrao();
            s.licenca = tela == "licenca";
            s.tela = match tela.as_str() {
                "ocupado" => Tela::Ocupado(r"C:\Users\Ana\Downloads\Kalkan-RS-0.8.0-win-x64".into()),
                "instalando" | "removendo" => {
                    s.nivel = 0.62;
                    if s.removendo { Tela::Removendo } else { Tela::Instalando }
                }
                "procurando" => Tela::Pronto(None),
                "pronto" => Tela::Pronto(Some("connected".into())),
                "pronto-uso" => Tela::Pronto(Some("busy".into())),
                "falhou" => Tela::Falhou(Falha::Studio),
                "removido" => Tela::Removido,
                _ => s.tela.clone(),
            };
        }
        s
    }

    fn t<'a>(&self, pt: &'a str, en: &'a str) -> &'a str {
        if self.pt { pt } else { en }
    }

    fn ir(&mut self, ctx: &egui::Context, tela: Tela) {
        self.tela = tela;
        self.desde = ctx.input(|i| i.time);
        ctx.request_repaint();
    }

    fn comecar(&mut self, ctx: &egui::Context) {
        if self.foto.is_some() {
            return;
        }
        self.andamento = Default::default();
        self.feito = false;
        let (a, envia, ctx2, pasta) = (self.andamento.clone(), self.envia.clone(), ctx.clone(), self.pasta.clone());
        if self.removendo {
            let guardar = self.guardar;
            std::thread::spawn(move || {
                let _ = envia.send(Aviso::Trabalho(motor::remover(&pasta, guardar, &a)));
                ctx2.request_repaint();
            });
            self.ir(ctx, Tela::Removendo);
        } else {
            self.nivel = 0.0;
            let p = Pedido { pasta, com_windows: self.com_windows, atalho: self.atalho };
            std::thread::spawn(move || {
                let _ = envia.send(Aviso::Trabalho(motor::instalar(&p, &a)));
                ctx2.request_repaint();
            });
            self.ir(ctx, Tela::Instalando);
        }
    }

    fn avisos(&mut self, ctx: &egui::Context) {
        while let Ok(a) = self.recebe.try_recv() {
            match a {
                Aviso::Trabalho(Ok(())) => {
                    RESPOSTA.store(0, Relaxed);
                    self.feito = true;
                    if !self.removendo {
                        let (envia, ctx2, pasta) = (self.envia.clone(), ctx.clone(), self.pasta.clone());
                        std::thread::spawn(move || {
                            let _ = envia.send(Aviso::Display(motor::iniciar(&pasta)));
                            ctx2.request_repaint();
                        });
                    }
                }
                Aviso::Trabalho(Err(f)) => {
                    RESPOSTA.store(2, Relaxed);
                    self.ir(ctx, Tela::Falhou(f));
                }
                Aviso::Display(s) => {
                    let s = Some(s.unwrap_or_else(|| "none".into()));
                    // A resposta pode chegar antes de a gota encher.
                    if matches!(self.tela, Tela::Pronto(_)) {
                        self.tela = Tela::Pronto(s);
                    } else {
                        let _ = self.envia.send(Aviso::Display(s));
                        break;
                    }
                }
            }
        }
        // A tela só muda depois de a gota chegar ao fim.
        if self.feito {
            if self.tela == Tela::Instalando && self.nivel > 0.995 {
                self.feito = false;
                self.ir(ctx, Tela::Pronto(None));
            } else if self.tela == Tela::Removendo && self.nivel < 0.005 {
                self.feito = false;
                self.ir(ctx, Tela::Removido);
            }
        }
    }

    fn marca(&mut self, ui: &Ui, topo: f32) {
        let ctx = ui.ctx();
        let alvo = match self.tela {
            Tela::Instalar if self.antes.is_some() => 1.0,
            Tela::Instalando => self.andamento.valor(),
            Tela::Removendo => 1.0 - self.andamento.valor(),
            Tela::Pronto(_) | Tela::Remover => 1.0,
            Tela::Falhou(_) if self.removendo => 1.0,
            _ => 0.0,
        };
        if self.foto.is_some() {
            if !matches!(self.tela, Tela::Instalando | Tela::Removendo) {
                self.nivel = alvo;
            }
        } else if (self.nivel - alvo).abs() > 0.0005 {
            // No máximo uma gota por segundo, para dar para ver, sem ficar para trás do trabalho.
            let passo = ctx.input(|i| i.stable_dt).min(0.05) * if self.movimento { 1.1 } else { 100.0 };
            self.nivel += (alvo - self.nivel).clamp(-passo, passo);
            ctx.request_repaint();
        }
        let r = Rect::from_min_size(pos2(376.0, topo + 28.0), vec2(208.0, 208.0));
        if self.movimento && !matches!(self.tela, Tela::Falhou(_) | Tela::Removido) {
            self.ondas(ui, r.center());
        }
        let inteira = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let p = ui.painter();
        p.image(self.anel.id(), r, inteira, GELO);
        p.image(self.gota.id(), r, inteira, GELO.gamma_multiply(0.13));
        // A gota vai de y = 8,62 a 21,3 no desenho de 24 unidades.
        let y = (21.3 - 12.68 * self.nivel) / 24.0;
        let cheia = Rect::from_min_max(pos2(r.left(), r.top() + r.height() * y), r.max);
        p.image(self.gota.id(), cheia, Rect::from_min_max(pos2(0.0, y), pos2(1.0, 1.0)), GELO);
        if matches!(self.tela, Tela::Instalando | Tela::Removendo) {
            let v = if self.removendo { 1.0 - self.nivel } else { self.nivel };
            let texto = format!("{:.0}%", v * 100.0);
            let c = r.min + vec2(13.9, 12.5) / 24.0 * 208.0;
            escrever(p, c, Align2::CENTER_CENTER, &texto, negrito(23.0), TINTA);
            ui.interact(r, Id::unique("andamento"), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, &texto));
        }
    }

    /// Ondas na água, que somem antes de chegar ao texto.
    fn ondas(&self, ui: &Ui, c: Pos2) {
        let t = if self.foto.is_some() { 2.0 } else { ui.input(|i| i.time) };
        for i in 0..5 {
            let f = ((t / 7.0 + i as f64 / 5.0) % 1.0) as f32;
            let raio = 92.0 + 238.0 * f;
            let forca = 0.26 * if f < 0.12 { f / 0.12 } else { (1.0 - f) / 0.88 };
            let ponto = |k: usize| {
                let (s, co) = (k as f32 * std::f32::consts::TAU / 144.0).sin_cos();
                c + vec2(co, s) * raio
            };
            // A cor muda ao longo da linha: some conforme desce.
            let cor = GELO.gamma_multiply(forca);
            let traco = egui::epaint::PathStroke::new_uv(1.0, move |_, p| cor.gamma_multiply(1.0 - ((p.y - c.y - 68.0) / 52.0).clamp(0.0, 1.0)));
            ui.painter().add(Shape::closed_line((0..144).map(ponto).collect(), traco));
        }
        if self.foto.is_none() && ui.input(|i| i.viewport().focused != Some(false) && i.viewport().minimized != Some(true)) {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }

    fn conteudo(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let agora = ctx.input(|i| i.time);
        let entrada = if self.movimento && self.foto.is_none() { ((agora - self.desde) / 0.3).clamp(0.0, 1.0) as f32 } else { 1.0 };
        if entrada < 1.0 {
            ctx.request_repaint();
        }
        let suave = 1.0 - (1.0 - entrada).powi(3);
        ui.set_opacity(suave);
        let y = 292.0 + 10.0 * (1.0 - suave);
        match self.tela.clone() {
            Tela::Instalar => self.instalar(ui, y),
            Tela::Ocupado(pasta) => {
                let y = self.textos(ui, y, self.t("Outro Kalkan-RS está aberto", "Another Kalkan-RS is open"), &self.t("Só uma cópia pode usar a tela do water cooler. A que está em {p} será fechada e esta fica no lugar.", "Only one copy can use the cooler display. The one in {p} will be closed and this one takes its place.").replace("{p}", &pasta));
                let (a, b) = (self.t("Fechar a outra e continuar", "Close it and continue"), self.t("Cancelar", "Cancel"));
                match botoes(ui, y + 20.0, &[(a, Tipo::Principal), (b, Tipo::Comum)]) {
                    Some(0) => self.comecar(&ctx),
                    Some(_) => self.ir(&ctx, Tela::Instalar),
                    None => {}
                }
            }
            Tela::Instalando => {
                let linha = if self.nivel < 0.08 {
                    self.t("Conferindo o instalador", "Checking the installer")
                } else if self.nivel < 0.94 {
                    self.t("Copiando os arquivos", "Copying the files")
                } else {
                    self.t("Registrando no Windows", "Registering with Windows")
                };
                let titulo = if self.antes.is_some() { self.t("Atualizando", "Updating") } else { self.t("Instalando", "Installing") };
                let y = self.textos(ui, y, titulo, linha);
                self.cartao(ui, y + 16.0, 0);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Tela::Pronto(display) => self.pronto(ui, y, display.as_deref()),
            Tela::Remover => {
                let y = self.textos(ui, y, self.t("Remover o Kalkan-RS?", "Remove Kalkan-RS?"), self.t("O programa sai deste PC e deixa de iniciar com o Windows. A tela do water cooler para de mostrar os seus temas.", "The program leaves this PC and no longer starts with Windows. The cooler display stops showing your themes."));
                match botoes(ui, y + 20.0, &[(self.t("Ficar com ele", "Keep it"), Tipo::Comum), (self.t("Remover", "Remove"), Tipo::Perigo)]) {
                    Some(0) => ctx.send_viewport_cmd(ViewportCommand::Close),
                    Some(_) => self.comecar(&ctx),
                    None => {}
                }
                let nome = self.t("Guardar meus temas e ajustes", "Keep my themes and settings");
                chave(ui, y + 76.0, nome, &mut self.guardar);
                if !self.guardar {
                    centro(ui, y + 116.0, self.t("Eles serão apagados e isso não pode ser desfeito.", "They will be deleted, and this cannot be undone."), fonte(13.0), AMBAR, 560.0);
                }
            }
            Tela::Removendo => {
                self.textos(ui, y, self.t("Removendo", "Removing"), self.t("Apagando os arquivos do programa", "Deleting the program files"));
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Tela::Removido => {
                let linha = if self.guardar { self.t("Seus temas e ajustes continuam na pasta. Se instalar de novo, tudo volta como estava.", "Your themes and settings are still in the folder. If you install again, everything comes back as it was.") } else { self.t("O programa, os temas e os ajustes saíram deste PC.", "The program, themes and settings are gone from this PC.") };
                let y = self.textos(ui, y, self.t("Kalkan-RS removido", "Kalkan-RS removed"), linha);
                if botoes(ui, y + 20.0, &[(self.t("Fechar", "Close"), Tipo::Comum)]).is_some() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Tela::Falhou(f) => self.falhou(ui, y, f),
        }
    }

    fn textos(&self, ui: &Ui, y: f32, titulo: &str, linha: &str) -> f32 {
        let y = centro(ui, y, titulo, negrito(31.0), TINTA, 860.0);
        centro(ui, y + 5.0, linha, fonte(14.0), SUAVE, 580.0)
    }

    fn instalar(&mut self, ui: &mut Ui, y: f32) {
        let ctx = ui.ctx().clone();
        let (titulo, linha, acao) = match &self.antes {
            None => ("Kalkan-RS".to_string(), self.t("Temperaturas, música e os seus temas na tela do water cooler.", "Temperatures, music and your own themes on the cooler display.").to_string(), self.t("Instalar", "Install").to_string()),
            Some(a) if a.versao == VERSAO => (self.t("O Kalkan-RS já está instalado", "Kalkan-RS is already installed").into(), self.t("Instalar de novo repõe os arquivos do programa. Seus temas e ajustes ficam como estão.", "Installing again puts the program files back. Your themes and settings stay as they are.").into(), self.t("Instalar de novo", "Install again").into()),
            Some(a) => (
                self.t("Atualizar o Kalkan-RS", "Update Kalkan-RS").into(),
                self.t("Você tem a versão {v}. Seus temas e ajustes ficam como estão.", "You have version {v}. Your themes and settings stay as they are.").replace("{v}", &a.versao),
                format!("{} {VERSAO}", self.t("Mudar para a", "Change to")),
            ),
        };
        let y = self.textos(ui, y, &titulo, &linha);
        if botoes(ui, y + 20.0, &[(&acao, Tipo::Principal)]).is_some() {
            match motor::outras_copias(&self.pasta).first() {
                Some((_, exe)) if self.foto.is_none() => {
                    let onde = exe.parent().unwrap_or(exe).display().to_string();
                    self.ir(&ctx, Tela::Ocupado(onde));
                }
                _ => self.comecar(&ctx),
            }
        }
        let (a, b) = (self.t("Iniciar com o Windows", "Start with Windows"), self.t("Atalho na área de trabalho", "Desktop shortcut"));
        chave(ui, y + 76.0, a, &mut self.com_windows);
        chave(ui, y + 110.0, b, &mut self.atalho);

        // Rodapé: onde fica, a licença ou as novidades.
        let base = TAMANHO[1] - 30.0;
        let mut partes = vec![];
        if self.antes.is_none() {
            let casa = std::env::var("LOCALAPPDATA").unwrap_or_default();
            let onde = self.pasta.display().to_string();
            let onde = onde.strip_prefix(&casa).filter(|_| !casa.is_empty()).map_or(onde.clone(), |r| format!("AppData\\Local{r}"));
            let onde = if onde.chars().count() > 64 { format!("…{}", onde.chars().skip(onde.chars().count() - 63).collect::<String>()) } else { onde };
            let mb = if self.tamanho > 0 { format!("{} MB {} ", (self.tamanho >> 20).max(1), self.t("em", "in")) } else { String::new() };
            partes.push((format!("{mb}{onde}"), None));
            partes.push((self.t("Mudar pasta", "Change folder").into(), Some(0)));
        } else {
            partes.push((self.t("Ver o que mudou", "See what changed").into(), Some(1)));
        }
        partes.push((self.t("Licença MIT", "MIT license").into(), Some(2)));
        match rodape(ui, base, &partes) {
            Some(0) => {
                if let Some(p) = escolher_pasta(self.t("Onde instalar o Kalkan-RS", "Where to install Kalkan-RS")) {
                    self.pasta = motor::pasta_propria(p);
                }
            }
            Some(1) => abrir_link("https://github.com/Pokeralho/kalkan-rs/releases"),
            Some(_) => self.licenca = true,
            None => {}
        }
    }

    /// Um tema de verdade e o que ele mostra do programa.
    fn cartao(&self, ui: &Ui, y: f32, n: usize) {
        let cartoes = [
            (self.t("Temperatura de relance", "Temperatures at a glance"), self.t("Processador e placa de vídeo sempre à vista. O número muda de cor quando esquenta.", "CPU and GPU always in sight. The number changes color when it gets hot.")),
            (self.t("A música que está tocando", "The music that is playing"), self.t("A capa, o tempo e a letra sincronizada entram sozinhos quando você dá play.", "Cover, time and synced lyrics show up by themselves when you press play.")),
            (self.t("Temas para o seu jeito", "Themes your way"), self.t("Seis temas prontos. No Kalkan Studio, você muda textos, cores e fundo, com foto, GIF ou vídeo.", "Six ready themes. In Kalkan Studio you change texts, colors and the background, with a photo, GIF or video.")),
            (self.t("Troca sozinho", "Switches by itself"), self.t("Um tema para cada jogo, um alerta quando a placa esquenta ou uma tecla para alternar.", "A theme for each game, an alert when the GPU gets hot, or a key to switch.")),
        ];
        let n = (n + ((ui.input(|i| i.time) - self.desde).max(0.0) / 6.0) as usize) % cartoes.len();
        let r = Rect::from_min_size(pos2(160.0, y), vec2(640.0, 176.0));
        let p = ui.painter();
        p.rect(r, 14, PAINEL, Stroke::new(1.0, LINHA), StrokeKind::Inside);
        let tela = Rect::from_min_size(r.min + vec2(15.0, 15.0), vec2(194.67, 146.0));
        egui::Image::new((self.temas[n].id(), tela.size())).corner_radius(9).paint_at(ui, tela);
        let x = tela.right() + 24.0;
        let largura = r.right() - 22.0 - x;
        let nome = p.layout(cartoes[n].0.into(), negrito(18.0), TINTA, largura);
        let texto = p.layout(cartoes[n].1.into(), fonte(14.0), SUAVE, largura);
        let topo = r.center().y - (nome.size().y + 4.0 + texto.size().y) / 2.0;
        let abaixo = topo + nome.size().y + 4.0;
        p.galley(pos2(x, topo), nome, TINTA);
        p.galley(pos2(x, abaixo), texto, SUAVE);
    }

    fn pronto(&mut self, ui: &mut Ui, y: f32, display: Option<&str>) {
        let ctx = ui.ctx().clone();
        let y = self.textos(ui, y, self.t("Pronto", "Ready"), self.t("O Kalkan-RS fica perto do relógio do Windows. Escolha um tema para começar.", "Kalkan-RS stays near the Windows clock. Pick a theme to begin."));
        let (cor, texto) = match display {
            None | Some("connecting") => (APAGADO, self.t("Procurando o display", "Looking for the display")),
            Some("connected") => (VERDE, self.t("Display conectado", "Display connected")),
            Some("busy") => (AMBAR, self.t("Outro programa está usando o display. Feche o software oficial da Kalkan.", "Another program is using the display. Close the official Kalkan software.")),
            Some("not_found") => (AMBAR, self.t("Display não encontrado. Confira o cabo USB do water cooler.", "Display not found. Check the USB cable of the cooler.")),
            Some("no_answer") => (AMBAR, self.t("O display não respondeu. Reconecte o cabo USB do water cooler.", "The display did not answer. Reconnect the USB cable of the cooler.")),
            Some(_) => (AMBAR, self.t("O Kalkan-RS não abriu. Abra pelo menu Iniciar.", "Kalkan-RS did not open. Open it from the Start menu.")),
        };
        let g = ui.painter().layout_no_wrap(texto.into(), fonte(14.0), SUAVE);
        let x = 480.0 - (g.size().x + 15.0) / 2.0;
        let meio = y + 14.0 + g.size().y / 2.0;
        ui.painter().circle_filled(pos2(x + 3.5, meio), 3.5, cor);
        let r = Rect::from_min_size(pos2(x + 15.0, y + 14.0), g.size());
        ui.interact(r, Id::unique("display"), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::Label, true, texto));
        ui.painter().galley(r.min, g, SUAVE);
        match botoes(ui, r.bottom() + 20.0, &[(self.t("Escolher um tema", "Pick a theme"), Tipo::Principal), (self.t("Fechar", "Close"), Tipo::Comum)]) {
            Some(0) => {
                let _ = motor::abrir(&self.pasta, "kalkan-studio.exe");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(_) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }

    fn falhou(&mut self, ui: &mut Ui, y: f32, f: Falha) {
        let ctx = ui.ctx().clone();
        let linha = match &f {
            Falha::Danificado => self.t("O instalador está incompleto ou foi alterado. Baixe de novo na página do projeto no GitHub. Nada foi alterado neste PC.", "The installer is incomplete or was changed. Download it again from the project page on GitHub. Nothing was changed on this PC.").to_string(),
            Falha::Espaco(n) => self.t("Faltam {n} MB no disco. Libere espaço e tente de novo. Nada foi alterado.", "{n} MB are missing on the drive. Free some space and try again. Nothing was changed.").replace("{n}", &((n >> 20) + 1).to_string()),
            Falha::Pasta => self.t("O Windows não deixa gravar nesta pasta. Volte e escolha outra. Nada foi alterado.", "Windows does not allow writing to this folder. Go back and choose another one. Nothing was changed.").into(),
            Falha::Studio => self.t("O Kalkan Studio está aberto. Salve o seu tema, feche o Studio e tente de novo. Nada foi alterado.", "Kalkan Studio is open. Save your theme, close Studio and try again. Nothing was changed.").into(),
            Falha::Arquivos if self.removendo => self.t("Alguns arquivos estão em uso. Feche o Kalkan-RS pelo ícone perto do relógio e tente de novo.", "Some files are in use. Close Kalkan-RS from the icon near the clock and try again.").into(),
            Falha::Arquivos => self.t("O Windows não deixou gravar os arquivos. O antivírus pode estar segurando algum. Espere um pouco e tente de novo.", "Windows did not let the files be written. The antivirus may be holding one. Wait a little and try again.").into(),
        };
        let titulo = if self.removendo { self.t("Não deu para remover", "Could not remove") } else { self.t("Não deu para instalar", "Could not install") };
        let y = self.textos(ui, y, titulo, &linha);
        let fechar = self.t("Fechar", "Close");
        let clique = match f {
            Falha::Danificado => botoes(ui, y + 20.0, &[(self.t("Baixar de novo", "Download again"), Tipo::Principal), (fechar, Tipo::Comum)]),
            Falha::Pasta => botoes(ui, y + 20.0, &[(self.t("Voltar", "Back"), Tipo::Principal), (fechar, Tipo::Comum)]),
            _ => botoes(ui, y + 20.0, &[(self.t("Tentar de novo", "Try again"), Tipo::Principal), (fechar, Tipo::Comum)]),
        };
        match (clique, f) {
            (Some(0), Falha::Danificado) => abrir_link("https://github.com/Pokeralho/kalkan-rs/releases/latest"),
            (Some(0), Falha::Pasta) => self.ir(&ctx, Tela::Instalar),
            (Some(0), _) => self.comecar(&ctx),
            (Some(_), _) => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
    }

    fn barra(&self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(TAMANHO[0], 40.0));
        if ui.interact(r, Id::unique("barra"), Sense::DRAG).drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let p = ui.painter();
        let inteira = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let icone = Rect::from_center_size(pos2(24.0, 20.0), vec2(20.0, 20.0));
        p.image(self.anel.id(), icone, inteira, GELO);
        p.image(self.gota.id(), icone, inteira, GELO);
        let nome = escrever(p, pos2(42.0, 20.0), Align2::LEFT_CENTER, "Kalkan-RS", negrito(14.0), TINTA);
        escrever(p, pos2(nome.right() + 9.0, 20.5), Align2::LEFT_CENTER, VERSAO, fonte(12.0), APAGADO);
        let trabalhando = matches!(self.tela, Tela::Instalando | Tela::Removendo);
        for (i, nome) in [self.t("Fechar", "Close"), self.t("Minimizar", "Minimize")].into_iter().enumerate() {
            if i == 0 && trabalhando {
                continue;
            }
            let b = Rect::from_min_size(pos2(TAMANHO[0] - 46.0 * (i + 1) as f32, 0.0), vec2(46.0, 40.0));
            let e = ui.interact(b, Id::unique(("janela", i)), Sense::CLICK);
            e.widget_info(|| WidgetInfo::labeled(Role::Button, true, nome));
            let cor = if e.hovered() { TINTA } else { APAGADO };
            if e.hovered() {
                ui.painter().rect_filled(b, 0, if i == 0 { Color32::from_rgb(196, 43, 28) } else { PAINEL });
            }
            let (c, s) = (b.center(), Stroke::new(1.2, cor));
            if i == 0 {
                ui.painter().line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                ui.painter().line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], s);
            } else {
                ui.painter().line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
            }
            if e.clicked() {
                ctx.send_viewport_cmd(if i == 0 { ViewportCommand::Close } else { ViewportCommand::Minimized(true) });
            }
        }
    }
}

impl eframe::App for Janela {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        FUNDO.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.avisos(&ctx);
        // No meio da cópia a janela não fecha: diz quanto falta.
        if matches!(self.tela, Tela::Instalando | Tela::Removendo) && self.foto.is_none() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        ui.painter().rect_filled(ctx.content_rect(), 0, FUNDO);
        self.marca(ui, 40.0);
        self.barra(ui);
        ui.scope(|ui| self.conteudo(ui));
        if self.licenca {
            let r = egui::Modal::new(Id::unique("licenca")).frame(egui::Frame::new().fill(PAINEL).stroke(Stroke::new(1.0, LINHA)).corner_radius(14).inner_margin(22)).show(&ctx, |ui| {
                ui.set_width(600.0);
                ui.label(egui::RichText::new(self.t("Licença MIT", "MIT license")).font(negrito(20.0)).color(TINTA));
                ui.add_space(8.0);
                // No arquivo as linhas são quebradas à mão; aqui quem quebra é a largura.
                let texto = include_str!("../../LICENSE").replace("\r\n", "\n").replace("\n\n", "\0").replace('\n', " ").replace('\0', "\n\n");
                ui.label(egui::RichText::new(texto).font(fonte(13.0)));
                ui.add_space(12.0);
                let (r, _) = ui.allocate_exact_size(vec2(600.0, 40.0), Sense::hover());
                botao(ui, Rect::from_min_size(r.min, vec2(96.0, 40.0)), self.t("Fechar", "Close"), Tipo::Comum)
            });
            if r.inner || r.should_close() {
                self.licenca = false;
            }
        }
        if let Some((_, arquivo)) = &self.foto {
            ctx.request_repaint();
            if !self.fotografou && ctx.input(|i| i.time) > 0.8 {
                self.fotografou = true;
                let (arquivo, ctx2) = (arquivo.clone(), ctx.clone());
                ctx.request_screenshot(move |i| {
                    if let Err(e) = image::save_buffer(&arquivo, i.as_raw(), i.width() as u32, i.height() as u32, image::ColorType::Rgba8) {
                        eprintln!("{e}");
                    }
                    ctx2.send_viewport_cmd(ViewportCommand::Close);
                });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    Principal,
    Comum,
    Perigo,
}

fn botao(ui: &Ui, r: Rect, texto: &str, tipo: Tipo) -> bool {
    let e = ui.interact(r, ui.scope_id().with(("botao", texto)), Sense::click());
    e.widget_info(|| WidgetInfo::labeled(Role::Button, true, texto));
    let (fundo, borda, tinta) = match (tipo, e.hovered()) {
        (Tipo::Principal, false) => (GELO, GELO, ESCURO),
        (Tipo::Principal, true) => (Color32::from_rgb(169, 237, 246), GELO, ESCURO),
        (Tipo::Comum, false) => (PAINEL, LINHA, TINTA),
        (Tipo::Comum, true) => (Color32::from_rgb(27, 35, 38), LINHA, TINTA),
        (Tipo::Perigo, false) => (FUNDO, Color32::from_rgb(90, 43, 40), VERMELHO),
        (Tipo::Perigo, true) => (Color32::from_rgb(42, 21, 19), Color32::from_rgb(90, 43, 40), VERMELHO),
    };
    let r = if e.is_pointer_button_down_on() { r.shrink2(r.size() * 0.015) } else { r };
    ui.painter().rect(r, 9, fundo, Stroke::new(1.0, borda), StrokeKind::Inside);
    escrever(ui.painter(), r.center(), Align2::CENTER_CENTER, texto, negrito(14.0), tinta);
    foco(ui, &e, r, 11);
    e.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
fn foco(ui: &Ui, e: &egui::Response, r: Rect, raio: u8) {
    if e.has_focus() {
        ui.painter().rect_stroke(r.expand(3.0), raio, Stroke::new(2.0, GELO), StrokeKind::Inside);
    }
}
/// Botões lado a lado, no meio. Diz qual foi clicado.
fn botoes(ui: &Ui, y: f32, lista: &[(&str, Tipo)]) -> Option<usize> {
    let larguras: Vec<f32> = lista.iter().map(|b| ui.painter().layout_no_wrap(b.0.into(), negrito(14.0), TINTA).size().x.ceil() + 44.0).collect();
    let mut x = 480.0 - (larguras.iter().sum::<f32>() + 10.0 * (lista.len() - 1) as f32) / 2.0;
    let mut clique = None;
    for (i, (texto, tipo)) in lista.iter().enumerate() {
        if botao(ui, Rect::from_min_size(pos2(x.round(), y.round()), vec2(larguras[i], 40.0)), texto, *tipo) {
            clique = Some(i);
        }
        x += larguras[i] + 10.0;
    }
    clique
}
/// Uma linha com o nome e a chave; vale clicar em qualquer ponto dela.
fn chave(ui: &Ui, y: f32, nome: &str, valor: &mut bool) {
    let r = Rect::from_min_size(pos2(315.0, y.round()), vec2(330.0, 34.0));
    let e = ui.interact(r, ui.scope_id().with(("chave", nome)), Sense::click());
    if e.clicked() {
        *valor = !*valor;
    }
    e.widget_info(|| WidgetInfo::selected(Role::Switch, true, *valor, nome));
    let on = ui.ctx().animate_bool_with_time(e.id, *valor, 0.14);
    escrever(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, nome, fonte(14.0), if e.hovered() { TINTA } else { SUAVE });
    let t = Rect::from_min_size(pos2(r.right() - 38.0, r.center().y - 11.0), vec2(38.0, 22.0));
    ui.painter().rect_filled(t, 11, Color32::from_rgb(43, 53, 56).lerp_to_gamma(GELO, on));
    ui.painter().circle_filled(pos2(t.left() + 11.0 + 16.0 * on, t.center().y), 8.0, Color32::from_rgb(223, 232, 234).lerp_to_gamma(ESCURO, on));
    foco(ui, &e, r.expand2(vec2(5.0, -3.0)), 10);
    e.on_hover_cursor(egui::CursorIcon::PointingHand);
}
/// Texto centralizado na janela, com quebra. Devolve onde termina.
fn centro(ui: &Ui, y: f32, texto: &str, f: FontId, cor: Color32, largura: f32) -> f32 {
    let compor = |largura: f32| {
        let mut job = egui::text::LayoutJob::simple(texto.into(), f.clone(), cor, largura);
        job.halign = Align::Center;
        ui.painter().layout_job(job)
    };
    // Linhas de tamanho parecido, em vez de uma palavra sozinha na última.
    let mut g = compor(largura);
    let mut l = largura - 20.0;
    while g.rows.len() > 1 && l > largura / 2.0 {
        let menor = compor(l);
        if menor.rows.len() > g.rows.len() {
            break;
        }
        (g, l) = (menor, l - 20.0);
    }
    let r = Rect::from_center_size(pos2(480.0, y + g.size().y / 2.0), g.size());
    ui.interact(r, ui.scope_id().with(("texto", texto)), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::Label, true, texto));
    ui.painter().galley(pos2(480.0, y), g, cor);
    r.bottom()
}
/// Itens separados por ponto; os que têm número são links.
fn rodape(ui: &Ui, y: f32, partes: &[(String, Option<usize>)]) -> Option<usize> {
    let larguras: Vec<f32> = partes.iter().map(|p| ui.painter().layout_no_wrap(p.0.clone(), fonte(12.0), APAGADO).size().x).collect();
    let mut x = 480.0 - (larguras.iter().sum::<f32>() + 20.0 * (partes.len() - 1) as f32) / 2.0;
    let mut clique = None;
    for (i, (texto, link)) in partes.iter().enumerate() {
        if i > 0 {
            ui.painter().text(pos2(x - 10.0, y), Align2::CENTER_CENTER, "·", fonte(12.0), APAGADO);
        }
        let r = Rect::from_center_size(pos2(x + larguras[i] / 2.0, y), vec2(larguras[i], 22.0));
        match link {
            None => {
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, texto, fonte(12.0), APAGADO);
            }
            Some(n) => {
                let e = ui.interact(r, ui.scope_id().with(("link", n)), Sense::click());
                e.widget_info(|| WidgetInfo::labeled(Role::Link, true, texto));
                let cor = if e.hovered() { GELO } else { SUAVE };
                let t = ui.painter().text(r.left_center(), Align2::LEFT_CENTER, texto, fonte(12.0), cor);
                ui.painter().hline(t.x_range(), t.bottom() + 0.5, Stroke::new(1.0, cor.gamma_multiply(0.6)));
                foco(ui, &e, r.expand2(vec2(3.0, 0.0)), 5);
                if e.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    clique = Some(*n);
                }
            }
        }
        x += larguras[i] + 20.0;
    }
    clique
}

/// Cantos arredondados do Windows 11, que uma janela sem moldura não ganha sozinha.
fn cantos(cc: &eframe::CreationContext) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
        let v = DWMWCP_ROUND;
        let _ = unsafe { DwmSetWindowAttribute(windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _), DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const v).cast(), 4) };
    }
}
