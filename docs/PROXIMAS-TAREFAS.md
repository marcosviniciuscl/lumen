# Próximas tarefas

Leia antes o `AGENTS.md` (regras, estrutura, comandos).

## Feito em 21/12/2026 (as 6 tarefas pedidas)

1. **"Fundos" saiu do menu.** Fundo da Bíblia em Configurações › Bíblia: *Sem fundo* (preto liso)
   ou uma *imagem* da Mídia, nunca vídeo (`TextStyle.bible_background`). Igual no telão web
   (`SlideView`) e no nativo (`output.rs`), com teste em `crates/lumen-render/tests/render.rs`.
   O núcleo ainda aceita `set_media_layer` (apps antigos); a interface não usa mais.
2. **Ctrl+K é uma busca geral** (`QuickSearch.svelte`): Bíblia, músicas, mídia, apresentações,
   cenas, ações, configurações e telas.
3. **Ícone na bandeja** (`src-tauri/src/tray.rs`), com a opção *Ao fechar a janela* (sair ou
   continuar na bandeja) em Configurações › Geral.
4. **Abrir ao ligar o computador** (`src-tauri/src/autostart.rs`), sem plugin, em Configurações ›
   Geral e no menu da bandeja. Abre a janela normal (não minimizado): no GNOME sem a extensão o
   ícone da bandeja não aparece, e o programa ficaria invisível.
5. **Editor de cena com os atalhos do OBS:** corte com Alt (`Layer.crop`), Shift estica livre, Ctrl
   sem guias, Ctrl + clique seleciona várias, Ctrl+R/F/S/D.
6. **Selects novos** (`Select.svelte`) no lugar dos 35 `<select>`.

## Tela Ao vivo e Bíblia (21/12/2026, à noite)

- **Bíblia como na prancha 02:** livros, capítulos e versículos lado a lado. Clicar no livro abre o
  capítulo 1; clicar no capítulo abre aquele. O capítulo no ar ganha uma bolinha vermelha. Em telas
  estreitas a lista de livros some (digitar continua funcionando). A versão continua numa lista de
  escolha, e não em botões como na prancha, porque pode haver muitas versões importadas.
- **Ao vivo: esperando o usuário aprovar as pranchas 16a a 16d no Penpot** (à direita da 02): o
  centro muda conforme o que está no ar (Bíblia em lista, música em cartões, vídeo com linha do
  tempo, apresentação, imagem, texto, contagem, quiz, sorteio, câmera, nada no ar, tela preta), com
  "Projetar de novo" embaixo. A versão que está no código (`LiveView.svelte`) o usuário achou
  confusa; refazer seguindo as pranchas depois da aprovação, exportar os PNGs para `docs/design` e
  pôr a 16 na lista de pranchas do `AGENTS.md`.

## Celular como tela e botões menores no app (21/12/2026, à noite)

- **Modo tela do celular:** ao tocar em *Ativar modo tela*, o celular cria a própria tela em Telas e
  saídas (`register_screen` no servidor). As três funções ficam sempre disponíveis no app.
- **Botões do app menores** (app 0.9.1): botão comum 44 dp, Anterior/Próximo 116 dp, Limpar/Fundo/
  Logo/Preto 40 dp, cartões do modo tela mais baixos.

Conferir no celular de verdade:

- O celular aparece em Telas e saídas assim que ativa o modo tela, com "1 aparelho conectado".
- Trocar a função no celular (Apresentação → Retorno do pregador) muda a mesma tela, sem criar outra.
- Os tamanhos novos num celular pequeno (360 dp) e num grande.

## Pilha, som e fundos da Bíblia (21/12/2026, à noite)

- **Pilha dinâmica:** o último colocado no ar fica por cima (`LiveState.stack`, `engine::restack`,
  `stack.ts`). A lista "O que está em cada nível" saiu do painel Ao vivo.
- **Saída de som:** `src-tauri/src/sound.rs` toca a música e o som do vídeo quando o telão principal
  não toca, no aparelho escolhido em Configurações › Vídeos e imagens (com *Testar o som*).
- **8 fundos prontos da Bíblia** (`scripts/fundos-biblia.py`), em Configurações › Bíblia › Prontos.
- Cartões dos Interativos com o ícone à esquerda (o botão padrão centralizava).

Conferir no programa instalado:

- **Som pelo HDMI do telão e por uma placa USB**, e trocar de aparelho com um vídeo tocando.
- **Windows:** os nomes dos aparelhos que a libmpv lista (WASAPI) e o *Testar o som*.
- **Telão na versão web com um aparelho escolhido:** o som do vídeo sai pelo programa, não pela
  WebView. Ver se fica fora de sincronia com a imagem (com o telão nativo não acontece).
- **Pilha num telão de verdade:** sorteio, vídeo por cima, sortear de novo; contagem com letra por cima.

## Modo de depuração (21/12/2026)

Configurações › Geral › *Relatar um problema*: interruptor *Modo de depuração* e *Gerar relatório*
(ver o AGENTS.md, seção Modo de depuração). Testado com o programa de verdade numa pasta de teste:
comandos de um "celular" pelo WebSocket, erro de tom, comando inválido e relatório gerado.

## Conferir no programa instalado

Testado nos testes automáticos e na demonstração no navegador; falta ver no `npx tauri dev` e nos
pacotes:

- **Relatório de erro no Windows:** a pasta, o botão *Abrir a pasta* e o *Copiar o texto*.

- **Bandeja:** o ícone e o menu no KDE/XFCE, no GNOME com a extensão AppIndicator e no Windows.
  Neste Debian com GNOME sem a extensão, o ícone não tem onde aparecer (Configurações › Geral avisa
  e fechar a janela sai do programa).
- **Abrir ao ligar:** marcar, reiniciar o computador e ver o Lumen abrir (Linux e Windows); desmarcar
  remove a entrada. Testado só o conteúdo do `.desktop` (teste em `autostart.rs`).
- **Selects no WebKitGTK:** a lista usa o `popover` do HTML (WebKitGTK 2.42 ou mais novo). Sem ele,
  abre com `position: fixed` comum.
- **Corte nas cenas** num telão de verdade, com câmera, e depois de fechar e abrir o programa.

## Ainda não testado no programa instalado (entrega anterior)

Testado só nos testes automáticos e na demonstração no navegador. Confira no `npx tauri dev`:

- Mídia › Apresentações: Importar, arrastar um PDF/PowerPoint para a Mídia, "Salvar e projetar".
- Envio de PowerPoint/PDF por um celular de verdade (app 0.8.0): Mídia › Do celular › Apresentação.
- Bíblia com uma versão completa: Próximo passando de capítulo e de livro (ex.: Malaquias 4:6 →
  Mateus 1:1).

## Depois (o usuário deixou para mais tarde)

Biblioteca com tags e favoritos, Avisos (item "Em breve" do menu), Timer e Textos, transições,
saída para músicos. A ordem do culto existe, mas **não** deve virar o centro do programa.
