// Navegador embutido do Lumen (fonte "Navegador" das cenas e do Ao vivo).
//
// Roda escondido, sem janela e sem mouse: cada página é desenhada fora da tela
// (offscreen) e cada quadro vai sem compressão para o Lumen, que o mostra como uma
// câmera em todas as telas. O Lumen manda os comandos (abrir, navegar, os
// cliques e as teclas da prévia) pela mesma conexão TCP local.
//
// Mensagens nos dois sentidos: 4 bytes de tamanho (big-endian, conta o tipo),
// 1 byte de tipo e o conteúdo.
//   tipo 1: JSON (comandos do Lumen; eventos daqui)
//   tipo 2: quadro (1 byte com o tamanho do id, o id, largura e altura em 4
//   bytes cada e os pixels em BGRA)
"use strict";

const { app, BrowserWindow, clipboard, ipcMain, session } = require("electron");
const net = require("net");
const path = require("path");

const arg = (name) => {
  const a = process.argv.find((x) => x.startsWith(`--${name}=`));
  return a ? a.slice(name.length + 3) : null;
};
const PORT = Number(arg("lumen-port"));
const TOKEN = arg("lumen-token") ?? "";
const DATA = arg("lumen-data");

// Vídeo toca sozinho (sem precisar de clique), tamanho exato do quadro e as
// teclas de mídia do teclado continuam com o sistema.
app.commandLine.appendSwitch("autoplay-policy", "no-user-gesture-required");
app.commandLine.appendSwitch("force-device-scale-factor", "1");
app.commandLine.appendSwitch("disable-features", "HardwareMediaKeyHandling,MediaSessionService");
app.setName("Lumen navegador");
// Cookies e logins dos sites ficam guardados aqui (entre uma vez e outra).
if (DATA) app.setPath("userData", DATA);

let sock = null;
const views = new Map(); // id → { win, m, videoOnly, volume, muted }

function send(kind, payload) {
  if (!sock || sock.destroyed) return;
  const head = Buffer.alloc(5);
  head.writeUInt32BE(payload.length + 1, 0);
  head.writeUInt8(kind, 4);
  sock.cork();
  sock.write(head);
  sock.write(payload);
  sock.uncork();
}
const event = (obj) => send(1, Buffer.from(JSON.stringify(obj)));

// Quadros que esperam o anterior sair: só o mais novo de cada página.
const waiting = new Map();

function frame(id, image) {
  if (!sock || sock.destroyed) return;
  // O Lumen ainda está recebendo: fica só o mais novo, em vez de acumular. Assim o último quadro
  // de uma página que parou de mexer sempre chega.
  if (sock.writableLength > 0) {
    waiting.set(id, image);
    return;
  }
  const { width, height } = image.getSize();
  const pixels = image.toBitmap();
  if (!width || !height || pixels.length !== width * height * 4) return;
  const idb = Buffer.from(id);
  const head = Buffer.alloc(5 + 1 + idb.length + 8);
  head.writeUInt32BE(head.length - 4 + pixels.length, 0);
  head.writeUInt8(2, 4);
  head.writeUInt8(idb.length, 5);
  idb.copy(head, 6);
  head.writeUInt32BE(width, 6 + idb.length);
  head.writeUInt32BE(height, 10 + idb.length);
  sock.cork();
  sock.write(head);
  sock.write(pixels, flush);
  sock.uncork();
}

function flush() {
  for (const [id, image] of waiting) {
    if (!sock || sock.destroyed || sock.writableLength > 0) return;
    waiting.delete(id);
    if (views.has(id)) frame(id, image);
  }
}

function normalize(url) {
  const u = String(url ?? "").trim();
  if (!u) return "about:blank";
  if (/^[a-z][a-z0-9+.-]*:/i.test(u)) return u;
  // Sem ponto e com espaço: é uma busca.
  if (/\s/.test(u) || !u.includes(".")) return `https://www.google.com/search?q=${encodeURIComponent(u)}`;
  return `https://${u}`;
}

function state(id) {
  const v = views.get(id);
  if (!v) return;
  const wc = v.win.webContents;
  const h = wc.navigationHistory;
  event({
    ev: "state",
    id,
    url: wc.getURL(),
    title: wc.getTitle(),
    loading: wc.isLoading(),
    can_back: h ? h.canGoBack() : wc.canGoBack(),
    can_forward: h ? h.canGoForward() : wc.canGoForward(),
    audible: wc.isCurrentlyAudible(),
    video_only: v.videoOnly,
  });
}

