# Lumen para Android

App nativo (Kotlin + Jetpack Compose) que controla o Lumen do computador pela rede Wi-Fi.

## O que faz

- **Acha o computador sozinho** (mDNS `_lumen._tcp`) ou pelo endereço digitado. Lembra o último.
- **Abas (pranchas 11b–11e):** Ao vivo, Culto, Bíblia, Mídia e Mais. Cada uma com o título grande
  no topo, sem barra de ferramentas.
- **Ao vivo:** nome do culto e atraso da conexão ("● 8 ms"), o que está no ar ("AO VIVO · música ·
  Coro 4/10"), miniatura do telão, o próximo slide, fichas das partes da música (V1, PC, C…; toque
  vai direto), Anterior/Próximo grandes (**os botões de volume também passam**: ▲ próximo,
  ▼ anterior), Limpar/Fundo/Logo/Preto, aviso rápido e o controle do vídeo/música tocando.
- **Culto:** busca única no topo (música, versículo como "jo 3 16" ou mídia: + adiciona, ▶
  projeta) e a ordem do culto com a cor de cada tipo; o item no ar fica em vermelho ("agora").
  Toque abre os slides.
- **Bíblia:** digita a referência e o app já entende ("jo 3 16" → João 3:16); fichas das versões,
  versículos (toque escolhe, outro toque faz o trecho), Prévia ou Projetar e os recentes.
- **Cenas (prancha 11l):** aparece no lugar de Bíblia quando alguma saída usa cenas. Prévia e No ar
  com a câmera de verdade, Transição/Corte e o ajuste rápido (11m): layout, câmera da vaga, legenda.
  A Bíblia continua em *Mais*.
- **Interativos (em Mais):** contagem regressiva de 5/10/15/30 min e controle do quiz (Resposta,
  Ranking, Próxima) e do sorteio montados no computador.
- **Apresentações:** slides importados de PowerPoint/PDF aparecem como imagem na miniatura do telão.
- **Mais:** cronômetro da pregação (iniciar/pausar, meta, zerar), Telas (usar este aparelho como
  tela: função, manter ligada, paisagem, brilho máximo), Mensagem ao pregador, Câmera do celular e
  Trocar de computador. Câmera e tela ficam até a pessoa sair pelo botão da própria tela, mesmo
  fechando o app.
- **Funções** (escolhidas no computador, valem na hora): administrador e operador veem tudo; músico, a
  letra, a cifra e as músicas do culto; pregador, o cronômetro, a Bíblia para ler e o retorno; Só tela
  e Só câmera abrem direto nelas. Celular emprestado para filmar: escolha **Só câmera** ao digitar o
  código.
- **Mídia › Do celular:** fotos, vídeos e músicas deste aparelho (pede permissão para ler a
  galeria; no Android 14 dá para liberar só algumas). Tocar envia e projeta na hora; segurar
  seleciona vários ("+ Ao culto" / "Projetar agora"). ✓ verde = o computador já tem (mesmo nome e
  tamanho), não envia de novo. Abre **Tocando agora**: prévia, controle do player e a fila de envio
  (um arquivo por vez; falhou → "tentar"). "Arquivos" abre o seletor do Android para outras pastas.
- **Mídia › Do computador:** vídeos, imagens, áudios e fundos da biblioteca, com miniaturas.
- **Câmera ao vivo** (ícone de câmera na barra de cima): o celular transmite a câmera pelo Wi-Fi e
  aparece no Lumen do computador (Mídia › Câmeras e no painel Ao vivo). "Projetar no telão" põe no
  nível 1, no lugar da foto/vídeo; a letra ou a Bíblia que entrarem depois tiram a câmera, como
  qualquer vídeo. Qualidade Leve (480p, 12 qps), Normal (720p, 15 qps) ou Alta (1080p). Sem som.
  Se a rede ficar lenta, o app pula quadros em vez de atrasar. Fechar a câmera tira do telão.
- **Usar como tela:** o celular vira uma tela (retorno do pregador, dos músicos...), em tela
  cheia e sem apagar. Voltar retorna ao controle.

## Instalar e atualizar

- **Primeira vez:** no computador, Configurações › Controle remoto mostra um QR. A câmera do celular abre
  `http://<ip>:7070/app`, que baixa o APK (permita instalar apps do navegador quando o Android pedir).
