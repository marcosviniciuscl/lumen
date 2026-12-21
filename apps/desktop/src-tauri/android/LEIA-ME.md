# App Android embutido no programa

O Lumen do computador distribui o app Android para os celulares da igreja: a página
`http://<ip>:7070/app` (QR em Configurações › Controle remoto) instala na primeira vez, e o app instalado se
atualiza sozinho quando encontra aqui uma versão maior.

Esta pasta vai junto no instalador (`bundle.resources`). Para pôr a versão atual do app:

```bash
scripts/android-app.sh
```

O script compila o app e copia `output-metadata.json` (versão) e o APK para cá. Os dois ficam
fora do git.
