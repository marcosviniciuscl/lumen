# Lumen

Projeção para igrejas: músicas, Bíblia, vídeos, imagens, papel de parede, avisos, telas, câmeras, cenas e app Android.
Leve, rápido e feito para Linux e Windows (Mac no futuro).

## Estrutura

```
crates/lumen-core     Núcleo em Rust: músicas, Bíblia, ordem do culto, motor ao vivo (SQLite + FTS5)
crates/lumen-server   Servidor de rede: WebSocket (porta 7070) + descoberta mDNS (_lumen._tcp)
crates/lumen-render   Telão nativo: wgpu (Vulkan/DirectX/Metal) + libmpv para os vídeos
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

Para usar o programa (fora da compilação), o ícone da bandeja precisa da `libayatana-appindicator3-1`.
**No GNOME** a bandeja só aparece com a extensão AppIndicator:
`sudo apt install gnome-shell-extension-appindicator` e entrar de novo na sessão. KDE, XFCE e
Cinnamon já mostram.

Também é preciso ter o Node.js 20 ou mais novo. Para o vídeo no telão nativo durante o
desenvolvimento, rode uma vez `scripts/vendor-libmpv.sh linux` (põe a libmpv na pasta `vendor/`,
sem instalar nada no sistema).

## Rodar

```bash
cd apps/desktop
npm install
npm run tauri dev      # abre o app completo
```

Para mexer só nas telas, sem Rust: `npm run dev` e abra <http://localhost:1420>.
Esse **modo demonstração** usa um núcleo simulado (`src/lib/mock.ts`). Da Bíblia só tem
Salmos 23 e 24 e João 3, e não salva nada, mas permite testar a interface. O telão abre em outra aba do navegador.

Testes do núcleo e do servidor:

```bash
cargo test
```

Gerar o pacote (AppImage; no Windows, o instalador `.exe`). Depois, no Linux, rode
`scripts/finalizar-appimage.sh` (ver o AGENTS.md):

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

Tudo pode ser mudado depois em **Configurações** (engrenagem no canto inferior esquerdo); em
Configurações › Geral fica "Refazer assistente inicial".

Como a placa de vídeo é detectada:
- **Linux:** pelos dispositivos em `/sys/class/drm` e `/dev/dri`. Sem nenhum, a aceleração da interface é
  desligada antes de abrir a janela, para evitar a tela branca do WebKitGTK.
- **Windows:** pelo DirectX (DXGI), que informa o nome, o fabricante e a memória de vídeo, e marca o
  "Microsoft Basic Render Driver" de quem está sem driver.
- **As duas:** também pelo nome que a própria interface (WebView) usa para desenhar. Se ela estiver desenhando
  por software, o modo Leve é recomendado mesmo que exista uma placa.

## Vídeos, imagens e papel de parede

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
  para o outro.
- **Texto tira o vídeo do culto:** projetar Bíblia ou letra tira a foto/vídeo do culto do ar
  (o papel de parede fica por baixo).
- **Sincronia:** o núcleo guarda só "tocando desde tal hora, na posição tal". Cada telão calcula
  a posição sozinho e acerta quando chega um comando (tocar, pausar, pular); tocando, só corrige
  deriva grande (mais de 3 s no telão), para o vídeo não engasgar com saltos.
- **Níveis do telão (de baixo para cima):**
  - **0 · Papel de parede:** configuração (Configurações › Vídeos e imagens, ou "Usar como papel de parede" no menu
    de uma mídia). Aparece quando nada está por cima, no F2 e quando um vídeo sem repetição termina.
  - **1 · Mídia:** foto ou vídeo. Projetar uma foto/vídeo tira o texto.
  - **2 · Texto:** letra, Bíblia, textos. Entra por cima da mídia que já está no ar.
  - Aviso, logo e tela preta ficam por cima de tudo.
  - **Música (áudio)** não aparece no telão: só toca, pela saída de som do computador do operador.
  - O painel *Ao vivo* mostra o que está em cada nível, com ✕ para tirar só aquele nível, e
    *Tirar tudo* volta ao papel de parede.
- **Fundo da Bíblia:** Configurações › Bíblia › *Fundo dos versículos*: **Sem fundo** (preto liso)
  ou uma **imagem** da Mídia (vídeo não, para não tirar a atenção de quem lê). Enquanto um versículo
  está no ar, ele fica no lugar do papel de parede e da mídia; ao sair da Bíblia, tudo volta. O menu
  de uma imagem na Mídia tem *Usar como fundo da Bíblia*.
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
- **Telão nativo:** o telão de apresentação num monitor (HDMI) é desenhado direto pela placa de
  vídeo (wgpu) e os vídeos tocam pela libmpv, com decodificação na placa. Gasta bem menos que a
  versão web e não depende do GStreamer. Se faltar placa ou libmpv, abre sozinho a versão web.
  Para desligar: *Configurações › Desempenho › Telão HDMI nativo*. Esc ou duplo clique fecham.
- Cronômetro da pregação e recado ao pregador também ficam no painel da direita (*Retornos*).
  O relógio do culto começa na primeira coisa posta no ar.

### Telas pela rede (TV, celular, outro computador, OBS)

*Telas → Conectar nova tela → TV / Navegador*. Qualquer aparelho na mesma rede abre a tela no
navegador, sem instalar nada:

- O endereço aparece na configuração da tela, com QR code: `http://<ip-do-computador>:7070/#/output/<id>`.
  Só `http://<ip>:7070` mostra uma página para escolher a tela (boa para controle remoto de TV).
