<h1 align="center">Kalkan-RS</h1>

<p align="center">
  <img src="./docs/img/cover.png" width="94%" alt="Kalkan-RS e quatro dos temas: Órbita, Dark Hub, Now Playing e Nível" />
</p>

<p align="center">
  Painel e driver leves, escritos em Rust, para o display dos water coolers <b>Kalkan Aura LCD</b> (240 e 360).<br/>
  Substitui o software oficial (WPF, 400 MB+ de RAM) por um serviço nativo de ~22 MB e um editor de temas no estilo canvas.
</p>

<p align="center">
  <a href="https://github.com/Pokeralho/kalkan-rs/releases/latest"><img src="https://img.shields.io/github/v/release/Pokeralho/kalkan-rs?style=flat-square&label=release" alt="Última release" /></a>
  <a href="https://github.com/Pokeralho/kalkan-rs/releases"><img src="https://img.shields.io/github/downloads/Pokeralho/kalkan-rs/total?style=flat-square" alt="Downloads" /></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="Licença MIT" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-informational?style=flat-square" alt="Windows e Linux x64" />
  <img src="https://img.shields.io/badge/rust-stable-orange?style=flat-square" alt="Rust estável" />
</p>

<p align="center">
  <a href="./README.md">English</a> · <b>Português</b>
</p>

<p align="center">
  <a href="#instalação">Instalação</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#temas">Temas</a> ·
  <a href="#kalkan-studio">Studio</a> ·
  <a href="#configuração">Configuração</a> ·
  <a href="#desempenho">Desempenho</a> ·
  <a href="#compilando">Compilar</a>
</p>

<p align="center">
  <img src="./docs/img/studio.png" width="94%" alt="Kalkan Studio editando o tema Dark Hub" />
</p>

---

## Hardware

Feito para os water coolers **Kalkan Aura LCD** (240 e 360), que têm um display de 320×240 no bloco da bomba. O display usa USB `VID 0x1B80` / `PID 0xB550` e aparece como porta serial: porta COM no Windows, `/dev/ttyACM*` no Linux.

O mesmo display e o mesmo protocolo aparecem no software GAMDIAS ZEUS CAST. Por isso, outros coolers que vêm com a mesma `LcdComm.dll` devem funcionar, mas até agora só o modelo de 240 mm foi testado.

## Instalação

### Windows

