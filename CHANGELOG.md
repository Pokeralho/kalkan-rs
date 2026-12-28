# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [0.9.0] — 2026-12-28

### Adicionado
- **Instalador com a cara do Kalkan-RS:** uma tela só, com **Iniciar com o Windows** já ligado, a gota da marca enchendo conforme a instalação anda e a confirmação de que o display respondeu.
- Ele **avisa quando outra cópia está aberta** (a do zip, por exemplo) e se oferece para fechá-la.
- **Remoção na mesma janela**, com a opção de guardar os temas e ajustes.
- Em português ou inglês, conforme o Windows, e legível por leitor de tela.
- Instalação silenciosa: `/AUTOSTART` e `/DESKTOP`, além de `/NOAUTOSTART` e `/NODESKTOP`.

### Alterado
- O instalador confere a própria integridade antes de copiar qualquer arquivo.

## [0.8.0] — 2026-12-25

### Adicionado
- **Instalador para Windows** (`setup.exe`), sem administrador, com **Iniciar com o Windows** já marcado. O zip continua disponível.
- **Temas novos:** Órbita, Nível e Gráficos.
- **Studio em três telas:** Temas, Editar e Ajustes. A primeira mostra o que está no display, com brilho e apagar a tela à mão.
- **Selecionar vários itens** (Shift+clique, Ctrl+A ou arrastando) para mover, duplicar, centralizar e remover juntos. Os conjuntos prontos entram como uma peça só.
- **Menu do botão direito** e botões no rodapé para centralizar, trazer para a frente, enviar para trás, duplicar e remover.
- **Dados com nome dentro do texto:** "Temp. do processador" no lugar de `{cpu_temp:.0}`. O código continua nas opções avançadas.
- **Fontes pelo nome** ("Segoe UI Bold"), em lista.
- Ícone novo no programa, na bandeja e no Studio. O `kalkan-rs.exe` não tinha ícone.

### Alterado
- **Dark Hub, Minimal, Now Playing e a tela de abertura redesenhados** na identidade nova, com números maiores. Os conjuntos prontos do Studio seguem as mesmas cores.
- Cyberpunk e Neon Shapes saíram do pacote. Quem já os tem continua com eles.
- **Uso do processador duas vezes por segundo**, e prioridade um pouco maior para o display não atrasar com o PC em 100%. O consumo continua em cerca de 1% de um núcleo.
- Um botão só, **Salvar**, quando o tema já está no display.
- O nome do tema é editado na barra superior.
- Seções secundárias ficam recolhidas, e os rótulos abreviados foram escritos por extenso.

### Corrigido
- **Temperatura:** leituras perdidas, valores impossíveis e picos isolados do sensor não aparecem mais na tela.
- O dia da semana aparecia em inglês.
- Now Playing sem duração ou sem letra mostrava "--" e um espaço vazio; agora mostra o relógio.
- Mudar um ajuste do display marcava o tema como não salvo e entrava no desfazer.

## [0.7.1] — 2026-12-23

### Segurança
- Bibliotecas `zip` (importação de temas `.kalkan`) e `cookie` atualizadas para versões sem falhas conhecidas.
- A importação de temas ignora links simbólicos dentro do pacote.

## [0.7.0] — 2026-12-23

### Adicionado
- **Driver nativo no Windows** (`driver = "auto" | "native" | "dll"`): o Kalkan-RS fala com o display direto pela porta COM, sem precisar do software oficial. A 24 fps, usou 1,7% de um núcleo, contra 12,6% com a `LcdComm.dll`, no mesmo tempo por quadro. A DLL fica só de reserva.
- **Situação do display** na primeira linha do menu da bandeja, no ícone (ponto vermelho) e no Studio, com o motivo: cabo, porta em uso por outro programa ou aparelho sem resposta.
- **Galeria de temas** no Studio, com miniaturas reais e os botões usar, editar, exportar, importar (`.kalkan`) e excluir (vai para `.lixeira`).
- **Trocar as cores do tema inteiro** com um controle e **arrastar foto, GIF ou vídeo** para a janela.
- **Horário de descanso:** brilho reduzido ou tela apagada em um intervalo do dia.
- Clima pelo nome da cidade, lista de programas abertos nos gatilhos e condições sem precisar escrever fórmulas.
- `kalkan-rs --diagnose`, um resumo para pedidos de ajuda, e `--bench-display`, que mede o envio ao display.
- Reconexão mais rápida quando o cabo é solto.

