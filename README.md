# Lumen

Projeção para igrejas: músicas, Bíblia, vídeos, imagens, fundos, avisos, telas e (em breve) câmeras, cenas e app Android.
Leve, rápido e feito para Linux e Windows (Mac no futuro).

## Estrutura

```
crates/lumen-core     Núcleo em Rust: músicas, Bíblia, ordem do culto, motor ao vivo (SQLite + FTS5)
crates/lumen-server   Servidor de rede: WebSocket (porta 7070) + descoberta mDNS (_lumen._tcp)
apps/desktop          App do operador (Tauri 2 + Svelte 5)
```

O **motor** (`Engine`) é a única fonte da verdade. A tela do operador, o telão e o app do
celular só enviam comandos e recebem o estado ao vivo, então tudo fica sempre sincronizado.

## Preparar o computador (Debian/Ubuntu)

```bash
sudo apt update && sudo apt install -y pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --component rustfmt,clippy
source ~/.cargo/env
```

Também é preciso ter o Node.js 20 ou mais novo.

## Rodar

```bash
cd apps/desktop
npm install
npm run tauri dev      # abre o app completo
```

Para mexer só nas telas, sem Rust: `npm run dev` e abra <http://localhost:1420>.
Esse **modo demonstração** usa um núcleo simulado (`src/lib/mock.ts`). Não tem Bíblia nem
salva nada, mas permite testar a interface. O telão abre em outra aba do navegador.

Testes do núcleo e do servidor:

```bash
cargo test
```

Gerar instaladores (`.deb`, AppImage; no Windows, `.msi`/NSIS):

```bash
cd apps/desktop && npm run tauri build
```

## Primeira vez: assistente inicial

Na primeira abertura, o Lumen mostra um assistente com 6 etapas:

1. **Boas-vindas:** o nome da igreja (aparece na tela de logo), o nome deste computador (como o celular o
   encontra) e a aparência: **Escuro**, **Claro** ou **Automático** (segue o sistema). O tema só muda a tela do
   operador; o telão continua igual.
2. **Este computador:** examina processador, memória e placa de vídeo e recomenda um modo:
   - **Leve:** para computador fraco ou **sem placa de vídeo**. Troca de slide em corte seco, sem sombras nem
     animações, miniaturas só com texto, telão em 720p, sem vídeo de fundo, 1 câmera.
   - **Equilibrado:** para a maioria dos computadores.
   - **Completo:** para computador com placa de vídeo dedicada.

   Em *Avançado* dá para ligar e desligar cada recurso. Se a placa de vídeo existe mas o driver não funciona,
   o Lumen avisa para atualizar o driver.
3. **Telão:** escolhe e testa o monitor do projetor. Ele pode abrir sozinho nas próximas vezes.
4. **Bíblia:** mostra as versões instaladas e importa outras (pode pular).
5. **Celular:** permite ou não o controle pelo app Android na rede local.
6. **Tudo pronto:** um resumo.

Tudo pode ser mudado depois em **Ajustes** (engrenagem no canto inferior esquerdo), que também tem
"Refazer assistente inicial".

Como a placa de vídeo é detectada:
- **Linux:** pelos dispositivos em `/sys/class/drm` e `/dev/dri`. Sem nenhum, a aceleração da interface é
  desligada antes de abrir a janela, para evitar a tela branca do WebKitGTK.
- **Windows:** pelo DirectX (DXGI), que informa o nome, o fabricante e a memória de vídeo, e marca o
  "Microsoft Basic Render Driver" de quem está sem driver.
- **As duas:** também pelo nome que a própria interface (WebView) usa para desenhar. Se ela estiver desenhando
  por software, o modo Leve é recomendado mesmo que exista uma placa.

## Vídeos, imagens e fundos

- **Importar:** botão *Importar* ou arrastar arquivos para a janela. Os arquivos são **copiados**
  para a pasta de mídia do Lumen (`~/.local/share/app.lumen.desktop/media` no Linux,
  `%APPDATA%\app.lumen.desktop\media` no Windows), então dá para tirar o pendrive depois.
