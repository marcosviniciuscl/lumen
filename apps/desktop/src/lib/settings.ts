// Padrões das configurações: espelho de crates/lumen-core/src/settings.rs e
// style.rs. Servem para marcar o que mudou ("alterado do padrão"), para os
// botões Restaurar e para completar configurações antigas.
import { defaultSound } from "./mixer";
import type {
  BackupSettings,
  Controls,
  GeneralSettings,
  NetworkSettings,
  RemoteSettings,
  Role,
  Slide,
  TextPreset,
  TextStyle,
} from "./api";

export function textPreset(p: TextPreset): TextStyle {
  const base: TextStyle = {
    preset: p,
    font: "Inter",
    size: "auto",
    weight: "bold",
    shadow: true,
    align: "center",
    position: "middle",
    max_lines: 4,
    bible_max_lines: 0,
    show_reference: true,
    show_song_info: false,
    contrast: false,
    bible_background: null,
    text_background_on: true,
    text_background: null,
  };
  switch (p) {
    case "big_room":
      return { ...base, size: "large" };
    case "small_room":
      return { ...base, size: "medium", weight: "semibold", max_lines: 6 };
    case "broadcast":
      return { ...base, size: "small", position: "bottom", max_lines: 2 };
    case "high_contrast":
      return { ...base, size: "large", shadow: false, contrast: true, max_lines: 2 };
    default:
      return base;
  }
}

export const TEXT_PRESETS: { id: Exclude<TextPreset, "custom">; label: string }[] = [
  { id: "standard", label: "Padrão" },
  { id: "big_room", label: "Telão grande / auditório" },
  { id: "small_room", label: "Sala pequena / TV" },
  { id: "broadcast", label: "Foco em transmissão" },
  { id: "high_contrast", label: "Acessibilidade (alto contraste)" },
];

/** Campos que os perfis prontos definem (os outros não mudam o perfil). */
export const PRESET_FIELDS: (keyof TextStyle)[] = ["size", "weight", "shadow", "position", "max_lines", "contrast"];

/** Tamanho máximo da letra (px no quadro 1920×1080); sempre diminui para caber. */
export const TEXT_MAX_PX: Record<TextStyle["size"], number> = { auto: 112, small: 72, medium: 92, large: 132 };
export const TEXT_WEIGHT: Record<TextStyle["weight"], number> = { normal: 400, semibold: 600, bold: 800 };

export const DEFAULT_REMOTE: RemoteSettings = {
  allow_upload: true,
  control_others: true,
  notify_sender: true,
  project_without_approval: true,
  keep_days: 30,
  default_role: "operator",
  camera_link: "srt",
  screen_off: "dim",
};
export const DEFAULT_NETWORK: NetworkSettings = { port: 7070, mdns: true, interface: null };
export const DEFAULT_BACKUP: BackupSettings = { auto: false, dir: null, keep: 10, include_media: false };
export const DEFAULT_CONTROLS: Controls = { keys: {}, midi: [], midi_device: null };

export const DEFAULT_GENERAL: GeneralSettings = {
  church_name: "",
  computer_name: "Lumen",
  remote_enabled: true,
  output_monitor: null,
  auto_open_output: true,
  theme: "dark",
  setup_done: false,
  show_service: false,
  text: textPreset("standard"),
  song_blank_end: false,
  video_end_hold: false,
  auto_convert: false,
  keep_phone_media: true,
  close_to_tray: false,
  keep_screen_on: true,
  keep_awake: true,
  countdown_auto_off: true,
  remote: DEFAULT_REMOTE,
  network: DEFAULT_NETWORK,
  backup: DEFAULT_BACKUP,
  controls: DEFAULT_CONTROLS,
  log_level: "normal",
  debug_mode: false,
  audio_device: null,
  tech_device: null,
  sound: defaultSound(),
  sound_fade_ms: 1500,
  quiz_public: true,
  quiz_sound: true,
  quiz_volume: 80,
  status_bar: true,
  keep_mouse_out: true,
};

/** Completa configurações que vieram sem os campos novos (demonstração, versão antiga). */
export function normalizeGeneral(g: Partial<GeneralSettings>): GeneralSettings {
  return {
    ...DEFAULT_GENERAL,
    ...g,
    text: { ...DEFAULT_GENERAL.text, ...g.text },
    remote: { ...DEFAULT_REMOTE, ...g.remote },
    network: { ...DEFAULT_NETWORK, ...g.network },
    backup: { ...DEFAULT_BACKUP, ...g.backup },
    controls: { ...DEFAULT_CONTROLS, ...g.controls },
  };
}