- **Atualizações:** a cada conexão o app consulta `/app/android.json`. Se o computador tiver versão
  maior, baixa sozinho em segundo plano e mostra **Instalar agora**. O Android sempre pede a
  confirmação (app fora da Play Store não pode se instalar escondido) e só aceita APK assinado com a
  mesma chave do app instalado.
- **Versão:** o `versionCode` sobe sozinho a cada compilação (minutos desde 2025); o `versionName`
  fica em `app/build.gradle.kts`.
- **Publicar uma versão no computador:** `scripts/android-app.sh` compila e copia o APK para
  `apps/desktop/src-tauri/android/`, que vai junto no instalador do Lumen. No `tauri dev`, o Lumen
  também acha o APK direto em `app/build/outputs/apk/`.
- **Chave de assinatura:** sem `keystore.properties`, o APK sai com a chave de depuração deste
  computador (atualiza bem enquanto for sempre compilado aqui). Para distribuir de verdade, crie uma
  chave uma vez e guarde em lugar seguro (perdeu a chave, os celulares precisam desinstalar e
  instalar de novo):

  ```bash
  keytool -genkeypair -v -keystore lumen.jks -alias lumen -keyalg RSA -keysize 4096 -validity 36500
  ```

  e crie `apps/android/keystore.properties` (fora do git) com `storeFile=lumen.jks`,
  `storePassword=…`, `keyAlias=lumen`, `keyPassword=…`. O script passa a gerar a versão release.

## Pareamento

Na primeira vez em cada computador, o app pede o **código de 4 números** que aparece no Lumen em
**Configurações › Controle remoto**. Depois o celular fica autorizado (guarda um token). No computador dá para
ver os celulares autorizados, remover um (ele perde o controle na hora), gerar outro código ou,
numa rede só da igreja, desligar a exigência. Cinco códigos errados bloqueiam novas tentativas
por um minuto.

Só celulares pareados enviam arquivos e transmitem a câmera.

## Requisitos

- No Lumen do computador: **Configurações › Controle remoto** com o controle remoto ligado (servidor na porta 7070).
- Android 8.0 ou mais novo. Celular e computador na mesma rede.

## Compilar

Precisa do Android SDK (o caminho fica em `local.properties`, que não vai para o git).

```bash
cd apps/android
./gradlew assembleDebug        # app/build/outputs/apk/debug/app-debug.apk
./gradlew testDebugUnitTest    # testes (usam um estado real capturado do servidor)
./gradlew installDebug         # instala no celular ligado no USB (depuração USB ativada)
```

## Protocolo

- `POST /upload?token=&name=<nome.ext>&background=<bool>&duration_ms=&width=&height=`: corpo = o
  arquivo (até 4 GB). Duração e tamanho vêm da galeria (a barra do vídeo funciona na hora).
  Responde o item da biblioteca em JSON; erro em `{"error": "..."}`.
- Consulta `known_media` (`files: [{name, size}]`): para cada arquivo, o item da biblioteca com o
  mesmo tipo, nome e tamanho, ou `null`.
- `set_media_layer` com `"sound": true` põe a foto/vídeo no telão com som (sem isso entra mudo,
  como fundo).
- `ws://<ip>:7070/camera/publish?token=&id=&name=`: cada mensagem binária é um quadro JPEG. O `id`
  é fixo por celular (reconectar não cria outra câmera). Quem mostra assiste em
  `/camera/watch?id=` e recebe sempre o quadro mais novo.
- O estado ao vivo traz `cameras` (conectadas) e `live_camera` (no ar); comandos `show_camera`
  (`id`) e `hide_camera`.


O mesmo WebSocket das telas pela rede (`ws://<ip>:7070/ws`), em JSON:

- servidor → app: `hello`, `auth` (`required`, `paired`), `paired` (com o `token`), `pair_failed`, `settings` (saídas e nome da igreja), `state` (estado ao vivo completo
  a cada mudança), `pong`, `reply`, `error`;
- app → servidor: `pair` (`pin`, `name`); comandos do núcleo (`{"type":"next"}`, `{"type":"go_live","item":…,"slide":0}`…),
  `ping` (acerto do relógio) e `request` com `id`, `method` e `params` para consultas:
  `search_songs`, `get_song`, `bible_versions`, `bible_lookup`, `list_media`, `known_media`.
- Conexão de aparelho pareado: `ws://<ip>:7070/ws?token=<token>`. Sem pareamento o aparelho só
  assiste (recebe o estado), como as telas pela rede; comandos e consultas voltam com erro.
- Miniaturas e arquivos: `http://<ip>:7070/media/<arquivo>`.
