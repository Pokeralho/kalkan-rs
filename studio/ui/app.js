// Kalkan Studio — editor visual de temas.
// O canvas é renderizado pelo motor Rust real; aqui ficam seleção, edição,
// camadas, inspector e histórico.
"use strict";

const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const $ = (s, el = document) => el.querySelector(s);
const W = 320, H = 240;

// ───────────────────────── Estado ─────────────────────────
const S = {
  info: null,
  themes: [],
  themeId: null,
  doc: null,            // { meta, background, layers: [...] }
  sel: -1,              // índice da camada selecionada
  extra: [],            // outras camadas selecionadas junto (Shift+clique)
  view: "themes",       // themes | editor | settings
  cat: "tela",          // categoria aberta em Ajustes
  folds: {},            // seções abertas no painel (título → aberta)
  fonts: [],            // { file, name }
  bounds: new Map(),    // z(índice) → [x,y,w,h] vindos do motor
  zoom: 3,
  snap: true,
  grid: false,
  dirty: false,
  docVersion: 0,        // incrementa a cada mudança local
  sentVersion: -1,      // versão já enviada ao motor
  undo: [], redo: [],
  clipboard: null,
  drag: null,
  guides: [],
  hover: -1,
  telemetry: {},
  config: null,
  adv: localStorage.getItem("adv") === "1", // mostra as opções avançadas
};

// ───────────────────────── Nomes em linguagem comum ─────────────────────────
const METRICS = {
  "Processador": { cpu_temp: "Temperatura (°C)", cpu_usage: "Uso (%)", cpu_clock_ghz: "Velocidade (GHz)", cpu_power: "Consumo (W)" },
  "Placa de vídeo": { gpu_temp: "Temperatura (°C)", gpu_usage: "Uso (%)", gpu_hotspot: "Ponto mais quente (°C)", gpu_vram_pct: "Memória usada (%)", gpu_vram_used_gb: "Memória usada (GB)", gpu_clock: "Velocidade (MHz)", gpu_power: "Consumo (W)", gpu_fan_pct: "Ventoinha (%)", gpu_fan_rpm: "Ventoinha (RPM)" },
  "Memória e disco": { ram_pct: "Memória RAM usada (%)", ram_used_gb: "Memória RAM usada (GB)", disk_pct: "Disco ocupado (%)", disk_used_gb: "Disco ocupado (GB)", disk_read_mb: "Leitura do disco (MB/s)", disk_write_mb: "Gravação no disco (MB/s)" },
  "Internet": { net_down_mb: "Download (MB/s)", net_up_mb: "Upload (MB/s)", net_down_kb: "Download (KB/s)", net_up_kb: "Upload (KB/s)" },
  "Música": { media_progress: "Progresso da música (%)" },
  "Clima": { weather_temp: "Temperatura lá fora (°C)", weather_humidity: "Umidade (%)", weather_wind: "Vento (km/h)" },
};
const METRIC_NAME = Object.fromEntries(Object.entries(METRICS).flatMap(([g, m]) => Object.entries(m).map(([k, n]) => [k, `${g}: ${n}`])));
const metricName = (k) => METRIC_NAME[k] || k;

/** Trechos prontos para inserir em textos: [rótulo, código]. */
const SNIPPETS = [
  ["Hora", "{time:%H:%M}"], ["Data", "{date:%d/%m/%Y}"], ["Dia da semana", "{weekday}"],
  ["Temp. do processador", "{cpu_temp:.0}°"], ["Uso do processador", "{cpu_usage:.0}%"],
  ["Temp. da placa de vídeo", "{gpu_temp:.0}°"], ["Uso da placa de vídeo", "{gpu_usage:.0}%"],
  ["Memória RAM", "{ram_pct:.0}%"], ["Disco", "{disk_pct:.0}%"], ["Download", "{net_down}"], ["Upload", "{net_up}"],
  ["Música", "{media_title}"], ["Artista", "{media_artist}"], ["Clima", "{weather_temp:.0}° {weather_desc}"],
  ["Nome do processador", "{cpu_name}"], ["Nome da placa de vídeo", "{gpu_name}"],
];

const SNIPPET_NAME = Object.fromEntries(SNIPPETS.map(([n, c]) => [/\w+/.exec(c)[0], n]));

/** Dados que só aparecem em textos prontos, para a lista de camadas. */
Object.assign(SNIPPET_NAME, {
  media_icon: "Ícone tocar/pausar", media_album: "Álbum", media_state: "Situação da música", media_position_str: "Tempo da música",
  media_duration_str: "Duração da música", media_remaining_str: "Tempo restante", lyrics_line: "Letra", lyrics_next: "Próximo verso",
  lyrics_prev: "Verso anterior", disk_read: "Leitura do disco", disk_write: "Gravação no disco", weather_desc: "Clima", weather_temp: "Temperatura lá fora",
  gpu_vram_total_gb: "Memória da placa de vídeo", ram_total_gb: "Memória RAM total", disk_total_gb: "Tamanho do disco",
  gpu_vram_used: "Memória usada da placa de vídeo", ram_used: "Memória RAM usada", ram_total: "Memória RAM total", cpu_clock: "Velocidade do processador",
});

const VISIBLE = [["", "Sempre"], ["media_active == 1", "Quando há música aberta"], ["media_active == 0", "Quando não há música"], ["cpu_temp >= 80", "Processador a 80 °C ou mais"], ["gpu_temp >= 80", "Placa de vídeo a 80 °C ou mais"], ["hour >= 18 || hour < 6", "À noite (18h às 6h)"]];

// ───────────────────────── Definições de widgets ─────────────────────────
const svgIcon = (d) => `<svg viewBox="0 0 24 24">${d}</svg>`;
const PALETTE = [
  { label: "Texto", icon: svgIcon('<path d="M5 6h14M12 6v13"/>'), make: () => ({ type: "text", text: "Texto {cpu_temp}°", size: 22, x: 160, y: 120, align: "center", valign: "middle", color_hex: "#FFFFFF", font: "segoeui.ttf" }) },
  { label: "Medidor", icon: svgIcon('<path d="M5 17a8 8 0 1 1 14 0"/><path d="M12 13l4-4"/>'), make: () => ({ type: "radial_gauge", metric: "cpu_usage", min: 0, max: 100, center_x: 160, center_y: 120, radius: 48, start_angle: -135, end_angle: 135, stroke_width: 8, color_gradient: ["#8FE6F2"], track_color: "#FFFFFF20", rounded_caps: true, smooth: true }) },
  { label: "Barra", icon: svgIcon('<rect x="3" y="9" width="18" height="6" rx="3"/><path d="M5 12h8"/>'), make: () => ({ type: "bar", metric: "ram_pct", min: 0, max: 100, x: 100, y: 116, width: 120, height: 8, radius: 4, orientation: "horizontal", color_gradient: ["#8FE6F2"], track_color: "#FFFFFF20", smooth: true }) },
  { label: "Gráfico", icon: svgIcon('<path d="M3 17l5-6 4 3 4-7 5 5"/>'), make: () => ({ type: "sparkline", metric: "cpu_usage", x: 60, y: 90, width: 200, height: 60, seconds: 30, min: 0, max: 100, color_hex: "#8FE6F2", fill_opacity: 0.25, stroke_width: 1.5 }) },
  { label: "Retângulo", icon: svgIcon('<rect x="4" y="6" width="16" height="12" rx="3"/>'), make: () => shape("rect", { corner_radius: 10, fill: "#8FE6F233", stroke: "#8FE6F2", stroke_width: 1.5 }) },
  { label: "Elipse", icon: svgIcon('<ellipse cx="12" cy="12" rx="8" ry="6"/>'), make: () => shape("ellipse", { fill_gradient: ["#8FE6F2", "#2B6F7C"], gradient_type: "radial" }) },
  { label: "Polígono", icon: svgIcon('<path d="M12 3l8 6-3 10H7L4 9z"/>'), make: () => shape("regular", { sides: 6, fill: "#8FE6F233", stroke: "#8FE6F2", stroke_width: 2 }) },
  { label: "Estrela", icon: svgIcon('<path d="M12 3l2.6 5.6 6 .7-4.5 4.1 1.2 6L12 16.5 6.7 19.4l1.2-6L3.4 9.3l6-.7z"/>'), make: () => shape("star", { sides: 5, inner_ratio: 0.45, fill: "#8FE6F2" }) },
  { label: "Livre", icon: svgIcon('<path d="M4 18l3-11 6 4 3-6 4 13z"/>'), make: () => shape("polygon", { points: [[0, 1], [0.15, 0.2], [0.45, 0.55], [0.7, 0], [1, 1]], fill_gradient: ["#8FE6F288", "#8FE6F211"], gradient_angle: 90, stroke: "#8FE6F2", stroke_width: 1.5 }) },
  { label: "Linha", icon: svgIcon('<path d="M4 18L20 6"/>'), make: () => shape("line", { points: [[0, 0.5], [1, 0.5]], height: 10, stroke: "#FFFFFF66", stroke_width: 2 }) },
  { label: "Imagem", icon: svgIcon('<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="9" cy="10" r="2"/><path d="M21 17l-5-5-8 7"/>'), make: null, action: () => addImage() },
  { label: "Painel", icon: svgIcon('<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18"/>'), make: () => ({ type: "rect", x: 10, y: 10, width: 140, height: 80, radius: 10, color_hex: "#00000088" }) },
  { label: "Capa", icon: svgIcon('<rect x="4" y="4" width="16" height="16" rx="3"/><circle cx="12" cy="12" r="3"/>'), make: () => ({ type: "album_art", x: 14, y: 16, width: 104, height: 104, radius: 10, opacity: 1, placeholder: "#FFFFFF14", glow: "#000000B0", glow_radius: 7 }) },
  { label: "Letra", icon: svgIcon('<path d="M4 7h10M4 12h16M4 17h8"/>'), make: () => ({ type: "lyrics", x: 12, y: 132, width: 296, height: 100, size: 16, size_other: 12.5, color_hex: "#FFFFFF", color_dim: "#FFFFFF8C", lines: 3, line_gap: 7, align: "center", empty_text: "♪", font: "seguisb.ttf" }) },
  { label: "Núcleos", icon: svgIcon('<path d="M5 20V12M9 20V6M13 20V14M17 20V9M21 20V4"/>'), make: () => ({ type: "cores", x: 40, y: 140, width: 240, height: 60, columns: 0, gap: 2, orientation: "vertical", radius: 2, color_gradient: ["#8FE6F2"], track_color: "#FFFFFF14" }) },
  { label: "Floco", icon: svgIcon('<path d="M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9"/>'), make: () => shape("line", { x: 110, y: 70, width: 100, height: 100, points: [[0.5, 0.5], [0.5, 0.05]], paths: [[[0.37, 0.11], [0.5, 0.24], [0.63, 0.11]], [[0.41, 0.28], [0.5, 0.37], [0.59, 0.28]]], repeat: 6, stroke: "#8FE6F2", stroke_width: 6, glow: "#8FE6F2", glow_radius: 7 }) },
  { label: "Gota", icon: svgIcon('<path d="M12 3c2.5 4.7 6 8.2 6 12a6 6 0 0 1-12 0c0-3.8 3.5-7.3 6-12z"/>'), make: () => shape("polygon", { x: 119, y: 53, width: 82, height: 133, points: clone(DROP), fill: "#8FE6F2" }) },
  { label: "Mandala", icon: svgIcon('<circle cx="12" cy="12" r="3"/><path d="M12 2c3 3 3 7 0 7s-3-4 0-7zM12 22c3-3 3-7 0-7s-3 4 0 7z"/>'), make: () => shape("ellipse", { x: 130, y: 60, width: 60, height: 120, repeat: 8, fill_gradient: ["#8FE6F255", "#8FE6F211"], gradient_type: "radial", stroke: "#8FE6F2", stroke_width: 1, animation: "spin", animation_speed: 0.15 }) },
];

const ICONS = { text: 0, radial_gauge: 1, bar: 2, sparkline: 3, image: 10, rect: 11, album_art: 12, lyrics: 13, cores: 14 };
const SHAPE_ICONS = { rect: 4, ellipse: 5, regular: 6, star: 7, polygon: 8, line: 9 };
const layerIcon = (l) => PALETTE[l.type === "shape" ? SHAPE_ICONS[l.kind] ?? 6 : ICONS[l.type] ?? 0].icon;
/** Como o catálogo de "Adicionar item" agrupa as ferramentas (índices de PALETTE). */
const CATALOG = [["Informações", [0, 1, 2, 3, 14]], ["Música", [12, 13]], ["Imagem e formas", [10, 11, 4, 5, 6, 7, 8, 9, 15, 16, 17]]];
const UI = {
  eye: svgIcon('<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>'),
  eyeOff: svgIcon('<path d="M4 4l16 16M9.5 5.8A9 9 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-3 3.7M6 7.5A17 17 0 0 0 2.5 12S6 18.5 12 18.5a9 9 0 0 0 4-.9"/>'),
  lock: svgIcon('<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>'),
  unlock: svgIcon('<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.5-2"/>'),
  centerH: svgIcon('<path d="M12 3v18"/><rect x="5" y="8" width="14" height="8" rx="1.5"/>'),
  centerV: svgIcon('<path d="M3 12h18"/><rect x="8" y="5" width="8" height="14" rx="1.5"/>'),
  front: svgIcon('<path d="M12 19V5M6 11l6-6 6 6"/>'),
  back: svgIcon('<path d="M12 5v14M6 13l6 6 6-6"/>'),
  copy: svgIcon('<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>'),
  trash: svgIcon('<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>'),
  more: svgIcon('<path d="M5 12h.01M12 12h.01M19 12h.01" stroke-width="3"/>'),
};

function shape(kind, extra) {
  return Object.assign({
    type: "shape", kind, x: 110, y: 70, width: 100, height: 100, rotation: 0,
    fill: "#FFFFFF", fill_gradient: [], gradient_type: "linear", gradient_angle: 0,
    stroke_width: 0, opacity: 1, sides: 5, inner_ratio: 0.5, corner_radius: 0, points: [],
    min: 0, max: 100, fill_direction: 270,
  }, extra);
}

