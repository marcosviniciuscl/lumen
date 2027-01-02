# O Lumen no Windows

O que era só do Linux foi levado para o Windows em 01/01/2027 (pedido do usuário). **Fez algo que só
funciona no Linux? Anote aqui no mesmo commit.**

## Como conferir

- **Daqui (Linux), em segundos:** compila o código do Windows sem gerar o programa. Precisa do
  `mingw-w64` e do alvo `x86_64-pc-windows-gnu` do Rust. O `TAURI_CONFIG` dispensa os arquivos de
  `vendor/windows`.

  ```bash
  TAURI_CONFIG='{"bundle":{"resources":null}}' ~/.cargo/bin/cargo clippy --offline --workspace --all-targets --target x86_64-pc-windows-gnu
  ```
- **Num Windows de verdade (GitHub):** Actions › Pacotes › Run workflow › `windows`. Roda os testes
  do código, monta o `.exe`, instala, derruba o Lumen e vê se ele volta
  (`scripts/testar-windows.ps1`). O `.exe` e as provas (fotos da tela e registro) ficam 3 dias.
- Projetor, mesa de som, webcam e celular só dá para testar num computador.

## Como cada coisa funciona lá

- **Som dos outros programas** (`render/wasapi.rs`): o Windows não deixa capturar um programa mudo.
  Por isso o programa é mandado para uma das saídas marcadas (a preferência de aparelho por
  programa, a mesma das Configurações do Windows, por uma interface não documentada:
  `AudioPolicyConfig`), com o volume na sessão dele, e as outras saídas recebem uma cópia (captura
  por processo, Windows 10 2004 ou mais novo). O que ele tinha antes fica em
  `som-dos-programas.json` e volta ao desligar, ao fechar ou ao abrir de novo depois de uma queda.
- **Navegador embutido:** o mesmo caminho, só para os processos do Electron.
- **Mouse** (`mouse.rs`): `ClipCursor`, refeito a cada 30 ms (o Windows o solta ao trocar de janela).
- **Fechar junto** (`job.rs`): um Job Object; ffmpeg, Electron e cloudflared acabam com o Lumen.
- **Launcher:** o instalado passa a vez ao `lumen-launcher.exe`, como no Linux. Instalar e remover é
  do instalador. `windows/instalador.nsh` fecha o launcher antes, senão ele reabriria o Lumen no meio.
- **Atualização:** baixa o `.exe` (WinHTTP; assinatura pela `ed25519-compact`). Um programa aberto
  não pode ser trocado: uma cópia do launcher, fora da pasta (`update::from_outside`), guarda a
  versão de agora em `Lumen.anterior`, roda o instalador e volta atrás se a nova não abrir.
- **Página que cai** (`webview_guard.rs`): o WebView2 avisa e ela abre de novo.
- **MIDI** (`midi.rs`): pela `winmm`. Não use o Web MIDI: o Edge pergunta, em inglês, a cada abertura.
- **ffmpeg e poppler** vão no instalador (`scripts/vendor-ffmpeg.sh`).

## Falta conferir num computador com Windows

- Som: cada canal nas saídas marcadas, volume, medidores, o som dos outros programas e do navegador,
  e ele voltar ao normal ao fechar o Lumen. Visualizar só no técnico.
- Telão no projetor, vídeo, o mouse barrado e o projetor que some e volta.
- Webcam (DirectShow) e a vigia que a religa; a câmera do celular em H.264.
- O celular como tela em vídeo: NVENC ou x264, pelo Wi-Fi (o cabo depende do `adb`, abaixo).
- Captura de tela e de janela (GDI), o navegador, converter vídeo e o link público do quiz.
- Não apagar a tela nem dormir, bateria, abrir ao ligar, bandeja, MIDI e relatório de erro.
- App Android e iPhone achando o computador: o firewall pergunta na primeira vez.
- A atualização de verdade, de uma versão publicada para a seguinte.

## Limites

- O instalador não é assinado: o Windows mostra "O Windows protegeu o computador" (Mais informações
  › Executar assim mesmo). Um certificado é pago.
- PowerPoint precisa do LibreOffice instalado, como no Linux.
- Com o som do computador passando pelo Lumen, a cópia para a segunda saída atrasa um pouco.
- Som marcado na cena (Editar cena › Som desta cena): entrar e sair sem estalo, com o técnico ouvindo.

## Câmera pelo cabo USB

No Windows falta levar o `adb.exe` (e as DLLs dele) no instalador, em `vendor/windows`, e conferir o
driver USB do fabricante do celular, que alguns aparelhos exigem.

## Câmera por SRT

O ffmpeg do instalador precisa ter `libsrt` (o do BtbN tem; conferir). Na primeira transmissão o
firewall do Windows deve perguntar se o ffmpeg pode receber pela rede: testar e, se preciso, criar a
regra no instalador.

## Câmera por WebRTC

Compila para Windows (criptografia do próprio Windows), mas nunca rodou lá: testar a transmissão e o
aviso do firewall para a porta UDP do Lumen.