function open(m) {
  close(m.id);
  const win = new BrowserWindow({
    show: false,
    width: m.w,
    height: m.h,
    useContentSize: true,
    frame: false,
    skipTaskbar: true,
    // A tela cheia do vídeo fica dentro do quadro (sem isso a página cresce
    // até o tamanho do monitor).
    fullscreenable: false,
    paintWhenInitiallyHidden: true,
    webPreferences: {
      offscreen: true,
      backgroundThrottling: false,
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
      partition: "persist:lumen",
      // O volume do mixer (preload.js) entra em todos os quadros da página.
      preload: path.join(__dirname, "preload.js"),
      nodeIntegrationInSubFrames: true,
    },
  });
  const v = { win, m, videoOnly: false, volume: vol(m.volume), muted: !!m.muted, timer: 0 };
  views.set(m.id, v);
  const wc = win.webContents;
  wc.setFrameRate(m.fps);
  wc.setAudioMuted(v.muted);
  wc.on("paint", (_e, _dirty, image) => frame(m.id, image));
  const upd = () => state(m.id);
  for (const e of ["did-start-loading", "did-stop-loading", "did-navigate", "did-navigate-in-page", "page-title-updated", "audio-state-changed"]) {
    wc.on(e, upd);
  }
  wc.on("enter-html-full-screen", () => ((v.videoOnly = true), upd()));
  wc.on("leave-html-full-screen", () => ((v.videoOnly = false), upd()));
  wc.on("did-fail-load", (_e, code, desc, url, main) => {
    // -3: carregamento interrompido por outro (não é erro).
    if (main && code !== -3) event({ ev: "error", id: m.id, message: `A página não abriu (${desc}): ${url}` });
  });
  wc.on("render-process-gone", () => {
    event({ ev: "error", id: m.id, message: "A página travou e foi aberta de novo." });
    if (views.get(m.id) === v) wc.reload();
  });
  // O cursor da página (mãozinha, texto…) e as opções do botão direito vão para a janela do Lumen.
  wc.on("cursor-changed", (_e, type) => event({ ev: "cursor", id: m.id, cursor: CURSORS[type] ?? (/-resize$|^(crosshair|help|wait|progress|grab|grabbing|move|not-allowed)$/.test(type) ? type : "default") }));
  wc.on("context-menu", (_e, p) =>
    event({
      ev: "menu",
      id: m.id,
      link: p.linkURL || "",
      editable: !!p.isEditable,
      selected: !!p.selectionText,
      can: { cut: !!p.editFlags.canCut, copy: !!p.editFlags.canCopy, paste: !!p.editFlags.canPaste },
    }),
  );
  devtools(v);
  // A lista de um <select> abriria numa janelinha à parte, que aqui não recebe cliques: assim ela
  // abre dentro da própria página.
  wc.on("dom-ready", () => wc.insertCSS("select:not([multiple]):not([size]), ::picker(select) { appearance: base-select !important; }", { cssOrigin: "user" }).catch(() => {}));
  // Link que abriria outra janela abre nesta mesma.
  wc.setWindowOpenHandler(({ url }) => {
    wc.loadURL(url);
    return { action: "deny" };
  });
  wc.loadURL(normalize(m.url)).catch(() => {});
}

const vol = (x) => (typeof x === "number" && x >= 0 ? Math.min(1, x) : 1);
const gainOf = (v) => (v.muted ? 0 : v.volume);

// O volume vai a todos os quadros da página (preload.js).
function gain(v, g, instant) {
  const wc = v.win.webContents;
  for (const f of wc.mainFrame?.framesInSubtree ?? []) {
    try {
      f.send("lumen-gain", g, !!instant);
    } catch {
      // quadro que acabou de sair
    }
  }
}