- Precisa do acesso pela rede ligado (**Configurações › Controle remoto**). O cartão mostra quantos aparelhos estão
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
  aparelho (Arquivos abre outras pastas). **Toque** num arquivo, ou em **Projetar**: ele entra no ar
  **na hora, direto do celular**, e o computador grava uma cópia enquanto toca, que aparece em **Mídia**
  quando chega inteira (desligue em Configurações › Vídeos e imagens › "Guardar o que o celular
  projetar"). No computador, a barra cinza mostra o que já chegou. O que já está no computador (mesmo nome e tamanho, com um
  ✓ verde) abre de lá. O app abre **Tocando agora** com barra, −10/+10 s, tocar/pausar, volume e "Parar
  e limpar a tela".
- **Guardar no computador:** **segure** o arquivo e toque em **Só enviar**. Com vários selecionados,
  "Projetar" envia todos: o primeiro vai ao ar e os outros entram no culto.
- **Vídeo ou música lidos do celular:** fique no Wi-Fi até acabar; se a rede cair, eles esperam e
  seguem de onde pararam. Para algo importante, prefira **Só enviar** antes.
- **Câmera pelo cabo USB:** ligue o celular ao computador com um cabo de dados e a imagem vai por
  ele, sem Wi-Fi e sem "Ancoragem USB" (aparece "Transmitindo pelo cabo"). Uma vez só, no celular:
  ative as Opções do desenvolvedor (toque 7 vezes no número da versão, em "Sobre o telefone"), ligue a
  **Depuração USB** e aceite o aviso ao ligar o cabo. Com ela, o computador autorizado consegue
  controlar o aparelho: no celular de um voluntário, peça permissão e desligue depois. O controle do
  app continua pelo Wi-Fi.
- **Na tela da câmera:** à direita ficam o **flash** (aceso enquanto transmite), o **zoom** e o
  **cadeado**, que trava foco, brilho e cor no que está no meio da imagem, para ela não "piscar".
- **Controle do celular:** em Cenas, **Controlar** ao lado da câmera do celular: escolher a lente,
  zoom, brilho, cor do branco, flash, foco (clique na imagem), qualidade, quadros por segundo, apagar
  a tela dele, fixar o app, "Não perturbar" e pausar; mostra bateria, temperatura, sinal e
  velocidade. Vale no Wi-Fi e no cabo.
- **Apagar a tela do celular:** em Configurações › Controle remoto, escolha **Só o brilho** (padrão)
  ou **Bloquear a tela**. Bloqueado, o celular continua filmando; na primeira vez ele pede para
  autorizar o Lumen como administrador do dispositivo (só para bloquear). O computador não
  desbloqueia. Se o aparelho cortar a câmera bloqueado, fica só no brilho. Para desinstalar o app,
  antes desligue essa autorização nas configurações do Android.
