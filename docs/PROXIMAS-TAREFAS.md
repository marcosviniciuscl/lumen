# Próximas tarefas (pedidas pelo usuário em 21/12/2026)

Leia antes o `AGENTS.md` (regras, estrutura, comandos). Cada tarefa abaixo traz o pedido como o
usuário escreveu, onde mexer e como saber que terminou. Faça uma de cada vez e confira (testes,
`npx svelte-check`, demonstração no navegador) antes de passar para a próxima. No fim, conte ao
usuário o que ficou diferente do design (`docs/design`).

Ao terminar todas, faça commit na `main` e push. O usuário pediu: "Depois de tudo faça o push".

---

## 1. Protetor de tela: em Configurações, não no menu

> "O protetor de tela coloca em configurações, não deixar no menu."

- **Confirme com o usuário numa frase o que ele chama de "protetor de tela".** O provável é o item
  **Fundos** do menu lateral (`Operator.svelte`, lista `nav`, `{ id: "backgrounds", label: "Fundos" }`
  e a view `backgrounds`, que abre `<MediaView mode="backgrounds">`). O **papel de parede** (o que o
  telão mostra quando nada está no ar) já fica em Configurações › Mídia (`settings/PageMedia.svelte`
  com `setup/WallpaperPicker.svelte`).
- Se for o Fundos:
  - tire o item do menu (`nav`);
  - leve o conteúdo para Configurações, ao lado do papel de parede. Pode ser um card "Fundos" em
    `PageMedia.svelte` que reaproveite `MediaView mode="backgrounds"`, ou uma página nova em `PAGES`
    (`src/lib/settings.ts`);
  - adicione as linhas na busca de Configurações (`SEARCH` em `settings.ts`);
  - troque os lugares que mandam para a view `backgrounds` (procure `"backgrounds"` em `Operator.svelte`
    e em `MediaView.svelte`, o `onmode`);
  - os vídeos e imagens marcados "Usar também como fundo" continuam na Mídia.
- O atalho F2 ("Fundo") da barra de cima continua; ele só troca o modo do telão.
- **Pronto quando:** o menu não tem mais o item e tudo o que ele fazia está em Configurações, achado
  também pela busca de Configurações.

## 2. Ctrl+K: busca geral, não só música

> "O ctrl + k atualmente so pesquisa musica, quero que seja mais completo e pesquise mais coisas que
> sejam uteis."

- **Hoje:** o atalho `search` (`src/lib/controls.svelte.ts`, `Ctrl+KeyK`, rótulo "Buscar música")
  e o botão da barra de cima (`Operator.svelte`, `button.search`) só abrem Músicas e dão foco na busca
  (`searchFocus++` → `SongsView`).
- **Fazer:** uma paleta de busca (janela no meio da tela, como o Ctrl+K do VS Code ou do Slack), num
  componente novo, por exemplo `components/QuickSearch.svelte`. Ela deve:
  - abrir com Ctrl+K e com o botão da barra de cima;
  - fechar com Esc;
  - ser usada só pelo teclado: ↑/↓ escolhem, Enter executa, Ctrl+Enter só deixa na prévia;
  - mostrar os resultados em grupos, nesta ordem (a Bíblia e o Próximo são o mais usado, veja
    `AGENTS.md`, "Como o usuário usa"):
    1. **Bíblia:** se o texto parece referência ("jo 3 16", "sl 23"), mostrar o versículo e projetar
       com `{ type: "show_bible", reference, version }`. A leitura da referência existe no núcleo
       (`reference.rs`); no front, veja como `BibleView.svelte` monta e confere a referência.
    2. **Músicas:** `api.searchSongs(q)`. Enter abre a música (`SongsView`) ou projeta.
    3. **Mídia:** `api.listMedia("all", q)` (confira o tipo `MediaFilter`). Vídeos, imagens e áudios.
    4. **Apresentações:** `api.listPresentations(q)`. Enter manda
       `{ type: "show_presentation", id }`.
    5. **Cenas:** as de `live.scenes`/estado (veja `ScenesView.svelte`). Enter põe na prévia ou no ar.
    6. **Ações:** as de `controls.svelte.ts` (Limpar, Logo, Preto, Próximo, …) com o atalho ao lado.
    7. **Configurações:** o índice `SEARCH` de `settings.ts`; Enter abre a página e destaca a opção
       (`sui.reveal(page, label)`, como faz o botão "Modo leve").
    8. **Telas e módulos:** "Telas", "Plugins", "Transmissão", "Interativos".
- Busca sem acento e sem maiúscula ("joao" acha "João").
- **Modo demonstração:** `mock.ts` precisa responder às mesmas consultas (já responde a
  `search_songs`, `list_media`, `list_presentations`).
