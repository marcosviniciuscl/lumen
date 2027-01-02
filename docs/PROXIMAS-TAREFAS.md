# Próximas tarefas

O Windows tem a sua lista do que falta conferir: [WINDOWS.md](WINDOWS.md).

Leia antes o `AGENTS.md` (regras, estrutura, comandos).

## Celular como tela em vídeo (02/01/2027)

App 0.9.23: a Apresentação do modo tela recebe o telão em H.264 (cabo USB, SRT, WebRTC ou direto), no
lugar da página web. Qualidade Auto, 720p ou 1080p em Telas e saídas. Saíram do Mais o Culto e a
contagem regressiva (pedido do usuário). Testado só no computador, sem um celular de verdade.

App 0.9.24: no primeiro teste o celular ficou em "Conectando ao telão…". No computador, o desenho parava
ao mudar de tamanho (e podia parar já no começo); consertado, com teste. No celular, o registro indica que
o player recusou a imagem, sem dizer por quê: agora ele tenta três jeitos (chip sem espera, chip comum,
processador), troca de caminho sozinho se em 7 s nada aparecer e manda o motivo ao registro do Lumen
("o celular não mostrou a imagem").

Falta conferir no Moto E32: se o vídeo abre e quanto atrasa; puxar e ligar o cabo; SRT e WebRTC;
Auto com Wi-Fi fraco; tela parada por muito tempo; cena com vídeo e câmera; o peso no computador com
o telão aberto.

Ideias deixadas de fora: som no celular; retornos do pregador e do técnico em vídeo; monitor virtual
do sistema (teria de servir em vários Linux e no Windows).

## Câmera do celular: cabo USB e o que vem depois (02/01/2027)

Pedido do usuário, nesta ordem: 1) cabo USB (feito, app 0.9.19); 2) qualidade **Auto** (padrão, muda
sozinha) e avisos de rede (feito; falta ver no celular com Wi-Fi fraco); 3) flash, zoom, foco e brilho travados (feito; falta ver no celular); 4) decodificar na placa NVIDIA (feito; medido com 1080p: cerca de um terço menos processador, porque
a conversão de cores continua nele);
5) SRT (`srtdroid` 1.9.0, a última que compila sem subir o Android Gradle Plugin; feito, falta testar
no celular); 6) WebRTC (`webrtc-sdk` e `str0m`, aprovados; feito, falta testar no celular).

Controle do celular pelo Lumen (app 0.9.21): feito, falta testar no celular, em especial quais lentes
o Moto E32 libera. Nas
configurações só SRT e WebRTC ("Atual" não aparece como opção); pelo cabo vai o canal direto.

Falta conferir no celular: cabo com "Depuração USB"; puxar e ligar o cabo transmitindo; a imagem pelo
cabo com o Wi-Fi do celular fraco. No próximo AppImage, conferir que o `adb` foi junto e roda.

App 0.9.22 (02/01/2027): consertados a lista de câmeras vazia ("Escolher"), o brilho que não voltava
e as barras do painel; **Bloquear a tela** (opção no Lumen), **Fixar o app** e **Não perturbar**.
Falta ver no Moto E32: se a câmera continua bloqueada (por uns 10 minutos, na bateria), se **Apagar a
tela** desligado acende a tela, e os pedidos de autorização.

Para depois (pedido do usuário): modo **dono do aparelho**, para um celular da igreja (travar no
Lumen e atualizar sozinho). Precisa de um botão no app para deixar de ser dono.

## Projetar do celular, guardando a cópia (01/01/2027)

App 0.9.18: "Projetar" usa o arquivo do computador se já estiver lá; senão entra no ar direto do
celular (vídeo, música e foto) e o computador grava a cópia enquanto toca (opção ligada por padrão).
Não deu (Lumen antigo, arquivo que não abre assim): copia antes. Barra cinza e "carregando" no Ao vivo,
no cartão flutuante e no player. Comprimir a cópia ficou de fora (pedido do usuário).

Falta conferir no celular: a cópia aparecer em Mídia e a segunda vez abrir dela; vídeo gravado no
aparelho começando na hora; Wi-Fi caindo no meio; parar antes de a cópia terminar (ela continua);
música de uns 13 MB.

O usuário relatou envio muito lento (23 MB a uns 20 s por 1%) em 31/12. O registro não tem esse
envio e a causa não foi achada; o Wi-Fi do computador estava bom ao conferir.

## Entradas e som nas cenas (01/01/2027)

Pedido do usuário: como no OBS, só entradas e cenas, e o som de cada cena marcado nela. Saíram as
vagas de câmera e a escolha "só quando aparece" das fontes. App 0.9.15 (ajuste rápido sem vagas).

Falta conferir no programa aberto: as cenas guardadas continuam com as mesmas câmeras; marcar um som
numa cena e trocar de cena (o resto fica mudo na igreja e volta); janela com live: o som dela só com a
cena marcada.

## Controle para iPhone, pelo navegador (01/01/2027)

Ao vivo, Bíblia, Mídia e Cenas em `http://<computador>:7070/controle`, com o QR em Controle remoto. Sem
prancha no Penpot: segue o desenho aprovado. Testado num navegador do tamanho do iPhone, com o servidor
de verdade: PIN errado e certo, versículo e Próximo, envio de vídeo, Parar, cenas, função Músico e queda.

Falta conferir num iPhone: abrir pelo QR, "Adicionar à Tela de Início", enviar foto (HEIC vira JPEG) e
vídeo comprido, bloquear e desbloquear a tela (reconecta sozinho) e o teclado na busca da Bíblia.

## Câmera do celular em H.264 (01/01/2027)

Pedido do usuário: a câmera do app travava e a do Iriun não. O Iriun (fechado) também recebe H.264.

- **App 0.9.14:** o chip do celular comprime (meta: 30 quadros por segundo em 720p); antes era uma foto
  JPEG por quadro, no máximo 15. Não conseguiu, ou Lumen antigo: volta ao JPEG sozinho.
- No computador, cada quadro sai em poucos ms (vídeo de teste).

Falta conferir no celular: cores, imagem em pé, quadros por segundo na tela da câmera ("qps"), trocar a
qualidade e a câmera da frente com ela no telão, e sair e voltar ao Wi-Fi.

## Etapa 4, primeira parte: projetar direto do celular (01/01/2027)

- **App 0.9.13:** na Mídia, segure um vídeo e toque em "Projetar direto do celular". O computador lê
  o vídeo pelo Wi-Fi, sem guardar o arquivo; para os outros aparelhos é uma mídia como outra.
- **Wi-Fi que cai:** o vídeo e o relógio dele esperam e seguem de onde pararam. Aviso no sino depois de
  6 s; 40 s sem resposta, sai do telão.
- Testado com um "celular" de mentira: queda de 3 s no meio, volta e fim do vídeo; e o servidor do app
  entregando o arquivo inteiro e em pedaços.

Sem prancha no Penpot. Falta conferir com o celular de verdade: vídeo comprido, avançar e voltar, tela
apagada, sair do Wi-Fi no meio e o "Parar de enviar" da notificação.

