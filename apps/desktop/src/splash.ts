// Janelinha de abertura (splash.html): marca com ✓ o que a janela do operador
// já carregou. Os passos chegam pelo Rust (main_window.rs: splash_step), que
// também guarda os que vieram antes desta página abrir.
//
// Aberto de um AppImage solto, pergunta antes se instala o Lumen (ou troca o
// instalado, se este arquivo for mais novo). A janela do operador espera a
// resposta (main_window::reveal). Instalou: este Lumen fecha e o launcher abre
// o instalado.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import type { LauncherInfo } from "./lib/api";

// Sem o menu do navegador no botão direito (context.svelte.ts faz o mesmo na janela do operador).
window.addEventListener("contextmenu", (e) => e.preventDefault());

const items = [...document.querySelectorAll<HTMLLIElement>("li[data-step]")];
const fill = document.querySelector<HTMLElement>(".fill")!;
const doing = document.getElementById("doing")!;
const pct = document.getElementById("pct")!;

function show(done: string[]) {
  for (const li of items)
    if (done.includes(li.dataset.step!)) li.classList.add("done");
  const n = items.filter((li) => li.classList.contains("done")).length;
  const p = Math.round((n / items.length) * 100);
  fill.style.width = `${p}%`;
  pct.textContent = `${p}%`;
  doing.textContent =
    items.find((li) => !li.classList.contains("done"))?.dataset.doing ??
    "Pronto";
}

const $ = (id: string) => document.getElementById(id)!;

function ask(info: LauncherInfo, version: string) {
  const upgrade = info.install.state === "upgrade";
  // Mesma versão (outro arquivo, ex.: um build de teste): "trocar".
  const same = upgrade && info.install.installed === version;
  $("ask-title").textContent = same
    ? "Trocar o Lumen instalado por este arquivo?"
    : upgrade
      ? "Atualizar o Lumen instalado?"
      : "Instalar o Lumen neste computador?";
  $("ask-text").textContent = upgrade
    ? "Músicas, cultos e configurações continuam os mesmos. Se a versão nova não abrir, o Lumen volta sozinho para a de agora."
    : "Ele fica no menu de aplicativos, com o ícone. Não pede senha, e músicas, cultos e configurações continuam os mesmos.";
  $("ask-yes").textContent = upgrade ? "Atualizar" : "Instalar";
  if (upgrade) {
    $("v-from").textContent = info.install.installed
      ? `instalado: ${info.install.installed}`
      : "instalado";
    $("v-to").textContent = `este arquivo: ${version}`;
    $("ask-vers").hidden = false;
  }
  document.body.classList.add("asking");

  $("ask-yes").onclick = async () => {
    const text = $("ask-text");
    text.classList.remove("err");
    $("busy-text").textContent = upgrade ? "Atualizando…" : "Instalando…";
    document.body.classList.add("working");
    try {
      await invoke("launcher_install");
      $("ask-title").textContent = upgrade
        ? "Pronto, o Lumen foi atualizado"
        : "Pronto, o Lumen está instalado";
      $("ask-vers").hidden = true;
      text.textContent = upgrade
        ? "Abrindo a versão nova…"
        : "Abrindo o Lumen do menu de aplicativos… O arquivo baixado já pode ser apagado.";
      $("busy-text").textContent = "Abrindo…";
      setTimeout(() => void invoke("launcher_switch"), 1600);
    } catch (e) {
      document.body.classList.remove("working");
      text.textContent = String(e);
      text.classList.add("err");
      $("ask-yes").textContent = "Tentar de novo";
    }
  };
  $("ask-no").onclick = () => {
    // A janela do operador aparece assim que carregar (ou já carregou).
    document.body.classList.remove("asking");
    void invoke("launcher_decline").catch(() => {});
  };
}

if ("__TAURI_INTERNALS__" in window) {
  // Primeiro escuta, depois pergunta o que já veio: nenhum passo se perde.
  void listen<string[]>("splash", (e) => show(e.payload)).then(() =>
    invoke<string[]>("splash_state").then(show),
  );
  void getVersion().then((v) => {
    document.getElementById("ver")!.textContent = `versão ${v}`;
    void invoke<LauncherInfo>("launcher_info").then((info) => {
      if (info.install.state === "offer" || info.install.state === "upgrade")
        ask(info, v);
    });
  });
} else if (location.search.includes("perguntar")) {
  // Para ver a pergunta no navegador (npm run dev): /splash.html?perguntar[=atualizar].
  const upgrade = location.search.includes("atualizar");
  ask(
    {
      supervised: true,
      install: {
        state: upgrade ? "upgrade" : "offer",
        path: "",
        installed: upgrade ? "0.1.0" : "",
      },
      update: {
        state: "off",
        version: "",
        notes: "",
        size: 0,
        done: 0,
        message: "",
        auto: true,
        checked_ms: 0,
      },
    },
    "0.2.0",
  );
}