- Troque o rótulo do atalho para "Buscar" e o texto do botão para "Buscar…".
- **Pronto quando:** Ctrl+K acha e projeta um versículo, uma música, um vídeo e uma apresentação, e
  abre uma configuração, tudo sem mouse.

## 3. Ícone na bandeja do sistema

> "Crie icone para ficar no sistema, atualmete não ta aparecendo icone no programa na bandeija."

- **Hoje:** não existe ícone na bandeja. O Tauri está sem a feature `tray-icon`
  (`apps/desktop/src-tauri/Cargo.toml`: `tauri = { version = "2", features = ["protocol-asset"] }`) e
  `main.rs` não cria `TrayIconBuilder`. O ícone do programa existe (sol branco em fundo roxo,
  `src-tauri/icons/`).
- **Fazer:**
  - adicione `"tray-icon"` às features do `tauri` e crie a bandeja no `setup` de `main.rs` com
    `tauri::tray::TrayIconBuilder`, ícone `app.default_window_icon()` (ou um PNG próprio de 32×32
    para a bandeja, em `icons/tray.png`);
  - menu da bandeja, em pt-BR: **Abrir o Lumen**, **Limpar telão**, **Tela preta**,
    **Próximo** / **Anterior**, **Iniciar com o computador** (marcável, tarefa 4) e **Sair**.
    Clique no ícone mostra e dá foco na janela principal;
  - fechar a janela principal: hoje fecha o programa. Avalie com o usuário se fechar deve só esconder
    (o programa segue na bandeja, telões ligados). Se sim, crie a opção em Configurações › Geral
    ("Ao fechar a janela: continuar na bandeja / sair"), com padrão "sair" para não surpreender.
- **Linux:** a bandeja usa AppIndicator. Em tempo de execução precisa de `libayatana-appindicator3-1`
  (o `-dev` já está no README para compilar). No GNOME, só aparece com a extensão
  "AppIndicator and KStatusNotifierItem Support". Escreva isso no README.
- Pacotes: confira se o `.deb` declara a dependência (`bundle.linux.deb.depends` em
  `tauri.conf.json`).
- **Pronto quando:** o ícone aparece na bandeja no Linux (KDE/XFCE, e no GNOME com a extensão) e no
  Windows, e o menu funciona.

## 4. Iniciar ao ligar o computador (Linux e Windows)

> "Coloque opção de iniciar ao ligar, tanto linux como Windows."

- **Hoje:** não existe.
- **Fazer:**
  - use o plugin oficial `tauri-plugin-autostart` (v2): Rust em `src-tauri/Cargo.toml` e `main.rs`;
    no front, `@tauri-apps/plugin-autostart` (`enable`, `disable`, `isEnabled`), ou comandos próprios
    em `config.rs`. Ele cria `~/.config/autostart/lumen.desktop` no Linux e a chave `Run` do registro
    no Windows;
  - permissão em `src-tauri/capabilities/*.json` (`autostart:default`), se usar a API do front;
  - opção em **Configurações › Geral**: "Abrir o Lumen ao ligar o computador", com padrão desligado,
    uma linha no `SEARCH`. O estado vem do sistema (`isEnabled`), não do banco;
  - argumento `--minimized` (o plugin aceita `args`): ao iniciar assim, abrir só na bandeja (precisa
    da tarefa 3) e reabrir os telões salvos;
  - no AppImage, o caminho do executável muda se o arquivo for movido: use `APPIMAGE` (variável de
    ambiente) como caminho, se existir;
  - no modo demonstração (`mock.ts`), a opção aparece desabilitada com a dica "só no programa
    instalado".
- **Pronto quando:** marcar a opção cria a entrada de início no Linux e no Windows, desmarcar
  remove, e o programa abre sozinho depois de reiniciar.

## 5. Editor de cena: cortar a fonte com os atalhos do OBS

> "Ao editar as cenas quando redimensionar permitir cortar a fonte e etc, usando os mesmos atalhos
> do OBS com alt, shift e ctrl junto com o mouse."

- **Hoje** (`components/SceneEditor.svelte`, `startDrag` e `onKey`):
  - arrastar move a camada, com encaixe nas bordas e no centro (`snap`, `SNAP = 1.2`);
  - as alças redimensionam (`handle` = n, s, e, w, ne…). Shift numa alça de canto mantém a proporção
    (o contrário do OBS);
  - setas movem 0,5% (Shift: 5%), Delete apaga, Ctrl+Z desfaz;
  - não existe corte: `Layer.fit` (`Fill`/`Fit`/`Crop`) só decide como a imagem enche a caixa.