## Etapa 3 do som: som do computador inteiro (01/01/2027)

- **Chave na tela de Som** ("Passar o som do computador pelo Lumen", desligada por padrão, só Linux).
- **Um canal por programa**, com volume, mudo, medidor e saídas. Programa novo começa só no Técnico;
  a escolha de cada um fica guardada.
- Fechou, caiu ou desligou a chave: a saída padrão do sistema volta sozinha.
- Testado num PipeWire separado: programa novo não vaza para a igreja, sem estouro ao começar, dois
  programas juntos, programa preso a uma caixa e queda de verdade do Lumen.

Sem prancha no Penpot (segue a tela de Som). Falta conferir no programa, com placas de verdade:
Chrome e VLC, tirar e pôr a placa USB com a chave ligada e fechar o Lumen com um programa tocando.

## Etapa 2 do som: tela de Som (01/01/2027)

- **Saídas** à vontade, com aparelho, volume, medidor e teste; **canais** (vídeo, música, quiz,
  navegador, Visualizar) com volume, mudo, medidor e as saídas de cada um.
- **Cenas:** medidor na cena no ar e a escolha de abaixar ou calar a música.
- **App 0.9.12:** só guarda o som da cena (o 0.9.11 o apaga ao ajustar a cena pelo celular).
- Testado num PipeWire separado: duas saídas a 3 ms uma da outra, cada uma no seu volume, e o som
  do navegador nas duas.

Sem prancha no Penpot (desenho aprovado na conversa). Falta conferir com duas placas de verdade:
eco entre as saídas, tirar e pôr a placa USB com o som tocando, e uma página do navegador.

## Etapa 1 do som e do dia a dia (01/01/2027)

Lista do usuário depois da virada, aprovada em 4 etapas. Feita a primeira:

- **Visualizar** na Mídia: só na janela, com som só pela saída do técnico.
- **Volume próprio** de cada mídia e **começo suave** (1,5 s).
- **Bíblia** volta onde estava e mostra os capítulos abertos antes.
- **Webcam que trava muito:** um aviso e espera maior (na virada, uma reabriu 40 vezes em 38 min).
- **App 0.9.11:** "Só enviar" e "Manter a tela acesa".
- `npx tauri dev` abria a janela sem estilo às vezes: corrigido em `vite.config.ts`.

Sem prancha no Penpot: Visualizar e "Abertos antes". Falta conferir no programa: a prévia com um
vídeo de celular em HEVC, o som numa segunda placa, o começo suave na mesa e o app num celular.

**Próximas etapas (mostrar o roteiro antes de programar):**

2. **Tela de Som:** feita (acima).
3. **Som do computador inteiro:** feito (acima).
4. **Celulares:** projetar sem copiar o arquivo (feito) e controle web para iPhone (feito). DLNA e Chromecast
   ficaram de fora (pedido do usuário).

## Captura leve, automações, Bíblia em partes e Parar no app (31/12/2026)

Pedido do usuário, no dia da virada (na reunião ele usa a 0.2.5 instalada):

- **Captura de tela e navegador** vão ao telão sem JPEG. Medido em Full HD: a captura leva uns 12 ms
  por quadro (antes, 59 ms só de JPEG); o navegador, 29,9 quadros por segundo.
- **Automações:** aba em Cenas, com a cena ao entrar e ao sair. Vídeo por cima de versículo agora troca.
- **"Usar cenas":** chave geral.
- **Bíblia:** máximo de linhas do versículo (Configurações › Bíblia), em até 3 partes.
- **App 0.9.10:** Parar em Ao vivo, Bíblia e Mídia.

Sem prancha no Penpot: Automações, "Usar cenas" e a faixa Parar.

Falta conferir no app: captura de janela e navegador no telão, as automações com câmera, a letra dos
versículos divididos no projetor e o Parar no celular.

## Avisos de celular, fim do vídeo e botão direito (27/12/2026)

Pedido do usuário, na igreja:

- **Sino:** celular que conecta ou sai não avisa mais (nem o usado como tela); a barra de baixo já
  mostra. Os avisos desse tipo que estavam guardados saem ao abrir. Continuam: celular autorizado,
  código errado e TV pela rede.
- **Fim do vídeo e da música:** saem do ar de verdade e o selo some. "Ver de novo" só aparece com
  "ficar no último quadro" ligado. Marcar "Repetir" na Mídia passou a valer também para o vídeo que
  já está no culto ou no ar.
- **Botão direito:** abre as opções do item em Mídia, Apresentações, Músicas, Culto, slides,
  versículos, Cenas (cenas e fontes), camadas do editor, monitor Ao vivo e Telas. O menu do
  navegador não abre mais.
- **Barra do fade em Cenas:** a parte roxa agora sobe de baixo até a bolinha, e o tempo muda
  enquanto se arrasta.

**Falta conferir (o usuário testa):** deixar um vídeo e uma música chegarem ao fim, no telão e no
celular; o botão direito em cada tela da lista; arrastar a barra do fade.

## Funções dos celulares e "Só câmera" (27/12/2026)

Pedido do usuário: emprestar o celular de alguém só como câmera, cada função ver só o que é dela, o
modo escolhido ficar até a pessoa trocar na tela, e a troca no computador valer na hora. Feito no app
0.9.9 e no servidor (função `camera`). Os apps antigos continuam mostrando tudo (o computador recusa
o que a função não permite).

**Falta conferir (o usuário testa, com celular):**

- entrar com o código escolhendo "Só câmera"; fechar e abrir o app;
- trocar a função no computador com o app aberto, passando por todas;
- câmera e tela escolhidas em Mais: o botão voltar não sai, e fechar o app também não;
- na câmera "Só câmera", a versão nova do app aparece em cima dos botões (só fora do ar).

**Cuidado:** um Lumen de antes desta mudança não conhece "Só câmera". Aberto com os mesmos dados, ele
esquece os celulares autorizados e cria outro PIN (`Pairing::load` volta ao padrão).

## Mouse fora do telão (27/12/2026)

Pedido do usuário: o mouse não aparecer no outro monitor. Com o telão aberto no projetor, ele para na
borda da tela do operador; em cima do telão em tela cheia, o cursor e a dica de fechar não aparecem
nunca. Opção "Manter o mouse fora do telão" em Configurações › Geral, ligada por padrão. Conferido num
servidor X11 separado, com movimentos simulados (`mouse.rs` explica a fresta do X11 e como foi
fechada).

**Falta conferir (o usuário testa):** empurrar o mouse para o projetor com o telão aberto e depois de
fechá-lo. No Windows, a barreira é o `ClipCursor`.

## Telão no monitor errado e vídeo pausado que voltou a tocar (27/12/2026)

Relato do usuário na igreja: tirou a energia do divisor HDMI e, ao religar, a projeção ficou na tela
do notebook e o telão mostrou o papel de parede do Linux. Depois, um vídeo pausado voltou a tocar
sozinho com o controle mostrando pausa.