/** Gota da marca, em proporção da caixa. */
const DROP = [[0.5, 0], [0.5651, 0.07294], [0.6327, 0.1443], [0.7007, 0.2144], [0.7668, 0.2835], [0.8288, 0.3518], [0.8846, 0.4197], [0.9317, 0.4875], [0.9682, 0.5553], [0.9917, 0.6235], [1, 0.6924], [0.9924, 0.7458], [0.9698, 0.7976], [0.933, 0.8462], [0.883, 0.8901], [0.8214, 0.928], [0.75, 0.9588], [0.671, 0.9815], [0.5868, 0.9953], [0.5, 1], [0.4132, 0.9953], [0.329, 0.9815], [0.25, 0.9588], [0.1786, 0.928], [0.117, 0.8901], [0.06699, 0.8462], [0.03015, 0.7976], [0.007596, 0.7458], [0, 0.6924], [0.008323, 0.6235], [0.03182, 0.5553], [0.06826, 0.4875], [0.1154, 0.4197], [0.1712, 0.3518], [0.2332, 0.2835], [0.2993, 0.2144], [0.3673, 0.1443], [0.4349, 0.07294]];
const ICE = "#8FE6F2", INK = "#EEF5F6", MUTED = "#8FA0A5", TRACK = "#FFFFFF20";
const txt = (text, x, y, size, o = {}) => ({ type: "text", text, font: "seguisb.ttf", size, x, y, color_hex: INK, ...o });
const LIGHT = "segoeuisl.ttf";
/** Laranja e vermelho só quando esquenta. */
const heat = (m) => [{ when: `${m} >= 85`, color: "#FF6B5E" }, { when: `${m} >= 75`, color: "#FFC46B" }];
const gaugePreset = (name, m, x) => [
  { type: "radial_gauge", metric: `${m}_usage`, min: 0, max: 100, center_x: x, center_y: 120, radius: 62, start_angle: 0, end_angle: 360, stroke_width: 9, color_gradient: [ICE], track_color: TRACK, rounded_caps: true, smooth: true },
  txt(name, x, 82, 15, { align: "center", color_hex: MUTED }),
  txt(`{${m}_temp:.0}°`, x + 3, 121, 46, { align: "center", valign: "middle", font: LIGHT, color_rules: heat(`${m}_temp`) }),
  txt(`{${m}_usage:.0}%`, x, 145, 16, { align: "center" }),
];
const PRESETS = [
  { name: "Player completo", desc: "capa + tempo + letra", layers: () => {
    const v = { visible_if: "media_active == 1" };
    return [
      { type: "album_art", x: 14, y: 14, width: 108, height: 108, radius: 12, opacity: 1, placeholder: "#FFFFFF14", ...v },
      txt("{media_title}", 136, 14, 21, { max_width: 172, animation: "marquee", animation_speed: 0.6, ...v }),
      txt("{media_artist}", 136, 44, 16, { max_width: 172, color_hex: "$album_light", ...v }),
      txt("{media_position_str}", 136, 85, 14, v),
      txt("{media_duration_str}", 308, 85, 14, { align: "right", color_hex: "#FFFFFFA6", ...v }),
      { type: "bar", metric: "media_progress", min: 0, max: 100, x: 136, y: 110, width: 172, height: 6, radius: 3, color_hex: INK, color_gradient: [], track_color: "#FFFFFF33", smooth: true, ...v },
      { type: "lyrics", x: 12, y: 132, width: 296, height: 102, size: 19, size_other: 14, color_hex: "#FFFFFF", color_dim: "#FFFFFF99", lines: 3, line_gap: 8, align: "center", empty_text: "", font: "seguisb.ttf", ...v },
    ];
  } },
  { name: "Relógio", desc: "hora + data", layers: () => [
    txt("{time:%H:%M}", 160, 96, 108, { align: "center", valign: "middle", font: "segoeuil.ttf" }),
    txt("{weekday}, {date:%d/%m}", 160, 152, 18, { align: "center", color_hex: MUTED }),
  ] },
  { name: "Processador", desc: "anel + temperatura", layers: () => gaugePreset("CPU", "cpu", 85) },
  { name: "Placa de vídeo", desc: "anel + temperatura", layers: () => gaugePreset("GPU", "gpu", 235) },
  { name: "Rede", desc: "velocidade + gráfico", layers: () => [
    txt("Download", 14, 140, 14, { color_hex: MUTED }), txt("{net_down}", 14, 156, 20),
    txt("Upload", 306, 140, 14, { align: "right", color_hex: MUTED }), txt("{net_up}", 306, 156, 20, { align: "right" }),
    { type: "sparkline", metric: "net_down_kb", x: 14, y: 186, width: 292, height: 44, seconds: 60, min: 0, color_hex: ICE, fill_opacity: 0.18, stroke_width: 2 },
  ] },
  { name: "Música", desc: "título + artista", layers: () => [
    txt("{media_title}", 14, 190, 20, { max_width: 292 }),
    txt("{media_artist}", 14, 214, 15, { max_width: 292, color_hex: ICE }),
  ] },
  { name: "Gota", desc: "enche conforme o uso", layers: () => {
    const drop = (o) => shape("polygon", { x: 119, y: 20, width: 82, height: 133, points: clone(DROP), ...o });
    return [drop({ fill: "#FFFFFF18" }), drop({ fill: ICE, metric: "cpu_usage" }), drop({ fill: "#00000000", stroke: ICE, stroke_width: 2 }),
      txt("CPU {cpu_usage:.0}%", 160, 164, 22, { align: "center" })];
  } },
];

// ───────────────────────── Utilitários ─────────────────────────
const clone = (o) => JSON.parse(JSON.stringify(o));
const round = (v, p = 1) => Math.round(v * 10 ** p) / 10 ** p;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

function toast(msg, isErr = false) {
  const t = $("#toast");
  // Um diálogo aberto cobre o resto da página: o aviso precisa estar dentro dele.
  ([...document.querySelectorAll("dialog[open]")].pop() || document.body).appendChild(t);
  t.textContent = msg;
  t.className = "toast show" + (isErr ? " err" : "");
  clearTimeout(toast._t);
  toast._t = setTimeout(() => (t.className = "toast" + (isErr ? " err" : "")), isErr ? 4200 : 1800);
}

/** Menu suspenso. `anchor`: elemento ou evento do mouse. `items`: [rótulo, ação, { key, danger }]. */
function menu(anchor, items) {
  const m = $("#menu");
  m._from = document.activeElement;
  m.replaceChildren(...items.filter(Boolean).map(([label, fn, { key = "", danger = false } = {}]) => {
    const b = document.createElement("button");
    b.setAttribute("role", "menuitem");
    b.className = danger ? "danger" : "";
    b.innerHTML = `<span>${esc(label)}</span><kbd>${key}</kbd>`;
    b.onclick = () => { closeMenu(); fn(); };
    return b;
  }));
  m.classList.remove("hidden");
  const a = anchor instanceof Element ? anchor.getBoundingClientRect() : { left: anchor.clientX, right: anchor.clientX, bottom: anchor.clientY, top: anchor.clientY };
  const { width, height } = m.getBoundingClientRect();
  m.style.left = `${clamp(anchor instanceof Element ? a.right - width : a.left, 6, innerWidth - width - 6)}px`;
  m.style.top = `${a.bottom + 4 + height > innerHeight ? Math.max(6, a.top - height - 4) : a.bottom + 4}px`;
  m.firstChild?.focus();
}
function closeMenu() {
  const m = $("#menu");
  if (m.classList.contains("hidden")) return;
  m.classList.add("hidden");
  m._from?.focus?.();
}
window.addEventListener("pointerdown", (e) => { if (!$("#menu").contains(e.target)) closeMenu(); }, true);
window.addEventListener("resize", closeMenu);
$("#menu").onkeydown = (e) => {
  const list = [...$("#menu").children], i = list.indexOf(document.activeElement);
  if (e.key === "Escape" || e.key === "Tab") closeMenu();
  else if (e.key === "ArrowDown") list[(i + 1) % list.length].focus();
  else if (e.key === "ArrowUp") list[(i - 1 + list.length) % list.length].focus();
  else return;
  e.preventDefault(); e.stopPropagation();
};

/** Refaz um painel sem perder o foco do teclado. */
function keepFocus(root, fn) {
  const all = () => [...root.querySelectorAll("button, input, select, textarea, summary")];
  const i = all().indexOf(document.activeElement);
  fn();
  if (i >= 0) all()[i]?.focus({ preventScroll: true });
}

function ask(title, value = "") {
  const dlg = $("#dlg");
  $("#dlgTitle").textContent = title;
  const inp = $("#dlgInput");
  inp.value = value;
  return new Promise((res) => {
    dlg.returnValue = "";
    dlg.onclose = () => res(dlg.returnValue === "ok" ? inp.value.trim() : null);
    $("#dlgCancel").onclick = () => dlg.close("");
    dlg.showModal();
    inp.select();
  });
}

/** Pergunta com botões. `buttons`: [valor, rótulo, classe]. Esc devolve null. */
function choose(title, text, buttons) {
  const dlg = $("#choice");
  $("h3", dlg).textContent = title;
  $("p", dlg).textContent = text;
  return new Promise((res) => {
    dlg.returnValue = "";
    $(".dlg-actions", dlg).replaceChildren(...buttons.map(([v, label, cls = "ghost"]) => {
      const b = document.createElement("button");
      b.className = `btn ${cls}`; b.textContent = label; b.onclick = () => dlg.close(v);
      return b;
    }));
    dlg.onclose = () => res(dlg.returnValue || null);
    dlg.showModal();
  });
}

/** Alterações pendentes: salva, descarta ou cancela. `true` = pode seguir. */
async function leaveTheme() {
  if (!S.dirty) return true;
  const r = await choose("Salvar as alterações?", `O tema "${S.doc.meta.name || S.themeId}" tem alterações que ainda não foram salvas.`,
    [["cancel", "Cancelar"], ["discard", "Descartar", "danger"], ["save", "Salvar", "primary"]]);
  if (r === "save") return save();
  if (r === "discard") { markDirty(false); return true; }
  return false;
}

/** "{time:%H:%M}" → "Hora". */
function tokenName(code) {
  const exact = SNIPPETS.find(([, c]) => c === code);
  const m = /^\{\s*(\w+)\s*(:[^}]*)?\}$/.exec(code);
  return (exact ? exact[0] : m && (SNIPPET_NAME[m[1]] || METRIC_NAME[m[1]]?.split(": ")[1] || (S.info?.numeric_keys?.includes(m[1]) && m[1]))) || "Fórmula";
}

function layerName(l) {
  switch (l.type) {
    case "text": {
      // Mostra "Hora" em vez de "{time:%H:%M}".
      const t = l.text.replace(/\{(\w+)[^}]*\}/g, (all, k) => SNIPPET_NAME[k] || METRIC_NAME[k]?.split(": ")[1] || all)
        .replace(/\{[^}]*\}/g, "Fórmula").replace(/\s*\([^)]*\)|[°%]/g, "");
      return t.length > 34 ? t.slice(0, 34) + "…" : t;
    }
    case "radial_gauge": return METRIC_NAME[l.metric] || "Medidor";
    case "bar": return METRIC_NAME[l.metric] || "Barra";
    case "sparkline": return METRIC_NAME[l.metric] || "Gráfico";
    case "image": return l.path || "Imagem";
    case "rect": return "Painel";
    case "cores": return "Núcleos do processador";
    case "album_art": return "Capa do álbum";
    case "lyrics": return "Letra da música";
    case "shape": {
      const n = { rect: "Retângulo", ellipse: "Elipse", regular: `Polígono ${l.sides}`, star: "Estrela", polygon: "Forma livre", line: "Linha" }[l.kind] || l.kind;
      return l.metric ? `${n} · ${METRIC_NAME[l.metric] || "Fórmula"}` : n;
    }
  }
  return l.type;
}

// Caixa de edição de cada tipo (texto/gauge usam a caixa calculada pelo motor).
function boxOf(i) {
  const l = S.doc.layers[i];
  switch (l.type) {
    case "rect": case "shape": case "bar": case "sparkline": case "cores": case "album_art": case "lyrics":
      return [l.x, l.y, l.width, l.height];
    case "radial_gauge": {
      const r = l.radius + l.stroke_width / 2;
      return [l.center_x - r, l.center_y - r, 2 * r, 2 * r];
    }
    default:
      return S.bounds.get(i) || [l.x || 0, l.y || 0, 10, 10];
  }
}

function moveLayer(l, dx, dy) {
  if (l.type === "radial_gauge") { l.center_x = round(l.center_x + dx); l.center_y = round(l.center_y + dy); }
  else { l.x = round(l.x + dx); l.y = round(l.y + dy); }
}

/** Índices selecionados; o primeiro é o principal. */
const picked = () => (S.doc && S.sel >= 0 ? [S.sel, ...S.extra] : []);
/** Caixa que envolve várias camadas. */
function groupBox(idx) {
  const b = idx.map(boxOf);
  const x = Math.min(...b.map((v) => v[0])), y = Math.min(...b.map((v) => v[1]));
  return [x, y, Math.max(...b.map((v) => v[0] + v[2])) - x, Math.max(...b.map((v) => v[1] + v[3])) - y];
}

// ───────────────────────── Histórico ─────────────────────────
function snapshot() { return JSON.stringify({ doc: S.doc, sel: S.sel, extra: S.extra }); }
function commit() {
  S.undo.push(S._before ?? snapshot());
  if (S.undo.length > 200) S.undo.shift();
  S.redo = [];
  S._before = null;
  markDirty();
}
function beginChange() { if (S._before == null) S._before = snapshot(); }
function change(fn, { history = true } = {}) {
  if (history) beginChange();
  fn();
  S.docVersion++;
  if (history) commit();
  refreshPanels();
}
function restore(snap) {
  const o = JSON.parse(snap);
  S.doc = o.doc; S.sel = o.sel; S.extra = o.extra || [];
  S.docVersion++;
  markDirty();
  refreshPanels();
  // O formulário do fundo aponta para o documento antigo; sem isto, editar
  // depois de desfazer não teria efeito.
  renderBackground();
}
function undo() { if (!S.undo.length) return; S.redo.push(snapshot()); restore(S.undo.pop()); }
function redo() { if (!S.redo.length) return; S.undo.push(snapshot()); restore(S.redo.pop()); }
function markDirty(v = true) {
  S.dirty = v;
  $("#btnUndo").disabled = !S.undo.length;
  $("#btnRedo").disabled = !S.redo.length;
  refreshActions();
}
const activeId = () => S.themes.find((t) => t.active)?.id;
/** Tema que já está no display: um botão só, Salvar. Outro tema: Salvar e Usar no display. */
function refreshActions() {
  const splash = S.themeId === "@splash", live = splash || S.themeId === activeId();
  const b = $("#btnSave");
  b.disabled = !S.dirty;
  b.textContent = S.dirty ? "Salvar" : "Salvo";
  b.classList.toggle("primary", live);
  $("#btnActivate").classList.toggle("hidden", live);
  $("#btnActivate").textContent = S.dirty ? "Salvar e usar" : "Usar no display";
}

// ───────────────────────── Render loop ─────────────────────────
const ctx2d = $("#screen").getContext("2d");
const img = ctx2d.createImageData(W, H);
let busy = false, lastErr = "";

async function frame() {
  requestAnimationFrame(frame);
  if (busy || !S.doc) return;
  const now = performance.now();
  // Na tela Temas a prévia ao vivo só vale para o tema do display, e mais devagar.
  const home = S.view === "themes" && S.themeId === activeId() && !S.dirty;
  if (S.view !== "editor" && !home) return;
  if (now - (frame._last || 0) < (home ? 100 : 33)) return;
  frame._last = now;
  busy = true;
  try {
    if (S.sentVersion !== S.docVersion) {
      const v = S.docVersion;
      try {
        await invoke("update_doc", { doc: S.doc });
        if (lastErr) { lastErr = ""; }
      } catch (e) {
        if (String(e) !== lastErr) { lastErr = String(e); toast(lastErr, true); }
      }
      S.sentVersion = v;
    }
    const buf = await invoke("render");
    const dv = new DataView(buf);
    const n = dv.getUint32(0, true);
    S.bounds.clear();
    let o = 4;
    for (let i = 0; i < n; i++, o += 20) {
      S.bounds.set(dv.getFloat32(o, true), [dv.getFloat32(o + 4, true), dv.getFloat32(o + 8, true), dv.getFloat32(o + 12, true), dv.getFloat32(o + 16, true)]);
    }
    img.data.set(new Uint8Array(buf, o, W * H * 4));
    ctx2d.putImageData(img, 0, 0);
    if (home && S.view === "themes") { $("#heroScreen").getContext("2d").putImageData(img, 0, 0); return; }
    // Refazer o SVG custa mais que o quadro: só quando algo dele mudou.
    const sig = [S.hover, S.zoom, S.docVersion, picked(), picked().filter((i) => S.doc.layers[i]).map(boxOf), S.doc.layers[S.hover] && boxOf(S.hover)].join();
    if (sig !== frame._sig) { frame._sig = sig; drawOverlay(); }
  } catch (e) {
    console.error(e);
  } finally { busy = false; }
}