/** Rodapé que aparece com este estilo (igual a `Slide::visible_footer` no Rust). */
export function visibleFooter(slide: Slide, style: TextStyle | undefined): string | null {
  const f = slide.footer?.trim();
  if (!f) return null;
  const kind = slide.footer_kind ?? "other";
  if (kind === "reference" && style && !style.show_reference) return null;
  if (kind === "song_info" && !(style?.show_song_info ?? false)) return null;
  return slide.footer!;
}

export const ROLES: { id: Role; label: string; can: string }[] = [
  { id: "admin", label: "Administrador", can: "tudo, inclusive aprovar o que vem dos celulares" },
  { id: "operator", label: "Operador", can: "projetar, enviar e controlar qualquer mídia" },
  { id: "musician", label: "Músico", can: "ver a letra, passar slides da música" },
  { id: "preacher", label: "Pregador", can: "ver retorno, Bíblia e cronômetro" },
  { id: "display", label: "Só tela", can: "apenas exibir conteúdo" },
  { id: "camera", label: "Só câmera", can: "apenas filmar para o telão" },
];
export const roleLabel = (r: Role) => ROLES.find((x) => x.id === r)?.label ?? r;

export const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

// ---------- Páginas e busca ----------

export type PageId =
  | "general"
  | "appearance"
  | "text"
  | "bible"
  | "songs"
  | "media"
  | "screens"
  | "remote"
  | "controls"
  | "plugins"
  | "backup"
  | "perf";

export const PAGES: { group: string; items: { id: PageId; label: string; icon: string }[] }[] = [
  {
    group: "Uso diário",
    items: [
      { id: "general", label: "Geral", icon: "settings" },
      { id: "appearance", label: "Aparência", icon: "sun" },
      { id: "text", label: "Texto e slides", icon: "type" },
      { id: "bible", label: "Bíblia", icon: "book" },
      { id: "songs", label: "Músicas", icon: "music" },
      { id: "media", label: "Vídeos e imagens", icon: "video" },
    ],
  },
  {
    group: "Conexões",
    items: [
      { id: "screens", label: "Telas e saídas", icon: "monitor" },
      { id: "remote", label: "Controle remoto", icon: "phone" },
    ],
  },
  {
    group: "Sistema",
    items: [
      { id: "controls", label: "Atalhos e MIDI", icon: "zap" },
      { id: "plugins", label: "Plugins", icon: "puzzle" },
      { id: "backup", label: "Backup e sincronização", icon: "upload" },
      { id: "perf", label: "Desempenho e rede", icon: "cpu" },
    ],
  },
];

export const pageLabel = (id: PageId) => PAGES.flatMap((g) => g.items).find((i) => i.id === id)?.label ?? "";