- **Monitor:** ele sumiu e voltou em 0,3 s. O vigia só comparava a lista de monitores, a cada 1 s, e
  não viu; e o winit ignorava o pedido de voltar, porque achava que a janela já estava lá. Agora o
  vigia confere onde a janela está de verdade, leva de volta em até 3 s, reabre o telão se ela não
  obedecer e avisa no sino.
- **Vídeo:** com o telão fechado, a pausa não chegava à thread das janelas; o telão reaberto usava o
  estado de antes. Agora ele parte sempre do estado de agora.
- Conferido num GNOME sem tela, com dois monitores virtuais que piscam por 0,3 s e 0,15 s: o jeito
  antigo ficava no monitor errado, o novo voltou nas duas vezes.

**Falta conferir (o usuário testa):** desligar e religar o divisor HDMI, rápido e devagar, com um
vídeo tocando e com ele pausado.

## Vídeo sem som na mesa da igreja (27/12/2026)

Relato do usuário na igreja: "Testar som" saía na mesa (P2) e o vídeo não. O Linux tinha posto o som
do vídeo no mudo (veja "PipeWire põe o player no mudo" no `AGENTS.md`). A proteção que havia parou no
commit `d6a363e` (o mudo passou a ser lido por um aviso que a libmpv não manda) e, antes disso, só
funcionava uma vez por player. Pedido: que nunca mais aconteça, nem no vídeo nem no áudio.

- O Linux não guarda nem devolve mais o volume e o mudo do Lumen (telão, música, efeitos, janela e
  navegador embutido). Efeito colateral: volume mudado no GNOME vale só até o próximo arquivo.
- Se ainda assim o sistema puser no mudo, o Lumen tira em menos de 1 s, sempre.
- Teste novo com um PipeWire separado (`crates/lumen-render/tests/sound.rs`); com cada defeito
  reposto, ele falha.

**Falta conferir (o usuário testa):** tocar vídeo e música na mesa, trocando de um para o outro.

## Webcam sem o cabo e imagem como camada comum (27/12/2026)

Pedidos do usuário, na igreja.

- **Webcam:** tirando o cabo, ela continuava como ligada e não voltava. Agora sai do ar na hora, com
  aviso no sino, e religa sozinha na mesma cena (`watch_cameras`, em `capture.rs`). O Linux deu
  outro número ao religar (`/dev/video2` virou `/dev/video8`): ela é reconhecida pelo aparelho.
  Imagem parada por 5 s com o cabo ligado: o Lumen reabre a câmera. Webcam nova aparece sozinha na
  janela de adicionar.
- **Imagem nas cenas:** "Foto de fundo" virou "Imagem", uma camada como as outras: várias por cena,
  em qualquer tamanho, lugar e ordem. "Usar como fundo" põe na tela inteira, atrás de tudo. Arrastar
  move a camada (antes escolhia a parte da foto; isso ficou nos controles).
- Escurecer uma imagem com parte transparente (PNG) não escurece mais o que está atrás.
- **App Android 0.9.8:** o ajuste rápido mantém todas as imagens da cena; o 0.9.7 guarda só uma.

**Falta conferir (o usuário testa):**

- Tirar e pôr o cabo da webcam com ela no telão, na mesma porta e em outra.
- Uma cena com imagem de fundo e outra pequena na frente da câmera, no telão e no editor.
- No Windows, a vigia da webcam (não dá para testar aqui).

## App 0.9.7: o mesmo computador em outro IP (27/12/2026)

Pedido do usuário, com o notebook na igreja: o app pedia o código de novo porque guardava a
autorização pelo IP. Feito:

- O Lumen tem uma identificação fixa, e o app guarda a autorização por ela.
- Sem resposta no IP antigo, o app procura o computador na rede e reconecta sozinho, sem código. Com
  o Lumen 0.2.4, que não tem a identificação, reconhece pelo nome do computador.
- IP digitado à mão também não pede o código, se o computador já autorizou o celular.
- Sem conexão, o app abria preso em "Carregando…"; agora diz que está procurando e tem "Escolher
  outro computador" (também na tela do código).
- O anúncio na rede já saía só com o endereço de cada rede (a `mdns-sd` filtra): os endereços do
  Docker não chegam ao celular, não foi preciso mudar.

**Falta conferir (o usuário testa):** instalar o 0.9.7, conectar uma vez, levar o notebook para outra
rede e abrir o app.

## Converter vídeo e foto de fundo nas cenas (27/12/2026)

Pedido do usuário. Nenhum dos dois tem prancha: seguem o estilo da Mídia e do editor de cena (15).

- **Converter vídeo** (`convert.rs`): botão "Converter" em cima da miniatura dos vídeos em AV1 e
  outros formatos pesados, com a porcentagem e Cancelar; "Voltar ao original" e "Apagar o original"
  no menu ⋮. "Converter vídeos ao importar" em Configurações › Vídeos e imagens, desligado.
- **Foto de fundo** nas cenas: editor › Adicionar › Foto de fundo (ou "Usar uma foto no lugar" no
  fundo escuro). Ampliar, posição (ou arrastar), preencher/caber, girar, espelhar, escurecer, cortar
  (Alt + borda) e "Usar em todas as cenas".
- **Foto de celular em pé** saía deitada no telão nativo (faltava ler a posição anotada na foto):
  corrigido para todas as imagens.
- A limpeza da mídia vinda do celular não apaga mais a foto que é fundo de cena, papel de parede ou
  fundo do texto.
- **App Android 0.9.6:** mostra a foto na miniatura da cena e a preserva no ajuste rápido. O 0.9.5
  apaga a foto ao salvar um ajuste.

**Falta conferir (o usuário testa):**

- Converter o vídeo em AV1 dele: a porcentagem, o som, e voltar ao original.
- A foto de fundo no telão, comparada com o editor (ampliada, girada, escurecida).
- Uma foto tirada com o celular em pé, projetada pela Mídia e como fundo de cena.
- Instalar o app 0.9.8 e fazer um ajuste rápido numa cena com foto.

## Telão e janela mais leves (27/12/2026)

Pedido do usuário: melhorar mais o desempenho ("faça do 1 ao 6"). Feito:

- **Telão sem esperar o vídeo:** com vídeo tocando, tudo caía para 24 quadros por segundo e o
  desenho parava até 0,2 s. Agora o desenho mais demorado leva 1,8 ms (teste
  `video_keeps_its_own_pace`).
- **Câmera a 30 quadros no telão** (era 20 a 24): teste `camera_shows_every_frame`.
- **Prévia do telão e das câmeras** (Desempenho): a opção existia e não fazia nada; agora limita a
  cópia do telão e as câmeras na janela (Leve 1, Equilibrado 10, Completo 15 por segundo).
  "Câmeras ao mesmo tempo" não fazia nada e saiu.
- **Monitor Ao vivo copiado do telão**, como no OBS: a janela não decodifica o vídeo e as câmeras
  de novo.