// ───────────────────────── Overlay (seleção, guias, pontos) ─────────────────────────
const ov = $("#overlay");
const NS = "http://www.w3.org/2000/svg";
function el(tag, attrs, parent = ov) {
  const e = document.createElementNS(NS, tag);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  parent.appendChild(e);
  return e;
}

function drawOverlay() {
  ov.innerHTML = "";
  if (!S.doc) return;
  const hs = 7 / S.zoom; // tamanho do handle em px de tela
  if (S.grid) {
    const g = el("g", { class: "grid" });
    for (let x = 10; x < W; x += 10) el("line", { x1: x, y1: 0, x2: x, y2: H }, g);
    for (let y = 10; y < H; y += 10) el("line", { x1: 0, y1: y, x2: W, y2: y }, g);
  }
  if (S.hover >= 0 && !picked().includes(S.hover) && S.doc.layers[S.hover]) {
    const [x, y, w, h] = boxOf(S.hover);
    el("rect", { x, y, width: w, height: h, class: "hover-box" });
  }
  if (S.extra.length) {
    for (const i of picked()) { const [x, y, width, height] = boxOf(i); el("rect", { x, y, width, height, class: "sel-box" }); }
    const [x, y, w, h] = groupBox(picked());
    el("rect", { x: x - 3, y: y - 3, width: w + 6, height: h + 6, class: "group-box" });
  }
  if (S.drag?.mode === "marquee") { const [x, y, width, height] = marqueeBox(S.drag); el("rect", { x, y, width, height, class: "marquee" }); }
  const l = S.extra.length ? null : S.doc.layers[S.sel];
  if (l) {
    const [x, y, w, h] = boxOf(S.sel);
    el("rect", { x, y, width: w, height: h, class: "sel-box" });
    if (resizable(l)) {
      for (const [hx, hy, id] of handlesOf(x, y, w, h)) {
        el("rect", { x: hx - hs / 2, y: hy - hs / 2, width: hs, height: hs, class: "handle", "data-h": id, style: `cursor:${id}-resize` });
      }
    }
    if (l.type === "shape" && (l.kind === "polygon" || l.kind === "line")) {
      const pts = l.points.map(([px, py]) => [l.x + px * l.width, l.y + py * l.height]);
      el("polyline", { points: pts.map((p) => p.join(",")).join(" ") + (l.kind === "polygon" && pts.length ? " " + pts[0].join(",") : ""), class: "poly-edit" });
      pts.forEach(([px, py], i) => el("circle", { cx: px, cy: py, r: 4.5 / S.zoom, class: "pt", "data-pt": i }));
    }
  }
  for (const g of S.guides) {
    if (g.x != null) el("line", { x1: g.x, y1: -20, x2: g.x, y2: H + 20, class: "guide" });
    else el("line", { x1: -20, y1: g.y, x2: W + 20, y2: g.y, class: "guide" });
  }
}

const resizable = (l) => ["rect", "shape", "bar", "sparkline", "image", "radial_gauge", "text", "cores", "album_art", "lyrics"].includes(l.type);
function handlesOf(x, y, w, h) {
  return [
    [x, y, "nw"], [x + w / 2, y, "n"], [x + w, y, "ne"], [x + w, y + h / 2, "e"],
    [x + w, y + h, "se"], [x + w / 2, y + h, "s"], [x, y + h, "sw"], [x, y + h / 2, "w"],
  ];
}

// ───────────────────────── Interação no canvas ─────────────────────────
function toCanvas(ev) {
  const r = ov.getBoundingClientRect();
  return [(ev.clientX - r.left) / r.width * W, (ev.clientY - r.top) / r.height * H];
}

function hitTest(px, py) {
  for (let i = S.doc.layers.length - 1; i >= 0; i--) {
    const l = S.doc.layers[i];
    if (l._hidden || l._locked) continue;
    const [x, y, w, h] = boxOf(i);
    if (px >= x - 2 && px <= x + w + 2 && py >= y - 2 && py <= y + h + 2) return i;
  }
  return -1;
}

const marqueeBox = (d) => [Math.min(d.start[0], d.cur[0]), Math.min(d.start[1], d.cur[1]), Math.abs(d.cur[0] - d.start[0]), Math.abs(d.cur[1] - d.start[1])];

ov.addEventListener("pointerdown", (ev) => {
  if (!S.doc || ev.button !== 0) return;
  if (document.activeElement !== document.body) document.activeElement?.blur?.();
  try { ov.setPointerCapture(ev.pointerId); } catch {}
  const [px, py] = toCanvas(ev);
  const t = ev.target;
  const l = S.doc.layers[S.sel];

  // Ponto de forma livre
  if (t.dataset.pt != null && l) {
    const i = +t.dataset.pt;
    if (ev.altKey) {
      const min = l.kind === "line" ? 2 : 3;
      if (l.points.length > min) change(() => l.points.splice(i, 1));
      return;
    }
    beginChange();
    S.drag = { mode: "point", i, start: [px, py], orig: clone(l.points[i]) };
    return;
  }
  // Handle de redimensionamento
  if (t.dataset.h && l) {
    beginChange();
    S.drag = { mode: "resize", h: t.dataset.h, start: [px, py], box: boxOf(S.sel), orig: clone(l) };
    return;
  }
  const i = hitTest(px, py);
  if (i >= 0 && (ev.shiftKey || ev.ctrlKey)) return toggleSelect(i);
  if (i < 0) {
    S.drag = { mode: "marquee", start: [px, py], cur: [px, py] };
    return;
  }
  if (!picked().includes(i)) select(i);
  switchTab("props");
  beginChange();
  const idx = picked();
  S.drag = { mode: "move", hit: i, idx, start: [px, py], origs: idx.map((k) => clone(S.doc.layers[k])), box: groupBox(idx), moved: false };
});

ov.addEventListener("contextmenu", (ev) => {
  ev.preventDefault();
  if (!S.doc) return;
  const i = hitTest(...toCanvas(ev));
  if (i >= 0 && !picked().includes(i)) select(i);
  itemMenu(ev, i >= 0);
});

ov.addEventListener("dblclick", (ev) => {
  const l = S.doc?.layers[S.sel];
  if (l?.type === "text") {
    const box = $("#tab-props .rich, #tab-props textarea");
    box?.focus();
    if (box) getSelection().selectAllChildren(box);
    box?.select?.();
    return;
  }
  if (!l || l.type !== "shape" || !(l.kind === "polygon" || l.kind === "line")) return;
  const [px, py] = toCanvas(ev);
  // Insere um ponto no segmento mais próximo.
  const pts = l.points.map(([x, y]) => [l.x + x * l.width, l.y + y * l.height]);
  const n = l.kind === "polygon" ? pts.length : pts.length - 1;
  let best = { d: Infinity, at: pts.length };
  for (let k = 0; k < n; k++) {
    const [ax, ay] = pts[k], [bx, by] = pts[(k + 1) % pts.length];
    const vx = bx - ax, vy = by - ay, len = vx * vx + vy * vy || 1;
    const t = clamp(((px - ax) * vx + (py - ay) * vy) / len, 0, 1);
    const d = Math.hypot(ax + vx * t - px, ay + vy * t - py);
    if (d < best.d) best = { d, at: k + 1 };
  }
  change(() => l.points.splice(best.at, 0, [round((px - l.x) / (l.width || 1), 3), round((py - l.y) / (l.height || 1), 3)]));
});

ov.addEventListener("pointermove", (ev) => {
  if (!S.doc) return;
  const [px, py] = toCanvas(ev);
  const d = S.drag;
  if (!d) {
    const h = hitTest(px, py);
    if (h !== S.hover) { S.hover = h; drawOverlay(); }
    return;
  }
  if (d.mode === "marquee") { d.cur = [px, py]; drawOverlay(); return; }
  const l = S.doc.layers[S.sel];
  let dx = px - d.start[0], dy = py - d.start[1];
  S.guides = [];

  if (d.mode === "move") {
    if (!d.moved && Math.hypot(dx, dy) < 0.6) return;
    d.moved = true;
    if (ev.shiftKey) { if (Math.abs(dx) > Math.abs(dy)) dy = 0; else dx = 0; }
    [dx, dy] = snapMove(d.box, dx, dy);
    d.idx.forEach((k, n) => moveLayer(Object.assign(S.doc.layers[k], clone(d.origs[n])), dx, dy));
  } else if (d.mode === "resize") {
    resizeLayer(l, d, dx, dy, ev.shiftKey);
  } else if (d.mode === "point") {
    l.points[d.i] = [round(d.orig[0] + dx / (l.width || 1), 3), round(d.orig[1] + dy / (l.height || 1), 3)];
  }
  S.docVersion++;
  updateGeometryInputs();
});

ov.addEventListener("pointerup", () => {
  const d = S.drag;
  if (!d) return;
  S.drag = null;
  S.guides = [];
  if (d.mode === "marquee") {
    const [x, y, w, h] = marqueeBox(d);
    const inside = w + h < 4 ? [] : S.doc.layers.map((_, i) => i).filter((i) => {
      const l = S.doc.layers[i], [bx, by, bw, bh] = boxOf(i);
      return !l._hidden && !l._locked && bx >= x && by >= y && bx + bw <= x + w && by + bh <= y + h;
    });
    select(inside[0] ?? -1, inside.slice(1));
    // Clicar no vazio é clicar no fundo.
    switchTab(inside.length ? "props" : "bg");
    return;
  }
  if (d.mode !== "move" || d.moved) commit();
  else {
    S._before = null;
    if (S.extra.length) S.sel = d.hit, S.extra = [];
  }
  refreshPanels();
});
ov.addEventListener("pointerleave", () => { if (!S.drag && S.hover !== -1) { S.hover = -1; drawOverlay(); } });

function snapMove(box, dx, dy) {
  const g = S.snap ? 4 / S.zoom * 1.5 : 0;
  let [x, y, w, h] = box;
  let nx = x + dx, ny = y + dy;
  if (S.snap) {
    const xs = [0, W / 2, W], ys = [0, H / 2, H];
    S.doc.layers.forEach((_, i) => {
      if (picked().includes(i) || S.doc.layers[i]._hidden) return;
      const [bx, by, bw, bh] = boxOf(i);
      xs.push(bx, bx + bw / 2, bx + bw); ys.push(by, by + bh / 2, by + bh);
    });
    const tryAxis = (pos, size, cands, key) => {
      let best = null;
      for (const off of [0, size / 2, size]) for (const c of cands) {
        const dd = c - (pos + off);
        if (Math.abs(dd) <= Math.max(g, 2) && (!best || Math.abs(dd) < Math.abs(best.dd))) best = { dd, c };
      }
      if (best) { S.guides.push({ [key]: best.c }); return pos + best.dd; }
      return Math.round(pos);
    };
    nx = tryAxis(nx, w, xs, "x");
    ny = tryAxis(ny, h, ys, "y");
  } else { nx = Math.round(nx); ny = Math.round(ny); }
  return [nx - x, ny - y];
}

function resizeLayer(l, d, dx, dy, keepRatio) {
  let [x, y, w, h] = d.box;
  const id = d.h;
  if (id.includes("e")) w += dx;
  if (id.includes("s")) h += dy;
  if (id.includes("w")) { x += dx; w -= dx; }
  if (id.includes("n")) { y += dy; h -= dy; }
  if (keepRatio || l.type === "radial_gauge" || l.type === "text") {
    const r = d.box[2] / (d.box[3] || 1);
    if (id === "n" || id === "s") w = h * r; else h = w / r;
    if (id.includes("n")) y = d.box[1] + d.box[3] - h;
    if (id.includes("w")) x = d.box[0] + d.box[2] - w;
  }
  w = Math.max(2, w); h = Math.max(2, h);
  const o = d.orig;
  switch (l.type) {
    case "radial_gauge": {
      const sw = o.stroke_width;
      l.radius = round(Math.max(4, Math.min(w, h) / 2 - sw / 2));
      l.center_x = round(x + w / 2); l.center_y = round(y + h / 2);
      break;
    }
    case "text":
      l.size = round(Math.max(4, o.size * h / (d.box[3] || 1)));
      break;
    case "image":
      l.x = round(x); l.y = round(y); l.width = Math.round(w); l.height = Math.round(h);
      break;
    default:
      l.x = round(x); l.y = round(y); l.width = round(w); l.height = round(h);
  }
}

// ───────────────────────── Teclado ─────────────────────────
window.addEventListener("keydown", (ev) => {
  if (document.querySelector("dialog[open]") || S.view !== "editor") return;
  const at = document.activeElement;
  const typing = at?.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(at?.tagName);
  const ctrl = ev.ctrlKey || ev.metaKey, key = ev.key.toLowerCase();
  if (ctrl && key === "s") { ev.preventDefault(); at?.blur?.(); save(); return; }
  if (typing) return;
  if (ctrl && key === "z") { ev.preventDefault(); ev.shiftKey ? redo() : undo(); return; }
  if (ctrl && key === "y") { ev.preventDefault(); redo(); return; }
  if (ctrl && key === "v") { pasteItems(); return; }
  if (ctrl && key === "a" && S.doc) {
    ev.preventDefault();
    const all = S.doc.layers.map((_, i) => i).filter((i) => !S.doc.layers[i]._hidden && !S.doc.layers[i]._locked);
    select(all[0] ?? -1, all.slice(1));
    return;
  }
  const idx = picked();
  if (!idx.length) return;
  if (ctrl && key === "c") { copyItems(); return; }
  if (ctrl && key === "d") { ev.preventDefault(); duplicate(); return; }
  if (ev.key === "Escape") { select(-1); return; }
  if (ev.key === "Delete" || ev.key === "Backspace") { removeItems(); return; }
  // Nos botões e abas as setas continuam do navegador.
  if (at && at !== document.body && !$("#layers").contains(at)) return;
  const step = ev.shiftKey ? 10 : 1;
  const arrows = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
  if (arrows[ev.key]) { ev.preventDefault(); change(() => idx.forEach((i) => moveLayer(S.doc.layers[i], ...arrows[ev.key]))); return; }
  if (S.extra.length) return;
  if (ev.key === "]") reorder(S.sel, S.sel + 1);
  if (ev.key === "[") reorder(S.sel, S.sel - 1);
});

// ───────────────────────── Camadas ─────────────────────────
function select(i, extra = []) {
  S.sel = i; S.extra = extra;
  refreshPanels();
  $("#layers .sel")?.scrollIntoView({ block: "nearest" });
}
function toggleSelect(i) {
  const p = picked(), n = p.includes(i) ? p.filter((k) => k !== i) : [...p, i];
  select(n[0] ?? -1, n.slice(1));
}

/** Entra por cima de tudo e já selecionado, para arrastar o conjunto. */
function addLayers(list) {
  change(() => {
    const at = S.doc.layers.length;
    S.doc.layers.push(...list);
    S.sel = at; S.extra = list.slice(1).map((_, k) => at + 1 + k);
  });
  setAdding(false);
  switchTab("props");
}

