# AGENTS.md: guia para agentes (e pessoas) que trabalham no Lumen

O Lumen é um programa de apresentação para igrejas (letras, Bíblia, vídeos, telões, cenas com
câmera), parecido com o Holyrics. Tem o programa do computador e um app Android que serve de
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
  `*.keystore` e `local.properties` (já estão no `.gitignore` do Android), e a chave secreta das
  atualizações (`*.pem`; fica no segredo `LUMEN_UPDATE_KEY` do GitHub).
- **Sem `sudo`.** Se faltar um pacote do sistema, diga ao usuário qual comando ele deve rodar.
- Commit e push só quando o usuário pedir. As mensagens de commit são em pt-BR.
- **Versão:** a cada pacote novo entregue ao usuário, suba a versão sozinho antes de compilar
  (`scripts/versao.sh correcao`; novidade grande: `novidade`) e diga qual saiu. Não espere ele
  pedir.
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
- Atrás do texto: o **papel de parede** (foto, vídeo, cor) ou um **fundo próprio**, que é **só
  imagem ou nenhum** (preto liso). A Bíblia sempre usa o dela; músicas e textos também têm o deles,
  ligado por padrão (Configurações › Texto, "Atrás da letra": papel de parede, preto liso ou
  imagem). Vídeo atrás do texto tira a atenção de quem lê. Não existe mais o item "Fundos" no menu;
  não o traga de volta. A Bíblia tem 8 fundos prontos, arte própria desenhada por
  `scripts/fundos-biblia.py` (`BackgroundPicker.svelte` escolhe, nas duas páginas).
- **Projetado na hora** (Projetar da Mídia, clique numa música, Ctrl+K) entra no culto marcado
  `adhoc` (selo "na hora" na lista) e sai dele quando o Lumen abre num outro dia
  (`Engine::new_day`). O que foi adicionado de propósito (botão +, Adicionar ao culto) fica.
- **Pilha dinâmica:** o último colocado no ar (foto/vídeo/câmera, texto ou interativo) fica por
  cima dos outros. Exemplo do usuário: número do sorteio na tela e depois um vídeo: o vídeo cobre o
  sorteio. Fundo em loop fica sempre atrás do texto. A pilha **não aparece** na tela do operador.
- **O som sempre sai**, mesmo sem telão aberto, pelo aparelho escolhido em Configurações › Vídeos e
  imagens (alto-falante, HDMI do telão, placa da mesa de som).
- O usuário roda o programa no Linux (Debian) em casa e também em outro PC; o celular é Android.

- **Windows:** tudo o que existe no Linux vale lá também. Como cada parte funciona, como conferir e o
  que falta testar estão em [`docs/WINDOWS.md`](docs/WINDOWS.md); o que só funcionar no Linux entra
  lá no mesmo commit.

## Estrutura

```
crates/lumen-core/      Núcleo em Rust: estado ao vivo, comandos, banco SQLite, Bíblia, músicas,
                        cenas, interativos, pareamento, perfis de desempenho
crates/lumen-server/    Servidor HTTP/WebSocket (axum), porta 7070: app Android, telas pela rede,
                        página de votação do quiz
  examples/demo.rs      Servidor de demonstração sem interface (para testar o Android)
crates/lumen-render/    Renderizador nativo dos telões HDMI (prancha 12): wgpu compõe as camadas,
                        libmpv toca os vídeos (carregada em tempo de execução, sem nada na compilação)
crates/lumen-frames/    Quadros da captura de tela: `Raw` (BGRA sem compressão, para o telão) e a
                        cópia reduzida em JPEG (para as prévias); separa os JPEGs da webcam
                        (`next_jpeg`) e comprime a cópia do telão (otimizado também no
                        desenvolvimento, `[profile.dev.package.lumen-frames]`, como o lumen-render)
apps/desktop/           Programa do computador: Tauri 2 + Svelte 5 + TypeScript (Vite)
  src-tauri/src/        Lado Rust do app (comandos Tauri)
  src-tauri/browser/    O app do navegador embutido (main.js), que roda dentro do Electron
  src/lib/              Interface: api.ts, live.svelte.ts, mock.ts, components/
apps/android/           App Android em Kotlin + Jetpack Compose (pacote app.lumen.remote)
docs/design/            PNGs das pranchas do Penpot (a referência visual)
scripts/android-app.sh  Compila o APK e o copia para apps/desktop/src-tauri/android/
scripts/vendor-libmpv.sh  Põe a libmpv em apps/desktop/src-tauri/vendor/ (vai dentro dos pacotes)
scripts/vendor-electron.sh  Põe o Electron (navegador embutido) em src-tauri/vendor/<sistema>/electron/
scripts/vendor-cloudflared.sh  Põe o cloudflared (link público do quiz) em src-tauri/vendor/<sistema>/
scripts/vendor-ffmpeg.sh  Põe o ffmpeg e o poppler em src-tauri/vendor/windows/ (no Linux vêm do sistema)
scripts/testar-windows.ps1  Instala o .exe num Windows e confere abrir, cair, voltar e fechar junto
scripts/fundos-biblia.py  Desenha os fundos prontos da Bíblia (src-tauri/fundos/ e src/lib/assets/fundos/)
scripts/sons-quiz.py    Gera os sons do quiz, arte própria (src/lib/assets/sons/*.wav)
scripts/chave-atualizacao.sh  Cria a chave das atualizações automáticas (uma vez só)
scripts/assinar-atualizacao.sh  Gera e assina o lumen-atualizacao.json de uma versão (o workflow usa)
scripts/finalizar-appimage.sh  Arruma o AppImage (plugins que derrubam a tela, AppRun extraído) e o
                        recomprime no máximo do zstd (rode depois do tauri build)
scripts/versao.sh       Muda a versão em todos os arquivos (`correcao`, `novidade` ou `1.2.3`)
.github/workflows/release.yml  Pacotes: AppImage (Ubuntu 22.04) e .exe (Windows), só esses dois; com a tag,
                        publica em Releases com o JSON assinado da atualização
```

### Núcleo (`crates/lumen-core`)

- `engine.rs`: o `Engine` guarda o `LiveState` e aplica os `Command`.
  - `apply()` clona o estado, aplica o comando, roda as automações de cena e persiste.
  - Se o comando falhar, o estado volta ao que era antes.
  - Cada novo estado é transmitido a todas as janelas e aparelhos.
- `model.rs`: os tipos que trafegam entre as partes (`LiveState`, `ServiceItem`, `Slide`,
  `OutputConfig`…). O serde usa `snake_case`.
- `scenes.rs`: cenas por camadas, com posição em % de um quadro 1920×1080.
  - Camadas: câmera, projeção, legenda, nome, logo, fundo escuro e imagem.
  - **Imagem** (`LayerKind::Photo`: `file` da Mídia, `zoom`, `pan_x`/`pan_y`, `turn`, `dark`;
    caber/preencher e espelhar são os da camada). É uma camada comum: várias por cena, em qualquer
    tamanho, lugar e ordem (pedido do usuário; antes era só o fundo). As contas são as mesmas em:
    `photo_rect` (`scenes.rs`, usado pelo telão), `photoRect` em `scenes.ts` (`PhotoLayer.svelte`) e
    `photoRect` no `Model.kt`. "Usar como fundo" a põe na tela inteira, atrás de tudo, no lugar do
    fundo escuro (`isBackdrop`). "Usar em todas as cenas" (`putPhoto`) troca a de mesmo id e, se
    ela fica atrás, pula as cenas cobertas por câmera, projeção ou logo (`coversAll`). Os layouts
    rápidos mantêm as imagens atrás ou na frente como estavam: `withPhotos` e, no app, `rebuild`
    (a mesma regra). Escurecer muda a cor da imagem, não o que nela é transparente (`Draw::dimmed`,
    `brightness` no CSS). O telão deixa carregadas as imagens da cena no ar, da prévia e das
    automações (`scene_photos`).
  - **Entradas, como no OBS** (pedido do usuário; as "vagas de câmera" saíram): a camada de câmera
    mostra a entrada `source`, e a mesma entrada pode estar em várias cenas; sem ela, "escolha a
    entrada". Vagas guardadas até a 0.3.0 viram `source` ao abrir (`SceneSet::sane`). A primeira
    entrada ligada entra nas câmeras se nenhuma tem entrada (`first_input`), para as cenas prontas
    funcionarem sozinhas. `cameras_on_air` diz que fontes aparecem agora (cenas no ar + câmera no
    telão).
  - **Som de cada cena** (`SceneDef.audio`, "Som desta cena" no editor, `SceneSoundPick.svelte`):
    canais marcados ("video", "music", "quiz", "web:<página>", "pc:<programa>"). Vazio: o som fica
    como está. Com algo marcado e a cena no ar do telão principal, só o marcado sai para o público
    (`LiveState::marked`, `heard`); o técnico continua ouvindo vídeo, música e programas (a página do
    navegador tem um volume só: fora da marca, fica muda). Programa marcado entra na igreja sem
    precisar da saída marcada na mesa. `None` no `save_scene` (app antigo) mantém o que havia.
  - Cada saída tem um `Bus` com prévia, no ar e transição.
  - Existem modelos prontos (`templates()`).
  - **"Usar cenas"** (`SceneSet.on`, `Command::UseScenes`; pedido do usuário): desligado, a tela
    Cenas some do computador e do app e todo telão mostra só o que é projetado, como no Holyrics.
    Instalação nova vem desligada; quem já tinha cenas guardadas ou um telão com cenas continua com
    elas. `OutputConfig.scenes` só vale com ela ligada: confira as duas. Na interface, `useScenes`
    (`modules.svelte.ts`) também faz o telão principal seguir as cenas se nenhum seguia.
  - **Automações** (`SceneSet.rules`, `Rule`; aba em Cenas, `SceneAutos.svelte`): por saída e por
    conteúdo (`Trigger`), a cena ao entrar e o que fazer ao sair (`Leave`: ficar, voltar à de antes
    ou ir a uma escolhida). `content` (`engine.rs`) acha o conteúdo que manda: o de cima da pilha
    que tem regra. `Bus.held` guarda a cena que a automação pôs e a de antes; se o ar mostra outra,
    alguém trocou à mão e, ao sair, fica a escolha da pessoa. `SceneDef.auto` é o jeito antigo (até
    a 0.2.5, e o app velho): vira regra ao abrir e ao salvar. Espelho em `scenes.ts` (`runAutos`).
  - As cenas ficam salvas na chave `"scenes"` das configurações.
  - `Layer.crop` (`Crop`: `left`, `top`, `right`, `bottom` em % da fonte) é o corte da fonte, como
    no OBS. A caixa (`x`, `y`, `w`, `h`) é a parte que aparece; `sourceBox` em `scenes.ts` dá a
    fonte inteira. Só vai no JSON se houver corte.