1. Baixe `Kalkan-RS-x.y.z-setup.exe` da [última release](https://github.com/Pokeralho/kalkan-rs/releases/latest).
2. **Feche o software oficial da Kalkan**, se você o tiver: dois programas não podem usar o display ao mesmo tempo. Ele não precisa estar instalado, porque o Kalkan-RS tem driver próprio.
3. Execute o instalador. **Iniciar com o Windows** já vem ligado; desligue se não quiser. Ele instala só para o seu usuário, sem pedir administrador, e avisa quando o display responde.
4. Um ícone aparece na bandeja do Windows, e o display mostra a tela de inicialização e depois o tema ativo.

<p align="center">
  <img src="./docs/img/installer.png" width="640" alt="Janela do instalador, com Iniciar com o Windows ligado" />
</p>

O instalador não tem assinatura digital paga, então o Windows pode mostrar o aviso do SmartScreen: clique em **Mais informações** e em **Executar assim mesmo**. Ao atualizar, seus temas e ajustes são mantidos.

Para instalar sem janela, use `/S` (opções: `/NOAUTOSTART`, `/NODESKTOP` e, por último, `/D=C:\pasta`).

**Sem instalar:** baixe `Kalkan-RS-x.y.z-win-x64.zip`, extraia em qualquer pasta e execute `kalkan-rs.exe`.

Para mudar depois se ele inicia junto com o Windows, use qualquer uma destas opções:
- marque **Iniciar com o Windows** no menu da bandeja;
- ou no Studio, em Ajustes → Geral;
- ou rode `kalkan-rs --autostart on`.

A opção cria uma entrada só para o seu usuário (`HKCU\...\Run`, sem administrador), sempre apontando para o executável em uso. Se você mudar a pasta de lugar, o caminho é corrigido na próxima vez que abrir o programa.

Se o software oficial da Kalkan também inicia com o Windows, desative-o lá, porque os dois não podem usar o display ao mesmo tempo.

Requisitos: Windows 10 ou 11, 64 bits. O Kalkan Studio usa o WebView2, que já vem no Windows 11. No Windows 10, instale o [runtime Evergreen](https://developer.microsoft.com/microsoft-edge/webview2/) se o Studio não abrir.

### Linux

Testado no CachyOS (Arch) com KDE Plasma em Wayland. O pacote pronto exige glibc 2.39 ou mais nova (Ubuntu 24.04, Fedora atual, Arch, CachyOS); em distros mais antigas, [compile a partir do código](#compilando). No Linux, o Kalkan-RS tem um **driver nativo**: fala o protocolo do display direto pela `/dev/ttyACM*`, sem DLL do fabricante e sem o software oficial.

1. Instale as dependências:

   ```bash
   # Arch / CachyOS / Manjaro
   sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator ffmpeg noto-fonts ttf-dejavu
   # Debian / Ubuntu (compilando a partir do código)
   sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 ffmpeg fonts-noto fonts-dejavu
   ```

   O `ffmpeg` só é usado para fundos de vídeo.
2. Baixe `Kalkan-RS-x.y.z-linux-x86_64.tar.gz` da [última release](https://github.com/Pokeralho/kalkan-rs/releases/latest), extraia e rode o instalador:

   ```bash
   tar xzf Kalkan-RS-*-linux-x86_64.tar.gz
   cd Kalkan-RS-*-linux-x86_64
   ./install.sh
   ```

   Ele instala em `~/.local/share/kalkan-rs`, cria os links `kalkan-rs` e `kalkan-studio` em `~/.local/bin` e adiciona os dois ao menu de aplicativos. O único passo que pede `sudo` é a regra udev (`/etc/udev/rules.d/70-kalkan-rs.rules`), que dá ao usuário logado acesso ao display e impede o ModemManager de sondá-lo. Depois da primeira instalação, reconecte o cabo USB do cooler (ou reinicie).
3. Rode `kalkan-rs` (ou abra **Kalkan-RS** pelo menu). Para iniciar junto com a sessão, use `kalkan-rs --autostart on` ou o menu da bandeja; isso cria `~/.config/autostart/kalkan-rs.desktop`.

Para remover, rode `./uninstall.sh` (com `--purge` apaga também config e temas).

Diferenças em relação ao Windows:

- **Telemetria** vem do hwmon (`k10temp`/`zenpower`/`coretemp`), RAPL, NVML (NVIDIA) ou sysfs do amdgpu e `/proc/diskstats`. Os watts da CPU exigem leitura do RAPL, que kernels recentes restringem ao root.
- **Modo música** lê qualquer player MPRIS (Spotify, Firefox, Chromium, VLC, mpv com mpv-mpris...).
- **Atalhos globais** não existem no Wayland. Em vez disso, associe estes comandos a atalhos nas configurações do desktop (KDE: Configurações do Sistema > Atalhos > Atalhos personalizados):

  ```bash
  kalkan-rs --next-theme
  kalkan-rs --previous-theme
  kalkan-rs --set-theme dark_hub
  ```

- **Gatilhos de programa** usam o nome do processo (`steam`, `obs`; nomes com `.exe` também casam). O Wayland não informa a janela em primeiro plano, então gatilhos "só em primeiro plano" valem enquanto o programa estiver aberto.
- Fontes do Windows usadas pelos temas (Segoe UI, Bahnschrift, Consolas...) são trocadas por Noto, DejaVu e Liberation.
- Com NVIDIA, o Studio define `WEBKIT_DISABLE_DMABUF_RENDERER=1` para evitar janela em branco no WebKitGTK.

---

## Recursos

### Serviço do display
- **Leve**: ~22 MB de RAM e ~0,03% de CPU com temas estáticos. Sem .NET e sem ffmpeg embutido.
- **Driver próprio**, que dispensa a DLL do fabricante e o software oficial e gasta cerca de 7 vezes menos CPU que a DLL:
  - quadros em triple buffer, que nunca travam a renderização;
  - keep-alive e reconexão automática quando o cabo USB volta;
  - quadros idênticos não são reenviados.
- **Menu da bandeja**: situação do display em linguagem comum (cabo, porta em uso, sem resposta), temas, brilho, posição da imagem, modo música, apagar a tela, iniciar com o Windows e atalho para o Kalkan Studio. Mudanças feitas pelo Studio no `config.toml` são aplicadas em até um segundo.
- **Horário de descanso**: reduz o brilho ou apaga a tela em um período do dia.
- **Tela de inicialização**: o anel do Dark Hub com uma gota que se enche. É um tema comum, que pode ser editado ou trocado.

### Modo música
- **Now Playing**: capa do álbum, título, artista, tempo atual, duração, barra de progresso e **letra sincronizada** do [LRCLIB](https://lrclib.net), no estilo karaokê com rolagem suave.
- **Visual adaptável**: o fundo pode ser a capa desfocada, e cores extraídas da capa (`$album_vibrant`, `$album_light`…) recolorem o tema inteiro a cada faixa.
- **Automático**: quando algo começa a tocar (Spotify, navegadores, qualquer app na sessão de mídia do Windows), o display troca para o tema de música e volta alguns segundos depois de você pausar. Pode ser desligado.

### Gatilhos
- **Programa**: troca o tema enquanto um app está aberto, ou só enquanto ele está em primeiro plano (`GTA5.exe` → seu tema de jogo).
- **Condição**: troca enquanto uma expressão é verdadeira (`gpu_temp >= 80` → um tema de alerta), com tempos para ligar e para voltar, para o display não piscar.
- **Atalho**: um atalho global como `F23` ou `Ctrl+Alt+1` que escolhe um tema, ou o próximo/anterior.
- Gatilhos de programa e de condição vencem o modo música, o de maior prioridade vence, e o display volta sozinho quando eles terminam. Configure no Studio (Ajustes → Troca automática) ou no `config.toml`.

### Telemetria
- **CPU**: uso total e por núcleo, clock efetivo, temperatura e consumo.
- **GPU**: temperatura, uso, clock, VRAM e ventoinha via D3DKMT no Windows, em NVIDIA, AMD e Intel, sem carregar bibliotecas do fabricante. O NVML é opcional, para consumo e porcentagem da ventoinha.
- **Também**: memória, disco, rede, sessão de mídia e clima ([Open-Meteo](https://open-meteo.com), desligado por padrão).
- **Sensores sem driver**: valores que o Windows só expõe com driver de kernel (Tdie, watts da CPU, hotspot da GPU) são lidos do LibreHardwareMonitor quando ele está aberto. Sem ele, aparecem como indisponíveis, nunca estimados.
- **Linux**: hwmon, RAPL, NVML ou sysfs do amdgpu (veja [Linux](#linux)).

### Fundos de mídia
- MP4/H.264/HEVC decodificados pelo Media Foundation do Windows (ffmpeg no Linux).
- GIF/WebP/APNG animados, mantidos em cache na memória.
- Imagens estáticas, cores sólidas e a capa do álbum.

---

## Temas

Um tema é uma pasta em `assets/themes/` com um `theme.toml`. Ao salvar o arquivo, o display atualiza na hora.

| Dark Hub | Órbita | Nível |
|:-:|:-:|:-:|
| ![](./docs/img/theme_dark_hub.png) | ![](./docs/img/theme_orbita.png) | ![](./docs/img/theme_nivel.png) |
| **Gráficos** | **Minimal** | **Now Playing** |
| ![](./docs/img/theme_graficos.png) | ![](./docs/img/theme_minimal_stats.png) | ![](./docs/img/now_playing.gif) |

<p align="center">
  <img src="./docs/img/splash.gif" width="320" alt="Tela de inicialização animada" /><br/>
  <sub>Tela de inicialização</sub>
</p>

<sub>As imagens do Now Playing foram geradas com `KALKAN_DEMO_MEDIA=1` (faixa, capa e letra fictícias).</sub>

- **Camadas**: texto, gauges radiais, barras, gráficos de linha, grade de núcleos, formas livres (polígonos, estrelas, elipses, linhas, repetição radial), imagens, capa do álbum e letra sincronizada.
- **Expressões** em placeholders e métricas: `{cpu_temp*1.8+32:.0}°F`, `ram_used_gb / ram_total_gb * 100`, com funções como `max`, `clamp` e `if`.
- **Comportamentos em qualquer camada**: condições `visible_if`, `color_rules`, animações (pulsar, piscar, girar, letreiro, surgir, deslizar), brilho e opacidade da camada.
- **Paleta**: cores nomeadas usadas como `$accent` em qualquer campo, além das cores extraídas da capa tocando.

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

Referência completa: [docs/THEMES.md](./docs/THEMES.md).

## Kalkan Studio

O Kalkan Studio é um editor visual (Tauri 2), aberto pela bandeja. O canvas é desenhado pelo mesmo motor que alimenta o display, com telemetria ao vivo: o que você vê é exatamente o que o cooler mostra.

São três telas:

- **Temas**: o que está no display agora, brilho e apagar a tela, e todos os temas em miniatura para usar, editar, duplicar, exportar (`.kalkan`) ou excluir.
- **Editar**: mover, redimensionar e selecionar vários itens na tela, com guias magnéticas, menu do botão direito e desfazer/refazer. Os conjuntos prontos (player de música, relógio, processador, placa de vídeo, rede, gota) entram como uma peça só.
- **Ajustes**: brilho, horário de descanso, orientação, troca automática de tema, modo música, letras, clima por cidade, iniciar com o Windows e sensores ao vivo.

Os dados aparecem no texto como etiquetas com nome ("Temp. do processador"), e as fontes, pelo nome. Fórmulas e ajustes técnicos ficam em "Mostrar opções avançadas". Também dá para soltar uma foto, GIF ou vídeo no editor e trocar as cores do tema inteiro com um controle.

<p align="center">
  <img src="./docs/img/studio_gallery.png" width="94%" alt="Galeria de temas do Kalkan Studio" />
</p>

<p align="center">
  <img src="./docs/img/studio_now_playing.png" width="94%" alt="Kalkan Studio editando o tema Now Playing" />
</p>

<p align="center">
  <img src="./docs/img/studio_settings.png" width="94%" alt="Troca automática de tema nos Ajustes do Kalkan Studio" />
</p>

Guia: [docs/STUDIO.md](./docs/STUDIO.md).

---

## Configuração

O `config.toml` é criado ao lado do executável. Todas as opções estão em [config.example.toml](./config.example.toml).

| Chave | Padrão | Descrição |
|---|---|---|
| `active_theme` | `"dark_hub"` | Pasta do tema em `assets/themes/` |
| `autostart` | `false` | Iniciar com o Windows (usuário atual, sem admin) |
| `[[triggers]]` | — | Gatilhos de tema: `kind = "process"`, `"condition"` ou `"hotkey"` (veja abaixo) |
| `brightness` | `80` | Brilho do painel (0–100) |
| `driver` | `"auto"` | `auto` (nativo, com a DLL do fabricante de reserva), `native` ou `dll` |
| `night_mode`, `night_from`, `night_to`, `night_brightness` | `false`, `"23:00"`, `"07:00"`, `10` | Horário de descanso (`0` = tela apagada) |
| `max_fps` | `24` | 1–30. Fundos animados custam CPU proporcional ao FPS |
| `flip_vertical` / `flip_horizontal` | `true` / `true` | Orientação (180° corresponde à montagem do Kalkan Aura LCD) |
| `music_mode` / `music_theme` | `true` / `"now_playing"` | Troca para o tema de música enquanto algo toca |
| `lyrics` | `true` | Busca letras sincronizadas no LRCLIB (envia título, artista, álbum e duração) |
| `splash` / `splash_ms` | `true` / `2600` | Tela de inicialização e sua duração |
| `gpu_backend` | `"auto"` | `auto` (D3DKMT), `nvml` (acrescenta consumo e ventoinha %, ~19 MB a mais de RAM) ou `pdh` |

```toml
[[triggers]]                 # GTA V em primeiro plano: tema de jogo
kind = "process"
process = "GTA5.exe"
foreground_only = true
theme = "orbita"
priority = 5

[[triggers]]                 # GPU quente: tema de alerta (liga após 3 s, volta após 10 s)
kind = "condition"
condition = "gpu_temp >= 80"
theme = "minimal_stats"
release_s = 10

[[triggers]]                 # F23: próximo tema ("@previous" também funciona)
kind = "hotkey"
key = "F23"
theme = "@next"
```

Linha de comando: `--theme <nome>`, `--no-tray`, `--autostart on|off`, `--preview <tema> [saida.png]`, `--record <tema> <saida.gif> [s]`, `--list-themes`, `--diagnose`, `--bench-display <auto|native|dll> [fps] [s]`, `--verbose`.

## Desempenho

Medições em um Ryzen de 16 threads com uma RTX 5060.

| Cenário | CPU total | RAM privada |
|---|---|---|
| Tema estático (relógio, telemetria) | ~0,03% | ~20 MB |
| Modo música (capa, título rolando, letra) | ~0,26% | ~20 MB |
| Fundo animado (GIF a 20 FPS) | ~0,22% | ~23 MB |

A CPU é contada em ciclos do processo inteiro. Na mesma medição, a versão 0.6.0 (que usava a `LcdComm.dll` do fabricante) gastou ~0,11% com o tema estático e ~0,89% com o animado. O protocolo obtido por engenharia reversa está documentado em [docs/PROTOCOL.md](./docs/PROTOCOL.md).

---

## Compilando

Requer [Rust](https://rustup.rs) estável 1.95 ou mais novo (toolchain MSVC no Windows). No Linux, instale também os pacotes de desenvolvimento do WebKitGTK 4.1, GTK 3 e libayatana-appindicator (`webkit2gtk-4.1 gtk3 libayatana-appindicator` no Arch; as variantes `-dev` no Debian/Ubuntu).

```bash
cargo build --release --workspace
cargo test --release -p kalkan-rs
```

O build gera `kalkan-rs` (serviço) e `kalkan-studio` (editor) em `target/release/` (`.exe` no Windows). Mantenha os dois ao lado da pasta `assets/`.

- Arquitetura: [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md)
- Mudanças por versão: [CHANGELOG.md](./CHANGELOG.md)

## Aviso

Projeto independente, sem afiliação com a Kalkan ou a GAMDIAS. Ele não inclui nem redistribui nenhum arquivo do fabricante: o driver do display é uma implementação própria do protocolo, e a `LcdComm.dll` do fabricante só serve de reserva se já estiver instalada. Use por sua conta e risco.

Distribuído sob a [licença MIT](./LICENSE).