- **Formatos:** imagens JPG, PNG, WebP, GIF; vídeos **MP4 (H.264)** e **WebM**. Vídeo de celular
  em HEVC/H.265 pode não abrir: o Lumen avisa e pede para converter.
- **Miniaturas:** geradas uma vez na importação (320 px). A grade nunca abre o vídeo de verdade,
  então fica leve até em computador fraco.
- **Projetar:** duplo clique, Enter ou *Projetar*. Vídeo entra tocando; o player (tocar/pausar,
  parar, barra de tempo, volume, repetir) aparece embaixo do *Ao vivo*. **Espaço** toca/pausa.
- **Um player para vídeo e música:** vídeo com som e música nunca tocam juntos: o que começa
  para o outro. Fundo mudo em loop pode ficar junto com a música.
- **Texto tira o vídeo do culto:** projetar Bíblia ou letra tira a foto/vídeo do culto do ar
  (fundo em loop fica por baixo).
- **Sincronia:** o núcleo guarda só "tocando desde tal hora, na posição tal". Cada telão calcula
  a posição sozinho e acerta quando chega um comando (tocar, pausar, pular); tocando, só corrige
  deriva grande (mais de 3 s no telão), para o vídeo não engasgar com saltos.
- **Níveis do telão (de baixo para cima):**
  - **0 · Papel de parede:** configuração (Ajustes → Telão, ou "Usar como papel de parede" no menu
    de uma mídia). Aparece quando nada está por cima, no F2 e quando um vídeo sem repetição termina.
  - **1 · Mídia:** foto ou vídeo (inclui fundos em loop). Projetar uma foto/vídeo tira o texto.
  - **2 · Texto:** letra, Bíblia, textos. Entra por cima da mídia que já está no ar.
  - Aviso, logo e tela preta ficam por cima de tudo.
  - **Música (áudio)** não aparece no telão: só toca, pela saída de som do computador do operador.
  - O painel *Ao vivo* mostra o que está em cada nível, com ✕ para tirar só aquele nível, e
    *Tirar tudo* volta ao papel de parede.
- **Fundos:** imagens ou vídeos marcados como fundo aparecem na tela *Fundos* e no painel da
  direita; clicar põe no nível 1. Vídeo de fundo entra sem som e em loop; no **modo leve** fica
  parado (só a miniatura).
- **Áudios:** MP3, M4A, OGG, WAV, FLAC. Controles (tocar, volume, repetir) no painel da direita.

## Telas e saídas

Menu lateral → **Telas** (ou o botão *Telas* no topo). Cada tela tem:

- **Função:** *Apresentação* (igual ao telão, com camadas que dá para esconder, margem segura e
  escala do texto), *Pregador* (texto atual, próximo, cronômetro da pregação, hora e recado do
  técnico) ou *Técnico* (ao vivo, próximo, fila do culto, processador/memória/disco/temperatura,
  tempos de pregação, louvor e culto, estatísticas e recados rápidos ao pregador).
- **Monitor:** abre em tela cheia nele; sem monitor, abre numa janela comum. Se for o monitor do
  operador, abre em janela para não prender a tela. *Identificar telas* mostra um número em cada
  monitor.
- **Abrir ao iniciar:** só abre sozinha se o monitor estiver ligado (e se houver mais de um).
- O limite de telas abertas ao mesmo tempo vem do modo de desempenho.
- Só o telão principal toca o som dos vídeos.
- Cronômetro da pregação e recado ao pregador também ficam no painel da direita (*Retornos*).
  O relógio do culto começa na primeira coisa posta no ar.

### Telas pela rede (TV, celular, outro computador, OBS)

*Telas → Conectar nova tela → TV / Navegador*. Qualquer aparelho na mesma rede abre a tela no
navegador, sem instalar nada:

- O endereço aparece na configuração da tela, com QR code: `http://<ip-do-computador>:7070/#/output/<id>`.
  Só `http://<ip>:7070` mostra uma página para escolher a tela (boa para controle remoto de TV).
- Precisa do acesso pela rede ligado (**Ajustes → Celular**). O cartão mostra quantos aparelhos estão
  conectados.