- **Sugestões automáticas:** uma faixa no alto da janela avisa quando o telão engasga, a webcam
  trava várias vezes ou o disco está acabando, com um botão para a tela que resolve. O Lumen só
  sugere; "Agora não" esconde até o problema passar.
- **Celular como tela:** em *Mais › Telas*, com a função **Apresentação**, o celular mostra o telão em
  vídeo, com cenas, vídeos, Bíblia e câmeras, mesmo sem projetor ligado. Pelo **cabo USB** ou pelo Wi-Fi;
  ligar ou tirar o cabo troca sozinho. Em **Telas e saídas**, escolha Auto (padrão), 720p ou 1080p. Sem
  som (ele sai do computador), até 2 celulares. Sem placa NVIDIA, fica em 720p.
- **SRT ou WebRTC:** em Configurações › Controle remoto › **Transmissão da câmera** escolha como a
  câmera do celular vai pelo Wi-Fi. **SRT** (padrão) aguenta melhor rede ruim; **WebRTC** tem menos
  atraso e baixa a qualidade sozinho. A troca vale na hora. Se a rede não deixar passar (UDP
  bloqueado), a imagem segue pelo jeito direto.
- **Placa NVIDIA:** se o computador tiver uma, é ela que decodifica a câmera do celular; se não der,
  o processador assume sozinho.
- **Qualidade da câmera:** **Auto** (padrão) muda a taxa sozinha conforme a rede, sem piscar. Leve,
  Normal e Alta ficam fixas; com a rede fraca, o app avisa e oferece a Auto.
- **Câmera ao vivo:** no app, ícone de câmera. O celular transmite o vídeo (H.264) pelo Wi-Fi
  (meta de 30 quadros por segundo em 720p, sem som) e aparece em **Mídia › Câmeras**; "Projetar" põe no nível 1. Se o
  celular desconectar, a câmera sai do telão sozinha. Serve para mostrar quem está falando, uma
  apresentação das crianças, um batismo. Para transmissão
  profissional (várias câmeras, cenas), veja "Cenas e transmissão".
- **iPhone (ou qualquer celular, pelo navegador):** em Configurações › Controle remoto, aponte a câmera do
  iPhone para o QR "iPhone: abrir" e digite o PIN. Tem Ao vivo, Bíblia, Mídia (envia do celular) e Cenas.
  Para abrir como um app: Safari › Compartilhar › **Adicionar à Tela de Início** (o atalho pede o PIN
  uma vez). Em outra rede, abra de novo pelo QR. Não filma: para câmera, use o app Android.
- Só celulares pareados enviam arquivos e transmitem.
- **Instalar e atualizar o app:** o computador distribui o APK (QR em Configurações › Controle remoto, página
  `/app`). O app instalado confere a versão a cada conexão, baixa a nova sozinho e pede para
  instalar. Para pôr uma versão nova no computador: `scripts/android-app.sh` (detalhes no
  `apps/android/LEIA-ME.md`).

### Cenas (pranchas 14 e 15)

- **Tela Cenas** (menu da esquerda): cada saída marcada **Usar cenas neste telão** tem *Prévia* e
  *No ar*. Clique numa cena = prévia; duplo clique = direto ao ar; **Corte** ou **Transição** (com
  duração) troca. Teclas 1–9 = prévia, Alt + número = ao ar. Arraste para reordenar.
- **Som à vista:** cada cena tem uma barra de som, mesmo em silêncio, e um selo só quando há problema
  (*fora do ar*, *sem saída*); barra cinza é som que chega ao Lumen, mas não sai para o público. À
  direita, **Som** tem uma linha por canal em uso (estado, mudo e volume; as saídas continuam na tela
  Som) e **Fontes** é uma lista curta: desligar fica no **⋯**, e as câmeras desconectadas, num
  aviso só.
- **Modelos prontos:** Projeção, Pregador + projeção, Pregador, Câmera 2, Projeção + câmera no canto,
  Louvor e Logo. *Editar* abre o editor: camadas (câmera, projeção, legenda, nome do pregador, logo,
  fundo) arrastando no quadro 1920×1080, com guias, cantos arredondados, borda, sombra, espelhar,
  animação de entrada, Ctrl+Z, "Salvar como novo modelo" e "Restaurar modelo".
