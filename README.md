<h1 align="center">Kalkan-RS</h1>

<p align="center">
  <img src="./docs/img/cover.png" width="94%" alt="Kalkan-RS and four of its themes: Órbita, Dark Hub, Now Playing and Nível" />
</p>

<p align="center">
  Lightweight panel and driver, written in Rust, for the display of <b>Kalkan Aura LCD</b> water coolers (240 and 360).<br/>
  Replaces the official software (WPF, 400 MB+ of RAM) with a ~22 MB native service and a canvas-style theme editor.
</p>

<p align="center">
  <a href="https://github.com/Pokeralho/kalkan-rs/releases/latest"><img src="https://img.shields.io/github/v/release/Pokeralho/kalkan-rs?style=flat-square&label=release" alt="Latest release" /></a>
  <a href="https://github.com/Pokeralho/kalkan-rs/releases"><img src="https://img.shields.io/github/downloads/Pokeralho/kalkan-rs/total?style=flat-square" alt="Downloads" /></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT license" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-informational?style=flat-square" alt="Windows and Linux x64" />
  <img src="https://img.shields.io/badge/rust-stable-orange?style=flat-square" alt="Rust stable" />
</p>

<p align="center">
  <b>English</b> · <a href="./README.pt-BR.md">Português</a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#themes">Themes</a> ·
  <a href="#kalkan-studio">Studio</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#building-from-source">Build</a>
</p>

<p align="center">
  <img src="./docs/img/studio.png" width="94%" alt="Kalkan Studio editing the Dark Hub theme" />
</p>

---

## Hardware

Built for the **Kalkan Aura LCD** water coolers (240 and 360), whose pump block carries a 320×240 display
(USB `VID 0x1B80` / `PID 0xB550`, exposed as a serial port: a COM port on Windows, `/dev/ttyACM*` on Linux). The same display and protocol are used
by GAMDIAS ZEUS CAST software, so other coolers that ship with the same `LcdComm.dll` should work too, but only the
240 mm model has been tested so far.

## Install

### Windows