- **Cor do vídeo:** H.264 1080p30 de teste caiu de 54% para 12% de um núcleo; o HEVC do celular, de
  52% para 15%. Continua no processador (a libmpv não entrega YUV por essa API): fazer na placa
  exigiria trocar a forma de o vídeo chegar ao telão.
- **Queda corrigida:** vídeo gravado com o celular em pé (H.264 com giro) derrubava o Lumen no telão
  nativo.
- **Depuração:** a bolinha não pisca mais (redesenhava a janela sem parar) e o `tauri dev` desenha
  o telão com o código otimizado.

**Falta conferir (o usuário testa):**

- O vídeo do celular gravado em pé no telão: em pé, sem cair.
- O monitor Ao vivo e o "No ar" de Cenas com o telão aberto (cópia) e fechado (desenho da janela).
- Vídeo com som: imagem e som juntos, pausar, pular e repetir.
- O processador na barra de status com câmera + projeção + vídeo.

## Cenas no telão nativo, sem versão web (27/12/2026)

Pedido do usuário para a virada do ano: um telão só (dentro e fora da igreja), com cenas, e **nada
de versão web no telão, nem como reserva**. Feito:

- O telão de apresentação, com ou sem cenas, é sempre o nativo (`output/scene.rs` repete o
  `SceneRender`). A opção "Telão HDMI nativo" saiu das Configurações e do assistente; o
  `LUMEN_RENDER=web` também. Retornos e telas pela rede continuam na versão web.
- Placa de vídeo que não abre: tenta todas as APIs (OpenGL incluído) e depois o desenho pelo
  processador, com aviso no sino. Sem nada: "Tela X não abriu" (não abre a versão web).
- Câmeras do telão: planos YUV do JPEG e a cor convertida na placa (medido: 1,3 ms por quadro
  720p contra 2,7 ms antes, só a decodificação).
- Testes novos em `crates/lumen-render/tests/render.rs` (`scene_*`): câmera ao lado da projeção,
  espelho, corte, cantos, sombra, contorno, nome, câmera desligada, legenda, logo no canto, tela
  preta, troca de cena e "Só projeção" igual ao telão sem cenas.

**Falta conferir no telão de verdade (o usuário testa):**

- Cada cena dele (Pastor, Pastor + projeção, Só projeção, Projeção no canto, Câmera 2, Louvor,
  Logo) comparando o telão com o monitor Ao vivo e a tela Cenas.
- Trocar de cena pelo celular e pelas automações (Bíblia, música, vídeo): o fade e as animações
  de entrada das camadas.
- Vídeo tocando com a cena "Pastor" (só câmera): o som continua.
- Celular como câmera (o JPEG dele) e a webcam juntos numa cena.
- Uso do processador na barra de status com câmera + projeção (comparar com a versão web de antes).

## Correções da simulação de reunião (0.2.4, 24/12/2026)

O usuário pediu uma reunião simulada na 0.2.3 instalada (cenas, câmera, Bíblia, músicas, vídeo,
interativos, celular) e depois a correção do que apareceu. Feito:

- **Telão:** "Tirar tudo" tira também o interativo e o aviso; o aviso nas cenas segue a prancha 03;
  F2/F3 cobrem as câmeras das cenas; logo sem imagem mostra só o nome da igreja, grande (não está
  no Penpot).
- **Fundo próprio das músicas e textos**, ligado por padrão (Configurações › Texto, "Atrás da
  letra"; "Usar como fundo das letras" na Mídia e no Ao vivo da imagem). Com ele, a contagem e o
  sorteio embaixo da letra não aparecem através dela.
- **Contagem** que zerou sai do telão 10 s depois (Configurações › Geral, ligado por padrão).
- **Versão da Bíblia:** a última escolhida vale na tela Bíblia, no Ctrl+K e no Ao vivo.
- **Versículo embaixo de vídeo/foto:** projetar um vídeo não tira mais o versículo; ele volta quando
  o vídeo sai.
- **"Projetar de novo" virou "Continuar projeção".** O vídeo aberto pela Mídia começa do zero (o
  núcleo e o som já começavam; a demora era da tela web, ver abaixo).
- **Queda:** o que estava no ar volta (texto, vídeo e música do ponto em que estavam, cenas,
  interativo, aviso); a câmera volta quando reconectar. Aviso no sino.
- **Aviso de cena:** saída com cenas cuja cena no ar não mostra a projeção ganha a faixa "A cena no
  ar (X) não mostra a projeção" com "Trocar para Só projeção" (não está no Penpot).
- **Menores:** nome digitado da webcam não some, câmera única já vem escolhida; Músicas: áudio não
  aparece como música e um clique abre a música; itens projetados na hora ganham o selo "na hora"
  e saem do culto num outro dia; celular que entra e sai vai só para o sino (sem balão) depois da
  primeira vez; o som não "procura" a posição a cada 5 s; webcam em MJPEG repassado (o ffmpeg caiu
  de 18% de um núcleo para ~0% e de 189 MB para 107 MB, medido nesta webcam 1280×720); nomes de
  acessibilidade nas chaves das Configurações, nas listas e nos menus "⋮"; pedido de não dormir
  direto ao GNOME, com o nome do Lumen (some o "[Invalid UTF-8]" e o aviso do GLib).
- **Conferido na 0.2.4 instalada** (atualizada pela pergunta da janelinha, telão no HDMI, fotos
  do operador e do telão a cada passo): webcam adicionada com a câmera já escolhida e o nome
  digitado mantido, em MJPEG repassado (0,7% de um núcleo); Ctrl+K "sl 23 4" saiu na versão
  escolhida na tela Bíblia (ARC); versículo + música + cena com câmera e o Lumen derrubado com
  SIGSEGV: reabriu em 2,6 s com tudo no ar e a música no ponto; vídeo da Mídia começou do zero e o
  versículo voltou quando ele saiu; contagem zerou e saiu 10 s depois; faixa "A cena no ar (Pastor)
  não mostra a projeção" e o botão de troca; aviso na cena como na prancha 03; "Tirar tudo" tirou
  versículo, contagem e aviso; F3 (só o nome "Universal") e F2 cobrindo a câmera da cena; música
  aberta com um clique, projetada com duplo clique, no preto liso; selo "na hora" no culto; nomes
  das chaves nas Configurações; o GNOME mostra `lumen-desktop` no pedido de não dormir (12).
- **Achado no reteste e corrigido:** depois da queda, a música tocava do começo por ~5 s antes de
  pular para o ponto (a libmpv recusa `seek` enquanto o arquivo carrega; agora abre já no ponto,
  `Player::load_at`, também para o vídeo do telão nativo e "Continuar projeção"); a tela Músicas
  mostrava o vídeo projetado pela Mídia (foto, vídeo e áudio agora abrem na Mídia,
  `openPicked`/`isMediaItem`); duas listas sem nome no painel (duração da transição, "Som sai em").
- **Demora do primeiro vídeo no telão web (item da simulação):** 7,7 s no primeiro vídeo depois de
  instalar; 0,25 s no seguinte. É o GStreamer refazendo o cache dos plugins
  (`~/.cache/lumen/gstreamer-registry.bin` regravado no mesmo instante em que a imagem apareceu),
  porque os plugins do pacote mudaram. Acontece uma vez por instalação/atualização. Próxima tarefa:
  preparar esse cache logo depois de instalar (o launcher, ao extrair) ou ao abrir, em segundo
  plano.
- **Visto e não mexido:** na linha do tempo do Ao vivo, as miniaturas da segunda metade do vídeo
  VID_20261218_152448_161 saíram verdes (tirar quadros com `frameVideo` nesse vídeo do celular); em
  "Continuar projeção" o mesmo vídeo aparece duas vezes (itens diferentes do culto, de sessões
  diferentes).
- **Pacotes:** só o AppImage (Linux) e o .exe (Windows), pedido do usuário. Saíram o .deb e o .msi
  (`targets` do `tauri.conf.json`, `release.yml`, AGENTS.md, README). Anotações antigas abaixo que
  falam do .deb ficaram como registro.
- **Fica para depois:**
  - **Queda do GTK na acessibilidade (não mexido):** na simulação o Lumen caiu 2 vezes enquanto a
    ferramenta de teste digitava num campo; a cópia de memória mostrou a queda na parte do GTK que
    repassa cada tecla aos programas de acessibilidade (AT-SPI). A causa provável é a ferramenta,
    que conectava e desconectava da acessibilidade a cada comando; com ela esperando, não caiu
    mais. Desligar a acessibilidade inteira tiraria os leitores de tela. Se voltar a acontecer sem
    ferramenta nenhuma, olhar a versão do `at-spi2-atk`/GTK do pacote.
  - **Celular "moto e32" que conecta e cai em ~1 s:** o registro mostra "conectou" e, 1,3 s depois,
    "desconectou: aparelho", repetidamente. Causa provável (não confirmada sem o aparelho): o app em
    segundo plano, que o Android acorda e congela. O app 0.9.4 desconecta em segundo plano (veja
    abaixo); **falta conferir no aparelho** se parou.
  - `ShowCamera` continua tirando o texto do ar (regra antiga, mantida).

## Transmissão e OBS removidos (27/12/2026)

Pedido do usuário ("pode remover esse recurso de transmissão por enquanto"; ele não quer usar o
OBS). Saíram a tela Transmissão e o módulo "Transmissão e OBS" de Plugins (transmissão direta por
RTMP, letra para o OBS em `/overlay/letra`, controle do OBS, NDI), a página Transmissão das
Configurações, o sinal de transmissão da barra de status, os avisos de transmissão no sino, o
"Fundo transparente" e a saída "Transmissão (OBS)" de Telas e saídas e do "+" das Cenas. Em Telas
e saídas, a parte "Transmissão" virou "Cenas". Passaram os testes do Rust, o clippy e o
svelte-check.

## Aviso no telão removido (27/12/2026)

Pedido do usuário: tirar o recurso de avisos. Saíram a faixa "AVISO" do telão (nas duas versões e
nas cenas), o "Aviso rápido na tela" do Ao vivo, o item "Avisos" (Em breve) do menu, a camada
"Avisos (rodapé)" de Telas e saídas, a prévia "Aviso" de Configurações › Texto, o atalho "Esconder o
aviso", a contagem de avisos do retorno técnico e os comandos `show_alert`/`hide_alert` (o app 0.9.4
ainda tem o botão: o computador responde que não conhece o comando). O recado ao pregador ficou.
Passaram os testes do Rust, o clippy e o svelte-check.

