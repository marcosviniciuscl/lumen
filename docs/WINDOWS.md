# O que falta no Windows

Tudo o que ficou de fora do Windows, para fazer de uma vez mais tarde (pedido do usuário em
01/01/2027). **Fez algo que só funciona no Linux? Anote aqui no mesmo commit.** Nada do Lumen foi
testado num Windows de verdade até agora: o pacote `.exe` só é gerado no GitHub (`release.yml`).

## Falta fazer

**Som**
- Som do computador inteiro: um canal por programa (`render/computer.rs` usa o PipeWire). Caminho
  provável: captura por processo do WASAPI (`ActivateAudioInterfaceAsync` com
  `AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS`, Windows 10 2004 ou mais novo). Falta decidir como calar o
  programa na saída original.
- Som do navegador embutido na saída escolhida, em várias saídas e no medidor (`render/route.rs`;
  hoje sai no aparelho padrão do Windows).
- Saber qual é a saída padrão (`preview::default_sink`). Sem isso, o Lumen não percebe quando a
  saída do técnico é a mesma da igreja em "Padrão do sistema", e o Visualizar pode sair nela.

**Telão**
- Barrar o mouse na borda do telão (`mouse.rs`; lá seria o `ClipCursor`). Hoje só esconde.

**Instalação**
- Launcher: reabrir depois de uma queda com o que estava no telão, avisar e reparar. Ele vai no
  instalador, mas o Lumen ainda não passa a vez para ele.
- Atualização pelo próprio programa (`lumen-launcher/update.rs`, só Linux).
- O `cloudflared.exe` continua aberto se o Lumen cair (no Linux morre junto); falta um Job Object.
  Conferir o mesmo com o ffmpeg e o Electron.

## Feito, mas nunca testado lá

- Telão nativo, vídeo e troca de monitor (sumir e voltar, divisor HDMI).
- Webcam pelo ffmpeg (DirectShow) e a vigia que a religa; a busca abre o ffmpeg a cada 5 s.
- Captura de tela e de janela (GDI) e o navegador embutido.
- Tela de Som: nomes dos aparelhos (WASAPI), teste, várias saídas e medidores.
- Música, sons do quiz e a `libmpv` dentro do instalador.
- Converter vídeo (NVENC e processador) e o link público do quiz.
- Não apagar a tela nem dormir, bateria, abrir ao ligar, bandeja, MIDI (pela interface) e relatório
  de erro.
- Janela sem a moldura do sistema, posição e tamanho guardados, ícone e o instalador `.exe`.
- App Android achando o computador: o firewall do Windows pergunta na primeira vez.