- **Mouse e teclado como no OBS:** cantos redimensionam sem deformar, **Shift** estica livre,
  **Alt + arrastar a borda corta a fonte** (a borda fica verde; para fora devolve o corte),
  **Ctrl** desliga as guias enquanto arrasta, **Ctrl + clique** seleciona mais de uma camada.
  **Ctrl+R** tira o corte, **Ctrl+F** cabe na tela, **Ctrl+S** estica na tela, **Ctrl+D** centraliza.
  O corte também pode ser digitado no painel da direita.
- **Fontes e cenas, como no OBS:** cada câmera, tela, janela ou página ligada é uma entrada; a mesma
  entrada pode estar em várias cenas. Nas cenas prontas, a primeira câmera ligada entra sozinha.
- **Som desta cena** (no editor): marque o que sai na igreja com a cena no telão (vídeo, música,
  quiz, páginas e programas do computador). Nada marcado: o som fica como está. O som de um programa
  é o do programa inteiro, não de uma janela só.
- **Usar cenas** (Configurações › Geral, ou Telas): desligado, o telão mostra só o que é projetado e a
  tela Cenas some. Vem desligado numa instalação nova.
- **Automações** (aba da tela Cenas): para cada conteúdo (Bíblia, música, vídeo, foto…), a cena que
  entra e a que fica quando ele sai.
- **Câmeras:** as dos celulares (app) e as **deste computador**: webcam ou placa de captura
  HDMI-USB, lidas pelo **ffmpeg** (`sudo apt install ffmpeg` no Linux).
- No celular, a aba **Cenas** aparece quando alguma saída usa cenas: prévia/ar, Transição/Corte e
  ajuste rápido (layout, câmera da cena).
- No celular, **Projetar** (ou tocar no arquivo) não guarda nada no computador: o vídeo é lido do
  celular pelo Wi-Fi, e foto e música vão numa cópia apagada depois. O que já está no computador
  abre de lá. Para guardar, use **Só enviar**.

### Transmissão (prancha 08)

- **Letra por cima da câmera no OBS:** fonte *Navegador* com `http://<ip>:7070/overlay/letra`
  (1920×1080, fundo transparente). Estilos: `?estilo=faixa|legenda|centro|canto`; `&nome=1` mostra o
  nome do pregador quando não há letra.
- **Controle do OBS** (obs-websocket 5, já vem no OBS 28+): endereço e senha; troca cena do OBS
  sozinho ao projetar vídeo, Bíblia, música ou tela preta; botões Transmitir e Gravar.
- **Transmitir direto (sem OBS):** o ffmpeg grava a tela escolhida (o telão ou uma saída de cenas) e o
  **som da mesa** (entrada de áudio) e manda por RTMP para YouTube/Facebook. Informe servidor e chave.
- **NDI:** ainda não. Para vMix/Resolume, use o endereço do overlay (navegador).

### Interativos (prancha 10)

- **Contagem regressiva** antes do culto (minutos ou horário, título e subtítulo).
- **Quiz bíblico:** perguntas com 4 alternativas; a igreja vota pelo celular, **sem instalar nada**:
  QR no telão abre `http://<ip>:7070/quiz`. Pontos por acerto e rapidez; ranking no telão.
- **Sorteio** de nomes ou números (sem repetir, se quiser).
- No app Android, em *Mais*: controle do quiz e do sorteio enquanto eles acontecem. A contagem começa no computador.

### Apresentações: PowerPoint e PDF (prancha 09)

- Ficam em **Mídia › Apresentações**, junto de vídeos e áudios (não têm item próprio no menu).
  *Importar* (ou arrastar o arquivo para a Mídia) converte PowerPoint (.pptx/.ppt), Keynote
  exportado, Impress (.odp) e PDF: cada slide vira **imagem** (fiel ao original) ou **texto** (usa as
  cores e fontes do Lumen). Clique num slide para deixá-lo de fora; *Salvar na mídia* ou *Salvar e
  projetar*. Depois é só *Projetar*; Próximo (→, botão, celular) passa os slides.