## App Android 0.9.5: Bíblia na barra (27/12/2026)

Pedido do usuário: a Bíblia no lugar do Culto na barra do app, e voltar para ela continua de onde
estava, mostrando o que está no telão.

- Barra: Ao vivo, Bíblia, Cenas (com cenas), Mídia e Mais. O Culto foi para o Mais (as pranchas
  11b a 11e mostram o Culto na barra).
- A aba Bíblia guarda a busca, o capítulo, o versículo escolhido e a rolagem ao trocar de aba
  (`BibleUi`). Com versículo no ar, abre nele e acompanha o Próximo, também passando de capítulo.
- Saiu o "Enviar aviso rápido…" do Ao vivo e a faixa de aviso da miniatura (o aviso saiu do
  Lumen, veja abaixo). A câmera do celular diz "Mostrar a imagem do celular no telão".
- APK 0.9.5 gerado em `apps/desktop/src-tauri/android/`. Passaram compile, testes e lint (os 9
  avisos antigos). **Falta o usuário conferir no celular**, em especial: trocar de aba e voltar,
  e o Próximo pelo volume passando de capítulo com a aba aberta.

## Prévia do Próximo menor (27/12/2026)

Pedido do usuário: a prévia "Próximo / prévia" do painel da direita era grande demais (70% da
largura). Agora tem metade, como na prancha 16a, e ao lado o resumo do que vem (rótulo e começo do
texto; a prancha põe ali o retorno do palco, que não fica neste painel). Passou o svelte-check;
falta o usuário conferir no app, também em janela pequena.

## Controle rápido flutuante e Ao vivo sem imagem repetida (26/12/2026)

Pedido do usuário: o Ao vivo é o lugar de controlar tudo o que está no ar; fora dele, os botões
principais devem aparecer em algum lugar, com animação. Ele viu o desenho (prévia) e pediu o
canto inferior direito. Também pediu tirar a imagem do centro do Ao vivo, que repetia a da
direita.

- `LiveDock.svelte`: cartão no canto inferior direito, em todas as telas menos o Ao vivo, só com
  algo no ar ou música tocando. Botões do que está por cima no telão e linha da música por baixo;
  "Abrir o Ao vivo" e "Tirar do ar"; recolher vira a bolinha "Ao vivo" (lembrado). Os pedidos de
  aprovação ficam por cima dele, no mesmo canto. Sem animação para quem pediu menos movimento no
  sistema.
- Centro do Ao vivo: imagem, câmera e cena sem a imagem (ficam os botões). O monitor da direita
  mostra a cena no ar quando o telão aberto segue as cenas.
- **Não tem prancha:** o cartão segue o design system; a 16d mostra a imagem nos cartões Imagem e
  Câmera, que saiu a pedido.
- **Os testes no app ficaram com o usuário:** passou o svelte-check (o Rust não mudou). Falta
  conferir: o cartão em cada tipo (Bíblia, música, vídeo, contagem, quiz na sala de espera, na
  pergunta e no ranking, sorteio, câmera, cena, tela preta), a música por baixo, recolher e abrir,
  a animação ao sair e voltar ao Ao vivo, o cartão por cima do fim do painel da direita (Músicas,
  Bíblia, Mídia), um pedido de aprovação junto, e o monitor com a cena Pastor.

## Ao vivo seguia no quiz com a cena da câmera no ar (26/12/2026)