- A função pode ser qualquer uma: telão numa Smart TV, retorno do pregador num tablet, retorno técnico
  num notebook. No **OBS**, use o endereço numa fonte *Navegador*.
- Um toque entra em tela cheia. Se o Wi-Fi cair, aparece "Reconectando…" e a imagem volta sozinha.
- Telas pela rede **não tocam som** (o som sai do computador do operador) e não contam no limite de
  janelas do modo de desempenho.
- Vídeos ficam sincronizados: cada tela mede a diferença do relógio dela para o do computador.
- O servidor serve a interface embutida no programa e a pasta de mídia (`/media`, com Range para
  vídeo). No `tauri dev` a interface não fica embutida: rode `npm run build` uma vez para gerar
  `apps/desktop/dist`.
- Teste sem o app: `cargo run -p lumen-server --example demo -- 7071` e abra `http://localhost:7071`.

### Do celular para o telão

- **Mídia do celular:** no app, aba Mídia › **Do celular**, aparecem as fotos, vídeos e músicas do
  aparelho (Arquivos abre outras pastas). **Toque** num arquivo: ele vai para o computador e entra no
  telão assim que chega (vídeo com som), e o app abre **Tocando agora** com barra, −10/+10 s,
  tocar/pausar, volume e "Parar e limpar a tela". **Segure** para escolher vários: "+ Ao culto" ou
  "Projetar agora" (o primeiro vai ao ar e os outros entram no culto). O que o computador já tem
  (mesmo nome e tamanho) tem um ✓ verde e abre na hora, sem enviar de novo. O envio continua mesmo
  saindo da tela. Tudo fica na biblioteca do computador ("Chegou do celular"; a miniatura é feita aqui).
- **Câmera ao vivo:** no app, ícone de câmera. O celular transmite quadros JPEG pelo Wi-Fi
  (até 1080p, 15 qps, sem som) e aparece em **Mídia › Câmeras**; "Projetar" põe no nível 1. Se o
  celular desconectar, a câmera sai do telão sozinha. Serve para mostrar quem está falando, uma
  apresentação das crianças, um batismo. Para transmissão
  profissional (várias câmeras, cenas), veja "Cenas e transmissão".
- Só celulares pareados enviam arquivos e transmitem.
- **Instalar e atualizar o app:** o computador distribui o APK (QR em Ajustes › Celular, página
  `/app`). O app instalado confere a versão a cada conexão, baixa a nova sozinho e pede para
  instalar. Para pôr uma versão nova no computador: `scripts/android-app.sh` (detalhes no
  `apps/android/LEIA-ME.md`).

### Cenas e transmissão (Fase 4a)

- **Tela Cenas** (menu da esquerda): escolhe o que vai para a transmissão: *Projeção*, *Câmera*,
  *Câmera + legenda* (letra/versículo numa faixa embaixo), *Lado a lado*, *Projeção + câmera*
  (câmera pequena no canto) ou *Só legenda* (para pôr por cima de outra câmera no OBS). Alt + 1 a 6.
- Só as saídas marcadas **Segue as cenas** mudam; o telão da igreja continua só com a projeção.
  "Telas e saídas › Transmissão" cria uma saída pela rede já marcada; no OBS, use o endereço dela
  numa fonte *Navegador* (1920×1080). Com **Fundo transparente**, o que não tem imagem fica
  transparente no OBS.
- **Câmeras:** as dos celulares (app) e as **deste computador**: webcam ou placa de captura
  HDMI-USB (para uma filmadora), lidas pelo **ffmpeg** (`sudo apt install ffmpeg` no Linux). Se a
  câmera da cena desconectar, a transmissão mostra a projeção até ela voltar.
- O servidor da porta 7070 agora fica sempre ligado; com o controle pelo celular desligado, ele só
  atende este computador (as janelas usam para mostrar as câmeras).

Referências de desenho: `docs/design/` (PNG de todas as telas do Penpot).
- **Linux:** precisa dos plugins do GStreamer (`gstreamer1.0-plugins-good`, `-bad`, `-libav`).

## Bíblias