// Volume (0 a 1) e mudo. O mudo é o do Electron (pega tudo, até o som que não
// vem de <video>); antes de emudecer, o volume desce, e ao voltar, sobe.
function audio(v, volume, muted) {
  const wc = v.win.webContents;
  v.volume = vol(volume);
  v.muted = !!muted;
  clearTimeout(v.timer);
  if (v.muted) {
    gain(v, 0);
    v.timer = setTimeout(() => wc.setAudioMuted(true), 280);
  } else {
    if (wc.isAudioMuted()) {
      gain(v, 0, true);
      wc.setAudioMuted(false);
    }
    gain(v, v.volume);
  }
  // Para o registro de depuração: o volume que ficou em cada vídeo da página.
  setTimeout(() => {
    if (views.get(v.m.id) !== v) return;
    const probe = '(window[Symbol.for("lumen.gain")]?.real?.() ?? [])';
    const frames = wc.mainFrame?.framesInSubtree ?? [];
    Promise.all(frames.map((f) => f.executeJavaScript(probe).catch(() => [])))
      .then((r) => console.log(`som de ${v.m.id}: volume ${Math.round(v.volume * 100)}%${v.muted ? ", mudo" : ""}; nos vídeos: ${JSON.stringify(r.flat())}`))
      .catch(() => {});
  }, 400);
}

function close(id) {
  const v = views.get(id);
  if (!v) return;
  views.delete(id);
  waiting.delete(id);
  if (!v.win.isDestroyed()) v.win.destroy();
}

// Nomes do Electron → CSS (lá, "pointer" é a seta).
const CURSORS = { pointer: "default", hand: "pointer", text: "text" };

// Duas coisas que a página escondida não faz sozinha: achar que está com o foco (o traço piscando
// nos campos) e arrastar itens de um lugar a outro dentro dela.
function devtools(v) {
  const d = v.win.webContents.debugger;
  try {
    d.attach("1.3");
  } catch {
    return;
  }
  d.on("message", (_e, method, params) => {
    if (method === "Input.dragIntercepted") v.drag = { data: params.data, over: false };
  });
  const run = (method, params) => d.sendCommand(method, params).catch(() => {});
  run("Emulation.setFocusEmulationEnabled", { enabled: true });
  run("Input.setInterceptDrags", { enabled: true });
}

// Arrastando um item da página: o mouse vira "está por cima de" e, ao soltar, "soltou aqui".
function dragTo(v, type, x, y) {
  return v.win.webContents.debugger.sendCommand("Input.dispatchDragEvent", { type, x, y, data: v.drag.data }).catch(() => {});
}

// Teclas da prévia (nomes do DOM) → nomes do Electron.
const KEYS = {
  ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down",
  Enter: "Enter", Backspace: "Backspace", Tab: "Tab", Escape: "Escape", Delete: "Delete", Insert: "Insert",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", " ": "Space",
};

function input(v, ev) {
  const wc = v.win.webContents;
  const x = Math.round((ev.x ?? 0) * v.m.w);
  const y = Math.round((ev.y ?? 0) * v.m.h);
  const modifiers = Array.isArray(ev.mods) ? ev.mods : [];
  const button = ev.button ?? "left";
  const clickCount = ev.clicks ?? 1;
  switch (ev.type) {
    case "move":
      if (v.drag) {
        if (!v.drag.over) dragTo(v, "dragEnter", x, y);
        v.drag.over = true;
        dragTo(v, "dragOver", x, y);
        break;
      }
      // `held`: o botão apertado. Sem ele a página acha que o mouse só passou, e nada arrasta.
      wc.sendInputEvent({ type: "mouseMove", x, y, ...(ev.held ? { button: ev.held } : {}), modifiers: ev.held ? [...modifiers, `${ev.held}ButtonDown`] : modifiers });
      break;
    case "down":
      wc.focus();
      wc.sendInputEvent({ type: "mouseDown", x, y, button, clickCount, modifiers });
      break;
    case "up":
      if (v.drag) {
        const drag = v.drag;
        dragTo(v, drag.over ? "drop" : "dragCancel", x, y);
        v.drag = null;
      }
      wc.sendInputEvent({ type: "mouseUp", x, y, button, clickCount, modifiers });
      break;
    case "leave":
      wc.sendInputEvent({ type: "mouseLeave", x, y, modifiers });
      break;
    case "wheel":
      // No DOM, positivo desce; no Chromium, positivo sobe.
      wc.sendInputEvent({ type: "mouseWheel", x, y, deltaX: -(ev.dx ?? 0), deltaY: -(ev.dy ?? 0), canScroll: true, modifiers });
      break;
    case "key": {
      const keyCode = KEYS[ev.key] ?? String(ev.key ?? "");
      if (!keyCode) break;
      wc.focus();
      wc.sendInputEvent({ type: "keyDown", keyCode, modifiers });
      // O Enter só quebra a linha e envia formulários com a letra junto.
      const char = ev.text || (keyCode === "Enter" ? "\r" : "");
      if (char) wc.sendInputEvent({ type: "char", keyCode: char, modifiers });
      wc.sendInputEvent({ type: "keyUp", keyCode, modifiers });
      break;
    }
    case "paste":
      wc.focus();
      wc.insertText(String(ev.text ?? ""));
      break;
  }
}