- **Atalhos do OBS a copiar** (confira na documentação do OBS antes de fechar):
  - **arrastar alça de canto:** redimensiona mantendo a proporção (padrão);
  - **Shift + arrastar alça:** redimensiona livre (estica, sem manter a proporção). Inverta o
    comportamento atual do Shift;
  - **Alt + arrastar alça:** **corta** a fonte por aquele lado. Arrastar para dentro corta, para fora
    devolve o corte. Mostre a borda cortada em outra cor (o OBS usa verde);
  - **Ctrl + arrastar** (mover, redimensionar ou cortar): desliga o encaixe enquanto segura;
  - **Ctrl + clique:** seleciona mais de uma camada;
  - atalhos do menu Transformar do OBS: Ctrl+R (redefinir: tira o corte e volta ao tamanho padrão),
    Ctrl+F (caber na tela), Ctrl+S (esticar na tela), Ctrl+D (centralizar). Se Ctrl+S já salvar a cena
    no editor, mantenha o salvar e não use o Ctrl+S do OBS.
- **Modelo:**
  - adicione `crop` em `Layer` (`crates/lumen-core/src/scenes.rs`):
    `#[serde(default)] pub crop: Crop` com `left`, `top`, `right` e `bottom` em % da fonte (0–100)
    e `Default` zerado. Assim as cenas salvas continuam valendo;
  - espelhe em `api.ts` (tipo `Layer`) e em `scenes.ts`;
  - no Android (`Model.kt`, classe da camada, perto de `val fit`/`val mirror`), o padrão tem que ser
    igual ao do Rust (`encodeDefaults = false`);
  - escreva teste de serde no `scenes.rs` (cena antiga sem `crop` lê com corte zero).
- **Desenho:** `SceneRender.svelte` (câmera em `CameraFeed`, projeção, logo, fundo). Aplique o corte
  com um invólucro `overflow: hidden` e o conteúdo deslocado e ampliado pelo corte (ou
  `clip-path: inset(...)` mais escala). O `SceneEditor` e o `SceneRender` têm que mostrar igual. O
  ajuste rápido de cena do celular (prancha 11m, `ScenesTab`) não precisa cortar, mas não pode
  perder o corte ao salvar.
- Mostre a dica dos atalhos no editor (uma linha discreta embaixo do quadro, como a prancha 15).
- **Pronto quando:** dá para cortar uma câmera com Alt + arrastar, esticar com Shift, mover sem
  encaixe com Ctrl, e o corte aparece igual no editor, no telão e depois de reabrir o programa.

## 6. Selects mais bonitos

> "Melhore os selects, estão feios."

- **Hoje:** 35 `<select>` nativos com estilo mínimo (`src/app.css`, regras `input, select, textarea`
  e `.field select`). A lista que abre é a do sistema (GTK no Linux), clara e fora do tema escuro.
  Arquivos com mais selects: `SceneEditor` (6), `TransmissionView` (4), `setup/StepPerformance` (4),
  `settings/PagePerf` (4), `settings/PageRemote` (3), `ScreensView` (3), `SongsView`, `PageScreens`,
  `OutputsPanel` (2 cada) e outros com 1 (`grep -rn "<select" apps/desktop/src`).
- **Fazer:**
  - um componente `components/Select.svelte` com o visual do design system (prancha 00: raio,
    `--s1`/`--s2`, borda, roxo `--pr` no foco e no item escolhido, seta própria, lista escura com
    sombra). Props: `value` (bindable), `options: { value, label, hint?, disabled? }[]`,
    `placeholder`, `size` ("sm" | "md"), `disabled`;
  - teclado igual ao select nativo: Enter/Espaço abrem, ↑/↓ andam, letras pulam para o item, Esc
    fecha, Tab sai. Acessibilidade com `role="listbox"`/`option`;
  - a lista abre para cima quando não cabe embaixo e não pode ser cortada por `overflow: hidden` do
    card. Use `position: fixed` calculado ou o `popover` do HTML;
  - troque todos os `<select>`. Confira cada tela na demonstração (`npm run dev`), inclusive o
    assistente inicial e as Configurações.
  - Também vale para o `typing()` de `Operator.svelte`, que hoje reconhece `SELECT`: o componente
    novo também precisa impedir que as teclas virem atalhos enquanto está aberto.
- **Pronto quando:** não sobra `<select>` nativo (ou só onde fizer sentido, explicado) e a lista
  aberta segue o tema escuro.

---

## Ainda não testado no programa instalado (da entrega anterior)

Testado só nos testes automáticos e na demonstração no navegador. Confira no `npx tauri dev`:

- Mídia › Apresentações: Importar, arrastar um PDF/PowerPoint para a Mídia, "Salvar e projetar".
- Envio de PowerPoint/PDF por um celular de verdade (app 0.8.0): Mídia › Do celular › Apresentação.
- Bíblia com uma versão completa: Próximo passando de capítulo e de livro (ex.: Malaquias 4:6 →
  Mateus 1:1).

## Depois (o usuário deixou para mais tarde)

Biblioteca com tags e favoritos, Avisos (item "Em breve" do menu), Timer e Textos, transições,
saída para músicos. A ordem do culto existe, mas **não** deve virar o centro do programa.
