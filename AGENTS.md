# AGENTS.md: guia para agentes (e pessoas) que trabalham no Lumen

O Lumen é um programa de apresentação para igrejas (letras, Bíblia, vídeos, telões, cenas de
transmissão), parecido com o Holyrics. Tem o programa do computador e um app Android que serve de
controle remoto e de tela extra. O repositório é público, com licença MIT:
https://github.com/marcosviniciuscl/lumen

> **O que falta conferir e o que ficou para depois está em
> [`docs/PROXIMAS-TAREFAS.md`](docs/PROXIMAS-TAREFAS.md).** Comece por lá.

## Regras do projeto (leia antes de tudo)

- **Idioma:** tudo em **português do Brasil**. Isso vale para a interface, os comentários no código,
  as mensagens de erro, a documentação e as mensagens de commit. Os nomes de código (funções, tipos,
  campos) ficam em inglês.
- **Siga o design:** cada tela tem uma prancha do Penpot exportada em `docs/design/*.png`. Antes de
  criar ou mudar uma tela, abra a prancha e copie o layout, os textos e as cores. O número de cada
  prancha está na seção [Pranchas de design](#pranchas-de-design-docsdesign). O que ficar diferente
  do design deve ser dito ao usuário.
- **Bíblias com direitos autorais nunca entram no repositório.** O arquivo `biblia_13V.sql` existe só
  na máquina do desenvolvedor e está no `.gitignore`. Só as versões de domínio público vão embutidas
  (`crates/lumen-core/src/builtin.rs`).
- **Segredos nunca entram no repositório:** `apps/android/keystore.properties`, `*.jks`,
  `*.keystore` e `local.properties` (já estão no `.gitignore` do Android).
- **Sem `sudo`.** Se faltar um pacote do sistema, diga ao usuário qual comando ele deve rodar.
- Commit e push só quando o usuário pedir. As mensagens de commit são em pt-BR.
- Programa para leigos: escreva textos curtos e diretos, sem jargão. Os padrões devem funcionar
  sem configurar nada.
- Converse com o usuário em português do Brasil, inclusive nos resumos.
- Downloads de arquivos e programas: pergunte antes.
- Nunca coloque no repositório letras de música com direitos autorais (as do exemplo são de domínio
  público ou escritas para o projeto).

## Como o usuário usa o programa

- Igreja pequena (Igreja Universal). As reuniões quase nunca são planejadas com antecedência: o
  operador projeta na hora.
- O mais importante é **Bíblia e Próximo**: projetar um versículo rápido e o botão Próximo (→, o
  celular, o volume) ir sempre para o versículo seguinte, passando de capítulo. O mesmo vale para as
  músicas (Próximo passa a estrofe).
- A **ordem do culto** existe e pode ser usada por outras igrejas, mas **não** deve ser o centro do
  programa. Não exija montar o culto para projetar nada.
- Funções secundárias não ganham item próprio no menu. Exemplo: Importar PowerPoint/PDF ficou dentro
  da Mídia, como a aba Apresentações.
- Atrás do texto: só o **papel de parede** (foto, vídeo, cor) e, na Bíblia, um fundo próprio que é
  **só imagem ou nenhum** (preto liso). Vídeo atrás do versículo tira a atenção de quem lê. Não
  existe mais o item "Fundos" no menu; não o traga de volta. A Bíblia tem 8 fundos prontos, arte
  própria desenhada por `scripts/fundos-biblia.py`.
- **Pilha dinâmica:** o último colocado no ar (foto/vídeo/câmera, texto ou interativo) fica por
  cima dos outros. Exemplo do usuário: número do sorteio na tela e depois um vídeo: o vídeo cobre o
  sorteio. Fundo em loop fica sempre atrás do texto. A pilha **não aparece** na tela do operador.
- **O som sempre sai**, mesmo sem telão aberto, pelo aparelho escolhido em Configurações › Vídeos e
  imagens (alto-falante, HDMI do telão, placa da mesa de som).
- O usuário roda o programa no Linux (Debian) em casa e também em outro PC; o celular é Android.

## Estrutura

```
crates/lumen-core/      Núcleo em Rust: estado ao vivo, comandos, banco SQLite, Bíblia, músicas,
                        cenas, interativos, pareamento, perfis de desempenho
crates/lumen-server/    Servidor HTTP/WebSocket (axum), porta 7070: app Android, telas pela rede,
                        overlay do OBS, página de votação do quiz
  examples/demo.rs      Servidor de demonstração sem interface (para testar o Android)
crates/lumen-render/    Renderizador nativo dos telões HDMI (prancha 12): wgpu compõe as camadas,
                        libmpv toca os vídeos (carregada em tempo de execução, sem nada na compilação)
apps/desktop/           Programa do computador: Tauri 2 + Svelte 5 + TypeScript (Vite)
  src-tauri/src/        Lado Rust do app (comandos Tauri)
  src/lib/              Interface: api.ts, live.svelte.ts, mock.ts, components/
apps/android/           App Android em Kotlin + Jetpack Compose (pacote app.lumen.remote)
docs/design/            PNGs das pranchas do Penpot (a referência visual)
scripts/android-app.sh  Compila o APK e o copia para apps/desktop/src-tauri/android/
scripts/vendor-libmpv.sh  Põe a libmpv em apps/desktop/src-tauri/vendor/ (vai dentro dos pacotes)
scripts/fundos-biblia.py  Desenha os fundos prontos da Bíblia (src-tauri/fundos/ e src/lib/assets/fundos/)
.github/workflows/release.yml  Pacotes: AppImage e .deb (Ubuntu 22.04), .exe e .msi (Windows)
```

### Núcleo (`crates/lumen-core`)

- `engine.rs`: o `Engine` guarda o `LiveState` e aplica os `Command`.
  - `apply()` clona o estado, aplica o comando, roda as automações de cena e persiste.
  - Se o comando falhar, o estado volta ao que era antes.
  - Cada novo estado é transmitido a todas as janelas e aparelhos.
- `model.rs`: os tipos que trafegam entre as partes (`LiveState`, `ServiceItem`, `Slide`,
  `OutputConfig`…). O serde usa `snake_case`.
- `scenes.rs`: cenas por camadas, com posição em % de um quadro 1920×1080.
  - Camadas: câmera, projeção, legenda, nome, logo e fundo.
  - Câmeras ocupam vagas (`SLOTS = 3`).
  - Cada saída tem um `Bus` com prévia, no ar e transição.
  - Existem modelos prontos (`templates()`) e automações (Bíblia, música, vídeo, tela preta).
  - As cenas ficam salvas na chave `"scenes"` das configurações.
  - `Layer.crop` (`Crop`: `left`, `top`, `right`, `bottom` em % da fonte) é o corte da fonte, como
    no OBS. A caixa (`x`, `y`, `w`, `h`) é a parte que aparece; `sourceBox` em `scenes.ts` dá a
    fonte inteira. Só vai no JSON se houver corte.
- `interactive.rs`: contagem regressiva (com pausa e ±1 min: `CountdownPause`, `CountdownAdd`;
  quanto falta é `Countdown::left_ms`, espelhado por `countdownLeft` em `interactive.ts`), quiz
  (pontos de 500 a 1000 por rapidez, aplicados ao revelar) e sorteio (aleatoriedade vinda dos bytes
  de um uuid v4).
- `db.rs` e `settings.rs`: SQLite (rusqlite com `bundled`) e configurações.
- `bible.rs`, `reference.rs` e `mysql_bible.rs`:
  - leitura de referências como "jo 3 16" e "1co 13";
  - importação de .sql (formato `versoes`/`livros`/`versiculos`) e de .json.
- `song.rs`: letras com `[Verso 1]`, `[Coro]`…; uma linha em branco começa um novo slide.
  `to_slides` (músicas) separa a cifra da letra; `text_slides` (textos e avisos) não procura acordes.
- `chords.rs`: cifras. Acorde (`is_chord`), linha de acordes, tablatura, acordes entre colchetes
  (`[D]Te lou[G]varei`) e transposição mantendo as colunas. A cifra fica em `Slide::chords`
  (`ChordRow`: acordes + letra); o telão nunca a mostra. O tom do culto fica em
  `ServiceItem::song` (`SongMeta.play_key`); `SetSongKey` e `RefreshSong` sempre transpõem a partir
  da música do banco (subir e descer não desalinha). O espelho em TypeScript é
  `apps/desktop/src/lib/chords.ts` (modo demonstração e prévia do editor): mudou um, mude o outro.
- Bíblia projetada na hora (`ShowBible`): o capítulo inteiro vira o item (um versículo por slide,
  rótulo `"3:16"`, `source` `"João 3|ARC"`), reaproveitado se já está no culto. `Next`/`Prev` na
  ponta de um item da Bíblia (`bible_continue`) trocam o item pelo capítulo vizinho, passando de
  capítulo e de livro: Próximo sempre vai ao versículo seguinte. `AddBible` continua guardando só o
  trecho digitado (para preparar o culto).
- `present.rs`: apresentações (PowerPoint/PDF) guardadas na mídia (tabela `presentations`, imagens em
  `<mídia>/apresentacoes/<uuid>/`). `convert` chama LibreOffice e poppler; usado pelo app e pelo
  servidor. `ShowPresentation` projeta (item com `source` `"presentation:<id>"`, reaproveitado).
- `perf.rs`: perfis de desempenho (leve, equilibrado, completo). O espelho em TypeScript é
  `apps/desktop/src/lib/perf.ts`.
- `pairing.rs`: PIN, aparelhos autorizados e a função de cada um (`Role`: administrador, operador,
  músico, pregador, só tela). `Role::allows` diz que comandos cada função pode mandar.
- `style.rs`: estilo do texto do telão (`TextStyle`, perfis prontos). `TextStyle.bible_background`
  é o fundo dos versículos (`None` = preto liso; senão o `file` de uma imagem da mídia). Fica fora
  dos perfis prontos (`PRESET_FIELDS`). `Slide::visible_footer` decide se o rodapé aparece
  (referência do versículo, nome da música) conforme o estilo.
- Aprovação: comandos de celular que precisam do operador entram em `LiveState.pending`
  (`RequestApproval`); `ApprovePending` aplica e `RejectPending` descarta.
- Pilha dinâmica: `LiveState.stack` (`Layer`: `Media`, `Text`, `Interactive`, de baixo para cima;
  sem o campo, a ordem antiga). `engine::restack` roda depois de cada comando que põe algo no ar
  (`raise_of`): sobe a camada que entrou; fundo em loop desce para baixo de tudo; votos do quiz não
  mexem. `LiveState::above`/`layers` para os desenhos. Espelho em TypeScript: `src/lib/stack.ts`.

### Servidor (`crates/lumen-server`, porta 7070)

- WebSocket de estado e comandos para o app Android e as telas pela rede.
- Câmeras:
  - `/camera/...`: o celular envia JPEG;
  - `/camera/watch`: as janelas assistem.
- Mídia: envio de arquivos do celular e miniaturas. `POST /upload/presentation` recebe PowerPoint/PDF,
  converte (imagens), guarda e responde com a apresentação; consulta `list_presentations`.
- Quiz:
  - `/quiz`: página de votação (`quiz.html`);
  - `/quiz/state`: estado sem a resposta certa até a revelação;
  - `/quiz/qr.svg` e `/quiz/vote`.
- O app Android para instalar e atualizar (QR em Configurações › Controle remoto).
- Porteiro (`AppState::gate`): cada comando de celular passa pela função do aparelho e pelas opções
  de Controle remoto. O resultado é aplicar, pedir aprovação (`ServerMsg::Notice` avisa quem enviou)
  ou negar (`ServerMsg::Error`). A mensagem `auth` leva a função do aparelho.
- Celular no modo tela: a consulta `register_screen` (`id` fixo do aparelho, sempre `cel-…`, e a
  função) cria ou acha a tela dele em Telas e saídas (tela pela rede) e responde com ela. A função
  segue o celular; nome e ajustes do operador ficam. `Config::on_outputs` avisa o programa (evento
  `outputs`). O celular nunca mexe numa tela que não começa com `cel-`.
- Porta e mDNS vêm de `general.network` (mudou, o programa reinicia o servidor).
- Qualquer outro caminho serve a interface web (fallback `index.html`). Por isso `/overlay/letra`
  e `#/output/<id>` funcionam pelo navegador.
- O servidor fica sempre ligado. Com o controle pelo celular desligado, só atende este computador.

### Programa do computador (`apps/desktop`)

- `src/lib/api.ts`: único ponto de contato com o "backend". Tem três modos:
  - **`inTauri`**: dentro do app, chama os comandos Tauri;
  - **`inNet`**: interface servida pela porta 7070 e aberta num navegador (TV, outro PC, OBS);
  - **demonstração**: `npm run dev` num navegador comum. Usa `mock.ts`, que **reproduz a lógica do
    núcleo** em TypeScript (`applySceneCommand`, `runAutos`, `fillSlots` em `scenes.ts`;
    `applyInteractive` em `interactive.ts`). Ao mudar um comando no Rust, atualize o mock.
- Roteamento em `App.svelte`:
  - `#/output` e `#/output/<id>`: telas de saída;
  - `#/identify/<n>`: identificar monitor;
  - `/overlay/letra`: letra para o OBS;
  - qualquer outro: o operador (`Operator.svelte`).
- Telas principais (`src/lib/components`):

  | Componente | O que é | Prancha |
  |---|---|---|
  | `LiveView` | Ao vivo (a primeira tela): cabeçalho, centro conforme o que está por cima no telão (`src/lib/onair.ts`; um componente por tipo em `components/live/`) e a faixa "Projetar de novo" (`src/lib/recent.svelte.ts` guarda onde cada item parou). O painel da direita (`OutputsPanel`) fica ao lado, como nas outras telas | 16a a 16d |
  | `SongsView` | música: abas Slides, Letra, Acordes (tom do culto) e Configurar; biblioteca embaixo | 01 |
  | `SongEditor` | editar letra e cifra (prévia do que vai ao telão) | — |
  | `BibleView` | Bíblia: livros, capítulos e versículos lado a lado (lista em `src/lib/bibleBooks.ts`); clicar no livro ou no capítulo abre como se tivesse digitado; Enter ou clique projeta o versículo (`show_bible`); marca o versículo e o capítulo no ar | 02 |
  | `MediaView` | Mídia: abas Vídeos, Imagens, Áudios e Apresentações ("Usar como fundo da Bíblia" no menu de uma imagem) | — |
  | `QuickSearch` | busca geral do Ctrl+K: Bíblia, músicas, mídia, apresentações, cenas, ações, configurações, telas | — |
  | `PresentationsView`, `ImportView` | Mídia › Apresentações: lista e painel de importar | 09 |
  | `ScenesView`, `SceneEditor` | cenas | 14, 15 |
  | `InteractiveView` | interativos | 10 |
  | `TransmissionView` | transmissão | 08 |
  | `PluginsView` | plugins | 04 |
  | `ScreensView` | telas e saídas | — |
  | `settings/SettingsView` | Configurações: barra lateral, busca, gravação automática; uma `Page*.svelte` por página | 13a, 13b, 13c |
  | `setup/SetupWizard` | assistente inicial | — |

- Listas de escolha: use `components/Select.svelte` (tema escuro, teclado, abre por cima de
  diálogos com o `popover`), nunca `<select>`. Atalhos globais devem ignorar teclas vindas de
  `[role=combobox]`, como já fazem `Operator.svelte` (`typing()`), `ScenesView` e `SceneEditor`.
- Desenho das saídas:
  - **telão de apresentação em HDMI:** renderizador nativo (`src-tauri/src/native.rs` +
    `crates/lumen-render`), se `perf.native_render` (padrão ligado), houver placa de vídeo e libmpv.
    Senão, e para retornos, cenas, fundo transparente e telas pela rede, a versão web abaixo;
  - `LiveOutput` desenha cada saída na versão web;
  - **ordem das camadas:** papel de parede e logo embaixo; mídia, texto e interativo na ordem de
    `LiveState.stack` (`SlideView` com `z-index`; `output.rs` monta os grupos e `stacked` os junta);
    relógio e aviso por cima. Texto ganha o véu escuro só se houver algo embaixo dele;
  - com `cfg.scenes`, usa `SceneRender` sobre o programa do bus;
  - sem cenas, usa `SlideView` + `InteractiveScreen`.
  - **Bíblia no ar** (`slide.footer_kind === "reference"`): o fundo da Bíblia entra no lugar do
    papel de parede, da mídia e da câmera (`SlideView.svelte` e `output.rs`, `bible_mode`).
  - **As duas versões têm que ficar iguais:** `crates/lumen-render/src/output.rs` repete as medidas
    de `SlideView` e `InteractiveScreen` no quadro 1920×1080. Mudou o visual de um, mude o outro.
- `src-tauri/src`:
  - `main.rs`: comandos e janelas; fechar a janela sai do programa ou esconde na bandeja
    (`general.close_to_tray`, só se o ícone tem onde aparecer);
  - `tray.rs`: ícone e menu da bandeja (`tray-icon` do Tauri). `tray::visible` diz se o painel
    mostra o ícone (no Linux, pergunta ao D-Bus se há `org.kde.StatusNotifierWatcher`; o GNOME só
    tem com a extensão AppIndicator);
  - `autostart.rs`: abrir ao ligar o computador, sem plugin: `~/.config/autostart/lumen.desktop`
    no Linux (usa `APPIMAGE` se existir) e `reg.exe` na chave `Run` do usuário no Windows;
  - `screens.rs`: monitores e telas, mais `qr_svg`;
  - `capture.rs`: webcams e placas de captura via ffmpeg;
  - `media.rs`: biblioteca. `builtin_background` põe um fundo pronto da Bíblia na Mídia (as imagens
    vão dentro do programa com `include_bytes!`; a lista é a mesma de `src/lib/backgrounds.ts`);
  - `sound.rs`: saída de som. Dois players da libmpv sem imagem (`lumen_render::sound::Track`) tocam
    a música e o som do vídeo quando o telão principal não toca (fechado, ou na versão web com um
    aparelho escolhido: a WebView só usa o padrão). O telão nativo toca o som do próprio vídeo, no
    mesmo aparelho (`Settings.audio_device`). Sem libmpv, a interface toca (`AudioPlayer.svelte` e
    o monitor Ao vivo do operador);
  - `hardware.rs`: detecção de placa de vídeo;
  - `present.rs`: comandos das apresentações (a conversão fica em `lumen_core::present`);
  - `stream.rs`: transmissão RTMP direta via ffmpeg, entradas de áudio e detecção do NDI;
  - `debug.rs`: modo de depuração. `ui_log` (erros da tela vão ao `lumen.log`) e o relatório de
    erro (`bug_report`: grava `logs/relatorios/lumen-relatorio-*.txt`; `redact` esconde PIN,
    senhas e chaves). Com `general.debug_mode`, `config::apply_log` troca o filtro por
    `settings::DEBUG_FILTER` (todo o Lumen em `trace`, bibliotecas em `info`);
  - `config.rs`: log (`lumen.log`, nível em Desempenho e rede; `RUST_LOG` manda mais), pastas,
    placas de rede, função dos aparelhos, backup e restauração (troca o banco ao abrir de novo),
    limpeza da mídia vinda do celular e cópia automática diária;
  - `midi.rs`: MIDI no Linux lendo `/dev/snd/midiC*D*` direto (sem libasound); no Windows o front usa
    o Web MIDI;
  - `native.rs`: telões nativos. Uma thread do winit para todas as janelas (só pode haver um
    `EventLoop` por processo) e uma thread de desenho por telão, no ritmo da tela. Esc ou duplo
    clique fecham; se o nativo falhar, `screens::show` abre a versão web.
- O controle do OBS (obs-websocket 5) roda no front: `src/lib/obs.svelte.ts`.
- `modules.svelte.ts`: módulos ligáveis na tela Plugins (desligado = some do menu).
- Configurações:
  - `src/lib/settings.ts`: padrões (`DEFAULT_*`), `normalizeGeneral` (completa configurações antigas),
    páginas (`PAGES`) e o índice da busca (`SEARCH`). Configuração nova: campo com `#[serde(default)]`
    no Rust (`settings.rs`), tipo em `api.ts`, padrão em `settings.ts`, uma linha em `SEARCH` e a
    `Row` na página. A barra laranja (`changed`) compara com o padrão.
  - `components/settings/`: `Card`, `Row` (com `advanced` = só aparece com "Mostrar opções
    avançadas"), `Seg`, `PageHead`; `ui.svelte.ts` guarda a página aberta e a busca.
  - As páginas mudam `live.general` e `live.perf` direto; `SettingsView` grava 400 ms depois.
  - `src/lib/toml.ts`: o `lumen.toml` (aba Arquivo de Desempenho e rede), só o TOML que o arquivo usa.
  - `src/lib/controls.svelte.ts`: atalhos de teclado (combinações de `e.code`, ex. `Ctrl+KeyK`) e MIDI
    (`note:canal:nota`, `cc:canal:n`, `pc:canal:n`).

### App Android (`apps/android`)

- Kotlin + Compose, um único módulo `app`, pacote `app.lumen.remote`.
- Arquivos principais:
  - `LumenClient.kt`: WebSocket e envio de comandos com `cmd("tipo", "campo" to valor)`;
  - `Model.kt`: espelho dos tipos do Rust;
  - `ControlScreen.kt`: abas;
  - `LiveTab`, `CultoTab`, `BibliaTab`, `ScenesTab` e `MoreTab`: telas;
  - `ScreenMode.kt`: o celular como tela. `ScreenSetup` (em `MoreTab.kt`) pede a tela ao
    computador com `register_screen` (`ScreenPrefs.screenId`); computador antigo: usa uma tela que
    já exista com a mesma função;
  - `Ui.kt` e `Widgets.kt`: componentes;
  - `MainActivity.kt`: as teclas de volume passam slides.
- **JSON (`LumenJson`):** `snake_case`, `ignoreUnknownKeys`, `explicitNulls = false` e
  **`encodeDefaults = false`**. Por isso os valores padrão no Kotlin precisam ser **iguais** aos
  `#[serde(default)]` do Rust. Se forem diferentes, o campo não vai e o Rust assume outro valor.
- O computador é encontrado por mDNS (`_lumen._tcp`) ou pelo endereço digitado.
- **Tamanhos:** o usuário achou os botões grandes demais. Botão comum (`FlatButton`) com 44 dp,
  Anterior/Próximo com 116 dp (a prancha 11b tem 170). Não volte a aumentar.
- `versionName` fica em `app/build.gradle.kts`. O `versionCode` é automático: cresce sozinho, ou é
  fixado com `-PversionCode=N`. Aumente o `versionName` a cada entrega.

## Comandos

Rust (o `cargo` pode não estar no PATH; use `~/.cargo/bin/cargo`):

```bash
~/.cargo/bin/cargo test --workspace
```

```bash
~/.cargo/bin/cargo run -p lumen-server --example demo
```

Teste real de importação de apresentação (precisa do LibreOffice e do poppler-utils):

```bash
~/.cargo/bin/cargo test -p lumen-core present -- --include-ignored
```

Interface do computador:

```bash
cd apps/desktop && npm install && npx svelte-check
```

Demonstração no navegador, em http://localhost:1420. No Claude Code, a configuração "lumen-ui" do
`.claude/launch.json` faz o mesmo.

```bash
cd apps/desktop && npm run dev
```

O app completo:

```bash
cd apps/desktop && npx tauri dev
```

Build de produção da interface:

```bash
cd apps/desktop && npx vite build
```

Android (JDK 21 e SDK em `~/Android/Sdk`):

```bash
cd apps/android && JAVA_HOME=$(ls -d /usr/lib/jvm/*21* | head -1) ANDROID_HOME=~/Android/Sdk ./gradlew :app:compileDebugKotlin testDebugUnitTest lintDebug
```

Gerar o APK e colocá-lo junto do programa do computador (assinado se houver `keystore.properties`):

```bash
JAVA_HOME=$(ls -d /usr/lib/jvm/*21* | head -1) ANDROID_HOME=~/Android/Sdk bash scripts/android-app.sh
```

Renderizador nativo, sem janela (desenha fora da tela e confere pixels; o teste de vídeo precisa da
libmpv e do ffmpeg). Com `LUMEN_RENDER_PNG=pasta`, grava cada quadro em PNG:

```bash
~/.cargo/bin/cargo test -p lumen-render
```

Variáveis úteis no app: `LUMEN_OPEN_SCREENS=main,retorno` abre telas ao iniciar (com um monitor só,
nada abre sozinho); `LUMEN_RENDER=web` força a versão web; `LUMEN_LIBMPV=/caminho` escolhe a libmpv;
`XDG_DATA_HOME=pasta` usa outro banco (testes sem mexer nos dados de verdade).

Pacotes (a libmpv vai dentro do AppImage e do instalador do Windows; o .deb depende de `libmpv2`):

```bash
scripts/vendor-libmpv.sh linux
```

```bash
cd apps/desktop && npx tauri build --bundles deb,appimage
```

No Windows, `scripts/vendor-libmpv.sh windows` (Git Bash, com 7-Zip) e `npx tauri build`. O
workflow `Pacotes` faz tudo isso no GitHub ao publicar uma tag `v*`.

**Antes de entregar:** `cargo test --workspace` e `npx svelte-check` sem erros nem avisos. Se mexeu
no Android, rode também compile, test e lint. O lint tem 9 avisos antigos aceitos (versões de
dependências, HTTP na rede local, um recurso sem uso). Não crie avisos novos.

## Dependências externas (em tempo de execução)

- **ffmpeg:** câmeras do computador e transmissão RTMP. Pode ser trocado pela variável `LUMEN_FFMPEG`.
- **LibreOffice** (`libreoffice-impress`) e **poppler-utils:** apresentações PowerPoint/PDF (no
  computador e as enviadas pelo celular).
- **libmpv:** vídeo no telão nativo e o som (música, e o som do vídeo sem telão: `sound.rs`). Vem dentro do AppImage (`usr/lib`) e do instalador do Windows
  (`libmpv-2.dll` junto do .exe); no .deb, o apt instala. Ordem de busca em `crates/lumen-render/src/mpv.rs`.
  Sem ela, o telão usa a versão web. É GPL: os pacotes que a levam seguem a GPL (o código é MIT).
- **GStreamer** (`gstreamer1.0-plugins-good`, `-bad`, `-libav`): vídeo na WebView no Linux (versão web
  dos telões).
- **NDI Runtime:** só é detectado. O envio NDI ainda não existe.

## Como adicionar um comando novo

1. Rust: adicione a variante em `Command` (`crates/lumen-core/src/engine.rs`, com serde `tag = "type"`
   e `snake_case`). Trate em `apply()` e escreva um teste no mesmo arquivo.
2. TypeScript: adicione o tipo em `Command` (`apps/desktop/src/lib/api.ts`) e trate em `mock.ts`.
3. Android: envie com `client.send(cmd("nome_do_comando", "campo" to valor))`. Se o estado ganhou
   campos, espelhe em `Model.kt` com os mesmos padrões do Rust.
4. Campos novos no `LiveState` precisam de `#[serde(default)]`, para que estados antigos e clientes
   desatualizados continuem funcionando.

## Armadilhas conhecidas

- **Svelte 5:**
  - use `class={[...]}` em vez de `class:`;
  - não use `{@const}`, que é marcado como obsoleto (use funções ou `$derived`);
  - para copiar estado `$state`, use `$state.snapshot()` ou clone por JSON. O `structuredClone`
    falha em proxies.
  - `bind:` só aceita variável ou propriedade, não `live.general!`. Para passar a um componente que
    muda a prop, use `let general = $state(live.general!)` e `bind:general`;
  - ações (`use:`) estão obsoletas: use `{@attach ...}`.
- **TypeScript:** o alvo não tem `.at()` (es2022). Use índice.
- **CSS:** classes genéricas (`name`, `quiz`, `right`…) colidem entre componentes aninhados. Use
  prefixos (`k-quiz`, `nametag`, `side`).
- **Barras horizontais em flex:** filhos encolhem e cortam. Use `flex-shrink: 0`.
- **Demonstração no navegador:**
  - o assistente inicial cobre a tela enquanto `lumen-demo-general.setup_done` e `lumen-demo-perf`
    não existem no `localStorage`;
  - um papel de parede salvo como blob fica inválido depois de recarregar a página.
  - a Bíblia da demonstração só tem Salmos 23 e 24 e João 3 da BPM (`src/lib/demoBible.ts`, gerado do
    `bpm.tsv.gz`); importar PowerPoint/PDF não funciona (a apresentação de exemplo é em texto).
- **libmpv:** `mpv_create` falha se `LC_NUMERIC` não for "C" (o GTK põe o do português). `mpv::api()`
  ajusta isso ao carregar; não chame `setlocale(LC_ALL, ...)` depois.
- **Testes do renderizador:** o primeiro quadro de um fade tem opacidade 0. Use `Transition::Cut`.
- **wgpu 31:** `get_current_texture()` devolve o enum `CurrentSurfaceTexture`; `queue.present(frame)`;
  descritores ganharam campos novos (`apply_limit_buckets`, `texture_binding_view_dimension`).
- **Android, mensagens novas:** o servidor manda `notice` (aviso que não é erro) e `auth` com `role`.
  O estilo do texto chega em `settings.general.text`; use `Slide.visibleFooter(style)` para o rodapé.
  Quem tem a função `musician` vê a cifra do slide no ar (`Slide.chords`, `ChordCard` em `LiveTab`).
  A aba Bíblia projeta com `show_bible`; a Mídia manda PowerPoint/PDF por `uploadPresentation`
  (`Uploads.sendPresentation`) e projeta com `show_presentation`.
- **Android lint:** use `onKeyDown`/`onKeyUp` e não `dispatchKeyEvent` (RestrictedApi). Coloque
  `modifier` como primeiro parâmetro opcional dos composables.

## Modo de depuração (registro detalhado)

- Para achar um problema relatado, leia o relatório que o usuário mandar (ou o último em
  `~/.local/share/app.lumen.desktop/logs/relatorios/`) e o `lumen.log` da mesma pasta.
- Anotações de depuração usam `tracing::debug!` com um destes destinos, que dizem de onde vem a linha:
  `lumen::comando` (cada comando, tempo e resumo do estado), `lumen::rede` (celulares e telas: quem
  conectou, cada comando e o que o porteiro decidiu), `lumen::telao`, `lumen::video` (libmpv),
  `lumen::camera`, `lumen::transmissao`, `lumen::config` (o que mudou nas configurações),
  `lumen::som` (aparelhos encontrados e quem toca o som do vídeo),
  `lumen::bandeja`, `lumen::tela` (vindo da interface), `lumen::relatorio` e `lumen::falha`
  (o programa travou: o panic vai ao log com o backtrace).
- Texto caro de montar: confira antes com `tracing::enabled!(target: "...", tracing::Level::DEBUG)`.
- Nunca anote segredos: a chave da transmissão vira "(chave escondida)"; configurações passam por
  `debug::redact`/`debug::changes`.
- Na interface, `src/lib/debug.ts`: `dlog()` só anota com o modo ligado (teclas, MIDI, busca, telas,
  chamadas que falharam); `elog()` e os erros do JavaScript vão sempre. Na demonstração, só o console.

## Pranchas de design (`docs/design`)

- 00: design system (cores, tipografia, componentes).
- 01 e 02: operador (Músicas e Bíblia).
- 03: saída do projetor.
- 04: Plugins.
- 05: Telas e saídas.
- 06: retorno técnico (tela Wi-Fi/HDMI).
- 07: retorno do pregador.
- 08: Transmissão (OBS e NDI).
- 09: Importar PowerPoint/PDF.
- 10: Interativos (quiz, sorteio, contagem).
- 11a a 11m: app Android:
  - 11a: conectar;
  - 11b a 11e: abas Ao vivo, Culto, Bíblia e Mais;
  - 11f e 11g: usar como tela;
  - 11h a 11j: mídia;
  - 11k: câmera;
  - 11l: Cenas;
  - 11m: ajuste rápido de cena.
- 12: arquitetura de conexão.
- 13a a 13c: Configurações (básico, avançado e controle remoto).
- 14: Cenas e câmeras.
- 15: Editor de cena.
- 16a a 16d: Ao vivo (Bíblia, música e vídeo no ar; como cada tipo aparece no centro).

Abra o PNG correspondente antes de mexer numa tela.

## O que ainda não existe (não finja que existe)

- Plugins de terceiros (WASM/JS). A aba Desenvolver mostra só a proposta da API.
- Renderizador nativo para retorno do pregador, retorno técnico, cenas e fundo transparente (usam a
  versão web).
- NDI e Chromecast.
- Chroma key e desfoque de fundo nas cenas; medidores de áudio das fontes.
- Extras do Interativos (fundo da contagem, avisos rotativos, sorteio "presentes no culto") e do
  Importar (notas do orador, vídeo embutido).
