# Kalkan Studio

O Studio é o editor visual de temas, feito em Tauri 2 (WebView2 + Rust). O canvas central é desenhado pelo **mesmo motor** que alimenta o display, usando telemetria real e passando pela conversão RGB565. O que aparece no editor é exatamente o que o painel vai mostrar.

<p align="center"><img src="img/studio.png" width="900" alt="Kalkan Studio"></p>

Há duas formas de abrir:
- pelo menu da bandeja, em **Personalizar (Kalkan Studio)…**;
- executando `kalkan-studio.exe`, que precisa estar na mesma pasta do `kalkan-rs.exe` e de `assets\`.

O Studio roda em um processo separado (~45 MB, por causa do WebView2) e só precisa ficar aberto enquanto você edita. O serviço do display continua leve.

## As três telas

| Tela | Função |
|---|---|
| **Temas** | O que está no display agora, brilho e apagar a tela, e os seus temas em miniatura. Cada tema tem **Usar** e **Editar**; o botão de três pontos (ou o botão direito) duplica, exporta (`.kalkan`) e exclui (a pasta vai para `assets/themes/.lixeira`) |
| **Editar** | O editor do tema: itens à esquerda, a tela no centro e os ajustes do item à direita |
| **Ajustes** | Tela, troca automática, música, clima, geral (iniciar com o Windows, tela de abertura, disco) e sensores |

<p align="center"><img src="img/studio_gallery.png" width="900" alt="Tela Temas"></p>

**Mostrar opções avançadas**, no fim de cada painel, revela fórmulas, códigos dos dados, paleta, cores por condição e ajustes técnicos. A escolha fica gravada.

## Editar um tema

| Área | Função |
|---|---|
| **Barra superior** | Nome do tema (clique para renomear), desfazer/refazer, situação do display e **Salvar**. Se o tema não é o que está no display, aparece também **Usar no display** |
| **Adicionar item** | Conjuntos prontos (player completo, relógio, processador, placa de vídeo, rede, música, gota) e itens avulsos: texto, medidor, barra, gráfico, núcleos, capa, letra, imagem, painel e formas |
| **Itens do tema** | Lista da frente para o fundo: arraste para reordenar; os botões à direita travam e escondem o item |
| **Item** | Conteúdo e aparência do item selecionado; **Posição** e **Animação e efeitos** abrem com um clique |
| **Fundo e cores** | Tipo de fundo (cor, foto, GIF, vídeo ou a capa do álbum), escurecer, desfoque e **troca das cores do tema inteiro** |
| **Rodapé** | Centralizar, trazer para a frente, enviar para trás, duplicar e remover; **Alinhar sozinho**, **Grade** e zoom |

- **Arrastar um arquivo para a janela:** foto ou GIF vira imagem ou fundo; vídeo vira fundo; fonte fica disponível no tema.
- **Selecionar:** clique no item. Clicar no fundo abre **Fundo e cores**.
- **Selecionar vários:** Shift+clique, Ctrl+A ou arraste a partir de uma área vazia. Os itens se movem, duplicam e centralizam juntos. Um conjunto pronto já entra com tudo selecionado.
- **Mover:** arraste. Com **Alinhar sozinho** ligado, o item gruda nas bordas e no centro da tela e dos outros itens, mostrando guias. Shift trava o movimento em um eixo.
- **Redimensionar:** use as 8 alças. Shift mantém a proporção. Em medidores a alça muda o raio; em textos, o tamanho da fonte.
- **Texto:** duplo clique no item leva ao campo de texto.
- **Formas livres e linhas:** os pontos podem ser arrastados. **Duplo clique** em um segmento adiciona um ponto; **Alt+clique** em um ponto remove.
- **Botão direito:** mostra as ações do item.

### Atalhos

| Tecla | Ação |
|---|---|
| Setas / Shift+setas | Move 1 px / 10 px |
| Ctrl+Z / Ctrl+Y (ou Ctrl+Shift+Z) | Desfazer / refazer |
| Ctrl+A | Selecionar tudo |
| Shift+clique | Somar à seleção |
| Ctrl+C / Ctrl+V | Copiar / colar |
| Ctrl+D | Duplicar |
| Delete | Remover |
| `[` / `]` | Mover para trás / para frente |
| Ctrl+S | Salvar |
| Ctrl+roda do mouse | Zoom |
| Esc | Limpar seleção |

## Campos

- **Números:** arraste o **rótulo** do campo (por exemplo, "X") para a esquerda ou direita para ajustar o valor; Shift multiplica o passo por 10.
- **Cores:** amostra e controle de opacidade. Nas opções avançadas há o campo hex, que também aceita nomes da paleta (`$accent`).
- **Degradês:** lista de paradas de cor com pré-visualização; use "Adicionar cor" para incluir outra.
- **Mostrar:** escolha um dado da lista ou "Fórmula personalizada" para usar uma **expressão** (`ram_used_gb / ram_total_gb * 100`). Detalhes em [THEMES.md](THEMES.md#expressões).
- **Texto:** escreva normalmente e clique em um dado (Hora, Temp. do processador…) para inseri-lo onde está o cursor. O dado aparece como uma etiqueta; nas opções avançadas, como código (`{cpu_temp:.0}`).
- **Fonte:** lista com o nome das fontes instaladas e das que estão na pasta do tema.
- **Animação e efeitos:**
  - **Aparece**, com situações prontas ou uma condição escrita à mão;
  - opacidade do item;
  - animação e velocidade;
  - brilho e tamanho do brilho;
  - **cores por condição** (avançado; a primeira regra verdadeira vence).

  O botão "Rever animação" faz `t` voltar a 0 para você rever entradas e fades.

## Salvar e exibir

- **Salvar** (Ctrl+S) grava o `theme.toml` e guarda o anterior como `theme.toml.bak`. Se o tema estiver ativo, o display atualiza na hora (hot-reload).
- **Usar no display** (ou **Salvar e usar**) salva, liga o Kalkan-RS se ele estiver fechado e define o tema como ativo no `config.toml`, e o serviço troca em cerca de 1 s.
- **Itens escondidos** não aparecem na pré-visualização, mas **continuam salvos** no arquivo.
- Os **Ajustes** valem na hora e não fazem parte do tema: não há o que salvar.

## Troca automática

<p align="center"><img src="img/studio_settings.png" width="900" alt="Troca automática em Ajustes"></p>

Em **Ajustes → Troca automática**, crie regras que trocam o tema sozinhas:

| Tipo | Quando vale | Campos |
|---|---|---|
| **Quando um programa abrir** | Enquanto o executável estiver aberto, ou só com a janela na frente | Escolha na lista de programas abertos ou escreva os nomes separados por vírgula (`GTA5.exe, eldenring.exe`) |
| **Quando um valor passar do limite** | Enquanto a condição for verdadeira | Dado, comparação e valor; nas opções avançadas, qualquer expressão (`gpu_temp >= 80`, `hour >= 22`) |
| **Ao apertar uma tecla** | Ao pressionar a combinação | Clique no campo e pressione as teclas (aceita F13–F24, Ctrl/Alt/Shift/Win) |

- **Prioridade:** quando mais de uma regra de programa ou de valor vale ao mesmo tempo, vence a de maior prioridade. Essas regras também ficam acima do modo música.
- **Tempos:** "Ativar após" e "Voltar após" (opções avançadas) são em segundos e evitam trocas rápidas demais.
- **Atalhos:** trocam o tema ativo, como escolher na bandeja, e podem apontar para "Próximo tema" ou "Tema anterior".
- **Escolha manual:** se você escolher um tema pela bandeja ou por atalho enquanto uma regra vale, a sua escolha é mantida até ela terminar.

## Temas de música

<p align="center"><img src="img/studio_now_playing.png" width="900" alt="Editando o Now Playing"></p>

- **Ponto de partida:** use o conjunto **Player completo**, ou os itens **Capa** e **Letra**.
- **Fundo:** em **Fundo e cores → Tipo → Álbum**, o fundo passa a ser a capa desfocada.
- **Cores que seguem a música:** use `$album_vibrant`, `$album_light`, etc. No editor, essas cores mostram valores de exemplo; no display, seguem a capa tocando.
- **Sem música tocando:** abra o Studio com `KALKAN_DEMO_MEDIA=1` para ter uma faixa fictícia com capa e letra.

## Tela de abertura

Em **Ajustes → Geral**, ligue ou desligue a tela que aparece ao iniciar o serviço (a padrão é a do Dark Hub), mude a duração e clique em **Personalizar a tela de abertura** para editá-la.
