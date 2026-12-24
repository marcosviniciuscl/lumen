// Volume do mixer do Lumen dentro da página. Roda em todos os quadros (também
// nos iframes, como o player do YouTube embutido em outro site) antes dos
// scripts da página: multiplica o volume de cada <video> e <audio> pelo volume
// do Lumen, sem a página perceber (ela continua vendo o volume que ela pôs).
// O "sem som" de verdade é o mudo do próprio Electron (pega tudo).
"use strict";

const { contextBridge, ipcRenderer } = require("electron");

// Isto roda no mundo da página (não no do preload).
function install(g0) {
  const K = Symbol.for("lumen.gain");
  if (window[K]) {
    window[K](g0, true);
    return;
  }
  const P = HTMLMediaElement.prototype;
  const d = Object.getOwnPropertyDescriptor(P, "volume");
  if (!d || !d.get || !d.set) return;
  const want = new WeakMap(); // volume que a página pediu
  const seen = new Set(); // WeakRef de cada elemento já visto
  let target = g0;
  let now = g0;
  let timer = 0;
  const put = (el) => {
    try {
      d.set.call(el, Math.min(1, Math.max(0, (want.has(el) ? want.get(el) : 1) * now)));
    } catch {
      // elemento sem som
    }
  };
  const see = (el) => {
    if (!want.has(el)) {
      want.set(el, d.get.call(el));
      seen.add(new WeakRef(el));
    }
    put(el);
  };
  Object.defineProperty(P, "volume", {
    configurable: true,
    enumerable: d.enumerable,
    get() {
      return want.has(this) ? want.get(this) : d.get.call(this);
    },
    set(v) {
      const n = Number(v);
      if (!(n >= 0 && n <= 1)) return d.set.call(this, v); // o mesmo erro do navegador
      if (!want.has(this)) seen.add(new WeakRef(this));
      want.set(this, n);
      put(this);
    },
  });
  const play = P.play;
  P.play = function (...a) {
    see(this);
    return play.apply(this, a);
  };
  document.addEventListener("play", (e) => e.target instanceof HTMLMediaElement && see(e.target), true);
  const all = () => {
    for (const r of seen) {
      const el = r.deref();
      if (el) put(el);
      else seen.delete(r);
    }
    document.querySelectorAll("video, audio").forEach(see);
  };
  // Muda o volume em uns 250 ms (sem estalo); `instant` muda na hora.
  const set = (g, instant) => {
    target = Math.min(1, Math.max(0, Number(g) || 0));
    clearInterval(timer);
    if (instant || target === now) {
      now = target;
      all();
      return;
    }
    const step = (target - now) / 8;
    timer = setInterval(() => {
      now = Math.abs(target - now) <= Math.abs(step) ? target : now + step;
      all();
      if (now === target) clearInterval(timer);
    }, 30);
  };
  // Para o registro de depuração: o volume que de fato está em cada elemento.
  set.real = () => [...document.querySelectorAll("video, audio")].map((e) => Math.round(d.get.call(e) * 100) / 100);
  Object.defineProperty(window, K, { value: set });
}

let g0 = 1;
try {
  const g = ipcRenderer.sendSync("lumen-gain");
  if (typeof g === "number") g0 = g;
} catch {
  // sem resposta: volume cheio
}
contextBridge.executeInMainWorld({ func: install, args: [g0] });
ipcRenderer.on("lumen-gain", (_e, g, instant) =>
  contextBridge.executeInMainWorld({
    func: (x, i) => {
      const f = window[Symbol.for("lumen.gain")];
      if (f) f(x, i);
    },
    args: [g, !!instant],
  }),
);