- `interactive.rs`: contagem regressiva (com pausa e ±1 min: `CountdownPause`, `CountdownAdd`;
  quanto falta é `Countdown::left_ms`, espelhado por `countdownLeft` em `interactive.ts`), quiz
  (pontos de 500 a 1000 por rapidez, aplicados ao revelar) e sorteio (aleatoriedade vinda dos bytes
  de um uuid v4).
  - Quiz: `QuizLoad` abre a **sala de espera** (`Quiz.lobby`: QR, quantos estão conectados, os
    nomes e quem entrou e saiu, `feed`, últimos 12); `QuizNext` vai à primeira pergunta. Quem está
    com a página aberta chega do servidor por `QuizPresence` (participante → nome). "Faltam X de
    Y" = `Quiz::answered` (só conta quem está online).
  - Tempo de resposta padrão 40 s (`QuizDef.seconds`; o `Model.kt` do Android repete o padrão).
  - **Automático** (`QuizDef.auto`, `reveal_after` 3 s, `next_after` 10 s; `QuizAuto` troca no
    meio): quando todos responderam ou o tempo acabou, conta e revela, conta e passa (na última, o
    ranking final). O passo marcado fica em `Quiz.step` (o telão mostra "Resposta em 3");
    `Quiz::due` diz o que fazer e `Engine::tick` manda `QuizTick` (a linha "relogio" chama a cada
    `TICK_MS` = 250 ms). Qualquer botão do operador cancela o passo marcado. Espelho em
    TypeScript: `applyInteractive`/`quizDue` em `interactive.ts` (o mock roda o relógio).
  - **Sons do quiz:** `QuizCues::update` (função pura, espelho `QuizCues` em `interactive.ts`)
    olha o estado a cada volta e diz o que tocar (`Cue`): passagem na pergunta nova, plim na
    resposta, fanfarra no ranking final, pop quando alguém entra na sala de espera e o relógio
    (tique e taque, sempre alternando) a cada segundo das contagens do automático e nos últimos
    `TICK_LAST_SECS` = 10 s da pergunta. A primeira olhada só anota; quiz escondido não toca.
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
- Versículo comprido em partes (`TextStyle.bible_max_lines`, 0 = desligado): `split_verse`
  (`bible.rs`, espelho em `bible.ts`) corta em até 3, de preferência na pontuação, pela conta de
  letras por linha de `verse_chars`. As partes têm o mesmo rótulo ("3:16"; quem procura acha a
  primeira) e a referência mostra "(1/3)". Mudou a opção: `Command::RefreshBible`.
- Bíblia projetada na hora (`ShowBible`): o capítulo inteiro vira o item (um versículo por slide,
  rótulo `"3:16"`, `source` `"João 3|ARC"`), reaproveitado se já está no culto. `Next`/`Prev` na
  ponta de um item da Bíblia (`bible_continue`) trocam o item pelo capítulo vizinho, passando de
  capítulo e de livro: Próximo sempre vai ao versículo seguinte. `AddBible` continua guardando só o
  trecho digitado (para preparar o culto). A versão escolhida por último fica em
  `LiveState.bible_version` (gravada; `SetBibleVersion`) e vale em todo lugar: `ShowBible`/`AddBible`
  sem versão usam ela (ou a primeira instalada).
- **Vídeo e música que acabam saem do ar de verdade** (`Command::MediaEnded`, também do
  `Engine::tick`), e com eles o selo "NO TELÃO"/"TOCANDO". Ficam: os que repetem, o vídeo com "ficar
  no último quadro" (`general.video_end_hold`) e o que não tem duração conhecida.
- Contagem regressiva que zerou sai do telão sozinha 10 s depois (`Engine::tick`, chamado a cada
  250 ms pela linha "relogio" do `main.rs`; `general.countdown_auto_off`, ligado por padrão).
- **Queda do programa:** `Engine::save_on_air` grava o que está no ar (`OnAir`: texto, prévia, vídeo e
  música com a posição, câmera, cenas, interativo, pilha) na chave `on_air` a cada mudança. O
  launcher reabre com `LUMEN_RECOVER=<hora da queda em ms>` e `Engine::recover` põe tudo de volta
  (vídeo e música do ponto em que estavam). A câmera volta quando reconectar (`camera_back`).
- `remote.rs`: **mídia projetada direto do celular** (`Command::ShowRemote`; pedido do usuário), sem
  entrar na biblioteca. O app a entrega por HTTP (Ktor, um servidor com vários arquivos) e manda
  `:porta/caminho`. **Vídeo e música:** a libmpv os lê de lá. No estado o `file` é `celular:<id>`; quem
  abre mídia usa `remote::path`, nunca `dir.join(file)` direto. O servidor registra o endereço com o IP
  de quem mandou (`own_video`) e leva as telas pela rede até ele (`/media/celular:…` redireciona). Sem
  rede, `Follow::network` avisa (`remote::waiting`), o relógio espera (`wait_for_phone`) e o arquivo
  abre de novo de onde parou; `phone_video` (`main.rs`) avisa em 6 s e tira do ar em 40 s. Testes:
  `lumen-render/tests/phone.rs` e `phone_music.rs`. **Foto:** o telão precisa dela inteira, então o
  servidor a busca no celular (`fetch_photo`, fora do laço da conexão; o pedido seguinte cancela) e
  guarda a cópia passageira `celular-<id>.<ext>`, aceita só se chegou nesta execução (`is_temp`), 20 no
  máximo, apagada ao abrir. Nada disso volta depois de uma queda do programa.
  **Guardar cópia** (`keep_phone_media`, ligado; `lumen-server/src/keep.rs`): o computador baixa o
  arquivo uma vez e o player lê `http://127.0.0.1:…/phone/<id>` (`remote::set_local`), que entrega o
  que já chegou, espera o que está perto e busca no celular só o que está longe (índice no fim do MP4,
  avanço). Completo, entra na Mídia com o mesmo nome e tamanho, e o app passa a abrir de lá; incompleto
  é descartado. `LiveState::phone_load` leva aos players a barra cinza e o "carregando". O app põe o
  formato no fim do caminho e só fecha o servidor dele depois de 10 s sem pedidos e fora do ar.
- `lumen-server/src/usb.rs`: **câmera pelo cabo USB** (pedido do usuário, sem ancoragem). `adb reverse`
  leva a porta 47811 do celular a uma porta própria, em `127.0.0.1`, que **só** tem `/info`,
  `/camera/publish` e `/screen/video`: o servidor principal confia em quem chega por `127.0.0.1`, e o celular chegaria
  assim. Não ponha outras rotas lá. O app tenta o cabo antes do Wi-Fi e troca sozinho quando ele
  aparece. O pacote leva o `adb` (`tauri.linux.conf.json`).
- **Câmera por SRT:** o WebSocket `/camera/publish` continua sendo o registro e a autorização. O
  Lumen anuncia `"srt":true`, o app manda o formato com `"srt":true` e recebe porta e senha; o ffmpeg
  escuta (`phone_cam.rs`, `listen`) e reabre quando o celular cai. O app põe a marca de "quadro novo"
  em cada quadro. Sem porta, sem ligação ou pelo cabo, os quadros vão pelo WebSocket.
- **Câmera por WebRTC:** a outra escolha (`remote.camera_link`). O Lumen só anuncia o caminho
  escolhido (`"srt"` ou `"webrtc"`), e o app obedece. A oferta e a resposta vão pelo WebSocket;
  `lumen-server/src/rtc.rs` (str0m) junta os quadros (H.264, ou VP8 em IVF) e os entrega ao mesmo
  ffmpeg, com o tamanho fixado. Criptografia do sistema: OpenSSL no Linux, wincrypto no Windows
  (o `rust-crypto` do str0m arrastaria o aws-lc, compilado em C).
- **Celular como tela, em vídeo** (pedido do usuário, no lugar da página web): o WebSocket
  `/screen/video?id=cel-…` (`lumen-server/src/screen.rs`) leva o telão em H.264 para a função
  Apresentação. O computador diz o caminho: `cable`/`direct` (os quadros vão pelo próprio WebSocket),
  `srt` ou `webrtc` (segue `remote.camera_link`, que vale nos dois sentidos). O celular confirma cada
  quadro (`{"seen":n}`), pede um inteiro (`{"key":true}`) e avisa se o UDP não passou
  (`{"direct":true}`). No SRT cada quadro leva a marca `LMN1` e o tamanho. Sem imagem em 7 s, o app
  troca de caminho, conta o motivo (`{"problem":…}`, vai para o registro) e, por fim, abre a página,
  como as TVs. Recusa (403, 404, 409): a página, direto. Os retornos do pregador e do técnico continuam na página.
- **Controle do celular:** pelo mesmo WebSocket da imagem, o app manda `{"status":…}` a cada 2 s e
  o computador manda `{"control":…}` (`lumen-server/src/phone.rs`, comandos `phone_list` e
  `phone_control`, painel `components/PhoneControl.svelte`, no app `CameraSession.kt` e
  `Lenses.kt`). Só o operador no computador controla: não há rota de rede para isso.
- **Câmera fora da tela do app:** com a tela apagada o Compose para de recompor. Câmera, envio,
  ordens e situação vivem em `CameraSession` (dona do próprio ciclo de vida), com o
  `FilmingService` (tipo `camera`) no primeiro plano; `CameraMode.kt` só desenha. Nada do que precisa
  acontecer com a tela bloqueada pode depender de efeito do Compose. O bloqueio usa
  `DevicePolicyManager.lockNow` (só `force-lock`); a opção é `remote.screen_off` e o computador
  manda `{"dark":true,"lock":bool}`.
- **Sugestões** (`src-tauri/src/suggest.rs`, `components/Suggestions.svelte`): problema com ação,
  evento `suggestions`. Quem percebe chama `suggest::telao`/`webcam`; o disco é olhado de minuto em
  minuto. Só sugere, nunca muda nada sozinho. Próximas: "Verificar tudo", mídia, envio, computador e
  som.
- `present.rs`: apresentações (PowerPoint/PDF) guardadas na mídia (tabela `presentations`, imagens em
  `<mídia>/apresentacoes/<uuid>/`). `convert` chama LibreOffice e poppler; usado pelo app e pelo
  servidor. `ShowPresentation` projeta (item com `source` `"presentation:<id>"`, reaproveitado).
- `perf.rs`: perfis de desempenho (leve, equilibrado, completo). O espelho em TypeScript é
  `apps/desktop/src/lib/perf.ts`.
- `tools.rs`: programas de fora (ffmpeg, pdftoppm, pdftotext, soffice). `tools::program` acha a
  cópia que vai dentro do pacote (ao lado do executável) antes da do sistema; `LUMEN_<NOME>` troca.
  Programa de fora novo: chame por aqui e ponha no pacote.
- `pairing.rs`: PIN, aparelhos autorizados e a função de cada um (`Role`: administrador, operador,
  músico, pregador, só tela, só câmera). `Role::allows` diz que comandos cada função pode mandar;
  `can_send_media`, `can_send_camera` e `can_ask` (consultas), o resto. "Só câmera" manda a imagem
  e mais nada. O celular emprestado entra assim direto (`pair` com `camera: true`): só tira acesso,
  quem dá mais é o computador. O app mostra só o que a função permite (`accessOf` no `Model.kt`);
  função nova ou comando liberado: mude os dois.
  `server_id` é a identificação fixa deste Lumen (tabela `settings`): vai no `hello`, no `/info` e
  no anúncio mDNS (`id`), para o app reconhecer o computador em outra rede.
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
  Foto ou vídeo no ar não tira o texto: ele fica embaixo (`visual_air` sobe a mídia) e volta quando
  a mídia sai.

### Servidor (`crates/lumen-server`, porta 7070)

- WebSocket de estado e comandos para o app Android e as telas pela rede.
- Câmeras:
  - `/camera/publish`: o celular manda a câmera. O computador diz `{"h264":true}` ao conectar; o app
    responde com o formato (`VideoFormat`) e um quadro H.264 por mensagem. Quem abre é o programa
    (`Config::decoder`). `{"h264":false}`, app antigo ou Lumen antigo: um JPEG por mensagem;
  - `/camera/watch?id=&fps=`: as janelas assistem; `fps` limita os quadros (as prévias).