- **Pelo celular:** Mídia › Do celular › **Apresentação** (ou *Arquivos*) manda um PowerPoint ou PDF;
  o computador converte, guarda e projeta. Em Do computador › Apresentações o celular projeta as
  que já estão guardadas.
- Precisa do **LibreOffice** e do **poppler-utils** no computador
  (`sudo apt install libreoffice-impress poppler-utils`).

### Plugins (prancha 04)

- Liga/desliga os módulos incluídos (Cenas, Transmissão, Importar, Interativos, Controle pelo
  celular); desligado só sai do menu. Plugins de terceiros (WASM) ainda são proposta.

### Configurações (pranchas 13a, 13b e 13c)

Engrenagem no canto de baixo do menu. Páginas em três grupos (Uso diário, Conexões, Sistema), com
busca e o interruptor **Mostrar opções avançadas** (itens marcados em roxo). Tudo grava sozinho; a
barra laranja marca o que está diferente do padrão e cada cartão tem **Restaurar**.

- **Texto e slides:** perfis prontos (Padrão, Telão grande, Sala pequena, Foco em transmissão, Alto
  contraste), fonte, tamanho, peso, sombra, alinhamento, posição (topo, meio, rodapé), máximo de
  linhas por slide (as músicas que já estão no culto são divididas de novo), referência do versículo
  e nome e autor da música. Vale igual no telão HDMI, nas telas pela rede e no app.
- **Geral** (abrir ao ligar o computador, ao fechar a janela, relatar um problema), **Aparência**, **Bíblia** (fundo dos
  versículos: sem fundo, um dos 8 fundos prontos ou uma imagem sua), **Músicas** (slide vazio no fim), **Vídeos e
  imagens** (ao terminar o vídeo: sumir ou ficar no último quadro; **saída de som**: alto-falante, HDMI do telão ou
  placa da mesa de som, com **Testar o som**) e **Telas e saídas**.
- **Controle remoto:** a função de cada aparelho (Administrador, Operador, Músico, Pregador, Só
  tela, Só câmera), conferida no computador a cada comando; o app mostra só o que ela permite e muda na
  hora; mídia enviada do celular (enviar, mexer na de outros,
  avisar quem enviou, aprovar no computador antes de ir ao telão, por quantos dias guardar); PIN.
- **Atalhos e MIDI:** troque a tecla de cada ação; controles MIDI (pedaleira, teclado musical, mesa)
  com **Aprender**. No Linux o Lumen lê o MIDI direto de `/dev/snd`, sem instalar nada; no Windows,
  pelo MIDI do próprio sistema.
- **Backup e sincronização:** cópia agora ou automática (uma por dia), com a mídia se quiser. Numa
  pasta do Google Drive, OneDrive ou Dropbox, a cópia vai para a nuvem. **Restaurar** troca o banco e
  reinicia o Lumen (o banco de antes fica guardado como `lumen.db.antes`).
- **Desempenho e rede:** perfil, motor gráfico (Vulkan, OpenGL ou DirectX 12; vale ao abrir de novo),
  quadros por segundo dos telões, porta, descoberta automática (mDNS), placa de rede, aparelhos
  autorizados, nível de log (arquivo `lumen.log`, botão **Abrir pasta de logs**), teste de telas e
  rede, e a mesma configuração em texto (`lumen.toml`) para editar e exportar.

#### Relatar um problema

Em Configurações › Geral › **Relatar um problema**:

1. Ligue o **Modo de depuração** (a barra de cima mostra **Depuração** enquanto ele está ligado).
2. Repita o que deu errado.
3. Escreva o que aconteceu e clique em **Gerar relatório**.
4. Envie o arquivo (ou **Copiar o texto**) e depois desligue o modo: o registro cresce rápido.

