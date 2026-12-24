# Próximas tarefas

Leia antes o `AGENTS.md` (regras, estrutura, comandos).

## Instalação e atualização pelo launcher (23/12/2026)

- **Instalar:** a pergunta saiu da janela do operador e foi para a janelinha de abertura (nada do
  programa aparece atrás). Instalou: este Lumen fecha e abre o instalado (antes continuava o
  arquivo baixado). Os dados nunca se perdem: ficam em `~/.local/share/app.lumen.desktop`, usados
  por qualquer cópia.
- **Abrir o AppImage baixado de novo:** igual ao instalado, abre o instalado e avisa ("Esta versão já
  está instalada"); mais antigo, abre o instalado; mais novo (ou mesma versão, outro arquivo),
  pergunta se atualiza, guardando a versão de antes e o banco, com volta automática.
- **Atualização automática:** procura, botão Atualizar no cabeçalho, baixa só com o clique, confere
  assinatura e SHA-256, entra ao abrir de novo ou em "Reiniciar agora", volta sozinha se a nova não
  abrir em 2 min. 28 testes do launcher (servidor HTTP local, assinatura com a chave do RFC 8032 e
  com o `openssl`, versão nova que abre, que cai e que trava).
- **Chave criada (23/12/2026):** a pública está em `src-tauri/chave-atualizacao.pub`; a secreta, em
  `~/.config/lumen/chave-atualizacao.pem` no computador do desenvolvedor (guardar uma cópia fora
  dele) e no segredo `LUMEN_UPDATE_KEY` do GitHub. Só os pacotes feitos a partir daí procuram
  atualizações (os de antes não têm a chave).
- **Versão 0.2.0 (24/12/2026):** a tag `v0.2.0` foi publicada, mas o GitHub não rodou o workflow
  (conta bloqueada por problema de cobrança). Depois disso o workflow mudou (manda os pacotes direto
  para a Release, sem artefatos): resolvida a cobrança, a tag tem que ir para o commit com o
  workflow novo (apagar e criar de novo; nenhuma Release foi criada) e o workflow roda sozinho. É a
  primeira execução dele: conferir Linux, Windows e a Release publicada com o
  `lumen-atualizacao.json` e o `.sig`.
- **Falta conferir no programa de verdade:** a pergunta na janelinha (AppImage solto), "Agora não"
  mostrando a janela, a troca para o instalado, o aviso de "já está instalada", e uma atualização
  inteira (duas tags publicadas, ou `LUMEN_UPDATE_URL` apontando para um servidor local com um
  build de depuração e `LUMEN_UPDATE_KEY`).
- Windows: nada disso ainda (o launcher não entra lá). O .deb atualiza pelo apt, não por aqui.
- Não está no Penpot: janelinha com a pergunta, botão e painel Atualizar, cartão Programa.

## Notificações e launcher (23/12/2026)

- **Notificações:** sino no cabeçalho com o painel (celular que conecta, sai, pareia ou erra o PIN;
  tela pela rede; mídia do celular; telão na versão web; transmissão; erros; quedas). Conferido no
  navegador (modo demonstração) e com testes no Rust (servidor, repetição, guardar). Falta ver no
  programa de verdade com um celular conectando. Não está no Penpot.
- **Launcher** (`src/bin/lumen-launcher.rs`): reabre o Lumen se ele cair ou travar, com os telões
  que estavam abertos, grava o relatório e avisa nas notificações; 3 quedas em 5 min: para e
  pergunta. AppImage solto: oferece instalar (pasta pessoal + atalho no menu com o ícone) e
  remover em Configurações › Geral. Testado com testes automáticos (instalar, remover, atalho da
  pessoa intocado, reabrir após queda, parar após 3). **Falta conferir num AppImage de verdade**
  (`npx tauri build --bundles appimage`): oferta, atalho e ícone no dock do GNOME, queda de verdade
  (ex.: `kill -SEGV` no `lumen-desktop`) e travamento.
- No Windows o launcher vai junto no instalador, mas o Lumen ainda não passa a vez para ele (falta
  testar lá; a caixa "tentar de novo" também não existe lá ainda).
- O .deb fica para depois.
- Limpar, Fundo, Logo e Preto saíram do cabeçalho (pedido do usuário): Ocultar e o "⋯" do painel
  Ao vivo; a prancha 16a ainda tem os quatro no cabeçalho.

## Janela sem a moldura do sistema (23/12/2026)

- O cabeçalho do Lumen virou a barra da janela, com minimizar, maximizar e fechar
  (`WindowControls.svelte`). Conferido no Linux (GNOME, X11) com cliques de verdade: arrastar pelo
  cabeçalho, dois cliques para maximizar e voltar, os três botões, puxar a borda para mudar o
  tamanho, fechar salvando o tamanho. Não está no Penpot.
- Falta conferir: Windows e Wayland.

## Logo novo: o amanhecer (23/12/2026)

- Logo novo em todo lugar: ícones do programa (Linux e Windows), cabeçalho, assistente inicial,
  favicon, abertura animada e Android (ícone e tela de conectar; versão 0.9.3). Ainda não está no
  Penpot (prancha 00 tem o sol antigo).
- Falta conferir: o ícone no menu do sistema depois de instalar o .deb/AppImage, e no Windows.

## Tela de abertura e tamanho da janela (23/12/2026)

- A janela do operador volta com o tamanho, o lugar e o "maximizada" da última vez
  (`src-tauri/src/main_window.rs`). Conferido no Linux (X11): mudar o tamanho, fechar e abrir;
  maximizar, fechar e abrir (volta maximizada e, ao tirar do maximizado, volta ao tamanho de antes).
- Tela de abertura: uma janelinha de 600×280 no meio da tela (`splash.html`) com o logo animado, a
  lista do que está carregando (programa, tela, configurações, culto, mídia) e a barra; a janela do
  programa carrega escondida e aparece inteira quando fica pronta. Não existe no Penpot.
- Falta conferir no programa de verdade a janelinha de abertura (visual conferido só no navegador):
  que ela aparece logo, que os ✓ chegam e que some quando o programa abre.
- Falta conferir: Windows (WebView2) e Wayland (lá o sistema não diz a posição; só o tamanho volta).

## Vídeo engasgando no monitor do operador (23/12/2026)

- O usuário mandou uma gravação: o vídeo no monitor "Ao vivo" parecia voltar. Medido quadro a
  quadro contra o arquivo: a cada 15 quadros aparecia um de 0,47 s antes. A causa era o
  decodificador da NVIDIA no GStreamer (nvcodec), escolhido pela WebView num notebook com Intel +
  NVIDIA. Desligando só ele (`GST_PLUGIN_FEATURE_RANK` em `main.rs`), o defeito sumiu: o vídeo
  HEVC 1080×1920 e o H.264 de 60 quadros a 28 Mbps tocaram sem nenhum quadro velho no Lumen de
  verdade. O telão nativo (libmpv) não tinha o defeito.
- Achado no caminho e corrigido: os quadrinhos da "Linha do tempo" (Ao vivo) e as miniaturas dos
  vídeos na Mídia saíam pretos com qualquer decodificador. O WebKitGTK não desenha um `<video>`
  fora da página; agora ele entra na página com 2 px (`frameVideo` em `src/lib/media.ts`). Ao
  abrir, o Lumen refaz uma vez as miniaturas pretas ou que faltam (`repairVideoThumbs`, com
  `black_video_thumbs` no Rust). Conferido no Lumen de verdade: as 4 miniaturas da Mídia do
  usuário voltaram e a linha do tempo mostra os 8 quadros. Falta ver no Windows (WebView2), onde
  o vídeo na página não deve mudar nada.

## Fontes que voltam sozinhas (22/12/2026, noite)

- Como no OBS, as fontes deste computador ligadas (tela, janela, página do navegador, webcam)
  ficam guardadas e voltam sozinhas ao abrir o Lumen. Só sai da lista quem o operador desliga
  ("Desligar" no cartão, ou "Esquecer").
- A janela ganhou um id que não muda: vem do programa (`pc-janela-google-chrome`), não do número
  da janela no sistema. Fechou o programa: a fonte espera; abriu de novo, ela volta em até 3 s e
  as cenas que a usam continuam funcionando. A janela é achada pelo mesmo título; se o título
  mudou (navegador trocando de aba), pela janela do mesmo programa que não está minimizada.
- Na tela Cenas, a fonte guardada que ainda não voltou aparece com "esperando a janela abrir
  (volta sozinha)", "a câmera não abriu" ou "a página não abriu", com **Tentar de novo** e
  **Esquecer**. No editor de cena, a camada mostra o nome dela e "esperando voltar".
- Testado no programa de verdade (dados separados, `XDG_DATA_HOME`): tela e janela voltaram ao
  abrir, a janela com outro título foi achada pelo programa, e a janela fechada e aberta de novo
  voltou em 3 s com o mesmo id. O código do Windows (nome do .exe) compila sem avisos, mas não foi
  rodado num Windows.
- Falta conferir: webcam e página voltando ao abrir (o caminho é o mesmo do botão Ligar); uma
  fonte de janela antiga (`pc-janela-<número>`) numa cena salva antes desta versão precisa ser
  escolhida de novo uma vez.

## Fontes como no OBS, mixer e editor de cena (22/12/2026, à noite)

- **Adicionar fonte** abre a lista de tipos (Celular, Webcam ou placa de captura, Tela inteira,
  Janela, Navegador) e cada tipo abre uma janela para configurar (`AddSource.svelte`). Tela e
  janela aparecem com miniatura (`screen_thumb`). A webcam também ganhou "Desligar" no cartão.
- **Cena com qualquer fonte:** a camada de câmera pode ser uma fonte fixa (`source`) além das 3
  vagas. No editor, *Adicionar* lista todas as fontes ligadas, e a camada tem a lista **Fonte**. Os
  layouts rápidos mantêm a câmera escolhida. O app Android (0.9.2) entende e preserva a fonte fixa
  no ajuste rápido.
- **Som das páginas como no OBS:** só toca quando a página está no ar (cena no ar de uma saída que
  segue as cenas, ou no telão); trocou de cena, fica muda, com uma descida de 250 ms. Volume de 0 a
  100% salvo por página. Funciona em qualquer site e dentro de iframes (testado: áudio da página,
  YouTube embutido, Vimeo embutido).
- **Mixer de áudio** embaixo das fontes, na tela Cenas: vídeo do Lumen, música e cada página
  ligada, com volume, mudo, "no ar / fora do ar" e a luz de "tocando som". A prévia da página
  (Mexer na página e Ao vivo) tem o mesmo volume.
- **Setas no editor de cena** só mexem a camada (não passam mais o slide); Enter/Espaço num botão do
  editor também não mandam a prévia ao ar.
- **Diferente do OBS:** o volume é em %, não em dB; não há medidor de nível (o Electron não dá o
  nível do som); a janela de configurar não mostra a fonte ao vivo antes de adicionar (só a
  miniatura).

Falta conferir no `npx tauri dev`: a página trocando de som ao mudar de cena numa saída de cenas e
ao pôr no telão; a miniatura das janelas; o ajuste rápido do celular numa cena com fonte fixa.

A sugestão de lembrar as fontes e dar à janela um id fixo foi feita (seção acima).

## Tela, janela e navegador nas fontes (22/12/2026)

Cenas › Fontes › *Adicionar fonte* ganhou duas partes além de Câmera. As duas entram como mais uma
câmera (`pc-tela-…`, `pc-janela-…`, `pc-web-…`): vaga nas cenas, Ao vivo, telão nativo e web,
retornos e celular, sem nada a mais. Nada depende de programa instalado no computador.

- **Tela ou janela deste computador** (`src-tauri/src/screencap.rs`): no Linux lê a imagem direto
  do X11 (MIT-SHM; janelas pelo Composite, então podem ficar atrás de outras, mas não minimizadas);
  no Windows, BitBlt (telas) e PrintWindow (janelas). O cursor nunca aparece. As janelas do próprio
  Lumen ficam fora da lista. O JPEG sai do `crates/lumen-frames` (pacote à parte para sair otimizado
  também no desenvolvimento): só codifica quando a imagem muda, em dois núcleos, em 1280×720
  (1920×1080 no perfil completo; 15 quadros por segundo no leve). Medido aqui: uns 50 ms de
  processador por quadro em 1080p.
- **Navegador** (`src-tauri/src/browser.rs` + `src-tauri/browser/main.js`): o Electron 45.8.2 vai
  junto do Lumen (`scripts/vendor-electron.sh`, conferido pelo SHA-256 oficial) e roda escondido,
  sem janela, só enquanto alguma página está ligada. Cada página é desenhada fora da tela (1920×1080
  a 30 quadros; 1280×720 a 15 no perfil leve) e os quadros JPEG chegam por TCP local. Páginas salvas
  em `browser_sources`; cookies e logins dos sites em `<dados>/navegador`. "Mexer na página" (no
  cartão da fonte) e o Ao vivo com a página no ar têm endereço, voltar/avançar/recarregar, **Só o
  vídeo** (põe o maior vídeo da página em tela cheia dentro do quadro) e som. Clique, rodinha e
  teclado na imagem vão para a página; as teclas não passam slide. Sites não podem usar câmera,
  microfone nem localização.
- **Som do navegador:** no Linux sai pelo aparelho de Configurações › Vídeos e imagens (`PULSE_SINK`
  ao abrir o Electron; trocar o aparelho reabre as páginas sozinho). No Windows sai pelo aparelho
  padrão do sistema.

Testado: testes automáticos (captura real da tela e da janela; o Electron de verdade abrindo uma
página e mandando quadros pelo código do Lumen; um vídeo do YouTube a 25–30 quadros por segundo
com "Só o vídeo"), o código do Windows compilando para Windows, e a interface na demonstração.
Falta conferir no `npx tauri dev`:

- Ligar uma tela e uma janela (ex.: o Chrome com uma live) e pôr numa vaga de cena e no Ao vivo;
  ver o uso do processador com vídeo tocando na janela.
- Adicionar uma página (ex.: a live do YouTube), mexer nela pela prévia, "Só o vídeo", tirar o som.
- Trocar o aparelho de som com uma página tocando.
- Gerar o pacote (`npx tauri build --bundles deb,appimage`) e ver se o Electron abre de dentro do
  AppImage (a proteção do Chromium pode não funcionar ali: o Lumen tenta de novo sem ela).
- No Windows: captura de tela e de janela e o navegador.

Ficou para depois: captura no Wayland (precisa do portal de captura do sistema; hoje aparece um aviso
para entrar na sessão "GNOME no Xorg"); som do navegador no aparelho escolhido no Windows; bloqueio
de anúncios do YouTube.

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
- **Ao vivo refeita pelas pranchas 16a a 16d** (`LiveView.svelte` + `components/live/`): cabeçalho
  (tipo, título, informações, "Abrir na…", "Tirar do ar"), "Projetar de novo" embaixo e o painel da
  direita ao lado (agora visível também no Ao vivo). O centro segue o que está por cima no telão
  (`onair.ts`): Bíblia em lista (versões em botões, capítulo anterior/próximo só abre a lista),
  música/texto/apresentação em cartões, vídeo com linha do tempo (quadros tirados do próprio vídeo),
  imagem, contagem, quiz, sorteio, câmera, nada no ar e Limpar/Fundo/Logo/Preto ("Voltar para…").
  Vídeo que terminou e sumiu do telão: o centro passa para o que está embaixo.
- **Contagem com pausa e ±1 min** (comandos `countdown_pause` e `countdown_add`, no núcleo, no
  telão web, no nativo e na demonstração).
- **Diferente da prancha:** "Ao terminar" do vídeo tem *Tirar do ar*, *Parar no fim* e *Repetir*
  (a prancha tem "Voltar ao fundo", que não existe no programa; "Parar no fim" é a opção que já
  existia em Configurações › Vídeos e imagens e vale para todos os vídeos). Com mais de 6 versões
  da Bíblia, a troca de versão vira lista de escolha. Tempos no formato do programa (0:42).
- **Esperando aprovação:** a linha "Também no ar" da 16c (o que fica embaixo do que está por cima)
  ficou de fora, porque mostra a ordem das camadas ao operador.

Conferir no programa instalado (`npx tauri dev`):

- Linha do tempo do vídeo no WebKitGTK (os quadros são tirados com um `<video>` escondido) e com um
  vídeo grande (1080p, vários minutos).
- "Som sai em" do vídeo trocando o aparelho com o vídeo tocando.
- Contagem pausada num telão nativo (o número fica parado) e no celular como tela.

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
