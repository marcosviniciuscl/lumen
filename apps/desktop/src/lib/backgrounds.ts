// Fundos prontos da Bíblia (Configurações › Bíblia). Desenhados por
// scripts/fundos-biblia.py: a imagem grande vai dentro do programa
// (src-tauri/src/media.rs, BUILTIN_BACKGROUNDS) e entra na Mídia quando escolhida;
// aqui ficam só as miniaturas. A lista é a mesma nos dois lados.

export type BuiltinBackground = { id: string; name: string; thumb: string };

const thumb = (id: string) => new URL(`./assets/fundos/${id}.jpg`, import.meta.url).href;

export const BUILTIN_BACKGROUNDS: BuiltinBackground[] = [
  { id: "azul", name: "Azul sereno" },
  { id: "raios", name: "Raios de luz" },
  { id: "amanhecer", name: "Amanhecer" },
  { id: "dourado", name: "Luzes douradas" },
  { id: "estrelas", name: "Céu estrelado" },
  { id: "pergaminho", name: "Pergaminho" },
  { id: "mar", name: "Mar calmo" },
  { id: "vinho", name: "Vinho" },
].map((b) => ({ ...b, thumb: thumb(b.id) }));

/** Nome do arquivo na pasta de mídia depois de escolhido. */
export const builtinFile = (id: string) => `fundo-${id}.jpg`;

/** O fundo pronto de um arquivo da Mídia (na demonstração o arquivo é a miniatura). */
export const builtinOf = (file: string | null | undefined) =>
  file ? BUILTIN_BACKGROUNDS.find((b) => builtinFile(b.id) === file || b.thumb === file) : undefined;