O relatório tem a versão, o sistema, a placa de vídeo, os monitores, os telões, o que está no ar, as
configurações e o fim do `lumen.log`. Senhas, chaves de transmissão e o PIN não vão. Fica em
`~/.local/share/app.lumen.desktop/logs/relatorios/` no Linux e em
`%LOCALAPPDATA%\app.lumen.desktop\logs\relatorios\` no Windows.

Referências de desenho: `docs/design/` (PNG de todas as telas do Penpot).
- **Linux:** precisa dos plugins do GStreamer (`gstreamer1.0-plugins-good`, `-bad`, `-libav`).

## Bíblias

O Lumen já vem com três traduções de licença livre, instaladas na primeira vez que abre
(`crates/lumen-core/assets/bibles`, veja o `LEIA-ME.md` de lá): **Bíblia Livre (BLIVRE)**,
**Nova Bíblia Viva (NBV)** e **Bíblia Portuguesa Mundial (BPM)**.

ARA, ARC, NVI, NAA, NTLH, NVT etc. têm direitos autorais e não vão junto com o programa.
Quem tiver os arquivos importa na tela da Bíblia ou em Configurações › Bíblia:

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
| F1 / F2 / F3 / F4 | limpar texto / só o papel de parede / logo / tela preta (aperte de novo para voltar) |
| Ctrl K | buscar tudo: versículo, música, mídia, apresentação, cena, ação, configuração |
| Ctrl B | Bíblia |

- **O que fica por cima:** o último que você colocou no ar. Com o número do sorteio na tela, um vídeo
  projetado em seguida cobre o sorteio; sortear de novo traz o sorteio para cima. Fundo em loop fica
  sempre atrás da letra.
- **Som:** a música e o som dos vídeos saem mesmo com o telão fechado, pelo aparelho escolhido em
  Configurações › Vídeos e imagens.
- **Tela de Som:** crie quantas saídas quiser (Igreja, Lado de fora, Técnico…), cada uma com o seu
  aparelho e volume, e marque por onde sai cada som: vídeo, música, quiz e navegador. Cada saída
  precisa de um aparelho próprio. Os medidores mostram o que está tocando, e cada cena pode abaixar
  a música ou deixá-la muda. O Visualizar sai só pelo técnico. O navegador em várias saídas
  funciona no Linux, com PipeWire.
- **Som do computador inteiro** (Linux): na tela de Som, ligue "Passar o som do computador pelo
  Lumen". Cada programa (Chrome, VLC…) vira um canal, com volume e saídas. Um programa novo começa
  só no Técnico, para nada sair na igreja sem querer; sem uma saída do técnico, ele fica sem som até
  você marcar outra. Com a chave ligada, as teclas de volume do computador não mudam o som. Ao
  desligar a chave ou fechar o Lumen, tudo volta ao normal.
- **Músicas:** `[Verso 1]`, `[Coro]`… marcam seções. Uma linha em branco começa um novo slide.
  Blocos com mais de 4 linhas são divididos sozinhos.
- **Cifras:** escreva os acordes na linha de cima da letra, como nos sites de cifra (dá para colar
  direto), ou entre colchetes no meio da letra (`[D]Te lou[G]varei`). Linhas só de acordes
  (`[Intro] D G A`, `Solo: Em C`) e tablaturas também valem. **No telão só aparece a letra.**
- **Abas da música** (prancha 01): *Slides*; *Letra* (a letra corrida, clique para projetar);
  *Acordes* (a cifra, com **−½ / +½** e escolha do tom deste culto, sem mudar a música da
  biblioteca); *Configurar* (tom do culto, artista, tom da cifra, andamento e CCLI). No celular, quem
  tem a função **Músico** vê a cifra do slide no ar.
- **Bíblia:** digite como fala (`sl 23 1`, `jo 3:16`, `1co 13`, `jó 1 21`) e aperte **Enter**, ou
  clique no versículo. O capítulo inteiro vai junto: **→, Próximo, o celular ou o volume passam
  para o versículo seguinte**, e no fim do capítulo seguem para o próximo. Na tela, o versículo no ar
  fica em vermelho e o próximo em roxo. Para preparar o culto, *Adicionar ao culto* (ou Shift + Enter)
  guarda só o trecho digitado. Versões: veja [Bíblias](#bíblias).
- **Busca (Ctrl K):** digite `jo 3 16` e Enter projeta o versículo; o nome de uma música, vídeo,
  imagem ou apresentação projeta na hora (**Ctrl + Enter** só põe na prévia). Também acha cenas,
  ações (Limpar, Preto, Próximo…), configurações (abre a página e marca a opção) e telas do menu.
  Tudo pelo teclado: ↑ ↓, Enter, Esc. Sem acento e sem maiúscula ("joao" acha João).
- **Telas:** botão *Telas* → escolha o monitor do telão. Ele abre em tela cheia.
- **Bandeja do sistema:** o ícone do Lumen fica perto do relógio, com Abrir, Anterior, Próximo,
  Limpar o telão, Tela preta, Abrir ao ligar o computador e Sair. Em Configurações › Geral, *Ao
  fechar a janela* escolhe entre sair ou continuar na bandeja (com os telões ligados).
- **Abrir ao ligar o computador:** Configurações › Geral (ou o menu da bandeja). No Linux cria
  `~/.config/autostart/lumen.desktop` (no AppImage, aponta para o arquivo `.AppImage`); no Windows,
  a entrada "Lumen" em `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.

