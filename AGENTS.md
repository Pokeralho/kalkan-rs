# AGENTS.md: notes for AI coding assistants

Kalkan-RS (MIT) drives the 320×240 display of the **Kalkan Aura LCD 240** water cooler (USB VID `0x1B80`, PID
`0xB550`, a serial port: COM on Windows, `/dev/ttyACM*` on Linux). It replaces the vendor's WPF app with a small Rust
service (`kalkan-rs`) and a Tauri theme editor (`kalkan-studio`). Human docs: [README.md](README.md) and
[README.pt-BR.md](README.pt-BR.md); the technical docs in `docs/` are in Portuguese.

## Layout

| Path | What it is |
| --- | --- |
| `src/main.rs`, `src/lib.rs` | the service: tray, config reload, render loop |
| `src/driver/` | display protocol (`lcd_comm.rs`) and the Linux serial port; spec in [docs/PROTOCOL.md](docs/PROTOCOL.md) |
| `src/renderer/` | canvas, layers/widgets and the expression language used by themes |
| `src/telemetry/` | CPU, GPU, hwmon (Linux) and media/"now playing" sources |
| `src/media/` | GIF and video backgrounds |
| `studio/` | Kalkan Studio (Tauri 2): `studio/src/main.rs` + plain HTML/JS UI in `studio/ui/` |
| `assets/themes/<name>/` | built-in themes; format in [docs/THEMES.md](docs/THEMES.md) |
| `config.example.toml` | every setting, commented; the real `config.toml` lives next to the executable |
| `packaging/linux/` | udev rule, `.desktop` files, install/uninstall scripts |
| `docs/ARCHITECTURE.md` | threads, render pipeline, GPU telemetry, Linux differences |

## Build and test

Stable Rust 1.90+ (MSVC on Windows). On Linux also the WebKitGTK 4.1, GTK 3 and libayatana-appindicator dev packages.

```bash
cargo build --release --workspace
cargo test --release -p kalkan-rs
```

Run both commands before proposing a change (when `.github/workflows/ci.yml` is present, CI runs the same build and tests on every pull request). A release is published by
`.github/workflows/release.yml` when a GitHub release is created; it builds, tests, zips and uploads the Windows
package with `SHA256SUMS-windows.txt`.

## Rules

- Talk to the device only as [docs/PROTOCOL.md](docs/PROTOCOL.md) describes; only the Kalkan Aura LCD 240 has been
  tested, so keep other coolers out of scope unless the user has one.
- Keep the service light: it is the reason the project exists (see "Performance" in the README). Animated backgrounds
  cost CPU in proportion to `max_fps`.
- New settings go in `src/config.rs` **and** `config.example.toml` (with a comment), with a default that keeps the
  current behaviour.
- The service must stay usable without administrator rights (autostart uses `HKCU\...\Run` on Windows).
- Do not commit `config.toml`, `.env` files or signing keys.

## Related projects

Part of the DarkHub ecosystem: <https://darkhub.ink>. Same author:
[darkhub-suite](https://github.com/Pokeralho/darkhub-suite), [RizeTune](https://github.com/Pokeralho/RizeTune),
[darkhub-vault-extension](https://github.com/Pokeralho/darkhub-vault-extension).