Relato do usuário: pôs o quiz e depois mudou para a câmera; o Ao vivo continuou no quiz. O log
mostrou que a "câmera" era a cena **Pastor** (só a câmera) no telão principal, que segue as cenas.
O centro do Ao vivo só olhava o projetado (pilha), não a cena no ar.

- Agora, cena no ar sem a projeção (mesma regra do aviso do painel da direita, `sceneCover`): o
  centro mostra a cena (selo "Cena", "o quiz continua guardado"), os botões das cenas e "Voltar
  para o quiz" (põe no ar a cena "Só projeção"). Cena com a projeção continua com os controles do
  quiz. Fundo, logo e preto continuam por cima de tudo.
- **Não tem prancha:** segue os cartões "Câmera" e "Tela preta" da 16d.
- **Os testes no app ficaram com o usuário:** passou o svelte-check (o Rust não mudou). Falta
  conferir: quiz no ar e cena Pastor (o centro troca), "Voltar para o quiz", trocar pelos botões
  das cenas, cena "Pastor + projeção" (fica no quiz) e telão fechado (fica no quiz).

## Interativos organizados: uma coisa por vez (26/12/2026)

Pedido do usuário: a tela de Interativos estava bagunçada (as opções da contagem e do sorteio
sempre abertas embaixo dos cartões e o quiz sempre no meio); as opções só devem aparecer ao
escolher contagem, quiz ou sorteio. Feito (roteiro aprovado):

- À esquerda só os três cartões; o que está no telão tem o selo "no telão" (a contagem mostra
  quanto falta). No meio, só as opções do escolhido; à direita, a prévia do telão (no quiz,
  também o QR e o link público). A prévia "Contagem ao vivo" saiu (o tempo está no cartão).
- Abre no que está no telão; sem nada no telão, nenhum vem escolhido e aparece o recado "Escolha
  contagem, quiz ou sorteio". Se algo for ao telão por outra tela antes de escolher, abre nele.
- **Diferença do Penpot:** a prancha 10 mostra tudo ao mesmo tempo; o visual (cartões, caixas,
  cores) é o dela.
- **Os testes no app ficaram com o usuário:** passou o svelte-check. Falta conferir a tela nos
  três casos, em janela pequena, e se o editor do quiz guarda o que foi digitado ao trocar de
  cartão (o rascunho fica salvo; o painel do quiz é montado de novo a cada troca).

## Barra de status (26/12/2026)

Pedido do usuário: uma barra embaixo do programa com informações relevantes, de preferência
ícones (mudo ou não, uso do processador…). Ele aprovou a proposta: telões, som (aparelho ou
"Mudo", clique liga e desliga o mudo da mídia no ar), celulares conectados, transmissão e link do
quiz só quando ligados, processador (memória, temperatura e disco no balão), bateria só em
notebook, hora, e avisos de disco quase cheio e de falta da libmpv. Opção em Configurações ›
Geral ("Barra de status", ligada por padrão). **Não tem prancha no Penpot:** segue as cores do
design system.

- **Os testes no app ficaram com o usuário** (pedido dele): passaram testes (bateria lida de um
  `/sys` de mentira, celulares entrando e saindo), clippy e svelte-check.
- **Falta conferir:** a barra no app (todas as telas, janela pequena, tema claro e escuro), os
  cliques, a cor dos telões com o projetor desligado, a bateria no notebook dele e no Windows
  (`GetSystemPowerStatus` não foi compilado aqui), e o número de celulares com o app conectado.

## Som das mídias que às vezes não saía (26/12/2026)

O usuário notou que o som das mídias às vezes sai e às vezes não. Duas causas, achadas no `tauri
dev` dele (telão web com cenas, aparelho de som HDMI escolhido, então o som do vídeo sai pela
linha de som da libmpv):

- **Mídia tocada de novo depois de acabar ficava pausada:** a libmpv pausa no fim do arquivo e a
  pausa tirada junto com a volta ao começo voltava na hora. Reproduzido gravando o som (7 de 8
  vezes muda) e visto no registro dele (pulando para 5, 10, 15, 20 s sem tocar). Agora
  `sound::heal` tira essa pausa (a cada 300 ms, só quando o estado diz "tocando").
- **O sistema de som punha o vídeo no mudo:** o PipeWire guarda o mudo por tipo de som e os
  vídeos mudos da tela marcaram "vídeo = mudo" (`media.role:Movie`), aplicado ao player da
  libmpv. Medido: fluxo "Lumen" no mudo e zero de som na saída HDMI. Agora `heal` tira esse mudo
  (`ao-mute`). Música (mp3) é outro tipo e não pegava.
- **Os testes ficaram com o usuário** (pedido dele): só passaram testes, clippy e svelte-check.
  Falta conferir no app: vídeo e música que acabam e são projetados de novo, e vídeo novo depois
  de outro (som sempre saindo), no telão web e no nativo.

## Quiz: link público por padrão, tempos novos e sons (26/12/2026)

Pedido do usuário: link público por padrão (quase ninguém está na mesma rede), mas com a opção
local; 40 s para responder (manual e automático) e 10 s para a próxima; sons na tela do quiz
(relógio nas contagens, algo de "passagem" para a próxima). Ele aprovou também os extras: tique
nos últimos 10 s, plim na resposta, fanfarra no ranking e um "pop" quando alguém entra.

- **Link público por padrão:** "Entrada pelo celular" (no editor do quiz e em Configurações ›
  Geral, `general.quiz_public`): Pela internet (padrão) ou Só na rede local. Pela internet,
  "Começar quiz" cria o link sozinho; enquanto isso o telão mostra "Preparando o link…" no lugar
  do QR; se não der em 40 s, o QR fica o da rede local e o sino avisa. O link fica ligado até
  desligar ou fechar o Lumen. Só na rede local desliga um link ligado ao começar.
- **Tempos:** 40 s para responder e "Próxima em" 10 s ("Resposta em" continua 3 s). O rascunho
  antigo com 20 s / 8 s passa para os novos uma vez (`DRAFT_V`).
- **Sons** (arte própria, `scripts/sons-quiz.py`; tique, taque, passagem, plim, fanfarra, entrou):
  saem do computador, no aparelho de som escolhido, mesmo sem telão aberto; os celulares ficam
  mudos. Botão de som no painel do quiz e "Som" (Ligado/Desligado + volume) no editor e em
  Configurações › Vídeos e imagens, ligado por padrão. Só tocam com o quiz à mostra (logo, fundo
  ou preto calam).
- **Conferido no `tauri dev`** (dados de teste, telão nativo no HDMI, saída de som num aparelho
  virtual do PipeWire **gravada**, já que daqui não dá para ouvir): "Preparando o link…" e, ~6 s
  depois, o QR público, no telão nativo e no web; 2 celulares simulados (pop a cada entrada); quiz
  automático de 2 perguntas do começo ao fim. Os 23 sons anotados no registro estavam todos na
  gravação, cada um ~0,2 s depois (0,08 s é o respiro do começo dos arquivos), com o relógio
  firme (batidas a cada 0,98–1,005 s).