O Lumen já vem com três traduções de licença livre, instaladas na primeira vez que abre
(`crates/lumen-core/assets/bibles`, veja o `LEIA-ME.md` de lá): **Bíblia Livre (BLIVRE)**,
**Nova Bíblia Viva (NBV)** e **Bíblia Portuguesa Mundial (BPM)**.

ARA, ARC, NVI, NAA, NTLH, NVT etc. têm direitos autorais e não vão junto com o programa.
Quem tiver os arquivos importa na tela da Bíblia ou em Ajustes → Bíblia:

- **.sql** no modelo `versoes` / `livros` / `versiculos` (dump MySQL, como o `biblia_13V.sql`):
  traz todas as versões de uma vez, com sigla e nome tirados do arquivo. O SQL **não é
  executado**; o Lumen só lê os dados dos INSERTs, tira as marcações (`<J>`, `<em>`, notas
  `<n>`) e arruma aspas e travessões.
- **.json** com 66 livros (`[{"chapters": [["v1", …]]}, …]`): uma versão; informe sigla e nome.

A versão aparece no seletor da tela da Bíblia, no rodapé do slide (`João 3:16 · NVI`) e
o aviso de licença fica embaixo da tela da Bíblia.

## Usando

| Atalho | Ação |
|---|---|
| → / Espaço / PageDown | próximo slide |
| ← / PageUp | slide anterior |
| Enter | manda a prévia para o ao vivo |
| F1 / F2 / F3 / F4 | limpar texto / só fundo / logo / tela preta (aperte de novo para voltar) |
| Ctrl K | buscar música |
| Ctrl B | Bíblia |

- **Músicas:** `[Verso 1]`, `[Coro]`… marcam seções. Uma linha em branco começa um novo slide.
  Blocos com mais de 4 linhas são divididos sozinhos.
- **Bíblia:** digite como fala: `sl 23 1`, `jo 3:16-18`, `1co 13`, `jó 1 21`.
  As traduções têm direitos autorais, por isso nenhuma vem junto. Importe um JSON com os 66 livros
  no formato `[{"name": "Gênesis", "chapters": [["v1", "v2", …], …]}, …]`.
- **Telas:** botão *Telas* → escolha o monitor do telão. Ele abre em tela cheia.

## Roteiro

- [x] **Fase 1:** núcleo, músicas, Bíblia, ordem do culto, telão, avisos, servidor de rede
- [x] **Fase 2a:** vídeos, imagens e fundos (biblioteca, controles, sincronia, modo leve)
- [x] **Fase 2b:** várias saídas (telão, retorno do pregador, retorno técnico)
- [x] **Fase 2c:** telas pela rede (TV / navegador / celular / OBS)
- [ ] NDI (Fase 4b) e Chromecast (em estudo)
- [x] **Fase 3a:** app Android (`apps/android`): controle remoto completo e usar o celular como tela
- [x] Pareamento de celulares por código (Ajustes › Celular)
- [x] **Fase 3b:** app Android: enviar fotos, vídeos e músicas do celular; câmera do celular ao vivo no telão
- [x] App Android: galeria do celular na aba Mídia (tocar = enviar e projetar) e tela "Tocando agora"
- [x] **Fase 4a:** cenas (câmera, câmera + legenda, lado a lado, picture-in-picture, só legenda), câmeras do
  computador (webcam/placa de captura via ffmpeg) e de celular, saída de transmissão para o OBS
- [x] App Android se atualiza pelo Lumen do computador (QR para instalar em Ajustes › Celular)
- [ ] **Fase 4b:** NDI, transmitir direto (RTMP para YouTube/Facebook), som da mesa na transmissão,
  trocar cena pelo celular
- [ ] **Fase 5:** importar PowerPoint/PDF, quiz bíblico, sorteio, contagem regressiva
- [ ] **Fase 6:** configurações completas (básico/avançado), plugins (WebAssembly)

O design de todas as telas está no Penpot.

## Licença

Código sob a [licença MIT](LICENSE). As Bíblias incluídas têm licenças próprias (Bíblia Livre:
CC BY 4.0; NBV da Biblica Open: CC BY-SA 4.0; BPM: domínio público); veja
`crates/lumen-core/assets/bibles/LEIA-ME.md`.