### Alterado
- O Studio mostra nomes em linguagem comum; o resto fica em "Mostrar opções avançadas".
- Na primeira execução, ou ao abrir o programa de novo, o Studio aparece.
- GPU, disco, letras e clima passam a valer sem reiniciar o serviço.
- Menos CPU no programa inteiro: ~0,22% com fundo animado (era ~0,89%) e ~0,03% com tema estático (era ~0,11%).
- Só as camadas em movimento são redesenhadas entre duas leituras de dados.
- O pacote de Linux passa a ser compilado e testado no GitHub e exige glibc 2.39 (era 2.43).
- A lista de processos só é lida quando algum gatilho ou tema a usa.

### Corrigido
- Um `config.toml` com erro era substituído pelos padrões; agora o arquivo é copiado para `config.toml.invalido` e o serviço em execução mantém as opções atuais.
- O Studio podia desfazer mudanças feitas pela bandeja enquanto estava aberto.
- O config podia ser lido pela metade durante a gravação.
- No Windows, 24 quadros por segundo configurados viravam cerca de 20.
- Fechar o Studio ou criar um tema descartava alterações sem perguntar.
- Depois de desfazer, editar o fundo não tinha efeito.
- Importar um arquivo com nome repetido apagava o anterior.
- Camadas com brilho perdiam as bordas suavizadas e as partes translúcidas (o trilho dos medidores do Dark Hub, por exemplo).
- A letra podia trocar de linha com até 1 segundo de atraso.
- No Cyberpunk, o nome da música passava por cima do título.
- `hold_s`/`release_s` com valores enormes derrubavam o serviço.

## [0.6.0] — 2026-12-06

### Adicionado
- **Versão para Linux** (x86_64, testada no CachyOS com KDE Plasma em Wayland):
  - **driver nativo** que fala o protocolo do display direto pela `/dev/ttyACM*`, sem `LcdComm.dll` e sem o software oficial;
  - telemetria por hwmon (`k10temp`, `zenpower`, `coretemp`), RAPL, NVML ou sysfs do amdgpu e `/proc/diskstats`;
  - modo música com qualquer player MPRIS (Spotify, Firefox, Chromium, VLC, mpv);
  - fundos de vídeo via `ffmpeg`;
  - bandeja via GTK/AppIndicator, iniciar com o sistema por `~/.config/autostart`, instância única por `flock`;
  - fontes do Windows usadas pelos temas trocadas por Noto, DejaVu e Liberation;
  - pacote `tar.gz` com `install.sh`/`uninstall.sh`, atalhos no menu e regra udev `70-kalkan-rs.rules`.
- Linha de comando para trocar o tema do serviço em execução: `--set-theme <pasta>`, `--next-theme` e `--previous-theme` (no Wayland, substituem os atalhos globais).

### Alterado
- O driver virou uma trait (`Panel`) com uma implementação por sistema; keep-alive, reconexão e descarte de quadros repetidos são comuns aos dois.
- "Iniciar com o Windows" aparece como "Iniciar com o sistema" no Linux.

## [0.5.0] — 2026-11-24

### Adicionado
- **Gatilhos de tema** (`[[triggers]]` no config e seção "Gatilhos" no Studio):
  - **programa:** enquanto um executável está aberto, ou só em primeiro plano;
  - **condição:** enquanto uma expressão é verdadeira, com `hold_s` e `release_s` para evitar trocas rápidas demais;
  - **atalho global:** F13–F24, combinações com Ctrl/Alt/Shift/Win e as ações `@next`/`@previous`.
- **Prioridade:** gatilhos de programa e de condição vencem o modo música, o de maior `priority` vence, e o display volta sozinho ao tema normal.
- **Escolha manual:** um tema escolhido pela bandeja ou por atalho enquanto um gatilho vale é respeitado até o gatilho terminar.
- Placeholder `{foreground_app}`, com o executável em primeiro plano.

## [0.4.0] — 2026-11-08

### Adicionado
- **Iniciar com o Windows:** opção na bandeja, no Studio (aba Display), no `config.toml` (`autostart`) e na linha de comando (`kalkan-rs --autostart on|off`).
  - Usa a chave `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`: só para o usuário atual, sem administrador.
  - A entrada sempre aponta para o executável em uso e é corrigida sozinha se a pasta mudar de lugar.

## [0.3.1] — 2026-11-08