const pickedLayers = () => picked().sort((a, b) => a - b).map((i) => clone(S.doc.layers[i]));
const shifted = (list) => list.map((l) => { moveLayer(l, 8, 8); return l; });
function copyItems() { S.clipboard = pickedLayers(); toast(S.clipboard.length > 1 ? "Itens copiados" : "Item copiado"); }
function pasteItems() { if (S.doc && S.clipboard) { S.clipboard = shifted(S.clipboard); addLayers(clone(S.clipboard)); } }
function duplicate() { addLayers(shifted(pickedLayers())); }
function removeItems() {
  const idx = picked();
  if (!idx.length) return;
  change(() => { S.doc.layers = S.doc.layers.filter((_, i) => !idx.includes(i)); S.sel = -1; S.extra = []; });
}
/** Leva os selecionados para a frente (1) ou para trás (-1) de tudo. */
function sendTo(dir) {
  const idx = picked().sort((a, b) => a - b);
  change(() => {
    const mine = idx.map((i) => S.doc.layers[i]), rest = S.doc.layers.filter((_, i) => !idx.includes(i));
    S.doc.layers = dir > 0 ? [...rest, ...mine] : [...mine, ...rest];
    const at = dir > 0 ? rest.length : 0;
    S.sel = at; S.extra = mine.slice(1).map((_, k) => at + 1 + k);
  });
}
function center(axis) {
  const [x, y, w, h] = groupBox(picked());
  change(() => picked().forEach((i) => moveLayer(S.doc.layers[i], axis === "x" ? (W - w) / 2 - x : 0, axis === "y" ? (H - h) / 2 - y : 0)));
}
const ITEM_ACTIONS = [
  ["Centralizar na horizontal", () => center("x"), {}, "centerH"], ["Centralizar na vertical", () => center("y"), {}, "centerV"],
  ["Trazer para a frente", () => sendTo(1), {}, "front"], ["Enviar para trás", () => sendTo(-1), {}, "back"],
  ["Duplicar", duplicate, { key: "Ctrl+D" }, "copy"], ["Remover", removeItems, { key: "Del", danger: true }, "trash"],
];
function itemMenu(anchor, onItem) {
  menu(anchor, onItem
    ? [["Copiar", copyItems, { key: "Ctrl+C" }], S.clipboard && ["Colar", pasteItems, { key: "Ctrl+V" }], ...ITEM_ACTIONS]
    : [["Adicionar item", () => setAdding(true)], S.clipboard && ["Colar", pasteItems, { key: "Ctrl+V" }], ["Mudar o fundo", () => switchTab("bg")]]);
}

/** Alterna o painel esquerdo entre a lista de itens e o catálogo. */
function setAdding(on) {
  $("#catalog").classList.toggle("hidden", !on);
  $("#layersPane").classList.toggle("hidden", on);
  $("#btnAdd").textContent = on ? "Voltar para os itens" : "Adicionar item";
  $("#btnAdd").setAttribute("aria-expanded", on);
}

function reorder(from, to) {
  if (to < 0 || to >= S.doc.layers.length || from === to) return;
  change(() => {
    const [l] = S.doc.layers.splice(from, 1);
    S.doc.layers.splice(to, 0, l);
    S.sel = to; S.extra = [];
  });
}

function renderLayers() {
  const ul = $("#layers");
  ul.innerHTML = "";
  $("#layerCount").textContent = S.doc ? S.doc.layers.length : "";
  if (!S.doc) return;
  // Lista exibida de cima (frente) para baixo (fundo).
  for (let i = S.doc.layers.length - 1; i >= 0; i--) {
    const l = S.doc.layers[i];
    const li = document.createElement("li");
    li.className = "layer" + (picked().includes(i) ? " sel" : "") + (l._hidden ? " off" : "");
    li.draggable = true;
    const nm = esc(layerName(l));
    li.innerHTML = `<span class="ico">${layerIcon(l)}</span><span class="name" title="${nm}">${nm}</span>
      <button class="mini ${l._locked ? "on" : ""}" data-act="lock" title="${l._locked ? "Destravar" : "Travar no lugar"}" aria-label="Travar">${l._locked ? UI.lock : UI.unlock}</button>
      <button class="mini ${l._hidden ? "on" : ""}" data-act="eye" title="${l._hidden ? "Mostrar" : "Esconder"}" aria-label="Esconder">${l._hidden ? UI.eyeOff : UI.eye}</button>`;
    li.onclick = (e) => {
      const act = e.target.closest("[data-act]")?.dataset.act;
      if (act === "eye") change(() => (l._hidden = !l._hidden));
      else if (act === "lock") change(() => (l._locked = !l._locked));
      else { if (e.ctrlKey || e.shiftKey) toggleSelect(i); else select(i); switchTab("props"); }
    };
    li.oncontextmenu = (e) => { e.preventDefault(); if (!picked().includes(i)) select(i); itemMenu(e, true); };
    li.ondragstart = (e) => e.dataTransfer.setData("text/plain", String(i));
    li.ondragover = (e) => { e.preventDefault(); li.classList.add("drag-over"); };
    li.ondragleave = () => li.classList.remove("drag-over");
    li.ondrop = (e) => { e.preventDefault(); reorder(+e.dataTransfer.getData("text/plain"), i); };
    ul.appendChild(li);
  }
}

// ───────────────────────── Inspector ─────────────────────────
/** <select> de métricas agrupadas; `only` restringe às chaves aceitas. */
function metricSelect(value, { only = null, formula = false } = {}) {
  const s = document.createElement("select");
  for (const [g, items] of Object.entries(METRICS)) {
    const og = document.createElement("optgroup"); og.label = g;
    for (const [k, n] of Object.entries(items)) if (!only || only.includes(k)) og.append(new Option(/^(Proc|Placa|Clima)/.test(g) ? METRIC_NAME[k] : n, k));
    if (og.children.length) s.add(og);
  }
  for (const k of only || []) if (!METRIC_NAME[k]) s.add(new Option(k, k));
  if (formula) s.add(new Option("Fórmula personalizada…", "*"));
  s.value = value ?? "";
  if (s.selectedIndex < 0) { if (formula) s.value = "*"; else if (value) { s.add(new Option(value, value)); s.value = value; } }
  return s;
}

function seg(options, value, onPick) {
  const d = document.createElement("div");
  d.className = "seg";
  for (const [v, label] of options) {
    const b = document.createElement("button");
    b.textContent = label;
    b.className = v === value ? "on" : "";
    b.onclick = () => onPick(v);
    d.appendChild(b);
  }
  return d;
}

/** Cores de exemplo para $album_* no editor (as reais vêm da capa tocando). */
const ALBUM_PREVIEW = { album: "#8FE6F2", album_vibrant: "#8FE6F2", album_dominant: "#464C5A", album_dark: "#0E1016", album_light: "#CDD4E0" };