// As opções do botão direito.
const EDITS = { cut: "cut", copy: "copy", paste: "paste", all: "selectAll", undo: "undo" };
function edit(v, c) {
  const wc = v.win.webContents;
  wc.focus();
  if (c.what === "link") clipboard.writeText(String(c.text ?? ""));
  else if (EDITS[c.what]) wc[EDITS[c.what]]();
}

// "Só o vídeo": põe em tela cheia (dentro do quadro) o maior vídeo da página,
// ou o maior player embutido de outro site. De novo: volta à página.
const VIDEO_ONLY = `(() => {
  if (document.fullscreenElement) { document.exitFullscreen(); return "off"; }
  const area = (e) => e.offsetWidth * e.offsetHeight;
  const all = [...document.querySelectorAll("video, iframe")].filter((e) => area(e) > 20000);
  all.sort((a, b) => area(b) - area(a));
  const el = all[0];
  if (!el) return "none";
  const host = (el.tagName === "VIDEO" && el.closest(".html5-video-player")) || el;
  host.requestFullscreen().catch(() => {});
  return "on";
})()`;

function command(c) {
  const v = views.get(c.id);
  switch (c.op) {
    case "open":
      open(c);
      return;
    case "close":
      close(c.id);
      return;
    case "quit":
      app.quit();
      return;
  }
  if (!v) return;
  const wc = v.win.webContents;
  switch (c.op) {
    case "nav":
      v.m.url = c.url;
      wc.loadURL(normalize(c.url)).catch(() => {});
      break;
    case "back":
      wc.navigationHistory ? wc.navigationHistory.goBack() : wc.goBack();
      break;
    case "forward":
      wc.navigationHistory ? wc.navigationHistory.goForward() : wc.goForward();
      break;
    case "reload":
      wc.reload();
      break;
    case "audio":
      audio(v, c.volume, c.muted);
      break;
    case "video":
      wc.executeJavaScript(VIDEO_ONLY, true)
        .then((r) => r === "none" && event({ ev: "error", id: c.id, message: "Não achei um vídeo nesta página." }))
        .catch(() => {});
      break;
    case "input":
      input(v, c.ev ?? {});
      break;
    case "edit":
      edit(v, c);
      break;
  }
}

function connect() {
  sock = net.connect(PORT, "127.0.0.1");
  let buf = Buffer.alloc(0);
  sock.on("connect", () => event({ ev: "hello", token: TOKEN, version: process.versions.electron }));
  sock.on("data", (chunk) => {
    buf = buf.length ? Buffer.concat([buf, chunk]) : chunk;
    while (buf.length >= 5) {
      const len = buf.readUInt32BE(0);
      if (buf.length < 4 + len) break;
      const kind = buf.readUInt8(4);
      const body = buf.subarray(5, 4 + len);
      buf = buf.subarray(4 + len);
      if (kind !== 1) continue;
      try {
        command(JSON.parse(body.toString("utf8")));
      } catch (e) {
        console.error("comando inválido:", e);
      }
    }
  });
  // O Lumen fechou: este também fecha.
  sock.on("close", () => app.quit());
  sock.on("error", () => app.quit());
}

// Sem janelas visíveis: não fecha quando não há páginas abertas.
app.on("window-all-closed", () => {});

// Volume inicial de cada quadro que abre (preload.js pergunta).
ipcMain.on("lumen-gain", (e) => {
  const v = [...views.values()].find((x) => !x.win.isDestroyed() && x.win.webContents === e.sender);
  e.returnValue = v ? gainOf(v) : 1;
});

app.whenReady().then(() => {
  const ses = session.fromPartition("persist:lumen");
  // Câmera, microfone, localização, notificações: nada disso para os sites.
  ses.setPermissionRequestHandler((_wc, perm, cb) => cb(perm === "fullscreen" || perm === "clipboard-sanitized-write"));
  if (!PORT) {
    console.error("faltou --lumen-port");
    app.quit();
    return;
  }
  connect();
});