### Corrigido
- Se o `theme.toml` sumisse por um instante (git checkout, sincronização do OneDrive, editores que salvam apagando e recriando o arquivo), o display ficava preso na tela "ERRO NO TEMA". Agora o tema atual continua na tela e o arquivo é lido de novo a cada 1 s até voltar.
- O hot-reload parava de funcionar se a pasta do tema fosse removida e recriada. Além do watcher do sistema, a pasta do tema exibido é conferida uma vez por segundo.

## [0.3.0] — 2026-11-08

### Adicionado
- **Música:**
  - capa do álbum (`album_art`), com cantos arredondados e crossfade;
  - posição/duração/progresso da faixa (`media_position_str`, `media_progress`…);
  - **letra sincronizada** (`lyrics`, via LRCLIB) no estilo karaokê, com rolagem suave.
- **Fundo `album`:** capa desfocada com crossfade. `blur` também funciona em imagens estáticas.
- **Paleta extraída da capa** (`$album_vibrant`, `$album_light`, `$album_dark`, `$album_dominant`): o tema se recolore a cada música.
- **Tema Now Playing e modo música automático** (`music_mode`, `music_theme`, `music_return_s`), com toggle na bandeja e no Studio.
- `$nome/NN`: cor da paleta com opacidade.
- `KALKAN_DEMO_MEDIA=1`: faixa fictícia para criar temas e documentação.
- **Studio:** ferramentas Capa e Letra, modelo "Player completo", fundo Capa, seção Música na aba Display.

### Alterado
- Camadas estáticas da base da pilha passam a ser rasterizadas uma única vez (até 5× menos custo por atualização).
- O letreiro (`marquee`) só pede quadros novos quando o texto realmente rola. O modo música fica em ~0,1% de CPU.
- `--preview` espera as transições terminarem antes de capturar.
- Tema padrão de uma instalação nova: Dark Hub.
- README em inglês, com versão em português (`README.pt-BR.md`).

## [0.2.0] — 2026-11-08

### Adicionado
- **Kalkan Studio** (Tauri 2): editor visual no estilo canvas. Pré-visualização pelo motor real, alças de redimensionamento, guias magnéticas, edição de pontos, camadas, desfazer/refazer, inspector, modelos prontos, paleta, abas Display e Dados.
- **Expressões** em placeholders, `metric`, `visible_if` e `color_rules`, com funções (`min`, `max`, `clamp`, `if`…) e variáveis de tempo (`t`, `hour`…).
- **Comportamentos em todas as camadas:** `visible_if`, `color_rules`, `animation` (`pulse`, `blink`, `spin`, `marquee`, `fade_in`, `slide_up`), `glow` e `layer_opacity`.
- **Novas camadas:**
  - `shape`: retângulo, elipse, polígono regular, estrela, polígono livre e linha, com degradês, rotação, repetição radial, traços extras e preenchimento guiado por métrica;
  - `cores`: grade de uso por núcleo.
- **Texto:** contorno, degradê vertical, maiúsculas e letreiro rolante.
- **Paleta do tema** (`[palette]`, `$nome`) e fonte padrão (`meta.font`).
- **Tela de inicialização Dark Hub** (`assets/splash/`), editável no Studio, com `splash` e `splash_ms` no config.
- Temas **Dark Hub** e **Neon Shapes**.
- `--record` para gravar a animação de um tema em GIF.
- **Bandeja:** submenu de FPS, abrir o Studio, aplicação ao vivo de mudanças externas no `config.toml`, lista de temas atualizada sozinha.
- Inverter e espelhar a imagem por software (`flip_vertical` / `flip_horizontal`).

### Alterado
- **GPU:** o backend padrão passou a ser D3DKMT/DXGI. A RAM do serviço caiu de ~40 MB para ~20 MB; NVML continua disponível como opção.
- **FPS** padrão de 24, configurável de 1 a 30.
- **Conversão RGB565** ~10× mais rápida (~8 µs por quadro).
- **Glow e opacidade** processam só a área ocupada pela camada.
- O driver descarta quadros idênticos ao anterior.

### Documentado
- Engenharia reversa completa do protocolo da `LcdComm.dll` em `docs/PROTOCOL.md`.

## [0.1.0] — 2026-11-08

### Adicionado
- Serviço em Rust:
  - driver via `LcdComm.dll` com triple buffer, keep-alive e reconexão;
  - telemetria (CPU, GPU, RAM, disco, rede, mídia, clima);
  - vídeo via Media Foundation;
  - GIF/WebP/APNG;
  - motor de temas TOML com hot-reload;
  - bandeja do sistema.
- Temas Cyberpunk e Minimal Clean.