function hexToParts(hex) {
  // Referências à paleta ($nome) são resolvidas só para exibição.
  let pct = null;
  for (let i = 0; i < 3 && typeof hex === "string" && hex.startsWith("$"); i++) {
    const [name, a] = hex.slice(1).split("/");
    if (a != null) pct = parseFloat(a);
    hex = S.doc?.palette?.[name] || ALBUM_PREVIEW[name] || "#FFFFFF";
  }
  if (pct != null && !isNaN(pct)) {
    const p0 = hexToParts(hex);
    return { rgb: p0.rgb, a: Math.round(p0.a * clamp(pct, 0, 100) / 100) };
  }
  let h = String(hex || "#FFFFFF").trim().replace(/^#/, "");
  // Só hexadecimal válido chega ao DOM (temas de terceiros não injetam HTML/CSS).
  if (!/^([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(h)) h = "FFFFFF";
  if (h.length === 3 || h.length === 4) h = [...h].map((c) => c + c).join("");
  return { rgb: "#" + h.slice(0, 6).padEnd(6, "F"), a: h.length >= 8 ? parseInt(h.slice(6, 8), 16) : 255 };
}
function partsToHex(rgb, a) {
  const aa = a >= 255 ? "" : clamp(Math.round(a), 0, 255).toString(16).padStart(2, "0").toUpperCase();
  return rgb.toUpperCase() + aa;
}
const cssColor = (hex) => { const p = hexToParts(hex); return p.rgb + p.a.toString(16).padStart(2, "0"); };

/** Seletor de cor com alfa: amostra + hex + opacidade. */
function colorCtl(value, onChange) {
  const wrap = document.createElement("div");
  wrap.className = "color";
  const p = hexToParts(value);
  wrap.innerHTML = `<label class="swatch"><i style="background:${cssColor(value)}"></i><input type="color" value="${p.rgb}"></label>
    <input class="hex" value="${esc(value || "")}" spellcheck="false">
    <input class="alpha" type="range" min="0" max="255" value="${p.a}" title="Opacidade">`;
  const [picker, hex, alpha] = [wrap.querySelector("input[type=color]"), wrap.querySelector(".hex"), wrap.querySelector(".alpha")];
  const emit = (v, live) => { hex.value = v; wrap.querySelector("i").style.background = cssColor(v); onChange(v, live); };
  picker.oninput = () => emit(partsToHex(picker.value, +alpha.value), true);
  picker.onchange = () => emit(partsToHex(picker.value, +alpha.value), false);
  alpha.oninput = () => emit(partsToHex(picker.value, +alpha.value), true);
  alpha.onchange = () => emit(partsToHex(picker.value, +alpha.value), false);
  hex.onchange = () => { const v = hex.value.trim(); if (/^#?[0-9a-f]{3,8}$/i.test(v)) { const pp = hexToParts(v.startsWith("#") ? v : "#" + v); picker.value = pp.rgb; alpha.value = pp.a; emit(v.startsWith("#") ? v.toUpperCase() : "#" + v.toUpperCase(), false); } };
  return wrap;
}

class Form {
  constructor(root, target, { onLive, onCommit, config = false }) {
    // `config`: edita os ajustes do aparelho, sem mexer no histórico do tema.
    this.root = root; this.t = target; this.onLive = onLive; this.onCommit = onCommit; this.config = config;
  }
  /** `adv`: a seção só aparece com as opções avançadas ligadas. */
  section(title, { adv = false } = {}) {
    // Seções secundárias começam fechadas para o painel caber na tela.
    const fold = !this.config && /^(Posição|Animação|Cor por|Efeitos|Preencher)/.test(title || "");
    const s = document.createElement(fold ? "details" : "div");
    s.className = "section";
    if (title) s.innerHTML = fold ? `<summary>${title}</summary>` : `<h4>${title}</h4>`;
    if (fold) { s.open = !!S.folds[title]; s.ontoggle = () => (S.folds[title] = s.open); }
    if (!adv || S.adv) this.root.appendChild(s);
    this.cur = s;
    return this;
  }
  _row(label, ctl, { scrub } = {}) {
    const r = document.createElement("div");
    r.className = "row";
    const lb = document.createElement("label");
    lb.textContent = label;
    r.appendChild(lb);
    const c = document.createElement("div");
    c.className = "ctl";
    c.appendChild(ctl);
    r.appendChild(c);
    (this.grid || this.cur).appendChild(r);
    if (scrub) { lb.classList.add("scrub"); scrub(lb); }
    return r;
  }
  set(key, v, live) { this._edit(() => (this.t[key] = v), live); }
  _edit(fn, live) {
    if (this.config) { fn(); (live ? this.onLive : this.onCommit)?.(); return; }
    beginChange();
    fn();
    S.docVersion++;
    if (live) { this.onLive?.(); return; }
    commit();
    if (this.onCommit) this.onCommit(); else refreshPanels();
  }
  grid2(fn) {
    const g = document.createElement("div");
    g.className = "grid2";
    this.cur.appendChild(g);
    this.grid = g; fn(); this.grid = null;
    return this;
  }
  num(label, key, { step = 1, min = -9999, max = 9999, def = 0 } = {}) {
    const i = document.createElement("input");
    i.type = "number"; i.step = step; i.value = round(+(this.t[key] ?? def), 4); i.dataset.key = key;
    i.oninput = () => i.value !== "" && this.set(key, clamp(+i.value, min, max), true);
    i.onchange = () => i.value !== "" && this.set(key, clamp(+i.value, min, max), false);
    this._row(label, i, { scrub: (lb) => {
      lb.onpointerdown = (e) => {
        const x0 = e.clientX, v0 = +(this.t[key] ?? def);
        lb.setPointerCapture(e.pointerId);
        lb.onpointermove = (m) => { const v = clamp(round(v0 + (m.clientX - x0) * step * (m.shiftKey ? 10 : 1), 3), min, max); i.value = v; this.set(key, v, true); };
        lb.onpointerup = () => { lb.onpointermove = null; this.set(key, +i.value, false); };
      };
    }});
    return this;
  }
  range(label, key, { min = 0, max = 1, step = 0.01, def = 0 } = {}) {
    const w = document.createElement("div");
    w.style.cssText = "display:flex;gap:8px;align-items:center;width:100%";
    const i = document.createElement("input");
    i.type = "range"; i.min = min; i.max = max; i.step = step; i.value = this.t[key] ?? def;
    const v = document.createElement("span"); v.className = "range-val"; v.textContent = round(+i.value, 2);
    i.oninput = () => { v.textContent = i.value; this.set(key, +i.value, true); };
    i.onchange = () => this.set(key, +i.value, false);
    w.append(i, v);
    this._row(label, w);
    return this;
  }
  text(label, key, { placeholder = "" } = {}) {
    const i = document.createElement("input");
    i.value = this.t[key] ?? ""; i.placeholder = placeholder;
    i.oninput = () => this.set(key, i.value, true);
    i.onchange = () => this.set(key, i.value, false);
    this._row(label, i);
    return this;
  }
  time(label, key) {
    const i = document.createElement("input");
    i.type = "time"; i.value = this.t[key];
    i.onchange = () => i.value && this.set(key, i.value, false);
    this._row(label, i);
    return this;
  }
  optText(label, key, { placeholder = "" } = {}) {
    const i = document.createElement("input");
    i.value = this.t[key] ?? ""; i.placeholder = placeholder;
    const apply = (live) => { if (i.value.trim() === "") this._edit(() => delete this.t[key], live); else this.set(key, i.value, live); };
    i.oninput = () => apply(true); i.onchange = () => apply(false);
    this._row(label, i);
    return this;
  }
  /** Número opcional: vazio remove o campo (ex.: mín/máx automáticos). */
  optNum(label, key, { placeholder = "auto" } = {}) {
    const i = document.createElement("input");
    i.type = "number"; i.step = "any"; i.placeholder = placeholder;
    i.value = this.t[key] ?? "";
    const apply = (live) => {
      if (i.value.trim() === "") this._edit(() => delete this.t[key], live);
      else if (!isNaN(+i.value)) this.set(key, +i.value, live);
    };
    i.oninput = () => apply(true); i.onchange = () => apply(false);
    this._row(label, i);
    return this;
  }
  select(label, key, options, { def } = {}) {
    const s = document.createElement("select");
    for (const o of options) { const [v, t] = Array.isArray(o) ? o : [o, o]; s.add(new Option(t, v)); }
    s.value = this.t[key] ?? def ?? options[0];
    // Valor vazio remove o campo (mantém o TOML limpo).
    s.onchange = () => { if (s.value === "") this._edit(() => delete this.t[key], false); else this.set(key, s.value, false); };
    this._row(label, s);
    return this;
  }
  seg(label, key, options, def) {
    const cur = () => (this.t[key] == null || this.t[key] === "" ? def : this.t[key]);
    const render = () => seg(options, cur(), (v) => { this.set(key, v, false); row.querySelector(".ctl").replaceChildren(render()); });
    const row = this._row(label, render());
    return this;
  }
  check(label, key, def = false) {
    const b = document.createElement("button");
    b.className = "switch"; b.setAttribute("role", "switch"); b.setAttribute("aria-label", label);
    b.setAttribute("aria-checked", !!(this.t[key] ?? def));
    b.onclick = () => { const v = b.getAttribute("aria-checked") !== "true"; b.setAttribute("aria-checked", v); this.set(key, v, false); };
    this._row(label, b).classList.add("sw");
    return this;
  }
  color(label, key, def = "#FFFFFF") {
    this._row(label, colorCtl(this.t[key] ?? def, (v, live) => this.set(key, v, live)));
    return this;
  }
  optColor(label, key) {
    const has = this.t[key] != null;
    const box = document.createElement("div");
    box.style.cssText = "display:flex;gap:6px;align-items:center;width:100%";
    if (has) {
      box.appendChild(colorCtl(this.t[key], (v, live) => this.set(key, v, live)));
      const x = document.createElement("button"); x.className = "x-btn"; x.textContent = "✕"; x.title = "Remover";
      x.onclick = () => { change(() => delete this.t[key]); };
      box.appendChild(x);
    } else {
      const b = document.createElement("button"); b.className = "link-btn"; b.textContent = "Adicionar";
      b.onclick = () => change(() => (this.t[key] = "#000000AA"));
      box.appendChild(b);
    }
    this._row(label, box);
    return this;
  }
  gradient(label, key, { allowEmpty = false } = {}) {
    const list = this.t[key] || (this.t[key] = []);
    const f = document.createElement("div");
    f.className = "field";
    f.innerHTML = `<label>${label}</label><div class="grad-preview"></div><div class="stops"></div>`;
    const pv = f.querySelector(".grad-preview");
    const paint = () => (pv.style.background = list.length > 1 ? `linear-gradient(90deg, ${list.map(cssColor).join(",")})` : list.length ? cssColor(list[0]) : "transparent");
    const stops = f.querySelector(".stops");
    list.forEach((c, i) => {
      const r = document.createElement("div");
      r.className = "stop";
      r.appendChild(colorCtl(c, (v, live) => { list[i] = v; paint(); this.set(key, list, live); }));
      const x = document.createElement("button"); x.className = "x-btn"; x.textContent = "✕";
      x.onclick = () => { if (list.length > (allowEmpty ? 0 : 1)) change(() => list.splice(i, 1)); };
      r.appendChild(x);
      stops.appendChild(r);
    });
    const add = document.createElement("button"); add.className = "link-btn"; add.textContent = "Adicionar cor";
    add.onclick = () => change(() => list.push(list[list.length - 1] || "#FFFFFF"));
    stops.appendChild(add);
    paint();
    this.cur.appendChild(f);
    return this;
  }
  /** Lista de métricas por nome; "Fórmula personalizada" abre o campo de expressão. */
  metric(label, key) {
    const s = metricSelect(this.t[key], { formula: true });
    let row = null;
    const sec = this.cur;
    const formula = (on) => {
      if (on && !row) { const before = this.cur; this.cur = sec; row = this._formula("Fórmula", key); this.cur = before; }
      else if (row) row.style.display = on ? "" : "none";
    };
    s.onchange = () => { if (s.value !== "*") this.set(key, s.value, false); formula(s.value === "*"); };
    this._row(label, s);
    formula(s.value === "*");
    return this;
  }
  _formula(label, key) {
    const i = document.createElement("input");
    i.setAttribute("list", "metricList");
    i.spellcheck = false;
    i.style.fontFamily = "var(--mono)";
    i.value = this.t[key] ?? "";
    i.placeholder = "cpu_usage ou expressão";
    i.title = "Nome de métrica ou expressão: + - * / % < > == && || e funções min, max, clamp, round, abs, sin, cos, if(c,a,b). Variáveis extras: t, hour, minute, second, day, month, weekday_num.";
    i.oninput = () => this.set(key, i.value, true);
    i.onchange = () => this.set(key, i.value, false);
    return this._row(label, i);
  }
  /** Quando a camada aparece: situações prontas ou condição escrita à mão. */
  visible(label, key) {
    const s = document.createElement("select");
    for (const [v, n] of VISIBLE) s.add(new Option(n, v));
    s.add(new Option("Condição personalizada…", "*"));
    const cur = this.t[key] ?? "";
    s.value = VISIBLE.some(([v]) => v === cur) ? cur : "*";
    this._row(label, s);
    const sec = this.cur;
    const custom = () => { const before = this.cur; this.cur = sec; this.optText("Condição", key, { placeholder: "ex.: media_playing == 1" }); this.cur = before; };
    if (s.value === "*") custom();
    s.onchange = () => {
      if (s.value === "*") { s.disabled = true; custom(); }
      else if (s.value === "") change(() => delete this.t[key]);
      else this.set(key, s.value, false);
    };
    return this;
  }
  /** Lista de regras {when, color}. */
  rules(label, key) {
    const list = this.t[key] || (this.t[key] = []);
    const f = document.createElement("div");
    f.className = "field";
    f.innerHTML = `<label>${label}</label>`;
    list.forEach((r, i) => {
      const row = document.createElement("div");
      row.className = "stop";
      const w = document.createElement("input");
      w.value = r.when; w.placeholder = "cpu_temp > 80"; w.style.cssText = "flex:1;font-family:var(--mono);min-width:0";
      w.oninput = () => { r.when = w.value; this.set(key, list, true); };
      w.onchange = () => { r.when = w.value; this.set(key, list, false); };
      row.appendChild(w);
      const cc = colorCtl(r.color, (v, live) => { r.color = v; this.set(key, list, live); });
      cc.style.width = "130px"; cc.querySelector(".alpha").remove();
      row.appendChild(cc);
      const x = document.createElement("button"); x.className = "x-btn"; x.textContent = "✕";
      x.onclick = () => change(() => list.splice(i, 1));
      row.appendChild(x);
      f.appendChild(row);
    });
    const add = document.createElement("button"); add.className = "link-btn"; add.textContent = "+ regra";
    add.onclick = () => change(() => list.push({ when: "cpu_temp > 80", color: "#FF4040" }));
    f.appendChild(add);
    this.cur.appendChild(f);
    return this;
  }
  /** Fontes pelo nome ("Segoe UI Bold"); as mais usadas vêm primeiro. */
  font(label, key) {
    const s = document.createElement("select"), cur = this.t[key] ?? "";
    s.add(new Option("Padrão", ""));
    const top = /^(segoeui|seguisb|segoeuib|segoeuil|bahnschrift|arial|impact|consola|georgia|comic|DejaVuSans|NotoSans-Regular)\.(ttf|otf)$/i;
    for (const [g, list] of [["Mais usadas", S.fonts.filter((f) => top.test(f.file))], ["Todas", S.fonts]]) {
      const og = document.createElement("optgroup"); og.label = g;
      for (const f of list) og.append(new Option(f.name, f.file));
      if (list.length) s.add(og);
    }
    const hit = S.fonts.find((f) => f.file.toLowerCase() === cur.toLowerCase());
    if (cur && !hit) s.add(new Option(cur, cur));
    s.value = hit ? hit.file : cur;
    s.onchange = () => this.set(key, s.value, false);
    this._row(label, s);
    return this;
  }
  /** Texto com dados: `{cpu_temp:.0}` aparece como uma etiqueta "Temp. do processador". */
  template(label, key) {
    const f = document.createElement("div");
    f.className = "field";
    f.innerHTML = `<label>${label}</label>`;
    const box = document.createElement(S.adv ? "textarea" : "div");
    let read, insert;
    if (S.adv) {
      box.value = this.t[key] ?? ""; box.rows = 2;
      read = () => box.value;
      insert = (p) => { const a = box.selectionStart ?? box.value.length; box.setRangeText(p, a, box.selectionEnd ?? a, "end"); };
    } else {
      box.className = "rich"; box.contentEditable = "plaintext-only"; box.spellcheck = false;
      box.setAttribute("role", "textbox"); box.setAttribute("aria-label", "Texto");
      const token = (code) => { const t = document.createElement("span"); t.className = "token"; t.contentEditable = "false"; t.dataset.code = code; t.textContent = tokenName(code); return t; };
      for (const part of (this.t[key] ?? "").split(/(\{[^}]*\})/)) if (part) box.append(/^\{.*\}$/.test(part) ? token(part) : part);
      // O cursor precisa de um texto depois da última etiqueta.
      const tail = () => { if (box.lastChild?.dataset) box.append("\u200b"); };
      tail();
      read = () => [...box.childNodes].map((n) => n.dataset?.code ?? (n.nodeName === "BR" ? "" : n.textContent)).join("").replace(/\u200b/g, "").replace(/\u00a0/g, " ");
      insert = (p) => {
        const sel = getSelection();
        if (!sel.rangeCount || !box.contains(sel.anchorNode)) { sel.selectAllChildren(box); sel.collapseToEnd(); }
        const r = sel.getRangeAt(0), t = token(p);
        r.deleteContents(); r.insertNode(t); tail();
        r.setStartAfter(t); r.collapse(true); sel.removeAllRanges(); sel.addRange(r);
      };
    }
    let last = read();
    box.oninput = () => this.set(key, read(), true);
    // contenteditable não tem "change": o histórico fecha ao sair do campo.
    box.onblur = () => { const v = read(); if (v !== last) { last = v; this.set(key, v, false); } };
    f.appendChild(box);
    const chips = document.createElement("div");
    chips.className = "chips";
    const all = !S.adv ? [] : ["{media_position_str}", "{media_duration_str}", "{lyrics_line}", "{time:%H:%M:%S}", "{time:%H:%M}", "{date:%d/%m/%Y}", "{weekday}", "{cpu_temp*1.8+32:.0}", "{ram_used_gb/ram_total_gb*100:.0}", "{max(cpu_temp, gpu_temp)}",
      ...(S.info?.numeric_keys || []).map((k) => `{${k}:.0}`), ...(S.info?.text_keys || []).map((k) => `{${k}}`)];
    for (const [name, p] of [...SNIPPETS, ...all.map((p) => [p, p])]) {
      const c = document.createElement("button");
      c.className = "chip"; c.textContent = name; c.title = S.adv ? `Inserir ${p}` : `Mostrar aqui: ${name}`;
      c.onpointerdown = (e) => e.preventDefault(); // mantém o cursor no texto
      c.onclick = () => { box.focus(); insert(p); this.set(key, read(), true); };
      chips.appendChild(c);
    }
    f.appendChild(chips);
    this.cur.appendChild(f);
    return this;
  }
  note(html) { const p = document.createElement("p"); p.className = "note"; p.innerHTML = html; this.cur.appendChild(p); return this; }
  button(text, fn, cls = "btn small") { const b = document.createElement("button"); b.className = cls; b.textContent = text; b.onclick = fn; this.cur.appendChild(b); return this; }
}

function renderProps() {
  const root = $("#tab-props");
  root.innerHTML = "";
  const l = S.doc?.layers[S.sel];
  if (!l || S.extra.length) {
    const many = picked().length;
    root.innerHTML = many
      ? `<div class="empty"><p>${many} itens selecionados. Arraste para mover todos juntos, ou clique em um deles para editar só ele.</p></div>`
      : `<div class="empty"><p>Clique em um item da tela para mudar o texto, as cores e o tamanho.</p></div>`;
    const box = $(".empty", root);
    const add = (label, fn, danger) => { const b = document.createElement("button"); b.className = "btn" + (danger ? " danger" : ""); b.textContent = label; b.onclick = fn; box.appendChild(b); };
    if (many) for (const [label, fn, o] of ITEM_ACTIONS) add(label, fn, o.danger);
    else {
      add("Adicionar item", () => setAdding(true));
      add("Mudar o fundo e as cores", () => switchTab("bg"));
      box.insertAdjacentHTML("beforeend", `<dl class="keys"><dt>Setas</dt><dd>movem o item (com Shift, 10 em 10)</dd><dt>Shift+clique</dt><dd>seleciona vários</dd><dt>Botão direito</dt><dd>mostra as ações do item</dd>
        <dt>Ctrl+D</dt><dd>duplica</dd><dt>Del</dt><dd>remove</dd><dt>Ctrl+Z / Ctrl+Y</dt><dd>desfaz e refaz</dd></dl>`);
    }
    return;
  }
  const f = new Form(root, l, {});
  const geo = () => f.grid2(() => { f.num("X", "x"); f.num("Y", "y"); f.num("Larg.", "width", { min: 1 }); f.num("Alt.", "height", { min: 1 }); });

  switch (l.type) {
    case "text":
      f.section("Texto").template("Escreva aqui, ou clique em um dado para inserir", "text");
      f.section("Aparência").font("Fonte", "font").num("Tamanho", "size", { min: 4, max: 300, step: 0.5 })
        .num("Espaçamento", "letter_spacing", { step: 0.1 }).color("Cor", "color_hex").optColor("Sombra", "shadow")
        .range("Opacidade", "opacity", { def: 1 }).check("Maiúsculas", "uppercase", false);
      f.section("Efeitos de texto", { adv: true }).optColor("Contorno", "outline").num("Espessura", "outline_width", { min: 0, max: 6, step: 0.5, def: 1 })
        .gradient("Degradê vertical (opcional)", "gradient", { allowEmpty: true });
      f.section("Posição").grid2(() => { f.num("X", "x"); f.num("Y", "y"); })
        .seg("Alinhar", "align", [["left", "Esq."], ["center", "Centro"], ["right", "Dir."]], "left")
        .seg("Na vertical", "valign", [["top", "Topo"], ["middle", "Meio"], ["bottom", "Base"]], "top")
        .optNum("Largura máx.", "max_width", { placeholder: "sem limite" });
      break;
    case "radial_gauge":
      f.section("Dados").metric("Mostrar", "metric").grid2(() => { f.num("De", "min"); f.num("Até", "max"); }).check("Movimento suave", "smooth", true);
      f.section("Posição e tamanho").grid2(() => { f.num("X", "center_x"); f.num("Y", "center_y"); })
        .num("Raio", "radius", { min: 2 }).num("Espessura", "stroke_width", { min: 1, step: 0.5 })
        .num("Início (°)", "start_angle").num("Fim (°)", "end_angle").check("Pontas arredondadas", "rounded_caps", true);
      f.section("Cores").gradient("Degradê", "color_gradient")
        .seg("Modo", "color_mode", [["arc", "Ao longo"], ["value", "Pelo valor"]], "arc").color("Parte vazia", "track_color", "#FFFFFF22");
      break;
    case "bar":
      f.section("Dados").metric("Mostrar", "metric").grid2(() => { f.num("De", "min"); f.num("Até", "max"); }).check("Movimento suave", "smooth", true);
      f.section("Posição e tamanho"); geo();
      f.seg("Direção", "orientation", [["horizontal", "Horizontal"], ["vertical", "Vertical"]], "horizontal").num("Cantos", "radius", { min: 0 });
      f.section("Cores").gradient("Degradê", "color_gradient").color("Parte vazia", "track_color", "#FFFFFF22");
      break;
    case "sparkline":
      f.section("Dados").select("Mostrar", "metric", (S.info?.history_keys || []).map((k) => [k, metricName(k)])).num("Segundos", "seconds", { min: 2, max: 120 })
        .optNum("Mín", "min").optNum("Máx", "max");
      f.section("Posição e tamanho"); geo();
      f.section("Estilo").color("Cor", "color_hex").num("Espessura", "stroke_width", { min: 0.5, step: 0.1 }).range("Preenchimento", "fill_opacity", { def: 0.25 });
      break;
    case "image":
      f.section("Imagem"); if (S.adv) f.text("Arquivo", "path"); f.grid2(() => { f.num("X", "x"); f.num("Y", "y"); f.num("Larg.", "width", { min: 1 }); f.num("Alt.", "height", { min: 1 }); })
        .range("Opacidade", "opacity", { def: 1 });
      break;
    case "album_art":
      f.section("Capa"); geo();
      f.num("Cantos", "radius", { min: 0 }).range("Opacidade", "opacity", { def: 1 }).optColor("Sem capa", "placeholder")
        .note("Mostra a capa da música tocando (Spotify, navegador…), e troca suavemente a cada faixa.");
      break;
    case "lyrics":
      f.section("Letra").font("Fonte", "font").num("Tamanho", "size", { min: 6, max: 60, step: 0.5 })
        .optNum("Outros versos", "size_other", { placeholder: "80% do atual" }).color("Verso atual", "color_hex").color("Outros versos", "color_dim", "#FFFFFF66")
        .num("Linhas", "lines", { min: 1, max: 9, def: 3 }).num("Espaço", "line_gap", { min: 0, max: 30, step: 0.5, def: 6 })
        .seg("Alinhar", "align", [["left", "Esq."], ["center", "Centro"], ["right", "Dir."]], "center")
        .text("Sem letra", "empty_text", { placeholder: "♪" })
        .note("As letras vêm do lrclib.net. Dá para desligar em Ajustes, Música.");
      f.section("Posição e tamanho"); geo();
      break;
    case "cores":
      f.section("Grade").num("Colunas", "columns", { min: 0, max: 64, def: 0 }).num("Espaço", "gap", { min: 0, max: 20, step: 0.5, def: 2 })
        .seg("Direção", "orientation", [["vertical", "Vertical"], ["horizontal", "Horizontal"]], "vertical").num("Cantos", "radius", { min: 0 })
        .note("0 colunas = todos os núcleos numa linha.");
      f.section("Posição e tamanho"); geo();
      f.section("Cores").gradient("Degradê", "color_gradient").color("Parte vazia", "track_color", "#FFFFFF22");
      break;
    case "rect":
      f.section("Posição e tamanho"); geo();
      f.num("Cantos", "radius", { min: 0 });
      f.section("Aparência").color("Cor", "color_hex");
      break;
    case "shape":
      f.section("Forma").select("Tipo", "kind", [["rect", "Retângulo"], ["ellipse", "Elipse"], ["regular", "Polígono regular"], ["star", "Estrela"], ["polygon", "Forma livre"], ["line", "Linha / caminho"]]);
      if (l.kind === "regular" || l.kind === "star") f.num("Lados/pontas", "sides", { min: 2, max: 64 });
      if (l.kind === "star") f.range("Raio interno", "inner_ratio", { min: 0.05, max: 1, def: 0.5 });
      if (l.kind === "rect") f.num("Cantos", "corner_radius", { min: 0 });
      if (l.kind === "polygon" || l.kind === "line") f.note("Arraste os pontos azuis na tela. <b>Duplo clique</b> adiciona ponto, <b>Alt+clique</b> remove.");
      f.section("Posição e tamanho"); geo();
      f.num("Rotação", "rotation", { step: 1 }).num("Repetir (radial)", "repeat", { min: 1, max: 64, def: 1 });
      if ((l.paths || []).length) f.note(`${l.paths.length} traço(s) extra(s) acompanham a forma e a repetição.`);
      if (l.kind !== "line") {
        f.section("Preenchimento").color("Cor sólida", "fill", "#FFFFFF").gradient("Degradê (opcional)", "fill_gradient", { allowEmpty: true })
          .seg("Degradê", "gradient_type", [["linear", "Linear"], ["radial", "Radial"]], "linear").num("Ângulo", "gradient_angle");
      }
      f.section("Contorno").optColor("Cor", "stroke").num("Espessura", "stroke_width", { min: 0, step: 0.5 }).range("Opacidade", "opacity", { def: 1 });
      if (l.kind !== "line") {
        f.section("Preencher conforme um dado");
        const has = !!l.metric;
        f.check("Ativar", "_metricOn", has);
        if (has) f.metric("Mostrar", "metric").grid2(() => { f.num("De", "min"); f.num("Até", "max"); }).num("Direção", "fill_direction").note("270° = de baixo para cima, 0° = da esquerda.");
      }
      break;
  }
  // ── Comportamentos comuns a todas as camadas ──
  f.section("Animação e efeitos")
    .visible("Aparece", "visible_if")
    .range("Opacidade", "layer_opacity", { min: 0, max: 1, step: 0.01, def: 1 })
    .select("Animação", "animation", [["", "Nenhuma"], ["pulse", "Pulsar"], ["blink", "Piscar"], ["spin", "Girar (formas)"], ["marquee", "Letreiro (texto)"], ["fade_in", "Surgir"], ["slide_up", "Deslizar para cima"]], { def: "" })
    .num("Velocidade", "animation_speed", { min: 0.05, max: 20, step: 0.05, def: 1 })
    .optColor("Brilho", "glow").num("Tamanho do brilho", "glow_radius", { min: 0, max: 24, step: 0.5, def: 6 });
  f.section("Cor por condição", { adv: true }).rules("Cor condicional (1ª regra verdadeira vence)", "color_rules")
    .note("Expressões aceitam métricas, <code>t</code> (segundos desde o carregamento), <code>hour</code>, <code>minute</code>… ");
  if (l.animation) f.button("Rever animação", () => invoke("restart_animations"));
  advToggle(root, renderProps);
}

function setAdv(on) { S.adv = on; localStorage.setItem("adv", on ? "1" : "0"); document.body.classList.toggle("adv", on); }

/** Botão no fim do painel que liga/desliga as opções avançadas. */
function advToggle(root, rerender) {
  const b = document.createElement("button");
  b.className = "link-btn adv-toggle";
  b.textContent = S.adv ? "Ocultar opções avançadas" : "Mostrar opções avançadas";
  b.onclick = () => { setAdv(!S.adv); rerender(); };
  root.appendChild(b);
}

// Liga/desliga métrica de shape via campo virtual
function normalizeVirtual(l) {
  if (l && "_metricOn" in l) {
    if (l._metricOn && !l.metric) l.metric = "cpu_usage";
    if (!l._metricOn) delete l.metric;
    delete l._metricOn;
  }
}

function updateGeometryInputs() {
  // Atualiza só os campos numéricos visíveis durante o arraste (barato).
  const l = S.doc.layers[S.sel];
  if (!l || S.extra.length) return;
  for (const i of document.querySelectorAll("#tab-props input[type=number]")) {
    const k = i.dataset.key;
    if (k && document.activeElement !== i && l[k] != null) i.value = l[k];
  }
  const [x, y, w, h] = boxOf(S.sel);
  $("#stSel").textContent = `${Math.round(x)}, ${Math.round(y)} · ${Math.round(w)}×${Math.round(h)}`;
}

function renderBackground() {
  const root = $("#tab-bg");
  root.innerHTML = "";
  if (!S.doc) return;
  const bg = S.doc.background;
  const f = new Form(root, bg, { onCommit: () => renderBackground() });
  f.section("Fundo").button("Usar minha foto, GIF ou vídeo…", () => importBackground(), "btn primary").seg("Tipo", "type", [["solid", "Cor"], ["static", "Foto"], ["gif", "GIF"], ["video", "Vídeo"], ["album", "Álbum"]], "auto");
  if (bg.type === "solid") f.color("Cor", "color", "#000000");
  else if (bg.type === "album") f.color("Sem capa", "color", "#0B0B12").num("Desfoque", "blur", { min: 0, max: 40, def: 14 })
    .note("A capa da música que está tocando, desfocada." + (!S.adv ? "" : " Use <code>$album_vibrant</code>, <code>$album_light</code>, <code>$album_dark</code> e <code>$album_dominant</code> nas cores para o tema inteiro acompanhar a capa."));
  else {
    if (S.adv) f.text("Arquivo", "path", { placeholder: "bg.png / bg.gif / bg.mp4" });
    else if (!bg.path) f.note("Escolha um arquivo no botão acima.");
    f.seg("Ajuste", "fit", [["cover", "Preencher"], ["contain", "Conter"], ["stretch", "Esticar"]], "cover");
    if (bg.type === "static") f.num("Desfoque", "blur", { min: 0, max: 40, def: 0 });
  }
  f.range("Escurecer", "dim", { min: 0, max: 0.9, step: 0.01, def: 0 });
  renderHue(root);
  const m = new Form(root, S.doc.meta, { onCommit: () => {} });
  m.section("Tema", { adv: true }).text("Autor", "author").num("FPS máx.", "fps", { min: 1, max: 30, def: 24 })
    .font("Fonte padrão", "font");
  if (S.adv) renderPalette(root);
  if (S.adv) m.note("Formatos: PNG/JPG, GIF/WebP/APNG animados, MP4/H.264, HEVC, WMV.");
  advToggle(root, renderBackground);
}

/** Gira o matiz de uma cor hex, preservando brilho, saturação e transparência. */
function rotateHue(hex, deg) {
  const p = hexToParts(hex);
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(p.rgb.slice(i, i + 2), 16) / 255);
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn, l = (mx + mn) / 2;
  if (d < 0.02) return hex; // cinzas não têm matiz
  const sat = d / (1 - Math.abs(2 * l - 1));
  const h = (60 * (mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4) + deg + 720) % 360;
  const f = (n) => { const k = (n + h / 30) % 12; return l - sat * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); };
  return partsToHex("#" + [f(0), f(8), f(4)].map((v) => clamp(Math.round(v * 255), 0, 255).toString(16).padStart(2, "0")).join(""), p.a);
}

/** Um controle que troca as cores do tema inteiro de uma vez. */
function renderHue(root) {
  const sec = document.createElement("div");
  sec.className = "section";
  sec.innerHTML = `<h4>Cores do tema</h4><input class="hue" type="range" min="0" max="360" value="0" aria-label="Trocar as cores do tema">
    <p class="note">Arraste para trocar todas as cores de uma vez. Fotos e vídeos não mudam.</p>`;
  const i = sec.querySelector("input");
  let base = null;
  const walk = (v, deg) => typeof v === "string" ? (/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(v) ? rotateHue(v, deg) : v)
    : Array.isArray(v) ? v.map((x) => walk(x, deg)) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x, deg)])) : v;
  i.oninput = () => { beginChange(); base ??= clone(S.doc); S.doc = walk(base, +i.value); S.docVersion++; };
  i.onchange = () => { if (!base) return; base = null; commit(); refreshPanels(); renderBackground(); };
  root.appendChild(sec);
}