- **Achado no teste e corrigido:** os efeitos tocavam uma vez e emudeciam (a libmpv pausa no fim
  do arquivo e reabrir a cada batida atrasava até 1 s e engolia o começo). Agora há um player por
  som, sempre aberto, e a pausa só sai depois de voltar ao começo. O relógio também dava dois
  "tique" seguidos quando o voto chegava no meio da contagem: agora sempre alterna.
- **Falta conferir:** ouvir os sons em caixas de som de verdade (volume e gosto: o usuário pode
  pedir outros); no Windows; sem libmpv (a interface toca, `QuizSound.svelte`; conferido só na
  demonstração do navegador).

## Quiz: sala de espera, automático, banco de perguntas e link público (26/12/2026)

Pedido do usuário: tela de antes de começar com quantos estão conectados, quem entrou e saiu e o
QR; "Faltam X de Y" em cada pergunta; opção Automático (conta, mostra a resposta, conta e passa,
com os tempos configuráveis); uns 10 modelos prontos, perguntas prontas para adicionar e um quiz
rápido que sorteia N perguntas; um link público grátis e fácil.

- Feito: sala de espera (`Quiz.lobby`, presença pela página do celular), "Faltam", Manual/Automático
  (`QuizDef.auto`, começa em Manual e lembra a última escolha), 10 modelos de 16 perguntas = 160
  no banco (`src/lib/quizbank.ts`; o quiz rápido evita as 120 últimas usadas e embaralha as
  opções), "Do banco" dentro do editor, link público pelo túnel rápido da Cloudflare (`tunnel.rs`,
  `cloudflared` dentro do pacote, porta só do quiz). Detalhes no AGENTS.md.
- **A sala de espera não tem prancha no Penpot:** segue o estilo da prancha 10 (QR à esquerda,
  contagem e nomes à direita). O painel do operador ganhou as partes novas no mesmo estilo.
- **Conferido no `tauri dev`** (dados de teste): 6 e 9 celulares simulados entrando e saindo
  (nomes, contagem e a faixa de quem entrou e saiu no painel, no telão nativo e no web); quiz
  sorteado de 10 perguntas no Automático do começo ao fim ("Todos responderam!" → "Resposta em
  3" → resposta → "Próxima pergunta em 8" → … → ranking final); quem para de perguntar sai da
  conta em 10 s; link público criado em ~6 s, aberto de fora (celular de tamanho de tela pelo
  endereço trycloudflare): entrou no meio, votou, viu o acerto, os pontos e o lugar; pela
  internet `/ws`, `/media`, o APK, `/info`, o QR e o envio respondem 404; desligar o link fecha o
  `cloudflared` e o QR volta ao da rede; Lumen derrubado com `kill -9` → o `cloudflared` fechou
  junto.
- **Falta conferir:** com celulares de verdade (4G e Wi-Fi) e muita gente ao mesmo tempo; no
  Windows (o `cloudflared.exe` não morre sozinho se o Lumen cair: fica aberto até o computador
  reiniciar; o túnel aponta para uma porta que não existe mais, então não expõe nada); internet da
  igreja que bloqueia a Cloudflare (o botão avisa depois de 40 s). O túnel rápido não tem
  garantia (a Cloudflare pode derrubar ou limitar); se cair, o sino avisa e é só criar de novo.

## Quiz pelo celular: teclado fechava no nome (26/12/2026)

Depois de ler o QR do quiz, não dava para digitar o nome: o teclado fechava. A página
(`crates/lumen-server/src/quiz.html`) pergunta o estado a cada segundo e redesenhava tudo,
recriando o campo do nome (e os botões das respostas, onde um toque na hora do redesenho se
perdia). Agora só redesenha quando algo muda (`view`) e o cronômetro só troca o número; o "Ir"
do teclado também entra. Conferido no servidor de demonstração (porta 7071) em tamanho de celular:
digitando devagar o texto fica e o campo segue selecionado; com um quiz rodando, os botões
continuam os mesmos enquanto o cronômetro anda, o voto chega e a revelação aparece. **Falta
conferir num celular de verdade** (o programa instalado só pega a página nova na próxima versão).

## Vigia de monitores (0.2.5, 26/12/2026)

O usuário viu a projeção na tela do notebook com o projetor ligado. O registro mostrou: o Lumen abriu
o telão no HDMI-1-0 às 09:26; às 09:29 o HDMI sumiu por um instante, o GNOME levou a janela do
telão para a tela do notebook e, quando o HDMI voltou, o Lumen não percebeu (só escolhia o monitor
ao abrir). Feito: `monitors.rs` (veja o AGENTS.md); a abertura ao iniciar passou para ele (antes,
com uma tela só na hora de abrir, nunca mais abria). A janela do telão nasce escondida: antes ela
piscava no canto da tela do operador antes de ir para o projetor.

- **Conferido no `tauri dev`** (dados copiados para uma pasta de teste; o HDMI desligado e religado
  pelo `xrandr`): abriu ao iniciar no HDMI; HDMI desligado → o telão fechou em ~1 s, nada na tela
  do notebook, aviso "Projetor desconectado"; religado → voltou em 0,2 s com "Projetor conectado";
  queda de 0,4 s → fechou e voltou; janela tirada da tela cheia e levada para o notebook → voltou
  para o HDMI em ~1,6 s; janela nova aparece direto no HDMI (anotado a cada 50 ms).
- **Falta conferir:** projetor de outro nome (adotar) e o telão nativo (o vigia fecha e abre; a
  checagem de "janela fora do monitor" é só da versão web); no Windows.
- O usuário pediu: testar no `tauri dev` e só gerar o AppImage quando estiver corrigido (demora).

## App Android 0.9.4 (24/12/2026)

Pedido do usuário depois da simulação: app mais leve, foto em vez de vídeo, câmera deitada e sem
o botão de projetar, e o app acompanhando o que mudou no computador. Feito (testes e lint do app
sem avisos novos; **não testado num celular**: atualize pelo aviso do app ou pelo QR em
Configurações › Controle remoto):

- **Câmera do celular** (`CameraMode.kt`): a tela fica deitada enquanto a câmera está aberta
  (`SCREEN_ORIENTATION_SENSOR_LANDSCAPE`; volta ao sair). Saiu o botão "Projetar no telão"/"Tirar
  do telão": quem filma não mexe no que o operador faz. No ar (no telão ou numa cena no ar,
  `LiveState.cameraOnAir`), a borda vermelha da prancha 11k e "Borda vermelha = sua câmera está no
  ar". **Diferente do Penpot:** a prancha 11k é em pé.
- **Cenas no celular** (`ScenesTab.kt`, `CameraThumb`): era vídeo a 10 quadros por segundo em cada
  miniatura; agora é uma foto a cada 5 s (conecta no `/camera/watch`, pega o quadro que o
  computador manda na hora e fecha). O celular como tela continua com vídeo (é o telão).
- **Segundo plano** (`LumenClient.pauseSoon`/`resume`, `App` em `MainActivity.kt`): 30 s depois de
  sair da tela o app fecha a conexão; ao voltar, reconecta. Como tela ou câmera, continua ligado.
