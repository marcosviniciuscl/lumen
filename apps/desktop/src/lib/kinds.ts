// Cor e nome de cada tipo de item do culto (lista do culto e tela Ao vivo).
import type { ItemKind } from "./api";

export const KIND_COLOR: Record<ItemKind, string> = {
  song: "var(--pr-l)",
  bible: "var(--warn)",
  text: "var(--mu)",
  image: "var(--ok)",
  video: "var(--live)",
  audio: "#4fc3f7",
  presentation: "#ff8a65",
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