/** Editor da paleta do tema: cores nomeadas usadas como $nome em qualquer campo. */
function renderPalette(root) {
  S.doc.palette ??= {};
  const pal = S.doc.palette;
  const sec = document.createElement("div");
  sec.className = "section";
  sec.innerHTML = "<h4>Paleta</h4>";
  for (const [name, val] of Object.entries(pal)) {
    const row = document.createElement("div");
    row.className = "stop";
    const n = document.createElement("input");
    n.value = name; n.style.cssText = "width:96px;font-family:var(--mono)";
    n.onchange = () => change(() => { const v = pal[name]; delete pal[name]; pal[n.value.trim().replace(/^\$/, "") || name] = v; });
    row.appendChild(n);
    row.appendChild(colorCtl(val, (v, live) => { beginChange(); pal[name] = v; S.docVersion++; if (!live) commit(); }));
    const x = document.createElement("button"); x.className = "x-btn"; x.textContent = "✕";
    x.onclick = () => change(() => delete pal[name]);
    row.appendChild(x);
    sec.appendChild(row);
  }
  const add = document.createElement("button"); add.className = "link-btn"; add.textContent = "+ cor nomeada";
  add.onclick = () => { let i = 1; while (pal[`cor${i}`]) i++; change(() => (pal[`cor${i}`] = "#8FE6F2")); renderBackground(); };
  sec.appendChild(add);
  const p = document.createElement("p"); p.className = "note";
  p.innerHTML = "Use <code>$nome</code> em qualquer campo de cor (ex.: <code>$accent</code>). Mudar a paleta recolore o tema inteiro.";
  sec.appendChild(p);
  root.appendChild(sec);
}

/** Converte um evento de teclado em "Ctrl+Alt+F23" (formato aceito pelo serviço). */
function comboFromEvent(e) {
  const mods = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Win");
  let k = null;
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.key)) k = e.key;
  else if (/^Numpad[0-9]$/.test(e.code)) k = "Num" + e.code.slice(6);
  else if (/^Key[A-Z]$/.test(e.code)) k = e.code.slice(3);
  else if (/^Digit[0-9]$/.test(e.code)) k = e.code.slice(5);
  else k = { Pause: "Pause", ScrollLock: "ScrollLock", Insert: "Insert", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", PrintScreen: "PrintScreen" }[e.code] || null;
  return k ? [...mods, k].join("+") : null;
}