- **Versão da Bíblia:** `LiveState.bibleVersion` (`bibleVersionIn`: a escolhida, se instalada;
  senão a primeira). A aba Bíblia e a busca do Culto abrem nela; escolher no celular manda
  `set_bible_version` (só administrador e operador).
- **Na hora:** Projetar da Mídia, do envio de arquivos e da busca do Culto manda `adhoc`
  (a Bíblia da busca projeta com `show_bible`, o capítulo inteiro). `addAndProject` projeta o item
  que o computador reaproveita (`reusedItem`, igual ao núcleo) em vez de esperar um novo (com o
  `adhoc` ele não duplica, e a espera dava erro). Selo "na hora" nos itens da aba Culto.

## Não apagar a tela nem dormir (24/12/2026)

- **Pedido do usuário:** opção em Configurações › Geral para o computador não apagar a tela e/ou
  não hibernar, ligada por padrão. São duas chaves ("Não deixar a tela apagar", "Não deixar o
  computador suspender ou hibernar"), valendo enquanto o Lumen está aberto (também na bandeja).
  `awake.rs`; configurações antigas entram com as duas ligadas.
- **Conferido na 0.2.3 instalada (GNOME, X11):** o Lumen aparece na lista do GNOME
  (`org.gnome.SessionManager.GetInhibitors`) com "O Lumen está aberto (telão da igreja)"; as duas
  ligadas = 12 (tela + suspender), só a tela desligada = 4, as duas desligadas = some da lista,
  religadas = 12 de novo.
- **Detalhes vistos (corrigidos na 0.2.4):** o GNOME mostrava o programa do pedido como "[Invalid
  UTF-8]" (o GTK mandava o id do aplicativo vazio); agora o pedido vai direto ao SessionManager com
  `lumen-desktop`. As chaves das Configurações ganharam o nome da linha.
- **Falta conferir:** no Windows (o trecho compila com a mesma versão da biblioteca `windows`, mas
  não foi rodado); KDE e outros (o GTK usa o portal do sistema).

## Pacote completo e instalação extraída (24/12/2026)

- **Pedido do usuário:** o Lumen não pode depender de quase nada do sistema. O AppImage agora leva
  também o `ffmpeg` e o poppler (`tools.rs` acha a cópia de dentro primeiro). Fica de fora só o
  LibreOffice (importar PowerPoint; PDF funciona sem ele).
- **Comprimido no máximo:** `scripts/finalizar-appimage.sh` (zstd 22, blocos de 1 MB): 332 → 307 MB.
  Só há zstd no mksquashfs do appimagetool (e no runtime). **Decisão do usuário:** a diferença é
  pequena (uns 6%); se a compressão máxima der qualquer problema, volta para o padrão do
  appimagetool (é só tirar a parte do mksquashfs do script).
- **Instalar extrai** o AppImage em `~/.local/share/lumen/programa/` (abre por `AppRun`); a de antes
  fica em `programa.anterior/`; a atualização baixada já fica extraída em `Lumen-<versão>/`. Cada
  cópia extraída ocupa uns 900 MB no disco.
- **Conferido com o AppImage de verdade** (teste `real_appimage`, 0.2.1 e 0.2.2): instala por cima
  da instalação antiga (vira `programa.anterior/`), em 5 a 19 s conforme o disco; ffmpeg, pdftoppm
  e pdftotext de dentro rodam só com as bibliotecas do pacote.
- **Conferido no programa aberto (24/12/2026):** com a 0.2.0 antiga instalada (`Lumen.AppImage`), o
  AppImage 0.2.1 perguntou na janelinha, extraiu, guardou a antiga em `programa.anterior/` e abriu
  pelo `AppRun` (atalho do menu também). Depois a 0.2.2 entrou por cima da 0.2.1 do mesmo jeito.
- **Falta conferir:** câmera (ffmpeg) e importar PDF sem nada instalado; abrir ao ligar o
  computador aponta para o `AppRun`.

## Tela branca ao tocar vídeo no AppImage (24/12/2026)

- **O que houve:** no AppImage, o GStreamer não achava plugin nenhum (o AppRun manda procurar só
  dentro do pacote, que não os levava). Ao tocar um vídeo, o processo do WebKit que desenha a tela
  caiu e a janela ficou branca para sempre; o som e o telão seguiram. O launcher não percebeu,
  porque o processo principal continuou vivo.
- **Corrigido:** o AppImage leva os plugins (`bundleMediaFramework`); sem eles, usa os do sistema
  (`gst_appimage_paths`); a página que cai ou trava abre de novo sozinha, e sem vídeo se cair duas
  vezes seguidas (`webview_guard.rs`); o launcher reabre o Lumen se a tela do operador não voltar;
  o som não fica mais pulando para depois do fim de um vídeo que acabou.
- **Conferido:** o AppImage feito aqui leva os 279 plugins (30 MB) e o GStreamer de dentro acha
  `appsink`, `autoaudiosink` e `decodebin` só com eles.
- **Conferido no programa instalado (24/12/2026):** matar o processo da tela do operador: volta
  sozinha com o balão "A tela do Lumen caiu e foi aberta de novo"; duas vezes em seguida: volta sem
  vídeo. Na 0.2.2, vídeo no telão (versão web) e no monitor Ao vivo do operador tocam sem cair.
- **A 0.2.1 instalada ainda caía ao tocar vídeo** (o AppImage aberto direto, não): extraído, o
  AppRun rodava os ganchos sem `APPDIR` e o GStreamer procurava o testador de plugins em `/usr/lib`;
  sem ele abria cada plugin dentro do processo da tela, e o `ges` (carrega um Python embutido, que
  abortava) derrubava o telão. Corrigido na 0.2.2: `scripts/finalizar-appimage.sh` tira `ges` e
  `gtk4` e põe `APPDIR` no AppRun, o launcher faz o mesmo ao extrair (`install::fix_apprun`) e
  `gst_appimage_paths` acerta as variáveis e tira as do Python do pacote.
- **Visto e não mexido:** com o telão na versão web, o som do vídeo (libmpv, `sound.rs`) pula para
  a posição do telão a cada 5 s (log `lumen::video: pulando para …`): a posição que chega muda a
  cada 5 s e a tolerância nesse caso é 400 ms. Conferir se dá para ouvir o engasgo; se der, aumentar
  a tolerância ou seguir o relógio do próprio som.
- **A Release 0.2.0 no GitHub** ficou em rascunho com os pacotes feitos antes desta correção.
  Antes de publicar: mover a tag `v0.2.0` para o commit com a correção (ou lançar a 0.2.1) e
  gerar de novo.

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
  (tipo, título, informações, "Abrir na…", "Tirar do ar"), "Projetar de novo" (hoje "Continuar projeção") embaixo e o painel da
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

Biblioteca com tags e favoritos, Timer e Textos, transições,
saída para músicos. A ordem do culto existe, mas **não** deve virar o centro do programa.