## Roteiro

- [x] **Fase 1:** núcleo, músicas, Bíblia, ordem do culto, telão, avisos, servidor de rede
- [x] **Fase 2a:** vídeos, imagens e fundos (biblioteca, controles, sincronia, modo leve)
- [x] **Fase 2b:** várias saídas (telão, retorno do pregador, retorno técnico)
- [x] **Fase 2c:** telas pela rede (TV / navegador / celular / OBS)
- [ ] NDI e Chromecast (em estudo)
- [x] **Fase 3a:** app Android (`apps/android`): controle remoto completo e usar o celular como tela
- [x] Pareamento de celulares por código (Configurações › Controle remoto)
- [x] **Fase 3b:** app Android: enviar fotos, vídeos e músicas do celular; câmera do celular ao vivo no telão
- [x] App Android: galeria do celular na aba Mídia (tocar = enviar e projetar) e tela "Tocando agora"
- [x] **Fase 4a:** cenas (câmera, câmera + legenda, lado a lado, picture-in-picture, só legenda), câmeras do
  computador (webcam/placa de captura via ffmpeg) e de celular, saída de transmissão para o OBS
- [x] App Android se atualiza pelo Lumen do computador (QR para instalar em Configurações › Controle remoto)
- [x] **Fase 4b:** cenas no padrão dos programas de transmissão (prévia/ar, editor, vagas de câmera,
  automação), controle do OBS, overlay de letra, transmitir direto por RTMP com som da mesa
- [x] **Fase 5:** importar PowerPoint/PDF, quiz bíblico com votação pelo navegador, sorteio, contagem regressiva
- [x] **Fase 6:** ajustes avançados, tela de plugins (módulos incluídos)
- [x] **Fase 7:** telão HDMI nativo (wgpu + libmpv); AppImage e instaladores com a libmpv dentro
- [x] **Fase 8:** configurações completas: estilo do texto, funções por aparelho com aprovação no
  computador, atalhos e MIDI, backup, porta e log
- [x] Cifras: acordes na letra, tom por culto (transpor), abas Letra, Acordes e Configurar; cifra no
  celular do músico
- [x] Bíblia: Próximo passa sempre para o versículo seguinte (e para o próximo capítulo)
- [x] Apresentações (PowerPoint/PDF) guardadas na Mídia; envio pelo celular
- [ ] Plugins de terceiros (WebAssembly), NDI, chroma key e desfoque de fundo nas cenas

O design de todas as telas está no Penpot.

## Licença

Código sob a [licença MIT](LICENSE). As Bíblias incluídas têm licenças próprias (Bíblia Livre:
CC BY 4.0; NBV da Biblica Open: CC BY-SA 4.0; BPM: domínio público); veja
`crates/lumen-core/assets/bibles/LEIA-ME.md`.

Os pacotes prontos (AppImage e instaladores do Windows) levam a [libmpv](https://mpv.io), que é GPL;
por isso esses pacotes, como um todo, são distribuídos sob a GPL. O aviso de licença dela vai junto
(`COPYRIGHT-libmpv.txt`); o código-fonte está em https://github.com/mpv-player/mpv.