/** Gatilhos: troca de tema por programa aberto, condição ou atalho de teclado. */
function renderTriggers(root, c, save) {
  c.triggers ??= [];
  const sec = document.createElement("div");
  sec.className = "section";
  sec.innerHTML = "";
  const themes = (S.themes || []).filter((t) => !t.splash).map((t) => [t.id, t.name]);
  const commit = (rerender = false) => { save(); if (rerender) renderDevice(); };

  c.triggers.forEach((t, i) => {
    const card = document.createElement("div");
    card.className = "trigger" + (t.disabled ? " off" : "");
    const head = document.createElement("div");
    head.className = "trigger-head";
    const kind = document.createElement("b");
    kind.textContent = { process: "Quando um programa abrir", condition: "Quando um valor passar do limite", hotkey: "Ao apertar uma tecla" }[t.kind];
    head.appendChild(kind);
    const onoff = document.createElement("button");
    onoff.className = "switch"; onoff.title = t.disabled ? "Ligar" : "Desligar"; onoff.setAttribute("role", "switch"); onoff.setAttribute("aria-checked", !t.disabled); onoff.setAttribute("aria-label", "Regra ligada");
    onoff.onclick = () => { t.disabled = !t.disabled; if (!t.disabled) delete t.disabled; commit(true); };
    const del = document.createElement("button");
    del.className = "x-btn"; del.textContent = "✕"; del.title = "Remover";
    del.onclick = () => { c.triggers.splice(i, 1); commit(true); };
    head.append(onoff, del);
    card.appendChild(head);

    const row = (label, el) => {
      const r = document.createElement("div"); r.className = "row";
      const lb = document.createElement("label"); lb.textContent = label;
      const ctl = document.createElement("div"); ctl.className = "ctl"; ctl.appendChild(el);
      r.append(lb, ctl); card.appendChild(r); return el;
    };
    const input = (val, ph, on, mono = false) => {
      const el = document.createElement("input");
      el.value = val ?? ""; el.placeholder = ph; el.spellcheck = false;
      if (mono) el.style.fontFamily = "var(--mono)";
      el.onchange = () => { on(el.value.trim()); commit(); };
      return el;
    };

    if (t.kind === "process") {
      const pick = document.createElement("select");
      pick.add(new Option("Escolher um programa aberto…", ""));
      for (const a of S.apps || []) pick.add(new Option(a.title ? `${a.title} (${a.exe})` : a.exe, a.exe));
      pick.onchange = () => { if (pick.value) { t.process = pick.value; commit(true); } };
      row("Programas abertos agora", pick);
      row("Arquivo do programa", input(t.process, "GTA5.exe, eldenring.exe", (v) => (t.process = v), true));
      const fg = seg([[false, "Enquanto estiver aberto"], [true, "Só com a janela na frente"]], !!t.foreground_only, (v) => { if (v) t.foreground_only = true; else delete t.foreground_only; commit(true); });
      row("Quando", fg);
    } else if (t.kind === "condition") {
      // Condições simples viram "dado + comparação + valor"; as demais ficam em texto.
      const m = /^\s*(\w+)\s*(>=|<=|>|<)\s*(-?[\d.]+)\s*$/.exec(t.condition || "");
      if (m && !t._raw) {
        let [, key, op, val] = m;
        const upd = () => { t.condition = `${key} ${op} ${val}`; commit(); };
        const ms = metricSelect(key, { formula: true });
        ms.onchange = () => { if (ms.value === "*") { Object.defineProperty(t, "_raw", { value: true, configurable: true }); renderDevice(); } else { key = ms.value; upd(); } };
        row("Quando", ms);
        const ops = document.createElement("select");
        for (const [v, n] of [[">=", "for maior ou igual a"], [">", "passar de"], ["<=", "for menor ou igual a"], ["<", "ficar abaixo de"]]) ops.add(new Option(n, v));
        ops.value = op; ops.onchange = () => { op = ops.value; upd(); };
        row("", ops);
        const n = document.createElement("input"); n.type = "number"; n.step = "any"; n.value = val;
        n.onchange = () => { if (n.value !== "") { val = n.value; upd(); } };
        row("Valor", n);
      } else {
        row("Condição", input(t.condition, "gpu_temp >= 80 || cpu_temp >= 90", (v) => (t.condition = v), true)).setAttribute("list", "metricList");
      }
    } else {
      const key = input(t.key, "clique e pressione as teclas", () => {}, true);
      key.readOnly = true;
      key.onkeydown = (e) => {
        e.preventDefault();
        const combo = comboFromEvent(e);
        if (combo) { key.value = combo; t.key = combo; commit(); }
      };
      row("Tecla ou combinação", key);
    }

    const sel = document.createElement("select");
    const opts = t.kind === "hotkey" ? [["@next", "Próximo tema"], ["@previous", "Tema anterior"], ...themes] : themes;
    for (const [v, n] of opts) sel.add(new Option(n, v));
    sel.value = t.theme || "";
    if (!sel.value && opts.length) { t.theme = opts[0][0]; sel.value = t.theme; }
    sel.onchange = () => { t.theme = sel.value; commit(); };
    row(t.kind === "hotkey" ? "Trocar para" : "Mostrar o tema", sel);

    if (t.kind !== "hotkey" && S.adv) {
      const adv = document.createElement("div");
      adv.className = "grid3";
      const num = (label, key, ph) => {
        const w = document.createElement("label"); w.className = "mini-field"; w.textContent = label;
        const el = document.createElement("input"); el.type = "number"; el.step = "any"; el.placeholder = ph; el.value = t[key] ?? "";
        el.onchange = () => { if (el.value === "") delete t[key]; else t[key] = +el.value; commit(); };
        w.appendChild(el); adv.appendChild(w);
      };
      num("Prioridade", "priority", "0");
      num("Ativar após (s)", "hold_s", t.kind === "condition" ? "3" : "0");
      num("Voltar após (s)", "release_s", "5");
      card.appendChild(adv);
    }
    sec.appendChild(card);
  });

  sec.insertAdjacentHTML("beforeend", `<h4 style="margin-top:${c.triggers.length ? 18 : 0}px">Adicionar regra</h4>`);
  const add = document.createElement("div");
  add.className = "btn-row";
  for (const [kind, label, tpl] of [
    ["process", "Quando um programa abrir", { process: "" }],
    ["condition", "Quando um valor passar do limite", { condition: "gpu_temp >= 80" }],
    ["hotkey", "Ao apertar uma tecla", { key: "" }],
  ]) {
    const b = document.createElement("button"); b.className = "btn small"; b.textContent = label;
    b.onclick = () => { c.triggers.push({ kind, theme: themes[0]?.[0] || "", ...tpl }); commit(true); };
    add.appendChild(b);
  }
  sec.appendChild(add);
  root.appendChild(sec);
}

/** Categorias de Ajustes: [id, nome, explicação, desenha(form, config, corpo)]. */
const LINUX = /Linux/i.test(navigator.userAgent) && !/Android/i.test(navigator.userAgent);
const themeOptions = () => S.themes.filter((t) => !t.splash).map((t) => [t.id, t.name]);
const SETTINGS = [
  ["tela", "Tela", "Brilho e posição da imagem no water cooler.", (f, c) => {
    f.section("Imagem").range("Brilho", "brightness", { min: 0, max: 100, step: 1 }).check("Apagar a tela", "silent");
    f.section("Posição").seg("Girar", "rotation", [[0, "0°"], [90, "90°"], [180, "180°"], [270, "270°"]], 0)
      .check("Virar de ponta-cabeça", "flip_vertical").check("Espelhar", "flip_horizontal")
      .note("A imagem está virada? Mude estas opções até ela ficar certa no water cooler.");
    f.section("Horário de descanso").check("Baixar o brilho sozinho", "night_mode", false);
    if (c.night_mode) f.time("Das", "night_from").time("Até", "night_to").range("Brilho nesse horário", "night_brightness", { min: 0, max: 100, step: 1, def: 10 })
      .note("Zero apaga a tela.");
  }],
  ["troca", "Troca automática", "O tema muda sozinho quando um jogo abre ou a placa de vídeo esquenta, e depois volta ao normal.", (f, c, root) => renderTriggers(root, c, saveConfig)],
  ["musica", "Música", "Ao tocar uma música, o display mostra a capa, o tempo e a letra.", (f, c) => {
    f.section().check("Trocar para o tema de música sozinho", "music_mode", true);
    if (c.music_mode ?? true) f.select("Tema da música", "music_theme", themeOptions()).num("Voltar após (segundos)", "music_return_s", { min: 1, max: 600, def: 8 });
    f.check("Mostrar a letra", "lyrics", true).note("As letras vêm do lrclib.net, que recebe o título e o artista da música.");
  }],
  ["clima", "Clima", "Mostra a temperatura e o tempo da sua cidade nos temas que usam clima.", (f, c) => {
    f.section();
    renderCity(f.cur, c);
    f.section("Coordenadas", { adv: true }).optNum("Latitude", "weather_lat", { placeholder: "-23.55" }).optNum("Longitude", "weather_lon", { placeholder: "-46.63" }).note("Deixe vazio para desativar.");
  }],
  ["geral", "Geral", "Como o Kalkan-RS abre e o que ele mede.", (f, c) => {
    f.section("Ao ligar o computador").check(LINUX ? "Iniciar com o sistema" : "Iniciar com o Windows", "autostart", false).check("Mostrar a tela de abertura", "splash", true);
    if (c.splash ?? true) f.num("Duração (milissegundos)", "splash_ms", { min: 300, max: 15000, step: 100, def: 2600 });
    f.button("Personalizar a tela de abertura", async () => { if (await leaveTheme() && await openTheme("@splash")) showView("editor"); });
    f.section("Disco").select("Disco mostrado nos temas", "disk_mount", [...new Set([c.disk_mount, ...(S.disks || [])])]);
    f.section("Desempenho", { adv: true }).range("FPS máx.", "max_fps", { min: 1, max: 30, step: 1, def: 24 }).num("Cache de animações (MB)", "anim_cache_mb", { min: 1, max: 512 });
    f.section("Técnico", { adv: true });
    if (!LINUX) f.seg("Driver do display", "driver", [["auto", "Auto"], ["native", "Nativo"], ["dll", "DLL oficial"]], "auto")
      .note("Auto usa o driver nativo e só recorre à LcdComm.dll do software oficial, se instalada, quando o display não responde. Vale a partir da próxima vez que o Kalkan-RS abrir.");
    f.seg("Leitura da placa de vídeo", "gpu_backend", [["auto", "Auto (leve)"], ["nvml", "NVML"], ["pdh", "PDH"]], "auto").note("NVML traz watts e ventoinha reais da NVIDIA, mas usa ~19 MB a mais de memória.");
  }],
  ["dados", "Sensores", "O que o seu computador está informando agora.", (f, c, root) => { const d = document.createElement("div"); d.id = "sensors"; root.appendChild(d); renderData(); }],
];

function renderDevice() {
  const c = S.config, root = $("#setBody");
  if (!c) return;
  const nav = $("#setNav");
  keepFocus(nav, () => {
    nav.replaceChildren(...SETTINGS.map(([id, name]) => {
      const b = document.createElement("button");
      b.textContent = name;
      if (id === S.cat) b.setAttribute("aria-current", "page");
      b.onclick = () => { S.cat = id; renderDevice(); $(".set-body").scrollTop = 0; };
      return b;
    }));
    advToggle(nav, renderDevice);
  });
  const [, name, lead, draw] = SETTINGS.find(([id]) => id === S.cat);
  keepFocus(root, () => {
    root.innerHTML = `<h2>${name}</h2><p class="lead">${lead}</p>`;
    draw(new Form(root, c, { config: true, onLive: saveConfig, onCommit: () => { saveConfig(); renderDevice(); } }), c, root);
  });
}

/** Relê o arquivo ao abrir Ajustes: a bandeja pode ter mudado algo. */
async function openSettings() {
  try {
    await flushConfig();
    const [, apps, disks] = await Promise.all([loadConfig(), invoke("list_apps"), invoke("list_disks")]);
    S.apps = apps; S.disks = disks;
    renderDevice();
  } catch (e) { toast(e, true); }
}

/** Lê o config do disco e guarda uma cópia para enviar só o que mudar. */
async function loadConfig() {
  S.config = await invoke("get_config");
  S.configSaved = clone(S.config);
}

async function flushConfig() {
  if (!S.config) return;
  const patch = {};
  for (const k of new Set([...Object.keys(S.config), ...Object.keys(S.configSaved)])) {
    if (JSON.stringify(S.config[k]) !== JSON.stringify(S.configSaved[k])) patch[k] = S.config[k] ?? null;
  }
  if (!Object.keys(patch).length) return;
  try { await invoke("patch_config", { patch }); S.configSaved = clone(S.config); } catch (e) { toast(e, true); }
}
const saveConfig = debounce(flushConfig, 250);

/** Clima pelo nome da cidade. */
function renderCity(sec, c) {
  const has = c.weather_lat != null && c.weather_lon != null;
  const box = document.createElement("div");
  box.innerHTML = `<div class="row"><input placeholder="Digite sua cidade" value="${esc(has ? c.weather_city || `${c.weather_lat}, ${c.weather_lon}` : "")}"><button class="btn small">Buscar</button></div><div class="places"></div>
    <p class="note">A busca e a previsão usam o serviço gratuito Open-Meteo. Só o nome digitado e as coordenadas da cidade são enviados.</p>`;
  const [inp, btn, list] = [box.querySelector("input"), box.querySelector("button"), box.querySelector(".places")];
  const link = (text, fn) => { const b = document.createElement("button"); b.className = "link-btn"; b.textContent = text; b.onclick = fn; list.appendChild(b); };
  if (has) link("Desativar o clima", () => { c.weather_lat = c.weather_lon = null; c.weather_city = ""; saveConfig(); renderDevice(); });
  btn.onclick = async () => {
    if (!inp.value.trim()) return;
    list.textContent = "Buscando…";
    try {
      const r = await invoke("search_city", { name: inp.value });
      list.textContent = r.length ? "" : "Nenhuma cidade encontrada.";
      for (const p of r) link(p.name, () => { Object.assign(c, { weather_lat: p.lat, weather_lon: p.lon, weather_city: p.name }); saveConfig(); renderDevice(); toast("Clima ativado"); });
    } catch { list.textContent = "Não foi possível buscar. Verifique a internet."; }
  };
  inp.onkeydown = (e) => { if (e.key === "Enter") btn.click(); };
  sec.appendChild(box);
}

function renderData() {
  const root = $("#sensors");
  if (!root) return;
  const T1 = S.telemetry, val = (v) => (typeof v === "number" ? v.toLocaleString("pt-BR") : esc(v));
  let html = "", missing = 0;
  if (S.adv) {
    html = `<div class="section"><table class="metrics">${Object.entries(T1).map(([k, v]) => `<tr><td data-k="${k}" title="Clique para copiar {${k}}">${esc(METRIC_NAME[k] || k)}</td><td>${v == null ? "—" : val(v)}</td></tr>`).join("")}</table></div>`;
  } else {
    for (const [g, items] of Object.entries(METRICS)) {
      // KB/s e MB/s são o mesmo dado: basta um.
      const rows = Object.entries(items).filter(([k]) => !/^net_.*_kb$/.test(k)).filter(([k]) => T1[k] != null || (missing++, false))
        .map(([k, n]) => { const [, name, unit = ""] = /^(.*?)(?: \((.*)\))?$/.exec(n); return `<tr><td>${name}</td><td>${val(T1[k])} ${unit}</td></tr>`; }).join("");
      if (rows) html += `<div class="section"><h4>${g}</h4><table class="metrics">${rows}</table></div>`;
    }
  }
  root.innerHTML = html + `<p class="note" style="margin-top:14px">${missing ? `${missing} dados não aparecem porque o seu computador não informa agora. ` : ""}Para a temperatura e o consumo do processador, deixe o programa gratuito LibreHardwareMonitor aberto.</p>`;
  root.querySelectorAll("td[data-k]").forEach((td) => td.onclick = () => { navigator.clipboard.writeText(`{${td.dataset.k}}`); toast(`{${td.dataset.k}} copiado`); });
}

function refreshPanels() {
  normalizeVirtual(S.doc?.layers[S.sel]);
  renderLayers();
  if (!S.drag) {
    const active = document.activeElement;
    const typingInProps = active && $("#tab-props").contains(active) && (active.isContentEditable || ["INPUT", "TEXTAREA"].includes(active.tagName));
    if (!typingInProps) keepFocus($("#tab-props"), renderProps);
  }
  const l = S.doc?.layers[S.sel];
  $("#selActions").classList.toggle("hidden", !l);
  $("#stSel").textContent = S.extra.length ? `${picked().length} itens` : l ? "" : "Clique em um item para editar. Solte aqui uma foto, GIF ou vídeo.";
  const nm = $("#docName");
  if (document.activeElement !== nm) nm.value = S.themeId === "@splash" ? "Tela de abertura" : S.doc?.meta.name || S.themeId || "";
  nm.readOnly = S.themeId === "@splash";
  drawOverlay();
}

// ───────────────────────── Ações ─────────────────────────
function debounce(fn, ms) { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; }

async function pickFile(filters) {
  const r = await invoke("plugin:dialog|open", { options: { multiple: false, directory: false, filters } });
  return typeof r === "string" ? r : r?.path ?? null;
}

/** Foto, GIF ou vídeo já copiado para a pasta do tema: vira fundo. */
function useAsBackground(name) {
  const ext = name.split(".").pop().toLowerCase();
  const type = ["mp4", "m4v", "mov", "wmv", "avi", "mkv"].includes(ext) ? "video" : ["gif", "webp", "apng"].includes(ext) ? "gif" : "static";
  change(() => Object.assign(S.doc.background, { type, path: name }));
  renderBackground();
}

async function dropFile(file) {
  if (S.view !== "editor") return toast("Para usar um arquivo, abra um tema em Editar e solte nele", true);
  const video = /\.(mp4|m4v|mov|wmv|avi|mkv)$/i.test(file.name), font = /\.(ttf|otf)$/i.test(file.name);
  if (!video && !font && !/\.(png|jpe?g|webp|gif|apng)$/i.test(file.name)) return toast("Formato não suportado: use uma foto, GIF, vídeo ou fonte", true);
  const use = video ? "bg" : font ? "font" : await choose("Como usar este arquivo?", file.name, [["img", "Adicionar como imagem"], ["bg", "Usar como fundo", "primary"]]);
  if (!use) return;
  try {
    const hex = [...new TextEncoder().encode(file.name)].map((b) => b.toString(16).padStart(2, "0")).join("");
    const name = await T.core.invoke("import_dropped", new Uint8Array(await file.arrayBuffer()), { headers: { "x-name": hex } });
    if (use === "bg") useAsBackground(name);
    else if (use === "font") { await loadFonts(); refreshPanels(); toast("Fonte adicionada. Escolha em um item de texto"); }
    else addLayers([{ type: "image", path: name, x: 10, y: 10, opacity: 1 }]);
  } catch (e) { toast(e, true); }
}

