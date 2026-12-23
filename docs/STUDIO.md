# Kalkan Studio

O Studio é o editor visual de temas, feito em Tauri 2 (WebView2 + Rust). O canvas central é desenhado pelo **mesmo motor** que alimenta o display, usando telemetria real e passando pela conversão RGB565. O que aparece no editor é exatamente o que o painel vai mostrar.

<p align="center"><img src="img/studio.png" width="900" alt="Kalkan Studio"></p>

Há duas formas de abrir:
- pelo menu da bandeja, em **Personalizar (Kalkan Studio)…**;
- executando `kalkan-studio.exe`, que precisa estar na mesma pasta do `kalkan-rs.exe` e de `assets\`.

O Studio roda em um processo separado (~45 MB, por causa do WebView2) e só precisa ficar aberto enquanto você edita. O serviço do display continua leve.

## Layout

| Área | Função |
|---|---|
| **Temas** | Galeria com miniaturas: usar no display, editar, exportar/importar (`.kalkan`) e excluir (a pasta vai para `assets/themes/.lixeira`) |
| **Barra superior** | Escolha de tema, novo/duplicar, desfazer/refazer, encaixe, grade, zoom, status do display, **Usar no display** e **Salvar** |
| **Adicionar** | Texto, medidor, barra, gráfico, retângulo, elipse, polígono, estrela, forma livre, linha, imagem, painel, **capa**, **letra**, núcleos, floco e mandala |
| **Modelos prontos** | Grupos de camadas pré-montados: **player completo**, relógio, cards de CPU/GPU, rede, música, medidor líquido |
| **Camadas** | Lista da frente para o fundo: arraste para reordenar; os botões à direita ocultam e travam a camada |
| **Canvas** | Selecionar, mover, redimensionar e editar pontos |
| **Propriedades** | Campos do tipo da camada mais a seção **Comportamento**, comum a todas |
| **Fundo** | Tipo de fundo (incluindo **capa** desfocada), importação de mídia, desfoque, escurecimento, **troca das cores do tema inteiro**, nome do tema, fonte padrão e **paleta** (avançado) |
| **Display** | Brilho, rotação, virar a imagem, apagar a tela, **horário de descanso**, **iniciar com o Windows**, **gatilhos** (programa, condição, atalho), **modo música** e letras, tela de inicialização, disco, clima por cidade; FPS, GPU e driver nas opções avançadas |
| **Dados** | Telemetria ao vivo; clique em um nome para copiar o placeholder |

**Mostrar opções avançadas**, no fim de cada painel, revela fórmulas, paleta, cores por condição e ajustes técnicos. A escolha fica gravada.

## Edição no canvas

- **Arrastar um arquivo para a janela:** foto ou GIF vira imagem ou fundo; vídeo vira fundo; fonte fica disponível no tema.

- **Selecionar:** clique na camada; a camada sob o cursor recebe um contorno tracejado.
- **Mover:** arraste. Com **Encaixe** ligado, a camada se alinha às bordas e ao centro da tela e de outras camadas, mostrando guias magenta. Shift trava o movimento em um eixo.
- **Redimensionar:** use as 8 alças. Shift mantém a proporção. Em gauges a alça muda o raio; em textos, o tamanho da fonte.
- **Formas livres e linhas:** os pontos ciano podem ser arrastados. **Duplo clique** em um segmento adiciona um ponto; **Alt+clique** em um ponto remove.

### Atalhos

| Tecla | Ação |
|---|---|
| Setas / Shift+setas | Move 1 px / 10 px |
| Ctrl+Z / Ctrl+Y (ou Ctrl+Shift+Z) | Desfazer / refazer |
| Ctrl+C / Ctrl+V | Copiar / colar camada |
| Ctrl+D | Duplicar |
| Delete | Remover |
| `[` / `]` | Mover para trás / para frente |
| Ctrl+S | Salvar |
| Ctrl+roda do mouse | Zoom |
| Esc | Limpar seleção |

## Inspector

- **Números:** arraste o **rótulo** do campo (por exemplo, "X") para a esquerda ou direita para ajustar o valor; Shift multiplica o passo por 10.
- **Cores:** amostra, campo hex e controle de opacidade (alfa). Nomes da paleta (`$accent`) também são aceitos.
- **Degradês:** lista de paradas de cor com pré-visualização; use "+ cor" para adicionar.
- **Mostrar:** escolha um dado da lista ou "Fórmula personalizada" para usar uma **expressão** (`ram_used_gb / ram_total_gb * 100`). Detalhes em [THEMES.md](THEMES.md#expressões).
- **Texto:** clique nos chips para inserir um dado na posição do cursor.
- **Comportamento:**
  - **Aparece**, com situações prontas ou uma condição escrita à mão;
  - opacidade da camada;
  - animação e velocidade;
  - brilho e raio do brilho;
  - **cores por condição** (avançado; a primeira regra verdadeira vence).

  O botão "Rever animações" faz `t` voltar a 0 para você rever entradas e fades.

## Salvar e exibir

- **Salvar** (Ctrl+S) grava o `theme.toml` e guarda o anterior como `theme.toml.bak`. Se o tema estiver ativo, o display atualiza na hora (hot-reload).
- **Usar no display** salva, liga o Kalkan-RS se ele estiver fechado e define o tema como ativo no `config.toml`, e o serviço troca em cerca de 1 s.
- **Camadas ocultas** não aparecem na pré-visualização, mas **continuam salvas** no arquivo.

## Gatilhos

Na aba **Display**, a seção **Trocar de tema sozinho** cria regras que trocam o tema sozinhas:

| Tipo | Quando vale | Campos |
|---|---|---|
| **Programa** | Enquanto o executável estiver aberto, ou só em foco | Nomes separados por vírgula (`GTA5.exe, eldenring.exe`) |
| **Condição** | Enquanto a expressão for verdadeira | Qualquer expressão (`gpu_temp >= 80`, `hour >= 22`) |
| **Atalho** | Ao pressionar a combinação | Clique no campo e pressione as teclas (aceita F13–F24, Ctrl/Alt/Shift/Win) |

- **Prioridade:** quando mais de um gatilho de programa ou de condição vale ao mesmo tempo, vence o de maior prioridade. Esses gatilhos também ficam acima do modo música.
- **Tempos:** "Ativar após" e "Voltar após" (opções avançadas) são em segundos e evitam trocas rápidas demais.
- **Atalhos:** trocam o tema ativo, como escolher na bandeja, e podem apontar para "Próximo tema" ou "Tema anterior".
- **Escolha manual:** se você escolher um tema pela bandeja ou por atalho enquanto um gatilho vale, a sua escolha é mantida até esse gatilho terminar.

## Temas de música

<p align="center"><img src="img/studio_now_playing.png" width="900" alt="Editando o Now Playing"></p>

- **Ponto de partida:** use o modelo **Player completo**, ou as ferramentas **Capa** e **Letra**.
- **Fundo:** em **Fundo → Tipo → Capa**, o fundo passa a ser a capa desfocada.
- **Cores que seguem a música:** use `$album_vibrant`, `$album_light`, etc. No editor, essas cores mostram valores de exemplo; no display, seguem a capa tocando.
- **Sem música tocando:** abra o Studio com `KALKAN_DEMO_MEDIA=1` para ter uma faixa fictícia com capa e letra.

## Tela de inicialização

Escolha **Tela de inicialização** na lista de temas para editar a tela que aparece ao ligar o serviço (a padrão é a do Dark Hub). Duração e ativação ficam na aba **Display**.
