// Cor e nome de cada tipo de item do culto (lista do culto e tela Ao vivo).
// As cores seguem as pranchas 16a a 16d.
import type { ItemKind } from "./api";

export const KIND_COLOR: Record<ItemKind, string> = {
  song: "var(--pr-l)",
  bible: "var(--warn)",
  text: "var(--mu)",
  image: "var(--ok)",
  video: "var(--live)",
  audio: "#4fc3f7",
  presentation: "#4db8ff",
};

export const KIND_LABEL: Record<ItemKind, string> = {
  song: "Música",
  bible: "Bíblia",
  text: "Texto",
  image: "Imagem",
  video: "Vídeo",
  audio: "Áudio",
  presentation: "Apresentação",
};

/** Contagem, quiz e sorteio (não são itens do culto). */
export const INTERACTIVE_COLOR = "#ff8a3d";
export const CAMERA_COLOR = "var(--ok)";