async function addImage() {
  const p = await pickFile([{ name: "Imagens", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]);
  if (!p) return;
  try {
    const name = await invoke("import_asset", { path: p });
    addLayers([{ type: "image", path: name, x: 10, y: 10, opacity: 1 }]);
  } catch (e) { toast(e, true); }
}

async function importBackground() {
  const p = await pickFile([{ name: "Mídia", extensions: ["png", "jpg", "jpeg", "gif", "webp", "apng", "mp4", "m4v", "mov", "wmv", "avi", "mkv"] }]);
  if (!p) return;
  try {
    const name = await invoke("import_asset", { path: p });
    useAsBackground(name);
  } catch (e) { toast(e, true); }
}

async function save() {
  if (!S.doc) return false;
  try {
    await invoke("save_theme", { doc: S.doc });
    markDirty(false);
    delete thumbs[S.themeId];
    S.themes = await invoke("list_themes");
    toast(activeId() === S.themeId ? "Salvo. O display já está atualizando" : "Salvo");
    return true;
  } catch (e) { toast(e, true); return false; }
}

// ───────────────────────── Galeria de temas ─────────────────────────
const thumbs = {}; // id → ImageData

async function paintThumbs(jobs) {
  // Poucas por vez: cada miniatura abre o tema de verdade.
  const next = async () => {
    for (let j; (j = jobs.shift()); ) {
      try {
        thumbs[j.id] ??= new ImageData(new Uint8ClampedArray(await invoke("theme_thumb", { id: j.id })), W, H);
        j.canvas.getContext("2d").putImageData(thumbs[j.id], 0, 0);
      } catch (e) { console.error(j.id, e); }
    }
  };
  await Promise.all([next(), next(), next()]);
}

async function renderThemes() {
  S.themes = await invoke("list_themes");
  const act = S.themes.find((t) => t.active);
  $("#heroName").textContent = act?.name || "Nenhum tema escolhido";
  $("#heroEdit").classList.toggle("hidden", !act);
  $("#heroEdit").onclick = () => editTheme(act.id);
  const cards = $("#cards"), jobs = [];
  if (act) jobs.push({ id: act.id, canvas: $("#heroScreen") });
  cards.replaceChildren(...S.themes.filter((t) => !t.splash).map((t) => {
    const el = document.createElement("article");
    el.className = "card" + (t.active ? " active" : "");
    el.innerHTML = `<canvas width="${W}" height="${H}"></canvas><div class="info"><div class="title"><b></b>${t.active ? '<span class="tag">No display</span>' : ""}<button class="icon-btn" title="Mais opções" aria-label="Mais opções">${UI.more}</button></div><div class="acts"></div></div>`;
    $("b", el).textContent = $("b", el).title = t.name;
    const add = (label, cls, fn) => { const b = document.createElement("button"); b.className = cls; b.textContent = label; b.onclick = fn; $(".acts", el).appendChild(b); };
    $("canvas", el).onclick = () => editTheme(t.id);
    if (!t.active) add("Usar", "btn small primary", async () => { if (await activate(t.id)) { toast(`“${t.name}” está no display`); $("#view-themes").scrollTo({ top: 0, behavior: "smooth" }); } });
    add("Editar", "btn small", () => editTheme(t.id));
    const more = [["Duplicar", () => duplicateTheme(t)], ["Exportar…", () => exportTheme(t)], !t.active && ["Excluir", () => deleteTheme(t), { danger: true }]];
    $(".icon-btn", el).onclick = (e) => menu(e.currentTarget, more);
    el.oncontextmenu = (e) => { e.preventDefault(); menu(e, more); };
    jobs.push({ id: t.id, canvas: $("canvas", el) });
    return el;
  }));
  renderHero();
  paintThumbs(jobs);
}

/** Brilho e tela apagada ao alcance da mão. */
async function renderHero() {
  try { await flushConfig(); await loadConfig(); } catch (e) { return toast(e, true); }
  const root = $("#heroCtl");
  root.replaceChildren();
  const f = new Form(root, S.config, { config: true, onLive: saveConfig, onCommit: saveConfig });
  f.cur = root;
  f.range("Brilho", "brightness", { min: 0, max: 100, step: 1 }).check("Apagar a tela", "silent");
}

async function editTheme(id) {
  if (id !== S.themeId && !(await leaveTheme() && await openTheme(id))) return;
  showView("editor");
}

/** Abre uma das telas: themes, editor ou settings. */
function showView(v) {
  flushConfig();
  S.view = document.body.dataset.view = v;
  document.querySelectorAll("#views button").forEach((b) => (b.dataset.view === v ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current")));
  if (v === "themes") renderThemes().catch((e) => toast(e, true));
  if (v === "settings") openSettings();
  if (v === "editor") { fitZoom(); refreshPanels(); }
}

async function newTheme(title, value, from) {
  if (!(await leaveTheme())) return;
  const name = await ask(title, value);
  if (!name) return;
  try {
    await loadThemes(await invoke("create_theme", { name, from }));
    showView("editor");
    if (!from) setAdding(true);
  } catch (e) { toast(e, true); }
}
const duplicateTheme = (t) => newTheme("Nome da cópia", `${t.name} (cópia)`, t.id);

/** Torna o tema ativo e liga o Kalkan-RS se ele estiver fechado. */
async function activate(id) {
  try {
    await flushConfig();
    await invoke("activate_theme", { id });
    if (!(await invoke("daemon_status")).running) await invoke("start_daemon");
    S.config = null;
    S.themes = await invoke("list_themes");
    refreshActions();
    if (S.view === "themes") await renderThemes();
    setTimeout(pollDaemon, 1500);
    return true;
  } catch (e) { toast(e, true); return false; }
}

async function exportTheme(t) {
  if (t.id === S.themeId && S.dirty && !(await save())) return;
  const path = await invoke("plugin:dialog|save", { options: { defaultPath: `${t.name.replace(/[\\/:*?"<>|]/g, "")}.kalkan`, filters: [{ name: "Tema do Kalkan", extensions: ["kalkan"] }] } });
  if (!path) return;
  try { await invoke("export_theme", { id: t.id, path }); toast("Tema exportado"); } catch (e) { toast(e, true); }
}

async function importTheme() {
  const path = await pickFile([{ name: "Tema do Kalkan", extensions: ["kalkan", "zip"] }]);
  if (!path) return;
  try { await invoke("import_theme", { path }); await renderThemes(); toast("Tema importado"); } catch (e) { toast(e, true); }
}

async function deleteTheme(t) {
  if (await choose(`Excluir “${t.name}”?`, "O tema sai da lista e vai para a pasta “.lixeira”, dentro da pasta de temas, de onde pode ser recuperado.", [["", "Cancelar"], ["ok", "Excluir", "danger"]]) !== "ok") return;
  try {
    await invoke("delete_theme", { id: t.id });
    delete thumbs[t.id];
    if (t.id === S.themeId) { markDirty(false); S.themeId = null; S.doc = null; await loadThemes(); }
    await renderThemes();
  } catch (e) { toast(e, true); }
}

async function loadThemes(selectId) {
  S.themes = await invoke("list_themes");
  $("#metricList").innerHTML = (S.info?.numeric_keys || []).concat(["t", "hour", "minute", "second"]).map((k) => `<option value="${k}">`).join("");
  const id = selectId || S.themeId || S.themes.find((t) => t.active)?.id || S.themes[0]?.id;
  if (id) await openTheme(id);
}

async function openTheme(id) {
  try {
    const doc = await invoke("open_theme", { id });
    doc.background.type ??= doc.background.kind;
    S.doc = doc; S.themeId = id; S.sel = -1; S.extra = []; S.undo = []; S.redo = [];
    // Reenvia imediatamente: o motor passa a usar z = índice da camada,
    // alinhando as caixas de seleção com a lista.
    S.docVersion++; S.sentVersion = -1;
    markDirty(false);
    setAdding(false); switchTab("props");
    refreshPanels(); renderBackground();
    loadFonts();
    return true;
  } catch (e) { toast(e, true); return false; }
}

/** Inclui as fontes da pasta do tema aberto. */
async function loadFonts() {
  try { S.fonts = await invoke("list_fonts"); } catch (e) { console.error(e); }
}

function switchTab(name) {
  if ($(`#tabs [data-tab=${name}]`).classList.contains("active")) return;
  document.querySelectorAll("#tabs button").forEach((b) => b.classList.toggle("active", b.dataset.tab === name));
  document.querySelectorAll(".tab-body").forEach((b) => b.classList.toggle("hidden", b.id !== `tab-${name}`));
  if (name === "bg") renderBackground(); else renderProps();
}

function setZoom(z) {
  S.zoom = clamp(z, 1, 6);
  const scr = $("#screen");
  $("#device").style.width = scr.style.width = `${W * S.zoom}px`; scr.style.height = `${H * S.zoom}px`;
  $("#zoomLabel").textContent = `${Math.round(S.zoom * 100)}%`;
  drawOverlay();
}
function fitZoom() {
  if (S.view !== "editor") return;
  const r = $("#stage").getBoundingClientRect();
  setZoom(Math.max(1, Math.floor(Math.min((r.width - 100) / W, (r.height - 100) / H) * 2) / 2));
}

async function pollDaemon() {
  try {
    const d = await invoke("daemon_status");
    const bad = d.running && d.state && !["connected", "connecting"].includes(d.state);
    const p = $("#daemonPill"), b = $("#banner");
    p.classList.toggle("on", d.running && !bad);
    p.classList.toggle("bad", bad);
    p.querySelector("span").textContent = !d.running ? "Display desligado" : bad ? "Sem display" : d.state === "connecting" ? "Conectando…" : "Display ligado";
    $("#heroStatus").textContent = !d.running || bad ? "Tema escolhido" : "No display agora";
    p.title = d.message || (d.running ? "O Kalkan-RS está aberto" : "Clique para ligar");
    b.classList.toggle("hidden", d.running && !bad);
    $("span", b).textContent = d.running ? d.message : "O Kalkan-RS está fechado, então a tela do water cooler não é atualizada.";
    const btn = $("button", b);
    btn.classList.toggle("hidden", d.running);
    btn.textContent = "Ligar agora";
  } catch {}
}

async function pollTelemetry() {
  try {
    S.telemetry = await invoke("telemetry");
    if (S.view === "settings" && S.cat === "dados") renderData();
  } catch {}
}

// ───────────────────────── Inicialização ─────────────────────────
async function init() {
  // A camada de fundo usa "type" no TOML; o serde do Rust usa o mesmo nome.
  S.info = await invoke("app_info");
  setAdv(S.adv);

  const cat = $("#catalog");
  const group = (title, cls) => { cat.insertAdjacentHTML("beforeend", `<h3>${title}</h3><div class="${cls}"></div>`); return cat.lastChild; };
  const pre = group("Conjuntos prontos", "presets");
  for (const p of PRESETS) {
    const b = document.createElement("button");
    b.className = "preset"; b.innerHTML = `<b>${p.name}</b>${p.desc}`;
    b.onclick = () => addLayers(p.layers());
    pre.appendChild(b);
  }
  for (const [title, items] of CATALOG) {
    const pal = group(title, "palette");
    for (const p of items.map((i) => PALETTE[i])) {
      const b = document.createElement("button");
      b.className = "tool"; b.innerHTML = `${p.icon}<span>${p.label}</span>`;
      b.onclick = () => (p.action ? p.action() : addLayers([p.make()]));
      pal.appendChild(b);
    }
  }
  $("#btnAdd").onclick = () => setAdding($("#catalog").classList.contains("hidden"));
  for (const [label, fn, { key } = {}, icon] of ITEM_ACTIONS) {
    const b = document.createElement("button");
    b.className = "icon-btn"; b.innerHTML = UI[icon]; b.title = key ? `${label} (${key})` : label; b.setAttribute("aria-label", label);
    b.onclick = fn;
    $("#selActions").appendChild(b);
  }

  document.querySelectorAll("#views button").forEach((b) => (b.onclick = () => showView(b.dataset.view)));
  $("#btnImport").onclick = importTheme;
  $("#btnNewTheme").onclick = () => newTheme("Nome do novo tema", "", null);
  $("#docName").onchange = (e) => { const v = e.target.value.trim(); if (v && S.doc) change(() => (S.doc.meta.name = v)); else refreshPanels(); };
  $("#docName").onkeydown = (e) => { if (e.key === "Enter") e.target.blur(); };
  $("#btnSave").onclick = save;
  $("#btnActivate").onclick = async () => {
    if (S.dirty && !(await save())) return;
    if (await activate(S.themeId)) toast("Pronto! Este tema está no display");
  };
  $("#daemonPill").onclick = $("#banner button").onclick = async () => { try { await invoke("start_daemon"); setTimeout(pollDaemon, 800); } catch (e) { toast(e, true); } };
  $("#btnUndo").onclick = undo;
  $("#btnRedo").onclick = redo;
  $("#btnZoomIn").onclick = () => setZoom(S.zoom + 0.5);
  $("#btnZoomOut").onclick = () => setZoom(S.zoom - 0.5);
  $("#zoomLabel").onclick = fitZoom;
  const toggle = (id, key) => { const b = $(id); b.onclick = () => { S[key] = !S[key]; b.setAttribute("aria-pressed", S[key]); drawOverlay(); }; };
  toggle("#btnSnap", "snap"); toggle("#btnGrid", "grid");
  $("#stageWrap").addEventListener("wheel", (e) => { if (e.ctrlKey) { e.preventDefault(); setZoom(S.zoom + (e.deltaY < 0 ? 0.5 : -0.5)); } }, { passive: false });
  document.querySelectorAll("#tabs button").forEach((b) => (b.onclick = () => switchTab(b.dataset.tab)));
  // Fechar a janela com alterações pendentes pergunta antes.
  T.window.getCurrentWindow().onCloseRequested(async (e) => { if (S.dirty) { e.preventDefault(); if (await leaveTheme()) T.window.getCurrentWindow().destroy(); } });

  const wrap = $("#stageWrap");
  const hasFile = (e) => [...e.dataTransfer.types].includes("Files");
  window.addEventListener("dragover", (e) => { if (hasFile(e)) { e.preventDefault(); wrap.classList.add("drop"); } });
  window.addEventListener("dragleave", (e) => { if (!e.relatedTarget) wrap.classList.remove("drop"); });
  window.addEventListener("drop", (e) => {
    wrap.classList.remove("drop");
    if (!hasFile(e)) return;
    e.preventDefault();
    if (S.doc && e.dataTransfer.files[0]) dropFile(e.dataTransfer.files[0]);
  });

  requestAnimationFrame(frame);
  setInterval(pollDaemon, 3000);
  setInterval(pollTelemetry, 1000);
  pollDaemon();
  fitZoom();
  window.addEventListener("resize", debounce(fitZoom, 150));
  await pollTelemetry();
  await loadThemes();
  markDirty(false);
  if (!localStorage.getItem("welcomed")) {
    localStorage.setItem("welcomed", "1");
    $("#themesSub").textContent = "Bem-vindo! Escolha um tema e clique em Usar. Depois dá para mudar tudo em Editar.";
  }
  showView("themes");
}

init().catch((e) => toast(String(e), true));