- Cópia do telão: `/screen/watch?id=<saída>` manda o que o telão nativo está mostrando (JPEG
  640×360), só para este computador (`ServerHandle::set_mirror`).
- Mídia: envio de arquivos do celular e miniaturas. `POST /upload/presentation` recebe PowerPoint/PDF,
  converte (imagens), guarda e responde com a apresentação; consulta `list_presentations`.
- Quiz (`quiz.rs`):
  - `/quiz`: página de votação (`quiz.html`: sala de espera, pergunta com "Já responderam" e as
    contagens do automático, ranking; redesenha só quando o estado muda);
  - `/quiz/state?voter=&name=`: estado sem a resposta certa até a revelação. A pergunta a cada
    1 s é a **presença** (`People`): 10 s sem perguntar = saiu (`/quiz/leave` ao fechar a página
    avisa na hora); mudou, vai ao núcleo (`QuizPresence`). No máximo 500 participantes;
  - `/quiz/vote`, `/quiz/qr.svg` e `/quiz/link` (endereço + QR para a interface; o link público,
    se ligado: `ServerHandle::set_quiz_public_url`).
  - **Porta só do quiz** (`ServerHandle::quiz_addr`, 127.0.0.1, porta sorteada,
    `quiz::public_router`): só as rotas do celular (sem `/ws`, mídia, app, QR, envio). É para onde
    o link público aponta.
- O app Android para instalar e atualizar (QR em Configurações › Controle remoto).
- Porteiro (`AppState::gate`): cada comando de celular passa pela função do aparelho e pelas opções
  de Controle remoto. O resultado é aplicar, pedir aprovação (`ServerMsg::Notice` avisa quem enviou)
  ou negar (`ServerMsg::Error`). A mensagem `auth` leva a função do aparelho e vai de novo, na hora,
  quando ela muda no computador; a câmera de quem deixou de poder filmar fecha junto.
- Celular no modo tela: a consulta `register_screen` (`id` fixo do aparelho, sempre `cel-…`, e a
  função) cria ou acha a tela dele em Telas e saídas (tela pela rede) e responde com ela. A função
  segue o celular; nome e ajustes do operador ficam. `Config::on_outputs` avisa o programa (evento
  `outputs`). O celular nunca mexe numa tela que não começa com `cel-`.
- Porta e mDNS vêm de `general.network` (mudou, o programa reinicia o servidor).
- Qualquer outro caminho serve a interface web (fallback `index.html`). Por isso `#/output/<id>`
  funciona pelo navegador.
- O servidor fica sempre ligado. Com o controle pelo celular desligado, só atende este computador.

### Programa do computador (`apps/desktop`)

- `src/lib/api.ts`: único ponto de contato com o "backend". Tem três modos:
  - **`inTauri`**: dentro do app, chama os comandos Tauri;
  - **`inNet`**: interface servida pela porta 7070 e aberta num navegador (TV, outro PC);
  - **demonstração**: `npm run dev` num navegador comum. Usa `mock.ts`, que **reproduz a lógica do
    núcleo** em TypeScript (`applySceneCommand`, `runAutos`, `firstInput` em `scenes.ts`;
    `applyInteractive` em `interactive.ts`). Ao mudar um comando no Rust, atualize o mock.
- Roteamento em `App.svelte`:
  - `#/output` e `#/output/<id>`: telas de saída;
  - `#/identify/<n>`: identificar monitor;
  - caminho `/controle` (pela porta 7070): o controle pelo navegador, para iPhone;
  - qualquer outro: o operador (`Operator.svelte`).
- **Controle pelo navegador** (`components/remote/`; pedido do usuário, sem prancha no Penpot): Ao vivo,
  Bíblia, Mídia e Cenas para quem não tem Android. Abre pelo QR "iPhone" em Controle remoto
  (`server_info`, `remote_qr`), com o mesmo PIN e as mesmas funções do app (`net.pair`, `net.auth`;
  quem decide é o porteiro do servidor). As consultas passam por `net.invoke` (`QUERIES` em `net.ts`).
  `stop.ts` é o espelho do `Stop.kt`. É HTTP: sem câmera e sem service worker, e a autorização vale
  só para aquele endereço (outra rede, ou o atalho na tela de início, pede o PIN de novo). O iPhone
  derruba a conexão calado em segundo plano: `net.wake` confere ao voltar. Campos com letra de 16 px
  ou mais, senão o Safari amplia a página. Teste com o `demo` (rode antes o `vite build`).
- Telas principais (`src/lib/components`):

  | Componente | O que é | Prancha |
  |---|---|---|
  | `LiveView` | Ao vivo (a primeira tela): cabeçalho, centro conforme o que está por cima no telão (`src/lib/onair.ts`; um componente por tipo em `components/live/`; imagem, câmera e cena sem a imagem repetida, que já está no monitor da direita) e a faixa "Continuar projeção" (`src/lib/recent.svelte.ts` guarda onde cada item parou). O painel da direita (`OutputsPanel`) fica ao lado, como nas outras telas | 16a a 16d |
  | `SongsView` | música: abas Slides, Letra, Acordes (tom do culto) e Configurar; biblioteca embaixo (um clique abre a música, duplo clique projeta). Também mostra o item do culto escolhido; foto, vídeo e áudio abrem na Mídia (`openPicked` em `Operator.svelte`, `isMediaItem`) | 01 |
  | `SongEditor` | editar letra e cifra (prévia do que vai ao telão) | — |
  | `BibleView` | Bíblia: livros, capítulos e versículos lado a lado (lista em `src/lib/bibleBooks.ts`); clicar no livro ou no capítulo abre como se tivesse digitado; Enter ou clique projeta o versículo (`show_bible`); marca o versículo e o capítulo no ar. Volta onde a pessoa parou (a não ser que um capítulo novo tenha ido ao ar) e mostra "Abertos antes" (`src/lib/bibleHistory.svelte.ts`, no localStorage) | 02 |
  | `MediaView` | Mídia: abas Vídeos, Imagens, Áudios e Apresentações ("Usar como fundo da Bíblia" no menu de uma imagem); o olho abre o Visualizar (`MediaPreview`) | — |
  | `QuickSearch` | busca geral do Ctrl+K: Bíblia, músicas, mídia, apresentações, cenas, ações, configurações, telas | — |
  | `PresentationsView`, `ImportView` | Mídia › Apresentações: lista e painel de importar | 09 |
  | `ScenesView`, `SceneEditor` | cenas; "Adicionar fonte" abre os tipos e a janela de configurar (`AddSource`); à esquerda Prévia, Transição e No ar e, embaixo, as cenas; à direita o som (`SceneMixer`: uma linha por canal em uso) e as fontes em lista curta (desligar no "⋯"; as que estão fora num aviso só). Cada cartão de cena tem a barra de som mesmo em silêncio, e o selo só quando há problema ("fora do ar", "sem saída"; regras em `channels.svelte.ts`; barra cinza = chega, mas não sai para o público). Fontes com som próprio (janela e tela) mostram barra e estado na lista (`SoundBar`). Sem prancha para o som | 14, 15 |
  | `InteractiveView` | interativos, **uma coisa por vez** (pedido do usuário; a prancha mostra tudo junto): os três cartões à esquerda, as opções do escolhido no meio, a prévia à direita (no quiz, também QR e link público); abre no que está no telão, senão nenhum escolhido (o quiz fica em `QuizPanel`: 10 modelos e o banco de 160 perguntas de `src/lib/quizbank.ts`, quiz rápido sorteado, Manual/Automático, sala de espera) | 10 (a sala de espera não tem prancha; segue o estilo da 10) |
  | `PluginsView` | plugins | 04 |
  | `ScreensView` | telas e saídas | — |
  | `settings/SettingsView` | Configurações: barra lateral, busca, gravação automática; uma `Page*.svelte` por página | 13a, 13b, 13c |
  | `setup/SetupWizard` | assistente inicial | — |

- Cabeçalho do operador: Culto, Telas, o sino das notificações e os botões da janela. Limpar,
  Fundo, Logo e Preto saíram de lá (a prancha 16a ainda os mostra): o Limpar é o "Ocultar" do
  painel Ao vivo e os outros três ficam no "⋯" ao lado dele (`OutputsPanel.svelte`); as teclas
  F1–F4 continuam, e o modo ligado aparece ao lado de "Ao vivo". "Tirar tudo" tira também o
  interativo; F2 (fundo) e F3 (logo) cobrem também as câmeras das cenas. Logo sem imagem:
  o nome da igreja, grande.
- **Barra de status** embaixo do operador (`StatusBar.svelte`; `general.status_bar`, ligada por
  padrão; não tem prancha, segue o design system): telões abertos (laranja = esperando o
  projetor, `monitors::waiting`), som (aparelho ou "Mudo"; clique liga e desliga o mudo da mídia
  no ar), celulares conectados, link do quiz só quando ligado,
  processador, bateria (só notebook) e hora. Detalhes no balão (`title`). Tudo vem de um comando
  só, `status_info` (`src-tauri/src/status.rs`), a cada 3 s com a janela à vista; os toasts e
  pedidos de aprovação sobem para não cobrir a barra.
- **Controle rápido** (`LiveDock.svelte`, pedido do usuário; não tem prancha): cartão flutuante no
  canto inferior direito em todas as telas menos o Ao vivo, com os botões principais do que está
  por cima no telão (a mesma regra do centro do Ao vivo: Anterior/Próximo/Ocultar, vídeo,
  contagem, quiz, sorteio, "Voltar para…" da cena e da tela preta) e uma linha para a música
  tocando por baixo. Entra pelo canto com os botões aparecendo um depois do outro; recolhido, vira
  a bolinha "Ao vivo" (`lumen-dock-collapsed` no `localStorage`). Fica no mesmo canto dos pedidos
  de aprovação (`.corner` em `Operator.svelte`; os pedidos ficam por cima). O nome do que está no
  ar vem de `onAirName` (`onair.ts`), o mesmo do "Voltar para…" do Ao vivo.
- Telas que usam as próprias teclas (as setas no editor de cena) chamam `ownKeys` de
  `controls.svelte.ts`: enquanto a função disser que a tecla é dela, o atalho global não roda.
- **Botão direito = as opções do item** (pedido do usuário; sem prancha, no estilo do menu ⋮ da
  Mídia): `src/lib/context.svelte.ts` + `ContextMenu.svelte`, um só na janela. Lista nova com
  opções: `oncontextmenu={(e) => openMenu(e, [...])}`; botão ⋮: `openMenuAt` com as mesmas opções.
  O menu do navegador não abre em lugar nenhum (`noBrowserMenu`), só o de copiar e colar nos campos
  de texto. O clique de fora só fecha o menu (o véu o segura): nunca projeta o que está atrás.
- Listas de escolha: use `components/Select.svelte` (tema escuro, teclado, abre por cima de
  diálogos com o `popover`), nunca `<select>`. Atalhos globais devem ignorar teclas vindas de
  `[role=combobox]`, como já fazem `Operator.svelte` (`typing()`), `ScenesView` e `SceneEditor`.