1. Download `Kalkan-RS-x.y.z-setup.exe` from the [latest release](https://github.com/Pokeralho/kalkan-rs/releases/latest).
2. **Close the official Kalkan software** if you have it: two programs cannot use the display at once. It does not need
   to be installed, because Kalkan-RS has its own display driver.
3. Run the installer. **Start with Windows** is on by default; turn it off if you prefer. It installs for your user only,
   without administrator rights, and tells you when the display answers.
4. An icon appears in the system tray; the display shows the boot screen and then the active theme.

<p align="center">
  <img src="./docs/img/installer.png" width="640" alt="Installer window, with Start with Windows turned on" />
</p>

The installer has no paid code-signing certificate, so Windows may show a SmartScreen warning: choose **More info**, then
**Run anyway**. Updates keep your themes and settings.

For a silent install, run it with `/S` (options: `/NOAUTOSTART`, `/NODESKTOP`, and `/D=C:\folder` last).

**Without installing:** download `Kalkan-RS-x.y.z-win-x64.zip`, extract it anywhere and run `kalkan-rs.exe`.

To change later whether it starts with Windows, tick **Iniciar com o Windows** in the tray menu (or in Studio, Ajustes → Geral), or run
`kalkan-rs --autostart on`. It adds an entry for your user only (`HKCU\...\Run`, no administrator rights) that
always points to the executable you are running: if you move the folder, the path is fixed the next time you open it.
If the official Kalkan software also starts with Windows, disable it there, since both cannot use the display at once.

Requirements: Windows 10 or 11, 64-bit. Kalkan Studio uses WebView2, which ships with Windows 11 (on Windows 10,
install the [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if Studio does not open).

### Linux

Tested on CachyOS (Arch) with KDE Plasma on Wayland. The prebuilt package needs glibc 2.39 or newer (Ubuntu 24.04, current Fedora, Arch, CachyOS); on older distros, [build from source](#building-from-source). On Linux, Kalkan-RS has a **native driver**: it speaks the
display protocol directly over `/dev/ttyACM*`, so no vendor DLL or official software is needed.

1. Install the runtime dependencies:

   ```bash
   # Arch / CachyOS / Manjaro
   sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator ffmpeg noto-fonts ttf-dejavu
   # Debian / Ubuntu (building from source)
   sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 ffmpeg fonts-noto fonts-dejavu
   ```

   `ffmpeg` is only used for video backgrounds.
2. Download `Kalkan-RS-x.y.z-linux-x86_64.tar.gz` from the
   [latest release](https://github.com/Pokeralho/kalkan-rs/releases/latest), extract it and run the installer:

   ```bash
   tar xzf Kalkan-RS-*-linux-x86_64.tar.gz
   cd Kalkan-RS-*-linux-x86_64
   ./install.sh
   ```

   It installs to `~/.local/share/kalkan-rs`, links `kalkan-rs` and `kalkan-studio` into `~/.local/bin` and adds both
   to the application menu. The only step that asks for `sudo` is the udev rule
   (`/etc/udev/rules.d/70-kalkan-rs.rules`), which gives the logged-in user access to the display and stops
   ModemManager from probing it. Replug the cooler's USB cable (or reboot) once after the first install.
3. Run `kalkan-rs` (or open **Kalkan-RS** from the menu). Enable start on login with `kalkan-rs --autostart on`
   or from the tray menu; it writes `~/.config/autostart/kalkan-rs.desktop`.

To remove it, run `./uninstall.sh` (add `--purge` to also delete your config and themes).

Differences from Windows:

- **Telemetry** comes from hwmon (`k10temp`/`zenpower`/`coretemp`), RAPL, NVML (NVIDIA) or amdgpu sysfs and
  `/proc/diskstats`. CPU watts need read access to RAPL, which recent kernels restrict to root.
- **Music mode** reads any MPRIS player (Spotify, Firefox, Chromium, VLC, mpv with mpv-mpris...).
- **Global hotkeys** are not available on Wayland. Bind the commands below to shortcuts in your desktop settings
  (KDE: System Settings > Shortcuts > Custom Shortcuts) instead:

  ```bash
  kalkan-rs --next-theme
  kalkan-rs --previous-theme
  kalkan-rs --set-theme dark_hub
  ```

- **Program triggers** work by process name (`steam`, `obs`; `.exe` names also match). Wayland does not expose the
  foreground window, so "only in foreground" triggers behave as "while running".
- Windows font names used by themes (Segoe UI, Bahnschrift, Consolas...) are mapped to Noto, DejaVu and Liberation.
- On NVIDIA, Studio sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` to avoid a blank WebKitGTK window.

---

## Features

### Display service
- **Light**: ~22 MB of RAM and ~0.03% CPU with static themes. No .NET, no bundled ffmpeg.
- **Own display driver**: no vendor DLL or official software needed, and about 7 times less CPU than the vendor's DLL.
  Triple-buffered frames that never block rendering, keep-alive, automatic reconnection when the USB
  cable comes back, and identical frames are not resent.
- **Tray menu**: display status in plain words (cable, port in use, no answer), themes, brightness, image position,
  music mode, screen off, start with Windows and a shortcut to Kalkan Studio. Changes made by Studio to `config.toml` are applied within a second.
- **Rest hours**: dims or turns off the screen during a period of the day.
- **Boot screen**: the Dark Hub ring with a drop that fills up. It is a regular theme and can be edited or replaced.

### Music mode
- **Now Playing**: album art, title, artist, elapsed time, duration, progress bar and **synced lyrics**
  (karaoke style, smooth scrolling) from [LRCLIB](https://lrclib.net).
- **Adaptive look**: the background can be the blurred album art, and colors extracted from the cover
  (`$album_vibrant`, `$album_light`, ...) recolor the whole theme on every track.
- **Automatic**: when something starts playing (Spotify, browsers, any app on the Windows media session) the display
  switches to the music theme, and goes back a few seconds after you pause. Can be turned off.

### Triggers
- **Program**: switch theme while an app is running, or only while it is in the foreground
  (`GTA5.exe` → your gaming theme).
- **Condition**: switch while an expression is true (`gpu_temp >= 80` → an alert theme), with delays to turn on and
  back off so the display does not flicker.
- **Hotkey**: a global shortcut such as `F23` or `Ctrl+Alt+1` that selects a theme, or the next/previous one.
- Program and condition triggers win over music mode, the highest priority wins, and the display goes back on its
  own when they end. Set them up in Studio (Ajustes → Troca automática) or in `config.toml`.

### Telemetry
- **CPU**: total and per-core usage, effective clock, temperature, power.
- **GPU**: temperature, usage, clock, VRAM and fan through D3DKMT on Windows (NVIDIA, AMD and Intel, no vendor library loaded).
  NVML is optional for power draw and fan percentage.
- **Memory, disk, network**, media session and weather ([Open-Meteo](https://open-meteo.com), off by default).
- Values that Windows does not expose without a kernel driver (Tdie, CPU watts, GPU hotspot) are read from
  LibreHardwareMonitor when it is running, and shown as unavailable otherwise, never estimated.
- On Linux: hwmon, RAPL, NVML or amdgpu sysfs (see [Linux](#linux)).

### Media backgrounds
- MP4 / H.264 / HEVC decoded by Windows Media Foundation (ffmpeg on Linux), animated GIF / WebP / APNG cached in memory,
  static images, solid colors and album art.

---

## Themes

A theme is a folder in `assets/themes/` with a `theme.toml`. Saving the file updates the display immediately.

| Dark Hub | Órbita | Nível |
|:-:|:-:|:-:|
| ![](./docs/img/theme_dark_hub.png) | ![](./docs/img/theme_orbita.png) | ![](./docs/img/theme_nivel.png) |
| **Gráficos** | **Minimal** | **Now Playing** |
| ![](./docs/img/theme_graficos.png) | ![](./docs/img/theme_minimal_stats.png) | ![](./docs/img/now_playing.gif) |

<p align="center">
  <img src="./docs/img/splash.gif" width="320" alt="Animated boot screen" /><br/>
  <sub>Boot screen</sub>
</p>

<sub>Now Playing images were generated with `KALKAN_DEMO_MEDIA=1` (fictional track, cover and lyrics).</sub>

- **Layers**: text, radial gauges, bars, sparklines, per-core grid, free-form shapes (polygons, stars, ellipses, lines,
  radial repetition), images, album art and synced lyrics.
- **Expressions** in placeholders and metrics: `{cpu_temp*1.8+32:.0}°F`, `ram_used_gb / ram_total_gb * 100`,
  with functions such as `max`, `clamp` and `if`.
- **Behaviors on any layer**: `visible_if` conditions, `color_rules`, animations (pulse, blink, spin, marquee,
  fade, slide), glow and layer opacity.
- **Palette**: named colors used as `$accent` anywhere, plus the colors extracted from the playing album.

```toml
[[widgets.text]]
text = "{cpu_temp:.0}°C"
x = 160
y = 120
align = "center"
color_hex = "$accent"
color_rules = [{ when = "cpu_temp >= 85", color = "#FF3B5C" }]
glow = "$accent/40"
```

Full reference (in Portuguese): [docs/THEMES.md](./docs/THEMES.md).

## Kalkan Studio

A visual editor (Tauri 2) opened from the tray. The canvas is drawn by the same engine that feeds the display,
with live telemetry, so what you see is exactly what the cooler shows.

Three screens (the interface is in Portuguese):

- **Temas** (themes): what is on the display now, brightness and screen off, and every theme as a thumbnail to use, edit, duplicate, export (`.kalkan`) or delete.
- **Editar** (editor): move, resize and multi-select items on the canvas with magnetic guides, a right-click menu and undo/redo. Ready-made blocks (music player, clock, CPU/GPU cards, network, filling drop) are inserted as one piece.
- **Ajustes** (settings): brightness, rest hours, orientation, automatic theme switching, music mode, lyrics, weather by city, start with Windows and live sensors.

Data in text shows up as named tags ("CPU temp") instead of codes, and fonts are listed by name. Formulas and technical settings are behind "show advanced options". Drop a photo, GIF or video on the editor, or recolor a whole theme with one slider.

<p align="center">
  <img src="./docs/img/studio_gallery.png" width="94%" alt="Theme gallery in Kalkan Studio" />
</p>

<p align="center">
  <img src="./docs/img/studio_now_playing.png" width="94%" alt="Kalkan Studio editing the Now Playing theme" />
</p>

<p align="center">
  <img src="./docs/img/studio_settings.png" width="94%" alt="Automatic theme switching in Kalkan Studio settings" />
</p>

Guide (in Portuguese): [docs/STUDIO.md](./docs/STUDIO.md).

---

## Configuration

`config.toml` is created next to the executable. See [config.example.toml](./config.example.toml) for every option.

| Key | Default | Description |
|---|---|---|
| `active_theme` | `"dark_hub"` | Theme folder in `assets/themes/` |
| `autostart` | `false` | Start with Windows (current user, no admin) |
| `[[triggers]]` | — | Theme triggers: `kind = "process"`, `"condition"` or `"hotkey"` (see below) |
| `brightness` | `80` | Panel brightness (0–100) |
| `driver` | `"auto"` | `auto` (native, vendor DLL as fallback), `native` or `dll` |
| `night_mode`, `night_from`, `night_to`, `night_brightness` | `false`, `"23:00"`, `"07:00"`, `10` | Rest hours (`0` = screen off) |
| `max_fps` | `24` | 1–30. Animated backgrounds cost CPU in proportion to FPS |
| `flip_vertical` / `flip_horizontal` | `true` / `true` | Orientation (180° matches the Kalkan Aura LCD mounting) |
| `music_mode` / `music_theme` | `true` / `"now_playing"` | Switch to the music theme while something plays |
| `lyrics` | `true` | Fetch synced lyrics from LRCLIB (sends title, artist, album and duration) |
| `splash` / `splash_ms` | `true` / `2600` | Boot screen and its duration |
| `gpu_backend` | `"auto"` | `auto` (D3DKMT), `nvml` (adds power and fan %, ~19 MB more RAM) or `pdh` |

```toml
[[triggers]]                 # GTA V in the foreground: gaming theme
kind = "process"
process = "GTA5.exe"
foreground_only = true
theme = "orbita"
priority = 5

[[triggers]]                 # hot GPU: alert theme (on after 3 s, back after 10 s)
kind = "condition"
condition = "gpu_temp >= 80"
theme = "minimal_stats"
release_s = 10

[[triggers]]                 # F23: next theme ("@previous" also works)
kind = "hotkey"
key = "F23"
theme = "@next"
```

Command line: `--theme <name>`, `--no-tray`, `--autostart on|off`, `--preview <theme> [out.png]`, `--record <theme> <out.gif> [s]`,
`--list-themes`, `--diagnose`, `--bench-display <auto|native|dll> [fps] [s]`, `--verbose`.

## Performance

Measured on a 16-thread Ryzen with an RTX 5060.

| Scenario | Total CPU | Private RAM |
|---|---|---|
| Static theme (clock, telemetry) | ~0.03% | ~20 MB |
| Music mode (album art, scrolling title, lyrics) | ~0.26% | ~20 MB |
| Animated background (GIF at 20 FPS) | ~0.22% | ~23 MB |

CPU is counted in cycles for the whole process. In the same measurement, version 0.6.0 (which used the vendor's
`LcdComm.dll`) took ~0.11% with the static theme and ~0.89% with the animated one. The reverse-engineered protocol is documented in
[docs/PROTOCOL.md](./docs/PROTOCOL.md).

---

## Building from source

Requires stable [Rust](https://rustup.rs) 1.95 or newer (MSVC toolchain on Windows).
On Linux, also install the development packages for WebKitGTK 4.1, GTK 3 and libayatana-appindicator
(`webkit2gtk-4.1 gtk3 libayatana-appindicator` on Arch; the `-dev` variants on Debian/Ubuntu).

```bash
cargo build --release --workspace
cargo test --release -p kalkan-rs
```

This produces `kalkan-rs` (service) and `kalkan-studio` (editor) in `target/release/` (`.exe` on Windows). Keep both
next to the `assets/` folder. Architecture notes: [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md).
Changes per version: [CHANGELOG.md](./CHANGELOG.md).

## Disclaimer

Independent project, not affiliated with Kalkan or GAMDIAS. It does not include or redistribute any vendor file;
the display driver is its own implementation of the protocol, and the vendor's `LcdComm.dll` is only a fallback when already installed. Use at your own risk.

Released under the [MIT license](./LICENSE).