/** Cada configuração, para a busca: nome, página e palavras extras. */
export const SEARCH: { page: PageId; label: string; words?: string }[] = [
  { page: "general", label: "Nome da igreja", words: "logo" },
  { page: "general", label: "Nome deste computador", words: "rede celular" },
  { page: "general", label: "Mostrar a ordem do culto", words: "lista culto" },
  { page: "general", label: "Abrir o telão sozinho ao iniciar", words: "projetor automático" },
  { page: "general", label: "Abrir o Lumen ao ligar o computador", words: "iniciar inicialização automático windows linux boot" },
  { page: "general", label: "Ao fechar a janela", words: "bandeja segundo plano sair minimizar ícone" },
  { page: "general", label: "Não deixar a tela apagar", words: "descanso protetor tela escura desligar monitor energia" },
  { page: "general", label: "Não deixar o computador suspender ou hibernar", words: "dormir suspensão hibernação energia desligar" },
  { page: "general", label: "Tirar a contagem do telão quando zerar", words: "contagem regressiva cronômetro zero acabou sair sozinha interativo" },
  { page: "media", label: "Saída de som", words: "áudio alto-falante caixa hdmi placa mesa fone volume música" },
  { page: "media", label: "Saída do técnico", words: "áudio fone prévia visualizar mudo som operador" },
  { page: "media", label: "Começo suave", words: "áudio fade volume estourar susto vídeo música aumentar aos poucos" },
  { page: "media", label: "Testar o som", words: "áudio bipe alto-falante" },
  { page: "media", label: "Sons do quiz", words: "áudio tique-taque relógio contagem volume efeitos interativos" },
  { page: "general", label: "Manter o mouse fora do telão", words: "cursor ponteiro seta projetor projeção monitor esconder prender borda" },
  { page: "general", label: "Usar cenas", words: "câmera obs telão ligar desligar automação" },
  { page: "general", label: "Barra de status", words: "rodapé embaixo processador cpu bateria mudo som celulares telões hora relógio" },
  { page: "general", label: "Entrada no quiz", words: "link público internet 4g rede local wi-fi qr celular interativos" },
  { page: "general", label: "Modo de depuração", words: "debug erro bug problema log registro detalhado" },
  { page: "general", label: "Gerar relatório de erro", words: "bug problema relatar enviar suporte log" },
  { page: "general", label: "Refazer o assistente inicial", words: "configuração inicial" },
  { page: "appearance", label: "Tema", words: "escuro claro cores modo noturno" },
  { page: "appearance", label: "Animações da interface" },
  { page: "appearance", label: "Miniaturas iguais ao telão", words: "prévia" },
  { page: "text", label: "Perfil pronto", words: "acessibilidade transmissão auditório tv" },
  { page: "text", label: "Fundo das músicas e textos", words: "fundo imagem letra música texto papel de parede preto liso" },
  { page: "text", label: "Família da fonte", words: "letra tipo" },
  { page: "text", label: "Tamanho", words: "fonte letra grande pequena" },
  { page: "text", label: "Peso", words: "negrito" },
  { page: "text", label: "Sombra no texto" },
  { page: "text", label: "Alinhamento", words: "esquerda centro direita" },
  { page: "text", label: "Posição vertical", words: "topo meio rodapé legenda" },
  { page: "text", label: "Máximo de linhas por slide", words: "estrofes dividir" },
  { page: "text", label: "Faixa escura atrás do texto", words: "contraste" },
  { page: "text", label: "Mostrar referência do versículo", words: "bíblia rodapé" },
  { page: "text", label: "Mostrar nome e autor da música", words: "rodapé título" },
  { page: "bible", label: "Versões da Bíblia", words: "importar ara nvi" },
  { page: "bible", label: "Máximo de linhas do versículo", words: "letra maior dividir partes grande" },
  { page: "bible", label: "Fundo dos versículos", words: "fundo imagem bíblia versículo sem fundo" },
  { page: "songs", label: "Slide vazio no fim da música" },
  { page: "media", label: "Papel de parede", words: "fundo" },
  { page: "media", label: "Ao terminar o vídeo", words: "último quadro" },
  { page: "media", label: "Guardar o que o celular projetar", words: "celular cópia salvar vídeo música foto" },
  { page: "media", label: "Vídeo como fundo", words: "fundo animado" },
  { page: "media", label: "Converter vídeos ao importar", words: "av1 h264 formato pesado converter automático" },
  { page: "media", label: "Pasta da mídia", words: "arquivos" },
  { page: "screens", label: "Monitor do telão", words: "projetor hdmi" },
  { page: "screens", label: "Resolução do telão", words: "4k 1080" },
  { page: "screens", label: "Telas ao mesmo tempo", words: "saídas retorno" },
  { page: "remote", label: "Enviar mídia do celular", words: "foto vídeo upload" },
  { page: "remote", label: "Controlar mídia enviada por outros aparelhos" },
  { page: "remote", label: "Avisar quem enviou quando alguém mexer" },
  { page: "remote", label: "Projetar sem aprovação do computador", words: "aprovar" },
  { page: "remote", label: "Guardar mídia enviada por", words: "dias apagar" },
  { page: "remote", label: "Permitir controle remoto", words: "celular android" },
  { page: "remote", label: "Exigir PIN para novos aparelhos", words: "código parear" },
  { page: "remote", label: "Função padrão para novos aparelhos", words: "músico pregador operador" },
  { page: "remote", label: "Aparelhos e funções", words: "celular tablet" },
  { page: "controls", label: "Atalhos de teclado", words: "teclas f1 f4" },
  { page: "controls", label: "Controle MIDI", words: "pedaleira teclado pedal" },
  { page: "plugins", label: "Módulos ligados", words: "cenas interativos importar" },
  { page: "backup", label: "Fazer cópia agora", words: "backup exportar" },
  { page: "backup", label: "Cópia automática", words: "backup nuvem drive dropbox" },
  { page: "backup", label: "Restaurar uma cópia", words: "voltar backup" },
  { page: "perf", label: "Perfil de desempenho", words: "leve equilibrado completo" },
  { page: "perf", label: "Motor gráfico", words: "vulkan opengl directx" },
  { page: "perf", label: "Taxa de quadros das saídas", words: "fps" },
  { page: "perf", label: "Decodificação de vídeo por hardware", words: "placa de vídeo" },
  { page: "perf", label: "Porta do servidor", words: "7070 rede" },
  { page: "perf", label: "Descoberta automática (mDNS)" },
  { page: "perf", label: "Interface de rede", words: "wi-fi ip cabo" },
  { page: "perf", label: "Aparelhos autorizados", words: "remover celular" },
  { page: "perf", label: "Nível de log", words: "registro diagnóstico" },
  { page: "perf", label: "Arquivo (TOML)", words: "texto exportar" },
];

/** Sem acento e minúsculo, para a busca. */
export const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Id do elemento de uma configuração (para rolar até ela pela busca). */
export const rowId = (label: string) => "cfg-" + fold(label).replace(/[^a-z0-9]+/g, "-");