- Desenho das saídas:
  - **telão de apresentação (com ou sem cenas):** sempre o renderizador nativo
    (`src-tauri/src/native.rs` + `crates/lumen-render`), **nunca a versão web, nem como reserva**
    (pedido do usuário). Placa de vídeo: a API de Desempenho (padrão Vulkan/DirectX 12/Metal),
    depois todas (OpenGL) e por fim o desenho pelo processador (lavapipe, llvmpipe, WARP), com
    aviso no sino (`native::open_gpu`). Não abriu de jeito nenhum: aviso "Tela X não abriu" e nada
    de janela. Sem libmpv abre assim mesmo (vídeo parado). A opção "Telão HDMI nativo" saiu;
  - retornos (pregador, técnico) e telas pela rede usam a versão web: `LiveOutput` desenha cada
    saída;
  - **ordem das camadas:** papel de parede e logo embaixo; mídia, texto e interativo na ordem de
    `LiveState.stack` (`SlideView` com `z-index`; `output.rs` monta os grupos e `stacked` os junta);
    relógio por cima. Texto ganha o véu escuro só se houver algo embaixo dele;
  - com `cfg.scenes`, usa `SceneRender` sobre o programa do bus (na interface: o monitor Ao
    vivo, a tela Cenas e as telas pela rede);
  - sem cenas, usa `SlideView` + `InteractiveScreen`.
  - **Cenas no telão nativo** (`crates/lumen-render/src/output/scene.rs`): as camadas do
    `SceneRender` com as mesmas medidas (câmeras com corte, espelho e enquadramento; projeção na
    caixa; legenda; nome; logo; fundo; cantos arredondados, contorno e sombra do `box-shadow`;
    animação de entrada; fade entre cenas por cima da anterior, como o `LiveOutput`). A camada
    Projeção é a projeção inteira (`Output::projection`) desenhada numa textura; a projeção roda
    sempre, então o vídeo continua tocando (e o som) numa cena só de câmera. "Só projeção" sem
    efeito vai direto, igual ao telão sem cenas. Tela preta: nada; F2/F3: a projeção toma o telão.
    Dentro da cena a projeção não tem margem de segurança (como o `SceneRender`).
  - **Câmeras no telão nativo:** o JPEG vira os planos YUV no processador (`zune-jpeg`, sem
    converter a cor: metade do trabalho) e a cor vira RGB na placa (`gpu::YuvTex`,
    `Gpu::yuv_to_rgba`), como no OBS. Várias câmeras ao mesmo tempo (`Output::camera`), fechadas
    quando saem do ar. Imagem muito reduzida (projeção num canto) junta até 4×4 amostras por pixel
    no shader, para não serrilhar.
  - **Ritmo do telão nativo:** cada coisa anda no seu passo. `Output::render` diz quando acordar e
    `Output::idle` olha (a cada 4 ms) se chegou quadro de câmera ou de vídeo; sem novidade, não
    desenha. O vídeo nunca segura o desenho: `Player::render` só pega o quadro na hora dele
    (`BLOCK_FOR_TARGET_TIME` = 0) e o tamanho, o giro, a pausa e o mudo chegam por aviso
    (`mpv_observe_property`, `WATCHED`). Não use `get_property` no caminho do desenho: ele espera
    a libmpv, que às vezes espera o quadro que ainda não foi desenhado (0,2 s parado).
  - **Cor do vídeo:** a libmpv entrega RGB pelo caminho rápido do swscale (`sws-fast`, sem zimg,
    `format=yuv420p`), no tamanho do arquivo; a placa reduz e gira. A API de software da libmpv
    não entrega YUV, então a cor não dá para converter na placa como nas câmeras.
  - **Cópia do telão na janela (como no OBS):** `lumen_render::mirror::Mirror` desenha as mesmas
    camadas em 640×360 e lê sem esperar; `native.rs` comprime em outra thread e o servidor local
    entrega. Na interface, `ScreenCopy.svelte` mostra a cópia no monitor Ao vivo (`OutputsPanel`,
    saída escolhida por `copiedScreen`) e no "No ar" de Cenas; sem telão aberto, sem servidor ou
    com a prévia desligada, desenha o de antes (`SceneRender`/`SlideView`). Os quadros por segundo
    são os de "Prévia do telão e das câmeras" (`camera_preview_fps`; 0 ou `live_thumbnails`
    desligado = sem cópia), a mesma opção que limita o `CameraFeed` na janela do operador.
  - **Fundo próprio** (Bíblia no ar, `slide.footer_kind === "reference"`, ou música/texto com
    `text_background_on`): o fundo dele entra no lugar do papel de parede, da mídia, da câmera e do
    interativo embaixo (`SlideView.svelte` `ownBg` e `output.rs` `own_bg`). Mídia por cima do
    texto desliga o fundo próprio.
  - Saída com cenas cuja cena no ar não tem a projeção: o painel Ao vivo avisa ("A cena no ar (X)
    não mostra a projeção") com o botão para trocar para a cena "Só projeção", e o centro da tela
    Ao vivo mostra a cena (`live/LiveScene.svelte`: botões das cenas e "Voltar para o quiz"), não
    o projetado que ficou por baixo. Os dois usam a mesma regra (`sceneCover` e `projectionScene`
    em `src/lib/onair.ts`). Com o telão aberto seguindo as cenas, o monitor Ao vivo da direita
    mostra a cena no ar como o telão (`sceneOutput`), não só a projeção.
  - **As duas versões têm que ficar iguais:** `crates/lumen-render/src/output.rs` repete as medidas
    de `SlideView` e `InteractiveScreen`, e `output/scene.rs` as do `SceneRender`, no quadro
    1920×1080. Mudou o visual de um, mude o outro.
- `src-tauri/src`:
  - `main.rs`: comandos e janelas; fechar a janela sai do programa ou esconde na bandeja
    (`general.close_to_tray`, só se o ícone tem onde aparecer);
  - `main_window.rs`: a janela do operador abre com o tamanho, o lugar e o "maximizada" da última
    vez (`janela.json` na pasta de dados); se a tela onde ela estava sumiu (projetor), volta para a
    primeira. Ela carrega escondida (`"visible": false` no `tauri.conf.json`) enquanto a janelinha
    de abertura (janela `splash`, 600×280 no meio da tela: `splash.html` + `src/splash.ts`) mostra o
    logo e o que já carregou. A interface marca cada parte com `splashStep` (`src/lib/splash.ts` →
    comando `splash_step`, que repassa à janelinha) e, pronta, chama `appReady`: a janela aparece
    inteira e a janelinha fecha (`reveal`; se não vier em 20 s, aparece assim mesmo). Parte nova
    que demora ao abrir: ponha um `<li data-step>` no `splash.html` e marque com `splashStep`.
    A janela não tem a moldura do sistema (`"decorations": false`): o cabeçalho do operador é a
    barra (`data-tauri-drag-region="deep"`) e `components/WindowControls.svelte` tem minimizar,
    maximizar e fechar. Ele mesmo trata a área de arrastar: só move quando o mouse anda com o botão
    apertado e conta o duplo clique para maximizar (no Linux, o script do Tauri começa a mover no
    primeiro clique e o sistema engole o segundo). Redimensionar pelas bordas é do Tauri. O
    assistente inicial cobre a janela e tem a própria faixa de arrastar com os botões;
  - `notices.rs`: central de notificações (o sino no cabeçalho, `NotificationBell.svelte` +
    `src/lib/notices.svelte.ts`). `notices::add` guarda (últimas 200 em `avisos.json`; o mesmo aviso
    repetido em menos de 1 min vira um só, com a contagem) e manda o evento `notice` à janela do
    operador (`toast` = também o balão). `arrived`/`left` são para a tela pela rede (TV) que
    conecta e sai: avisa uma vez e só avisa a saída se não voltar em 20 s; o vai e vem de novo em
    até 10 min vai só para o sino, sem o balão (`Presence::arrive`/`leave`). **Celular que conecta e
    sai não avisa** (pedido do usuário: a barra de status já mostra quantos e quais). Hoje avisam:
    celular que pareia ou erra o PIN (`lumen_server::NetEvent`, pelo `Config::on_event`),
    tela pela rede, mídia e apresentação vindas do celular, telão que não abriu ou abriu sem a placa de vídeo, os erros que a
    interface mostra (`live.showError`) e os recados do launcher. Evento novo importante: chame
    `notices::add` (Rust) ou `notices.record` (interface);
  - `launch.rs`, `launcher_link.rs` e `bin/lumen-launcher/` (`main.rs` vigia, `install.rs`
    instalação, `update.rs` atualização): o **launcher**. São dois executáveis no mesmo pacote
    (`default-run = "lumen-desktop"`; o Tauri leva os dois nos pacotes). No Linux, compilação de
    produção, o `lumen-desktop` passa a vez ao launcher logo no começo do `main`
    (`launch::hand_off`, um `exec`); o launcher abre o Lumen com `LUMEN_LAUNCHER=endereço senha` e
    conversa por TCP local, uma linha JSON por mensagem (`ToLauncher`/`FromLauncher`; mudou o
    protocolo, mude os dois lados). No Windows é igual, mas quem instala e remove é o instalador e a
    atualização é aplicada por uma cópia do launcher fora da pasta (`update::from_outside`). O launcher fica pequeno de propósito e só usa o `launch.rs`.
    - **Vigia:** o Lumen avisa quando a tela abriu (`Ready`, de `main_window::reveal`), dá sinal de
      vida a cada 5 s com os telões abertos (`Alive`, só se a linha principal responder) e avisa
      quando o operador manda sair (`Bye`). Queda (código de erro, sinal do sistema, 60 s sem sinal
      com a tela aberta): grava `logs/relatorios/lumen-queda-*.txt` com o fim do `lumen.log`, deixa
      um recado em `avisos-do-launcher.jsonl` (o Lumen lê ao abrir; `toast` = balão quando a tela
      aparecer, `notices::show_waiting`) e reabre com `LUMEN_OPEN_SCREENS` e `LUMEN_RECOVER` (o que
      estava no ar volta); 3 quedas em 5 min: para e
      pergunta (caixa do GTK). Com o Lumen aberto, avisos vão na hora (`FromLauncher::Notice`).
    - **Instalação (AppImage solto):** a pergunta aparece na **janelinha de abertura**
      (`splash.ts`), antes da janela do operador, que espera a resposta
      (`launcher_link::asking`). Instalar **extrai** o AppImage em `~/.local/share/lumen/programa/`
      (`install::extract`: o runtime do próprio AppImage extrai, `--appimage-extract`, numa pasta ao
      lado que só no fim vai para o lugar); o instalado abre por `programa/AppRun` (sem FUSE e sem
      descomprimir a cada abertura). Grava o ícone e o atalho
      `~/.local/share/applications/lumen-desktop.desktop` (mesmo nome da janela, para o dock
      mostrar o ícone; marcado com `X-Lumen-Launcher=true`, atalho sem a marca ele não mexe) e então
      este Lumen fecha (`Switch`) e o launcher abre o instalado (`install::spawn`, sem as variáveis
      do AppImage de agora). Arquivo mais novo que o instalado (ou mesma versão e outro build,
      `install::fingerprint` anotado em `installed_build`): pergunta se atualiza; igual ou mais
      antigo: abre direto o instalado e avisa por quê (`Installer::startup`). Rodando da pasta
      instalada = `is_installed_copy` (o launcher está dentro de `programa/`). A versão instalada
      fica anotada em `launcher.json` (pasta de dados), com "Agora não", versões puladas e a
      atualização em andamento. Instalação antiga (`Lumen.AppImage` inteiro, até a 0.2.0) vale como
      instalada e vira pasta na próxima troca (`swap_in`). Remover: Configurações › Geral. Só um
      launcher por vez mexe no programa (`launcher.lock`, `install::take_lock`).
    - **Atualização automática** (só o instalado): procura um minuto depois de abrir e a
      cada 6 h (desligável em Configurações › Geral), ou no botão. Baixa o
      `lumen-atualizacao.json` da última versão em Releases (`update::MANIFEST_URL`) e a assinatura
      `.sig`, conferida com a chave pública `src-tauri/chave-atualizacao.pub` (Ed25519; vazia = não
      procura). HTTPS pela libsoup e a assinatura pela nettle, que já vão dentro do AppImage. Achou:
      notificação e o botão **Atualizar** no cabeçalho (`UpdateButton.svelte`, estado em
      `src/lib/launcher.svelte.ts`). Nada é baixado sem a pessoa apertar Baixar; o arquivo é
      conferido pelo SHA-256 do JSON assinado. A versão baixada entra ao abrir de novo ou em
      "Reiniciar agora" (a versão baixada já fica extraída em `Lumen-<versão>/`): o launcher da
      versão de agora copia o banco (`copias-antes-de-atualizar/`, as 3 últimas), guarda o programa
      como `programa.anterior/`, põe a nova no lugar, abre e espera ela abrir a tela (o launcher
      novo tira o `pending`). Não abriu em 2 min ou caiu antes: volta o programa e o banco, marca a versão como
      falha (nunca mais oferecida), abre a anterior e avisa. Trocar pelo arquivo baixado usa a mesma
      proteção. `LUMEN_UPDATE_URL` troca o endereço do JSON; `LUMEN_UPDATE_KEY` troca a chave (só no
      desenvolvimento);
  - `webview_guard.rs`: proteção das telas. No Linux cada janela é desenhada por um processo do
    WebKit à parte; se ele cai (sinal `web-process-terminated`) a página abre de novo sozinha e
    avisa; duas quedas em 1 min abrem a janela sem vídeo nem som na tela (`ui_recovery`,
    `src/lib/recovery.svelte.ts`: `SlideView`, `BgLayer`, `AudioPlayer` e as miniaturas
    respeitam) até fechar o Lumen. A página dá sinal a cada 3 s (`ui_alive`); 30 s sem sinal com a
    janela à vista = travou: o vigia fecha o processo dela, o que cai no caso anterior. Se a tela
    do operador ficar 45 s sem sinal, o sinal de vida para o launcher para (`main_page_ok`) e ele
    reabre o Lumen. Mídia nova na tela (`<video>`, `<audio>`): respeite `recovery.safe`;
  - `tray.rs`: ícone e menu da bandeja (`tray-icon` do Tauri). `tray::visible` diz se o painel
    mostra o ícone (no Linux, pergunta ao D-Bus se há `org.kde.StatusNotifierWatcher`; o GNOME só
    tem com a extensão AppIndicator);
  - `awake.rs`: com o Lumen aberto, a tela não apaga e o computador não dorme
    (`keep_screen_on`, `keep_awake` em Configurações › Geral, ligados por padrão). Linux: no GNOME,
    `org.gnome.SessionManager.Inhibit` pelo D-Bus com o id `lumen-desktop` (o pedido do GTK saía
    sem nome, "[Invalid UTF-8]"); fora dele, o do GTK (`gtk_application_inhibit`, portal); Windows:
    `SetThreadExecutionState` na linha principal. Aplicado ao abrir e em `set_general`; o sistema
    esquece o pedido quando o Lumen fecha. A tampa do notebook continua suspendendo;
  - `autostart.rs`: abrir ao ligar o computador, sem plugin: `~/.config/autostart/lumen.desktop`
    no Linux (usa `APPIMAGE` se existir) e `reg.exe` na chave `Run` do usuário no Windows;
  - `screens.rs`: monitores e telas, mais `qr_svg`. A janela do telão nasce escondida e só aparece
    já no monitor dela (`open_window`);
  - `monitors.rs`: **vigia de monitores** (thread "monitores", a cada 1 s, depois que a janela do
    operador apareceu e o assistente terminou). Projetor que sai: o telão dele fecha na hora (o
    sistema o levaria para a tela do operador) e fica esperando; que volta, ou é ligado depois de o
    Lumen abrir: o telão abre nele ("Abrir ao iniciar" ou esperando). Telão principal sem o monitor
    dele adota um monitor novo que não é o do operador nem de outra tela (projetor de outro nome) e
    o guarda em Telas e saídas. Monitor que mudou de lugar ou janela fora do monitor dela (2
    conferências seguidas): volta. **A lista de monitores não basta:** o projetor que pisca (divisor
    HDMI religado: some e volta em 0,3 s) não muda a lista entre duas conferências, mas o sistema já
    levou a janela para o notebook e não a devolve. Por isso o vigia pergunta onde cada janela está
    (`Native::places`; `place.rs`), a leva de volta, reabre se ela não obedecer e avisa no sino
    (`Stray`). Fechado à mão com o projetor ligado não reabre. Nunca abre em
    cima do operador. A regra é a função pura `plan` (testes no mesmo arquivo). Também é a abertura
    ao iniciar (saiu do `Operator.svelte`);
  - `capture.rs`: webcams e placas de captura via ffmpeg, e o registro de todas as fontes deste
    computador (`Captures`, `Worker`: câmera, tela/janela e página do navegador entram como câmera
    no servidor). Como no OBS, a fonte ligada fica guardada (`pc_sources` nas configurações,
    `remember`/`forget`) e `restore` a religa ao abrir o Lumen; só "Desligar"/"Esquecer" tira da
    lista. `waiting_sources` lista as guardadas que ainda não voltaram. No Linux a webcam abre
    primeiro em MJPEG repassado sem recodificar (`Mode::Copy`, o ffmpeg quase não usa o
    processador; `with_dht` põe a tabela Huffman padrão nos quadros que vêm sem ela); se não der,
    recodifica em 1280×720 e, por fim, no formato do aparelho. **Webcam que sai e volta**
    (`watch_cameras`): a que parou (cabo solto, ou 5 s sem quadro) sai do servidor com aviso no
    sino, e as guardadas são procuradas a cada 2 s (5 s fora do Linux). O `device` é só a chave da
    fonte (o id nas cenas vem dele): quem ela é está em `Saved::hw` (USB: fabricante, modelo e
    série), porque o número muda ao religar. `keys` diz qual aparelho é cada chave; nunca abra pelo
    `device` direto. O motivo de cada uma estar fora sai no `note` de `waiting_sources`. A que trava
    3 vezes em 10 min tem defeito (`Freezes`): um aviso só e espera de 15, 30 e 60 s para reabrir;
  - `screencap.rs`: tela inteira ou janela como fonte (`pc-tela-<n>`, `pc-janela-<programa>`), sem
    programa de fora: X11 (MIT-SHM e Composite) no Linux, GDI no Windows; Wayland ainda não. O quadro
    vai sem compressão ao telão pelo `raw.rs` (como o do navegador embutido); o JPEG é só a cópia
    pequena das prévias, em outro fio, e quase para quando ninguém assiste. O id da janela vem do programa
    (classe no X11, .exe no Windows), não do número do sistema, que muda: `window_device` dá o id,
    `find_window` acha a janela de novo (mesmo título; senão a do mesmo programa) e `watch_saved`
    (a cada 3 s, só com fonte esperando) religa a janela que fechou e abriu de novo;
  - `browser.rs`: navegador embutido (`pc-web-<id>`). Abre o Electron de `resource_dir/electron`
    (o `browser/` vai dentro dele, em `resources/app`; no desenvolvimento o Tauri copia os dois para
    `target/debug`) só enquanto há página ligada. Conversa por TCP local (4 bytes de tamanho, 1 de
    tipo: 1 = JSON, 2 = quadro BGRA com largura e altura). Páginas (nome, endereço, volume, mudo) na configuração
    `browser_sources`; no Linux o som vai pela saída própria (`route.rs`, tela de Som). Som como no OBS:
    `start` acompanha o estado e a página fora do ar fica muda. O volume entra pela
    `browser/preload.js` (em todos os quadros da página, qualquer site): multiplica o volume de cada
    `<video>`/`<audio>`; o mudo é o do Electron.
    **Mexer na página** (`BrowserControl.svelte`; pedido do usuário: como um navegador de verdade): o
    teclado entra por um campo escondido, que junta o acento com a letra; tecla vai como tecla e
    texto como texto. Ao mover com o botão apertado, mande `held`, senão nada arrasta. O Enter
    precisa da letra (`\r`) junto. O `debugger` do Electron faz a página achar que tem o foco e
    arrasta itens de um lugar a outro (`Input.dispatchDragEvent`); listas `<select>` abrem dentro da
    página (`base-select`), porque a janelinha delas não recebe cliques. O cursor e as opções do
    botão direito vêm da página (`browser-cursor`, `browser-menu`; `browser_edit` copia e cola);
  - `convert.rs`: **converter vídeos pesados** (AV1 e o que não for H.264, HEVC ou VP9:
    `heavy_codec` em `lumen-core/media.rs`) para H.264 com o ffmpeg: NVENC e, se não der, x264. O
    formato (`MediaItem.codec`) é visto ao abrir e ao importar (`look_at_new`, lendo o texto do
    `ffmpeg -i`; o ffprobe não vai no pacote). Fila de um por vez, prioridade baixa, evento
    `conversions`; o convertido só entra no lugar com o vídeo fora do ar
    (`Engine::media_file_changed` troca no culto e no papel de parede) e o original fica em
    `MediaItem.original` até "Apagar o original". `general.auto_convert` (desligado) converte
    sozinho só o que acabou de ser importado, com o telão sem vídeo. Na interface:
    `conversions.svelte.ts` e o botão em cima da miniatura (`MediaView`);
  - `media.rs`: biblioteca. `builtin_background` põe um fundo pronto da Bíblia na Mídia (as imagens
    vão dentro do programa com `include_bytes!`; a lista é a mesma de `src/lib/backgrounds.ts`);
  - `sound.rs`: saída de som (a libmpv recusa `seek` enquanto o arquivo carrega: abra já no ponto
    com `Player::load_at` + `lumen_render::sound::start_ms`). Dois players da libmpv sem imagem (`lumen_render::sound::Track`) tocam
    a música e o som do vídeo quando o telão principal não toca (fechado, ou na versão web com um
    aparelho escolhido: a WebView só usa o padrão). O telão nativo toca o som do próprio vídeo, no
    mesmo aparelho (`Settings.audio_device`). Sem libmpv, a interface toca (`AudioPlayer.svelte` e
    o monitor Ao vivo do operador). Também toca os **sons do quiz** (`QuizCues`, a cada 100 ms com
    o quiz à mostra): os WAV vão dentro do programa (`include_bytes!`) e são gravados em
    `<cache>/sons-quiz/`; `lumen_render::sound::Effects` tem um player por som, aberto quando o
    quiz aparece pela primeira vez e que fica aberto.
    **Começo suave** (`general.sound_fade_ms`): `Playback::level_at` calcula o volume pela posição,
    sem guardar nada; vale aqui e no telão nativo. **Volume próprio** de uma mídia
    (`MediaItem.volume` → `MediaRef.volume`): entra no lugar do volume do controle ao ir ao ar.
    Liga e volume em `general.quiz_sound`/`quiz_volume` (`sound::settings_changed`). Sem libmpv, toca o
    `QuizSound.svelte` da interface.
    **Tela de Som** (`SoundView.svelte`, uma mesa de som: `Fader.svelte` é o volume em pé e `Meter` com
    `tall` são as luzes, com a régua em dB e o pico em `PeakMeter.svelte`; "Segurar som alto" é o
    `alimiter` nos filtros de todo player da libmpv, `mpv::set_limit`, antes do medidor: não pega o
    navegador nem os outros programas; cada saída tem a sua cor, `outColor`; regras em `lumen-core/mixer.rs`, espelho em `mixer.ts`):
    saídas (`general.sound.outs`; o aparelho da igreja continua em `audio_device` e o do técnico em
    `tech_device`) e para onde vai cada canal (`sound.routes`). Cada canal tem um som principal, na
    saída da igreja (volume 0 se ela não estiver marcada: é ele que mede), e um player por saída a
    mais (`Strip::extra`), que segue o principal mudando a velocidade em até 2% (`Track::chase`;
    o ponto vem do `Lead`: `SCREEN` para o vídeo no telão nativo). Arquivo que repete: passe a
    duração, senão a saída pula a cada volta. Aparelho desligado, repetido ou igual ao da igreja não
    abre player (`extra_plays`). **Medidor:** filtro `astats` da libmpv, lido só com alguma tela
    olhando (`meter::watched`, comando `sound_levels`, `levels.svelte.ts`, `Meter.svelte`).
    **Som da janela capturada:** o programa é achado pelo nome da janela (`same_program`) e aparece
    primeiro no "Som desta cena". Sai o som do programa inteiro, não de uma janela ou aba. Não existe
    mais a escolha "só quando aparece" na fonte (pedido do usuário: quem manda é a cena).
    **Som na cena** (`SceneDef.sound`): a cena no ar do telão principal abaixa ou cala a música;
  - **som do navegador** (`lumen_render::route`, Linux): o Electron toca numa saída de mentira do
    PipeWire (`lumen_navegador`), e um `pw-loopback` leva a cada saída marcada. Quem abre é a thread
    "som" (`sound::browser_sink`), porque os processos morrem junto com a thread que os criou. Sem
    as ferramentas do PipeWire, ou com a saída da igreja direto no ALSA, volta ao jeito antigo
    (`PULSE_SINK` do aparelho da igreja);
  - **som no Windows** (`lumen_render::wasapi`): o do navegador e o do computador inteiro, com as
    mesmas regras, por outro caminho (`docs/WINDOWS.md`);
  - `job.rs` (Windows): o que o Lumen abriu fecha junto com ele;
  - **som do computador inteiro** (`lumen_render::computer`, Linux; `general.sound.computer`,
    desligado por padrão; ligar "Usar cenas" liga junto, em `useScenes`, mas desligar as cenas não mexe
    nela; pedido do usuário): a saída muda `lumen_computador` vira a padrão do sistema, e cada programa é
    capturado direto do fluxo dele por um `pw-loopback` por saída. A ponte nasce na saída muda, recebe
    o volume e só então vai à caixa (senão estoura em 100%). Programa novo: só no técnico
    (`GeneralSettings::program`); se o técnico não toca, `SoundAsk.svelte` avisa uma vez e oferece a
    igreja. Os sons do Lumen levam `lumen.own=true` (`own_volume`) e nunca são
    capturados. Com a chave ligada, "padrão do sistema" seria a saída muda: quem abre som no Lumen usa
    o aparelho de `sound::direct`, nunca `audio_device` cru. Ordem ao ligar: `open`, sons do Lumen
    presos à caixa, `take`. Um `sh` à parte devolve a saída padrão se o Lumen cair;
  - `preview.rs`: **Visualizar** da Mídia: um player da libmpv que mostra só na janela
    (`MediaPreview.svelte` busca os quadros com `preview_frame`) e toca só na **saída do técnico**
    (`general.tech_device`). Na dúvida, mudo (`ear`): sem saída escolhida, desligada ou igual à da
    igreja, não abre som nenhum, porque o sistema o mandaria para a saída padrão. Não use a WebView
    para isso: ela não abre HEVC e só toca na padrão;
  - `hardware.rs`: detecção de placa de vídeo;
  - `status.rs`: o retrato da barra de status (`status_info`): estatísticas do sistema
    (`screens::stats`, as mesmas do retorno técnico), telões, celulares conectados (contados
    pelos `NetEvent::DeviceIn`/`DeviceOut` em `net_notice`) e endereço;
  - `battery.rs`: bateria do notebook (`/sys/class/power_supply` no Linux, sem contar mouse e
    teclado sem fio; `GetSystemPowerStatus` no Windows);
  - `present.rs`: comandos das apresentações (a conversão fica em `lumen_core::present`);
  - `tunnel.rs`: **link público do quiz** (botão em Interativos). Abre o `cloudflared tunnel --url`
    (túnel rápido da Cloudflare, grátis, sem conta; endereço `https://…trycloudflare.com` novo a
    cada vez) apontando para a porta só do quiz. Com `general.quiz_public` (padrão), "Começar quiz"
    liga sozinho (`QuizPanel.svelte`). Enquanto cria (`tunnel::preparing`), o telão mostra
    "Preparando o link…" no lugar do QR (`Settings.quiz_preparing` no nativo; `/quiz/link` com
    `preparing` para as telas pela rede, `ServerHandle::set_quiz_preparing`). Pronto ("Registered
    tunnel connection"): o QR dos telões e da interface passa a ser o público (`tunnel::quiz_url`,
    evento `quiz_tunnel`), aviso no sino. Não deu em 40 s: avisa e o QR fica o da rede (`fail`).
    Caiu: avisa e o QR volta ao da rede. No Linux o `cloudflared` morre junto se o Lumen cair
    (`PR_SET_PDEATHSIG`); servidor reiniciado refaz o túnel (`server_changed`);
  - `debug.rs`: modo de depuração. `ui_log` (erros da tela vão ao `lumen.log`) e o relatório de
    erro (`bug_report`: grava `logs/relatorios/lumen-relatorio-*.txt`; `redact` esconde PIN,
    senhas e chaves). Com `general.debug_mode`, `config::apply_log` troca o filtro por
    `settings::DEBUG_FILTER` (todo o Lumen em `trace`, bibliotecas em `info`);
  - `config.rs`: log (`lumen.log`, nível em Desempenho e rede; `RUST_LOG` manda mais), pastas,
    placas de rede, função dos aparelhos, backup e restauração (troca o banco ao abrir de novo),
    limpeza da mídia vinda do celular e cópia automática diária;
  - `midi.rs`: MIDI no Linux lendo `/dev/snd/midiC*D*` direto (sem libasound); no Windows,
    pela `winmm` (o Web MIDI pediria licença a cada abertura);
  - `native.rs`: telões nativos. Uma thread do winit para todas as janelas (só pode haver um
    `EventLoop` por processo) e uma thread de desenho por telão, no ritmo da tela. Esc ou duplo
    clique fecham; se a placa de vídeo não abrir de jeito nenhum, `screens::show` avisa e não
    abre nada (nunca a versão web). O telão que abre parte sempre do estado de agora
    (`engine.snapshot()` em `Handler::open`); **não guarde o estado na thread das janelas:** com os
    telões fechados ele ficava velho, e um vídeo pausado voltava a tocar quando o projetor religava;
  - `mouse.rs`: **o mouse não passa para o telão** (pedido do usuário; `general.keep_mouse_out`, ligado
    por padrão). Com telão em tela cheia no projetor, o vigia (`fenced` em `monitors.rs`) manda cercar
    o monitor com barreiras do X11 (XFixes), que somem sozinhas se o Lumen cair. O X11 deixa passar
    alguns movimentos rápidos na diagonal perto do topo e do pé da tela: o telão que recebe o mouse o
    devolve (`send_back`). Em tela cheia o telão nunca mostra o cursor nem a dica "Fechar telão" (só
    numa janela comum). No Windows, `ClipCursor`. Wayland: só esconde. Retornos (versão web) não são cercados;
  - `phone_cam.rs`: **câmera do celular em H.264** (pedido do usuário: em JPEG travava, no Iriun não). Um
    ffmpeg por câmera entrega a imagem sem compressão ao `raw.rs`. Para não atrasar: marca de fim de
    quadro (`NEXT_FRAME`), sem threads por quadro e, se a fila encher, pula até um quadro inteiro. O
    celular pode voltar ao JPEG no meio: a fonte do telão (`camera_opener`) troca sozinha;
  - `phone_screen.rs`: **a tela do celular em vídeo**. Um `Output` próprio, fora de janela, com a sua
    placa de vídeo aberta (o telão nunca espera por ele; funciona sem HDMI), copia a imagem para um
    ffmpeg (NVENC, ou x264 em 720p). Parado, não manda nada; quadro inteiro só quando o celular pede
    (abre outro ffmpeg). Celular atrasado: não desenha, em vez de enfileirar. `Rate` é a qualidade
    Auto. Sem `-fflags nobuffer` no ffmpeg: ele engolia o primeiro quadro. Sai em FLV porque nele o
    quadro tem tamanho; no H.264 puro, ele só acaba quando o seguinte começa. Até 2 celulares;
  - `place.rs`: em que monitor a janela de um telão nativo está de verdade (`monitor_of`: pela
    posição, não pelo que o winit lembra) e como levá-la ao lugar (`put_on`: o winit ignora o pedido
    de tela cheia no monitor em que ele acha que a janela já está, então sai da tela cheia antes).
- `modules.svelte.ts`: módulos ligáveis na tela Plugins (desligado = some do menu).
- Configurações:
  - `src/lib/settings.ts`: padrões (`DEFAULT_*`), `normalizeGeneral` (completa configurações antigas),
    páginas (`PAGES`) e o índice da busca (`SEARCH`). Configuração nova: campo com `#[serde(default)]`
    no Rust (`settings.rs`), tipo em `api.ts`, padrão em `settings.ts`, uma linha em `SEARCH` e a
    `Row` na página. A barra laranja (`changed`) compara com o padrão.
  - `components/settings/`: `Card`, `Row` (com `advanced` = só aparece com "Mostrar opções
    avançadas"), `Seg`, `PageHead`; `ui.svelte.ts` guarda a página aberta e a busca. A `Row` dá o
    nome e a explicação dela ao controle de dentro (`aria-labelledby`/`aria-describedby`), para
    leitores de tela e automação.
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
  - **cada função vê só o que é dela** (pedido do usuário; `accessOf`, `modeFor` e `keepsMode` no
    `Model.kt`, `tabsFor` no `ControlScreen`): administrador e operador, tudo; músico, Ao vivo (com a
    cifra, só passa slides de música) e Músicas do culto; pregador, Pregação (cronômetro e o que
    está no telão), Bíblia só para ler e o retorno; "Só tela" e "Só câmera" abrem direto nelas, sem
    controle. Mudou no computador, a tela muda na hora (`Connected` em `MainActivity`). A última
    função fica guardada, para abrir no lugar certo antes de conectar;
  - **o modo escolhido fica** (pedido do usuário; `Mode`, `Saved.mode`): câmera e tela continuam ao
    fechar o app e ao apertar voltar; sai só pelo botão da própria tela. Função trocada no
    computador esquece o modo;
  - barra de baixo: Ao vivo, **Bíblia**, Cenas (só com "Usar cenas" ligado e algum telão seguindo as cenas),
    Mídia e Mais. A ordem do culto e a contagem regressiva ficam só no computador (pedido do usuário;
    as pranchas 11b a 11e mostram o Culto na barra). Quiz e sorteio aparecem no Mais enquanto acontecem;
  - a aba Bíblia guarda o que mostrava em `BibleUi`, que fica acima dela (`ControlScreen`):
    trocar de aba e voltar não sai de onde estava (busca, capítulo, versículo escolhido,
    rolagem). Ela acompanha o versículo no ar (`bibleOnAir`): ao voltar, se ele mudou, e a cada
    Próximo, também quando passa de capítulo. Sem Bíblia no ar, fica onde a pessoa parou;
  - `Stop.kt`: a faixa "No telão: … Parar" no alto de Ao vivo (o que está por cima), Bíblia
    (versículo) e Mídia (foto, vídeo, música), só para administrador e operador. O que estava
    embaixo volta;
  - `CameraStream.kt` e `CameraEncoder.kt`: o envio da câmera (H.264 pelo chip, JPEG de reserva). Rede
    lenta: pula o quadro **antes** de comprimir, senão a imagem quebra até o próximo quadro inteiro;
  - `CameraMode.kt`: o celular como câmera. Tela deitada e sem botão de projetar (quem filma não
    mexe no telão); no ar (`LiveState.cameraOnAir`), borda vermelha. Não tem a seta de voltar da
    prancha 11k: "Sair da câmera" (confirma) ou, na função "Só câmera", só trocar de computador;
  - `ScenesTab.kt`: as câmeras aparecem como foto trocada a cada 5 s (`CameraThumb`), não vídeo;
  - `ScreenMode.kt`: o celular como tela (`OwnScreen`): pede a tela ao computador com
    `register_screen` (`registerScreen`, `ScreenPrefs.screenId`) a cada abertura; computador antigo:
    usa uma tela que já exista com a mesma função. Apresentação é o vídeo de `ScreenStream.kt` (`MediaCodec`;
    no WebRTC, o player dele); os retornos, a página. Tocar nela mostra o botão de sair ("Só tela": o
    das opções, `ScreenSetup` em `MoreTab.kt`);
  - `Ui.kt` e `Widgets.kt`: componentes;
  - `MainActivity.kt`: as teclas de volume passam slides.
- **JSON (`LumenJson`):** `snake_case`, `ignoreUnknownKeys`, `explicitNulls = false` e
  **`encodeDefaults = false`**. Por isso os valores padrão no Kotlin precisam ser **iguais** aos
  `#[serde(default)]` do Rust. Se forem diferentes, o campo não vai e o Rust assume outro valor.
- O computador é encontrado por mDNS (`_lumen._tcp`) ou pelo endereço digitado.
- **O computador é o mesmo em outro IP.** Quem ele é vem da identificação (`Host.id`, de
  `pairing::server_id`); sem ela (Lumen até 0.2.4), do nome (`sameComputer`). A autorização fica
  guardada pela identificação, pelo endereço e pelo nome (`tokenKeys`), e o `LumenClient` só pede o
  código depois que o computador recusa todas. Sem resposta por 2 s, `AppModel.follow` procura o
  mesmo computador na rede, confirma pelo `/info` e abre outra conexão com a mesma autorização. O
  `host` de um `LumenClient` nunca muda: IP novo é cliente novo (`key(c)` em `App`).
- Em segundo plano o app fecha a conexão depois de 30 s (`LumenClient.pauseSoon`) e reconecta ao
  voltar (`resume`); como tela ou câmera, não.
- Projetar pelo celular entra no culto como "na hora" (`adhoc`); `addAndProject`
  usa `reusedItem` (espelho da regra do núcleo) para achar o item reaproveitado. A versão da Bíblia
  segue `LiveState.bibleVersion` (`bibleVersionIn`) e a escolha no app manda `set_bible_version`.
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

Launcher no desenvolvimento (no `tauri dev` ele não entra): compile os dois e abra com
`LUMEN_LAUNCHER_DEV=1`. `LUMEN_NO_LAUNCHER=1` abre o Lumen sem ele, mesmo no programa instalado.

```bash
~/.cargo/bin/cargo build -p lumen-desktop --bins && LUMEN_LAUNCHER_DEV=1 target/debug/lumen-desktop
```

Atualização automática: a chave é criada uma vez com `scripts/chave-atualizacao.sh` (a secreta fica
fora do repositório e vai para o segredo `LUMEN_UPDATE_KEY` do GitHub; a pública, para
`src-tauri/chave-atualizacao.pub`). Ao publicar uma tag `v*` anotada (igual à versão do `tauri.conf.json`,
do `Cargo.toml` e do `package.json`; a mensagem da tag é o "o que mudou" que o Lumen mostra), o
workflow cria a versão em Releases como rascunho, Linux e Windows mandam os pacotes direto para
ela (com o JSON assinado por `scripts/assinar-atualizacao.sh`) e, com os dois prontos, ela é
publicada. Os pacotes não passam pelos artefatos do Actions, que cobram espaço (Releases não
cobra); só a execução à mão, sem tag, guarda os pacotes nos artefatos, por 3 dias.

Variáveis úteis no app: `LUMEN_OPEN_SCREENS=main,retorno` abre telas ao iniciar (com um monitor só,
nada abre sozinho); `WGPU_BACKEND=gl` força a API gráfica do telão; `LUMEN_LIBMPV=/caminho` escolhe a libmpv;
`XDG_DATA_HOME=pasta` usa outro banco (testes sem mexer nos dados de verdade);
`LUMEN_ELECTRON=/caminho/electron` escolhe o Electron do navegador embutido (com o app em
`resources/app`).

Testes que precisam da área de trabalho ou do Electron baixado (ficam de fora do `cargo test` comum):

```bash
~/.cargo/bin/cargo test -p lumen-desktop screencap browser -- --ignored --nocapture
```

Pacotes: **só o AppImage no Linux e o .exe no Windows** (pedido do usuário: nada de .deb nem
.msi; os `targets` do `tauri.conf.json` são `appimage` e `nsis`). A libmpv, o Electron e o
`cloudflared` vão dentro dos dois:

```bash
scripts/vendor-libmpv.sh linux
```

```bash
scripts/vendor-electron.sh linux
```

```bash
scripts/vendor-cloudflared.sh linux
```

```bash
cd apps/desktop && npx tauri build --bundles appimage
```

Depois do `tauri build`, finalize (tira plugins que derrubam a tela, arruma o AppRun para o
programa extraído e recomprime, uns 6% menor; o workflow faz). **Sem isso o pacote não presta:**

```bash
scripts/finalizar-appimage.sh target/release/bundle/appimage/*.AppImage
```

Instalação com o AppImage de verdade (extrai por cima de uma instalação antiga numa pasta de teste,
confere ffmpeg, poppler e plugins; uns 2 GB em `target/teste-instalacao`, apagados no fim):

```bash
LUMEN_TEST_APPIMAGE=$(ls target/release/bundle/appimage/*.AppImage) ~/.cargo/bin/cargo test -p lumen-desktop --bin lumen-launcher real_appimage -- --ignored
```

O AppImage leva tudo o que dá para levar: os plugins do GStreamer (`bundleMediaFramework`), a
libmpv, o Electron, o `ffmpeg` e o poppler (`pdftoppm`, `pdftotext`), copiados do sistema que
compila (`files` no `tauri.linux.conf.json`; o linuxdeploy junta as bibliotecas deles). Só o
LibreOffice (importar PowerPoint) fica de fora: é grande demais. Precisa do `patchelf` (sem
`sudo`, use o que vem dentro do linuxdeploy: `target/release/bundle/appimage/tools/linuxdeploy-*.AppImage
--appimage-extract` e ponha `squashfs-root/usr/bin` no `PATH`). **Pacote feito aqui é só para
testar neste computador:** ele exige a glibc desta máquina (Debian 13) e não abre em sistemas mais
antigos. O que vai para outras máquinas é o do lançamento, feito no GitHub (Ubuntu 22.04).

No Windows, `scripts/vendor-libmpv.sh windows`, `scripts/vendor-electron.sh windows`,
`scripts/vendor-cloudflared.sh windows` e `scripts/vendor-ffmpeg.sh windows` (Git Bash, com 7-Zip) e `npx tauri build`. O
workflow `Pacotes` faz tudo isso no GitHub ao publicar uma tag `v*`. **Testes são compilados aqui;
o GitHub só roda para lançar uma versão** (pedido do usuário), ou para testar no Windows, quando ele
autorizar (à mão, sem tag).

**Antes de entregar:** `cargo test --workspace` e `npx svelte-check` sem erros nem avisos. Se mexeu
no Android, rode também compile, test e lint. O lint tem 9 avisos antigos aceitos (versões de
dependências, HTTP na rede local, um recurso sem uso). Não crie avisos novos.

## Dependências externas (em tempo de execução)

- **ffmpeg:** câmeras do computador. Vai dentro dos pacotes (`tools.rs`). Pode ser trocado pela variável `LUMEN_FFMPEG`.
- **poppler-utils** (`pdftoppm`, `pdftotext`): apresentações em PDF. Vai dentro dos pacotes.
- **LibreOffice** (`libreoffice-impress`): só para importar PowerPoint (.pptx, .ppt, .odp), no
  computador e o enviado pelo celular. Não vai junto (grande demais): sem ele, só essa importação
  avisa que falta; PDF funciona.
- **libmpv:** vídeo no telão nativo e o som (música, e o som do vídeo sem telão: `sound.rs`). Vem dentro do AppImage (`usr/lib`) e do instalador do Windows
  (`libmpv-2.dll` junto do .exe). Ordem de busca em `crates/lumen-render/src/mpv.rs`.
  Sem ela, os vídeos aparecem parados no telão. É GPL: os pacotes que a levam seguem a GPL (o código é MIT).
- **GStreamer** (`gstreamer1.0-plugins-good`, `-bad`, `-libav`): vídeo na WebView no Linux (versão web
  dos telões). Os plugins vão dentro do AppImage.
- **Electron** (navegador embutido): vem dentro dos pacotes (`scripts/vendor-electron.sh`, que o
  workflow roda). Sem ele o programa funciona e a parte Navegador avisa que não veio junto.
- **cloudflared** (link público do quiz, Apache 2.0, ~40 MB): vem dentro dos pacotes
  (`scripts/vendor-cloudflared.sh`, que o workflow roda; recurso `cloudflared` do Tauri, achado em
  `resource_dir`). Sem ele, o botão avisa que não veio junto; o quiz pela rede local funciona.
  O túnel rápido da Cloudflare não tem garantia de ficar no ar.
- Captura de tela e de janela: nada de fora (X11 no Linux, GDI no Windows).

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
- **Interface pela porta 7070 no `tauri dev`:** o servidor serve o `apps/desktop/dist/` (o
  `vite build` da última vez), não o Vite. Para conferir telas pela rede, rode `npx vite build`.
- **Demonstração no navegador:**
  - o assistente inicial cobre a tela enquanto `lumen-demo-general.setup_done` e `lumen-demo-perf`
    não existem no `localStorage`;
  - um papel de parede salvo como blob fica inválido depois de recarregar a página.
  - a Bíblia da demonstração só tem Salmos 23 e 24 e João 3 da BPM (`src/lib/demoBible.ts`, gerado do
    `bpm.tsv.gz`); importar PowerPoint/PDF não funciona (a apresentação de exemplo é em texto).
- **GStreamer no AppImage:** o AppRun manda o GStreamer (vídeo e som dentro da tela) procurar
  plugins só dentro do pacote. Por isso o AppImage leva os plugins (`bundleMediaFramework` no
  `tauri.linux.conf.json`; o workflow instala `gstreamer1.0-plugins-*` para ter o que copiar). Sem
  eles, o WebKit caía ao tocar um vídeo e a tela ficava branca. `gst_appimage_paths` (`main.rs`)
  usa os do sistema quando o pacote não os traz e guarda o cache dos plugins em
  `~/.cache/lumen/` (o do sistema não é apagado). Com os plugins no pacote, o testador de plugins
  (`gst-plugin-scanner`) tem que ser o de dentro: sem ele o GStreamer abre cada plugin dentro do
  processo da tela, e o `ges` (Python embutido) e o `gtk4` derrubam o telão ao tocar um vídeo. Por
  isso `scripts/finalizar-appimage.sh` tira esses plugins e põe `APPDIR` no AppRun (extraído,
  ninguém o define e os ganchos apontavam para `/usr/lib`), o launcher faz o mesmo ao extrair
  (`install::fix_apprun`) e `gst_appimage_paths` acerta as variáveis. Teste vídeo e som no
  **programa instalado** (a pasta extraída), não só no AppImage aberto direto nem no `tauri dev`.
- **Prettier:** o projeto não tem configuração dele; rodar em arquivo antigo reescreve tudo com
  outra largura de linha. Use só em arquivo novo.
- **Vídeo na WebView do Linux com placa NVIDIA:** os decodificadores da NVIDIA no GStreamer
  (`nvh265dec`, `nvh264dec`…) mostram um quadro velho a cada meio segundo (o vídeo parece voltar).
  `main.rs` os desliga com `GST_PLUGIN_FEATURE_RANK` antes de abrir a janela
  (`gst_feature_rank`; o que a pessoa já tiver na variável vale mais). Fica o da Intel/AMD
  (VA-API) ou o por software. Não tire.
- **Quadro de vídeo no canvas (Linux):** o WebKitGTK não desenha os quadros de um `<video>` fora
  da página: no canvas saem pretos. Para tirar quadros (miniatura da Mídia, linha do tempo do Ao
  vivo) use `frameVideo`/`dropVideo` de `src/lib/media.ts`, que põem o vídeo na página com 2 px e
  quase transparente. `repairVideoThumbs` refaz uma vez as miniaturas pretas antigas
  (`black_video_thumbs` no Rust diz quais).
- **libmpv:** `mpv_create` falha se `LC_NUMERIC` não for "C" (o GTK põe o do português). `mpv::api()`
  ajusta isso ao carregar; não chame `setlocale(LC_ALL, ...)` depois.
- **Foto de celular:** vem deitada, com a posição certa anotada (EXIF). O navegador acerta sozinho; no
  telão nativo quem acerta é `open_upright` (`output.rs`) e, no Android, o `ImageDecoder`
  (`decodeUpright`). Imagem nova na tela: passe por eles.
- **libmpv, vídeo gravado em pé:** o celular grava deitado e marca "girar 90°". Girar pela libmpv
  na API de software derruba o programa inteiro (`mp_image_crop: Assertion`, na 0.40). Por isso
  `video-rotate=no` e o giro na placa (`Player::turn`, `Gpu::turn`). Não tire.
- **libmpv, hora do quadro:** a documentação do `mpv_render_frame_info` diz microssegundos, mas a
  0.40 manda nanossegundos. `time_left` (`mpv.rs`) aceita os dois.
- **libmpv, sons curtos:** com `keep-open` o player pausa no fim do arquivo, e o `seek` é
  assíncrono: tirar a pausa antes de ele voltar ao começo pausa de novo na hora (som mudo).
  Reabrir o arquivo a cada vez fecha e abre a saída de som (atrasa até 1 s e come o começo). Por
  isso `Effects` deixa cada som carregado e espera a volta ao começo antes de tocar. Teste com som
  de verdade gravado: `LUMEN_TEST_AUDIO=<aparelho> cargo test -p lumen-render effects_play_again
  -- --ignored`.
- **libmpv, mídia que toca de novo:** pelo mesmo motivo, tocar de novo um vídeo ou música que
  acabou ficava pausado e mudo (o Lumen pulava a cada 5 s e nada tocava). `sound::heal` (chamado
  pelo `Follow::apply` a cada 300 ms) tira a pausa quando o estado diz "tocando" e a mídia não
  acabou. Não volte a confiar só no `set_paused` da hora do comando.
- **PipeWire põe o player no mudo** (calou o vídeo numa reunião): o WirePlumber lembra volume e
  mudo por tipo de som (`media.role`: "Movie" no vídeo, "Music" no som sem imagem; em
  `~/.local/state/wireplumber/stream-properties`), não por programa. Os vídeos mudos da tela
  gravavam "Movie = mudo" e ele aplicava no player da libmpv. Duas proteções, não tire nenhuma:
  - `sound::own_volume` (primeira coisa do `main`) põe `state.restore-props=false` em
    `PIPEWIRE_PROPS` (libmpv) e `PULSE_PROP` (WebKit, Electron): o sistema não guarda nem devolve;
  - `heal` tira o mudo do fluxo quando o Lumen não pediu mudo. A libmpv **não avisa** quando o
    `ao-mute` muda (não o ponha em `WATCHED`): `Player::system_mute` pergunta sem esperar, e
    `clear_system_mute` manda sempre (o `set` pula valor repetido, e só tirava uma vez).
  `crates/lumen-render/tests/sound.rs` confere tudo num PipeWire separado (`tests/room`), sem tocar
  nada; `tests/computer.rs` faz o mesmo com o som do computador inteiro.
- **Som no alto-falante do notebook junto com o P2:** não é do Lumen; é o "Auto-Mute Mode" da placa
  desligado. `amixer -c PCH sset 'Auto-Mute Mode' Enabled`.
- **Testes do renderizador:** o primeiro quadro de um fade tem opacidade 0. Use `Transition::Cut`.
- **wgpu 31:** `get_current_texture()` devolve o enum `CurrentSurfaceTexture`; `queue.present(frame)`;
  descritores ganharam campos novos (`apply_limit_buckets`, `texture_binding_view_dimension`).
- **Android, mensagens novas:** o servidor manda `notice` (aviso que não é erro) e `auth` com `role`.
  O estilo do texto chega em `settings.general.text`; use `Slide.visibleFooter(style)` para o rodapé.
  Quem tem a função `musician` vê a cifra do slide no ar (`Slide.chords`, `ChordCard` em `LiveTab`).
  A aba Bíblia projeta com `show_bible`; a Mídia manda PowerPoint/PDF por `uploadPresentation`
  (`Uploads.sendPresentation`) e projeta com `show_presentation`.
- **Android, Mídia:** "Projetar" é `Uploads.project`: o que o computador já tem abre de lá; o resto
  (vídeo, foto e música) vai por `PhoneVideo.kt` (servidor Ktor; para vídeo e música há um serviço com
  notificação e a conexão fica aberta em segundo plano) e, se não der, é copiado. "Só enviar" é
  `Uploads.Then.Keep`. Não há "+ Ao culto" (pedido do usuário). "Manter a tela acesa" (`AwakePref`, no
  Mais, ligada por padrão) vale em `ControlScreen`; o modo tela tem a própria opção (`ScreenPrefs`).
- **Perguntas de sim ou não na interface:** sempre `await confirmed(...)` (`src/lib/confirm.ts`), nunca
  `confirm()` direto: no programa ele responde depois e o Lumen apagava antes da resposta. O teste
  `every_question_waits_for_the_answer` (`ui_guard.rs`) cobra.
- **Android lint:** use `onKeyDown`/`onKeyUp` e não `dispatchKeyEvent` (RestrictedApi). Coloque
  `modifier` como primeiro parâmetro opcional dos composables.

## Modo de depuração (registro detalhado)

- Para achar um problema relatado, leia o relatório que o usuário mandar (ou o último em
  `~/.local/share/app.lumen.desktop/logs/relatorios/`) e o `lumen.log` da mesma pasta.
- Anotações de depuração usam `tracing::debug!` com um destes destinos, que dizem de onde vem a linha:
  `lumen::comando` (cada comando, tempo e resumo do estado), `lumen::rede` (celulares e telas: quem
  conectou, cada comando e o que o porteiro decidiu), `lumen::telao`, `lumen::video` (libmpv),
  `lumen::camera` (também a captura de tela), `lumen::navegador` (o Electron: abrir, páginas,
  o que ele escreve), `lumen::config` (o que mudou nas configurações),
  `lumen::som` (aparelhos encontrados, quem toca o som do vídeo e cada som do quiz),
  `lumen::bandeja`, `lumen::tela` (vindo da interface), `lumen::relatorio` e `lumen::falha`
  (o programa travou: o panic vai ao log com o backtrace).
- Texto caro de montar: confira antes com `tracing::enabled!(target: "...", tracing::Level::DEBUG)`.
- Nunca anote segredos: configurações passam por
  `debug::redact`/`debug::changes`.
- Na interface, `src/lib/debug.ts`: `dlog()` só anota com o modo ligado (teclas, MIDI, busca, telas,
  chamadas que falharam); `elog()` e os erros do JavaScript vão sempre. Na demonstração, só o console.

## Logo

- O logo é o **amanhecer**: sol nascendo no horizonte, dois anéis de luz e o reflexo dourado, num
  quadrado roxo. A fonte é `apps/desktop/public/logo.svg` (também é o favicon e o logo do
  cabeçalho e do assistente inicial, via `/logo.svg`).
- Ícones do programa: `cd apps/desktop && npx tauri icon public/logo.svg` e depois apague
  `src-tauri/icons/ios` (não usamos). Os ícones entram no programa na compilação: toque o
  `main.rs` se o cargo não recompilar.
- O mesmo desenho está, animado, na abertura (`splash.html`, classes `lg-*`) e, no Android, em
  `res/drawable/ic_launcher.xml` (também usado na tela de conectar). Mudou um, mude os outros.
- Vídeo da animação: `docs/logo/lumen-logo-animacao.mp4`; o logo em PNG: `docs/logo/lumen-logo.png`.

## Pranchas de design (`docs/design`)

- 00: design system (cores, tipografia, componentes).
- 01 e 02: operador (Músicas e Bíblia).
- 03: saída do projetor.
- 04: Plugins.
- 05: Telas e saídas.
- 06: retorno técnico (tela Wi-Fi/HDMI).
- 07: retorno do pregador.
- 08: Transmissão (OBS e NDI). A tela saiu do programa (veja "O que ainda não existe").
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

- **Transmissão e OBS**: saíram a pedido do usuário (27/12/2026): a tela Transmissão (módulo
  "Transmissão e OBS"), a transmissão direta por RTMP (`stream.rs`), a letra para o OBS
  (`/overlay/letra`), o controle do OBS (obs-websocket), o "Fundo transparente" das telas
  (`OutputConfig.transparent`) e a saída "Transmissão (OBS)". Voltam pelo histórico do git
  (commit "Tira a transmissão e o OBS"). Configurações antigas com `transparent` abrem (ignorado).
- **Aviso no telão** (a faixa "AVISO" no rodapé, `ShowAlert`/`HideAlert`): saiu a pedido do
  usuário (27/12/2026), junto com o item "Avisos" do menu. Volta pelo histórico do git
  (commit "Tira o aviso do telão"). Estados antigos com `alert` continuam abrindo (o campo é
  ignorado). O "alerta discreto" ao pregador (`StageMessage`) é outra coisa e ficou.
- Plugins de terceiros (WASM/JS). A aba Desenvolver mostra só a proposta da API.
- Renderizador nativo para retorno do pregador e retorno técnico (usam a versão web).
- NDI e Chromecast.
- Chroma key e desfoque de fundo nas cenas; medidores de áudio das fontes.
- Captura de tela no Wayland (aparece um aviso); bloqueio de anúncios no navegador; medidor de nível no
  mixer (só a luz de "tocando som").
- Extras do Interativos (fundo da contagem, sorteio "presentes no culto") e do
  Importar (notas do orador, vídeo embutido).
