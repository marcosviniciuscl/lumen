// Banco de perguntas do quiz bíblico: 10 temas, que também são os modelos prontos.
// Cada pergunta é [pergunta, resposta certa, errada, errada, errada]: a certa vem sempre
// primeiro aqui e muda de lugar ao montar o quiz (no modelo, num lugar fixo; no quiz rápido,
// sorteado). Perguntas escritas para o projeto, só com fatos da Bíblia.
import type { Question, QuizDef } from "./interactive";

type Raw = [string, string, string, string, string];
export type BankTheme = { id: string; title: string; questions: Raw[] };

export const QUIZ_THEMES: BankTheme[] = [
  {
    id: "herois",
    title: "Heróis da fé",
    questions: [
      ["Quem foi lançado na cova dos leões?", "Daniel", "José", "Davi", "Elias"],
      ["Quem construiu a arca?", "Noé", "Moisés", "Abraão", "Jacó"],
      ["Quem derrotou o gigante Golias?", "Davi", "Saul", "Sansão", "Gideão"],
      ["Quem atravessou o mar Vermelho à frente do povo?", "Moisés", "Josué", "Arão", "Calebe"],
      ["De onde vinha a força de Sansão, pelo voto de nazireu?", "Do cabelo nunca cortado", "De um anel de ouro", "De uma espada", "De uma comida especial"],
      ["Quem foi vendido pelos irmãos e virou governador do Egito?", "José", "Benjamim", "Rúben", "Judá"],
      ["Com quantos homens Gideão venceu os midianitas?", "300", "1.000", "12", "3.000"],
      ["Que cidade teve as muralhas derrubadas depois de sete dias de voltas?", "Jericó", "Ai", "Nínive", "Babilônia"],
      ["Quem Deus chamou para sair de Ur dos caldeus?", "Abraão", "Isaque", "Ló", "Noé"],
      ["Quem eram os três amigos de Daniel lançados na fornalha?", "Sadraque, Mesaque e Abede-Nego", "Pedro, Tiago e João", "Sem, Cam e Jafé", "Arão, Hur e Josué"],
      ["Quem sucedeu Moisés na liderança do povo?", "Josué", "Calebe", "Arão", "Gideão"],
      ["Quem lutou com o anjo e passou a se chamar Israel?", "Jacó", "Esaú", "Isaque", "José"],
      ["Que juíza de Israel julgava debaixo de uma palmeira?", "Débora", "Rute", "Ana", "Miriã"],
      ["O que Davi usou para derrubar Golias?", "Uma funda e uma pedra", "Uma lança", "Um arco e flecha", "Uma espada"],
      ["Quem levou o filho Isaque ao monte Moriá para oferecê-lo a Deus?", "Abraão", "Jacó", "Noé", "Moisés"],
      ["Que profeta ungiu Davi como rei?", "Samuel", "Natã", "Elias", "Isaías"],
    ],
  },
  {
    id: "jesus",
    title: "Vida de Jesus",
    questions: [
      ["Em que rio Jesus foi batizado?", "Jordão", "Nilo", "Eufrates", "Tigre"],
      ["Quem batizou Jesus?", "João Batista", "Pedro", "André", "Tiago"],
      ["Quantos dias Jesus jejuou no deserto?", "40", "7", "12", "3"],
      ["Qual foi o primeiro milagre de Jesus, no Evangelho de João?", "Água em vinho", "Andar sobre as águas", "Curar um cego", "Multiplicar os pães"],
      ["Em que cidade Jesus foi criado?", "Nazaré", "Belém", "Jerusalém", "Cafarnaum"],
      ["Quantos apóstolos Jesus escolheu?", "12", "7", "10", "70"],
      ["O que Pedro fazia antes de seguir Jesus?", "Era pescador", "Era carpinteiro", "Cobrava impostos", "Era pastor"],
      ["Qual apóstolo era cobrador de impostos?", "Mateus", "João", "Tomé", "Filipe"],
      ["Quem subiu numa árvore para ver Jesus passar?", "Zaqueu", "Nicodemos", "Lázaro", "Bartimeu"],
      ["Com quantos anos Jesus foi achado no templo entre os mestres?", "12", "7", "18", "30"],
      ["Quem visitou Jesus de noite e ouviu sobre nascer de novo?", "Nicodemos", "Zaqueu", "Pilatos", "Herodes"],
      ["Quais discípulos viram Jesus transfigurado no monte?", "Pedro, Tiago e João", "André, Filipe e Tomé", "Mateus, Judas e Simão", "Paulo, Silas e Barnabé"],
      ["Que oração Jesus ensinou aos discípulos?", "O Pai Nosso", "O Salmo 23", "O cântico de Moisés", "A oração de Jabez"],
      ["Qual apóstolo era irmão de Pedro?", "André", "Tiago", "João", "Filipe"],
      ["Sobre que cidade Jesus chorou ao avistá-la?", "Jerusalém", "Roma", "Nazaré", "Jericó"],
      ["Qual irmã ficou aos pés de Jesus ouvindo, enquanto a outra servia?", "Maria", "Marta", "Isabel", "Joana"],
    ],
  },
  {
    id: "natal",
    title: "Natal",
    questions: [
      ["Em que cidade Jesus nasceu?", "Belém", "Nazaré", "Jerusalém", "Cafarnaum"],
      ["Que anjo anunciou a Maria que ela seria mãe de Jesus?", "Gabriel", "Miguel", "Elias", "Samuel"],
      ["Onde o menino Jesus foi deitado ao nascer?", "Numa manjedoura", "Num berço de ouro", "Numa cesta no rio", "Numa cama do palácio"],
      ["Quem recebeu a notícia do nascimento no campo, de noite?", "Os pastores", "Os soldados romanos", "Os sacerdotes", "Os pescadores"],
      ["Que presentes os magos levaram?", "Ouro, incenso e mirra", "Prata, pão e vinho", "Ouro, prata e bronze", "Mel, azeite e trigo"],
      ["O que guiou os magos até o menino?", "Uma estrela", "Um anjo", "Uma nuvem", "Um profeta"],
      ["Que rei mandou matar os meninos de Belém?", "Herodes", "Davi", "Faraó", "Nabucodonosor"],
      ["Para onde José fugiu com Maria e o menino?", "Egito", "Babilônia", "Roma", "Síria"],
      ["Que imperador mandou fazer o recenseamento no nascimento de Jesus?", "César Augusto", "Nero", "Tibério", "Constantino"],
      ["Qual era a profissão de José, marido de Maria?", "Carpinteiro", "Pescador", "Pastor", "Soldado"],
      ["Que nome o anjo mandou José dar ao menino?", "Jesus", "Davi", "João", "Samuel"],
      ["O que quer dizer “Emanuel”?", "Deus conosco", "Príncipe da paz", "Filho de Davi", "Rei dos reis"],
      ["Quem era o marido de Isabel, que ficou mudo até João nascer?", "Zacarias", "Simeão", "José", "Eli"],
      ["Que profeta disse que o Messias nasceria em Belém?", "Miqueias", "Jonas", "Elias", "Amós"],
      ["Quem tomou o menino Jesus nos braços no templo e louvou a Deus?", "Simeão", "Zacarias", "Nicodemos", "Gamaliel"],
      ["Que profetisa idosa falou do menino Jesus no templo?", "Ana", "Débora", "Miriã", "Hulda"],
    ],
  },
  {
    id: "pascoa",
    title: "Páscoa",
    questions: [
      ["Por quantas moedas de prata Judas traiu Jesus?", "30", "10", "40", "100"],
      ["Quem negou Jesus três vezes?", "Pedro", "Judas", "Tomé", "João"],
      ["O que cantou depois que Pedro negou Jesus?", "Um galo", "Um pássaro", "Um anjo", "Uma ovelha"],
      ["Quem lavou as mãos dizendo-se inocente do sangue de Jesus?", "Pilatos", "Herodes", "Caifás", "Anás"],
      ["Que preso foi solto no lugar de Jesus?", "Barrabás", "Pedro", "Paulo", "Lázaro"],
      ["Quem foi obrigado a carregar a cruz de Jesus?", "Simão de Cirene", "José de Arimateia", "Nicodemos", "Pedro"],
      ["Como se chamava o lugar onde Jesus foi crucificado?", "Gólgota", "Getsêmani", "Betânia", "Sinai"],
      ["Em que jardim Jesus orou antes de ser preso?", "Getsêmani", "Éden", "Jardim do Rei", "Betel"],
      ["Em que dia depois da morte Jesus ressuscitou?", "No terceiro dia", "No sétimo dia", "No primeiro dia", "No quadragésimo dia"],
      ["Quem cedeu o túmulo onde Jesus foi sepultado?", "José de Arimateia", "Nicodemos", "Lázaro", "Zaqueu"],
      ["Quem viu Jesus ressuscitado primeiro, segundo Marcos?", "Maria Madalena", "Pedro", "João", "Tomé"],
      ["Que discípulo só creria se tocasse nas feridas de Jesus?", "Tomé", "Pedro", "Filipe", "André"],
      ["Por quantos dias Jesus apareceu aos discípulos antes de subir ao céu?", "40", "3", "7", "50"],
      ["Que festa os judeus celebravam quando Jesus foi crucificado?", "A Páscoa", "Pentecostes", "Tabernáculos", "Purim"],
      ["O que Jesus partiu na última ceia dizendo “isto é o meu corpo”?", "O pão", "O peixe", "O cordeiro", "A uva"],
      ["O que se rasgou no templo quando Jesus morreu?", "O véu", "O livro da lei", "A porta", "O altar"],
    ],
  },
  {
    id: "parabolas",
    title: "Parábolas",
    questions: [
      ["O que o pai fez quando o filho pródigo voltou?", "Correu e o abraçou", "Mandou-o embora", "Fez dele um empregado", "Não o reconheceu"],
      ["Quem cuidou do homem ferido na parábola do bom samaritano?", "Um samaritano", "Um sacerdote", "Um levita", "Um soldado"],
      ["Quantas ovelhas o pastor deixou para buscar a perdida?", "99", "9", "49", "100"],
      ["Na parábola do semeador, o que é a semente?", "A palavra de Deus", "O dinheiro", "O trabalho", "O pão"],
      ["A que semente Jesus comparou o reino dos céus?", "Grão de mostarda", "Grão de trigo", "Semente de uva", "Grão de cevada"],
      ["Na parábola das dez virgens, quantas eram prudentes?", "5", "3", "7", "10"],
      ["O que faltou às virgens imprudentes?", "Azeite para as lâmpadas", "Roupa de festa", "O convite", "Comida"],
      ["O que fez o servo que recebeu um só talento?", "Enterrou o talento", "Dobrou o talento", "Gastou tudo", "Deu aos pobres"],
      ["O que aconteceu com a casa construída sobre a areia?", "Caiu", "Ficou firme", "Pegou fogo", "Foi vendida"],
      ["Quantas moedas tinha a mulher da parábola da moeda perdida?", "10", "3", "7", "100"],
      ["O que o filho pródigo pediu ao pai antes de sair de casa?", "Sua parte da herança", "Um cavalo", "Uma esposa", "Um emprego"],
      ["O que o filho pródigo quis comer quando passou fome?", "A comida dos porcos", "O pão do céu", "Peixe do mar", "Frutas do campo"],
      ["Quem voltou para casa justificado: o fariseu ou o publicano?", "O publicano", "O fariseu", "Os dois", "Nenhum"],
      ["Na parábola do rico e Lázaro, para onde Lázaro foi ao morrer?", "Para o seio de Abraão", "Para o Egito", "Para o templo", "Para o deserto"],
      ["O que o homem fez ao achar um tesouro escondido num campo?", "Vendeu tudo e comprou o campo", "Levou o tesouro escondido", "Contou para todos", "Deixou o tesouro lá"],
      ["Quem pagou o mesmo a todos os trabalhadores, dos primeiros aos últimos?", "O dono da vinha", "O rei", "O pastor", "O semeador"],
    ],
  },
  {
    id: "milagres",
    title: "Milagres",
    questions: [
      ["Quantos homens comeram dos cinco pães e dois peixes?", "Cerca de 5.000", "500", "50", "12"],
      ["Quem Jesus ressuscitou depois de quatro dias no túmulo?", "Lázaro", "Jairo", "Pedro", "Zaqueu"],
      ["Que discípulo andou sobre as águas com Jesus?", "Pedro", "João", "Tiago", "André"],
      ["Que cego de Jericó clamava “Filho de Davi, tem misericórdia de mim”?", "Bartimeu", "Zaqueu", "Nicodemos", "Malco"],
      ["De quem era a menina de doze anos que Jesus ressuscitou?", "De Jairo", "De Pedro", "De Zaqueu", "De Simão"],
      ["Quantos leprosos Jesus curou de uma vez, e só um voltou para agradecer?", "10", "3", "7", "12"],
      ["O que Jesus disse ao mar na tempestade?", "Cala-te, aquieta-te", "Afasta-te", "Obedece-me", "Para agora"],
      ["Como o paralítico chegou até Jesus na casa cheia?", "Desceram-no pelo telhado", "Entrou pela janela", "Jesus foi até a rua", "Esperou a multidão sair"],
      ["Há quantos anos sofria a mulher que tocou nas vestes de Jesus?", "12", "3", "18", "38"],
      ["Há quantos anos estava doente o homem curado no tanque de Betesda?", "38", "12", "40", "7"],
      ["Que profeta fez descer fogo do céu no monte Carmelo?", "Elias", "Eliseu", "Isaías", "Jonas"],
      ["Que profeta fez o machado flutuar na água?", "Eliseu", "Elias", "Samuel", "Daniel"],
      ["O que aconteceu com o sol quando Josué orou na batalha?", "Parou no céu", "Escureceu", "Ficou vermelho", "Nasceu duas vezes"],
      ["O que Deus mandou do céu para alimentar o povo no deserto?", "Maná", "Pão de trigo", "Frutas", "Mel"],
      ["O que Jesus fez com a orelha do servo que Pedro cortou?", "Curou a orelha", "Nada", "Mandou o servo embora", "Repreendeu o servo"],
      ["Em que rio Naamã mergulhou sete vezes e ficou curado da lepra?", "Jordão", "Nilo", "Eufrates", "Abana"],
    ],
  },
  {
    id: "livros",
    title: "Livros da Bíblia",
    questions: [
      ["Qual é o primeiro livro da Bíblia?", "Gênesis", "Êxodo", "Mateus", "Salmos"],
      ["Qual é o último livro da Bíblia?", "Apocalipse", "Malaquias", "Judas", "Atos"],
      ["Quantos livros tem a Bíblia?", "66", "73", "39", "27"],
      ["Quantos livros tem o Novo Testamento?", "27", "39", "66", "12"],
      ["Quantos livros tem o Antigo Testamento?", "39", "27", "66", "46"],
      ["Qual livro tem mais capítulos?", "Salmos", "Isaías", "Gênesis", "Jeremias"],
      ["Quantos são os Evangelhos?", "4", "3", "5", "12"],
      ["Em que livro uma moabita diz “o teu povo é o meu povo”?", "Rute", "Ester", "Juízes", "Neemias"],
      ["Qual é o último livro do Antigo Testamento?", "Malaquias", "Zacarias", "Isaías", "Mateus"],
      ["Quem escreveu a maior parte das cartas do Novo Testamento?", "Paulo", "Pedro", "João", "Tiago"],
      ["Que livro vem logo depois dos quatro Evangelhos?", "Atos dos Apóstolos", "Romanos", "Apocalipse", "Hebreus"],
      ["Em que livro aparecem os Dez Mandamentos pela primeira vez?", "Êxodo", "Gênesis", "Levítico", "Números"],
      ["Que livro reúne ditados de sabedoria, a maioria de Salomão?", "Provérbios", "Salmos", "Eclesiastes", "Jó"],
      ["Que evangelista era médico?", "Lucas", "Mateus", "Marcos", "João"],
      ["Que livro conta a reconstrução do muro de Jerusalém?", "Neemias", "Esdras", "Ester", "Crônicas"],
      ["Em que livro está a história do grande peixe que engoliu um profeta?", "Jonas", "Daniel", "Juízes", "Miqueias"],
    ],
  },
  {
    id: "reis",
    title: "Reis e profetas",
    questions: [
      ["Quem foi o primeiro rei de Israel?", "Saul", "Davi", "Salomão", "Samuel"],
      ["Que rei pediu a Deus sabedoria?", "Salomão", "Davi", "Saul", "Ezequias"],
      ["Quem construiu o primeiro templo em Jerusalém?", "Salomão", "Davi", "Moisés", "Neemias"],
      ["Que profeta foi engolido por um grande peixe?", "Jonas", "Elias", "Jeremias", "Amós"],
      ["Para que cidade Jonas foi mandado pregar?", "Nínive", "Babilônia", "Jerusalém", "Tiro"],
      ["Que profeta subiu ao céu num redemoinho?", "Elias", "Eliseu", "Moisés", "Enoque"],
      ["Quem pediu porção dobrada do espírito de Elias?", "Eliseu", "Geazi", "Samuel", "Jonas"],
      ["Que rainha perseguiu o profeta Elias?", "Jezabel", "Ester", "Vasti", "Atalia"],
      ["Que rei sonhou com uma estátua de ouro, prata, bronze, ferro e barro?", "Nabucodonosor", "Belsazar", "Dario", "Ciro"],
      ["Que rei viu uma mão escrevendo na parede?", "Belsazar", "Nabucodonosor", "Dario", "Acabe"],
      ["Que profeta repreendeu Davi com a história da ovelhinha?", "Natã", "Samuel", "Gade", "Elias"],
      ["Que rei orou e ganhou mais 15 anos de vida?", "Ezequias", "Josias", "Saul", "Acabe"],
      ["Que rei começou a reinar com oito anos e, no seu tempo, achou-se o livro da lei?", "Josias", "Joás", "Uzias", "Manassés"],
      ["Que profeta viu um vale de ossos secos voltar à vida?", "Ezequiel", "Isaías", "Daniel", "Oseias"],
      ["Quem era o pai do rei Salomão?", "Davi", "Saul", "Jessé", "Natã"],
      ["Que profeta disse “Eis-me aqui, envia-me a mim”?", "Isaías", "Jeremias", "Ezequiel", "Amós"],
    ],
  },
  {
    id: "mulheres",
    title: "Mulheres da Bíblia",
    questions: [
      ["Quem foi a primeira mulher?", "Eva", "Sara", "Maria", "Rute"],
      ["Que esposa de Abraão teve um filho já idosa?", "Sara", "Rebeca", "Raquel", "Lia"],
      ["Que rainha disse “se perecer, pereci” para salvar seu povo?", "Ester", "Vasti", "Jezabel", "A rainha de Sabá"],
      ["Quem era a sogra de Rute?", "Noemi", "Orfa", "Ana", "Débora"],
      ["Quem escondeu os espias em Jericó?", "Raabe", "Débora", "Jael", "Mical"],
      ["Quem orou no templo pedindo um filho e foi mãe de Samuel?", "Ana", "Penina", "Isabel", "Sara"],
      ["Que irmã de Moisés cantou depois da travessia do mar?", "Miriã", "Débora", "Zípora", "Joquebede"],
      ["Quem foi a esposa de Isaque?", "Rebeca", "Raquel", "Lia", "Sara"],
      ["Quantos anos Jacó combinou trabalhar para casar com Raquel?", "7", "14", "3", "20"],
      ["Que vendedora de púrpura recebeu Paulo em casa, em Filipos?", "Lídia", "Priscila", "Dorcas", "Febe"],
      ["Quem Pedro ressuscitou em Jope, conhecida por fazer roupas aos pobres?", "Dorcas", "Lídia", "Marta", "Rode"],
      ["Quem Jesus elogiou por dar duas moedinhas no templo?", "Uma viúva pobre", "Ana", "Noemi", "A sunamita"],
      ["De quem era o poço onde Jesus falou com a mulher samaritana?", "De Jacó", "De Abraão", "De Davi", "De Moisés"],
      ["Quem foi a mãe de João Batista?", "Isabel", "Maria", "Ana", "Salomé"],
      ["Que mulher matou o general Sísera com uma estaca de tenda?", "Jael", "Débora", "Dalila", "Jezabel"],
      ["Quem enganou Sansão para descobrir o segredo da força dele?", "Dalila", "Jezabel", "Mical", "Vasti"],
    ],
  },
  {
    id: "atos",
    title: "Atos e os apóstolos",
    questions: [
      ["O que desceu sobre os discípulos no dia de Pentecostes?", "O Espírito Santo", "O maná", "Um anjo", "Uma nuvem"],
      ["Como eram as línguas que apareceram em Pentecostes?", "Como de fogo", "Como de água", "Como pombas", "Como estrelas"],
      ["Quem ficou no lugar de Judas entre os doze?", "Matias", "Paulo", "Barnabé", "Silas"],
      ["Qual era o nome de Paulo antes da conversão?", "Saulo", "Simão", "Silas", "Estêvão"],
      ["A caminho de que cidade Saulo se converteu?", "Damasco", "Jerusalém", "Roma", "Antioquia"],
      ["Quem foi o primeiro mártir da igreja, morto a pedradas?", "Estêvão", "Tiago", "Pedro", "Filipe"],
      ["Onde os discípulos foram chamados cristãos pela primeira vez?", "Antioquia", "Jerusalém", "Roma", "Corinto"],
      ["Quem curou o coxo na porta do templo chamada Formosa?", "Pedro e João", "Paulo e Silas", "Tiago e André", "Filipe e Tomé"],
      ["Quem batizou o eunuco etíope?", "Filipe", "Pedro", "Paulo", "Barnabé"],
      ["O que aconteceu na prisão enquanto Paulo e Silas cantavam?", "Um terremoto abriu as portas", "Um anjo trouxe comida", "Os guardas fugiram", "Choveu fogo"],
      ["Quantos se converteram depois da pregação de Pedro em Pentecostes?", "Quase três mil", "12", "120", "Cinco mil"],
      ["Que casal mentiu sobre o preço de uma propriedade?", "Ananias e Safira", "Áquila e Priscila", "Zacarias e Isabel", "Abraão e Sara"],
      ["Quem foi com Paulo na primeira viagem missionária?", "Barnabé", "Timóteo", "Lucas", "Pedro"],
      ["Que centurião chamou Pedro à sua casa e recebeu o Espírito Santo?", "Cornélio", "Júlio", "Cláudio", "Félix"],
      ["Em que ilha Paulo naufragou e foi picado por uma víbora?", "Malta", "Chipre", "Creta", "Patmos"],
      ["Que jovem caiu da janela enquanto Paulo pregava e foi levantado vivo?", "Êutico", "Timóteo", "Marcos", "Rode"],
    ],
  },
];

/** Quantas perguntas o banco tem. */
export const BANK_SIZE = QUIZ_THEMES.reduce((n, t) => n + t.questions.length, 0);

/** Monta a pergunta com a certa no lugar `at`. */
function build([text, right, ...wrong]: Raw, at: number): Question {
  const options = [...wrong];
  options.splice(at, 0, right);
  return { text, options, correct: at };
}

/** Pergunta do banco para o editor: a certa num lugar fixo, que muda de uma pergunta para outra. */
export const bankQuestion = (raw: Raw, i: number): Question => build(raw, (i * 3 + 1) % 4);

/** O modelo pronto de um tema (sempre igual: o operador sabe onde está a certa). */
export function themeQuiz(t: BankTheme, base: Pick<QuizDef, "seconds" | "auto" | "reveal_after" | "next_after">): QuizDef {
  return { ...base, title: t.title, questions: t.questions.map(bankQuestion) };
}

/** Perguntas usadas nos últimos quizzes (o quiz rápido evita repetir). */
const USED_KEY = "lumen-quiz-used";
const USED_MAX = 120;
export function usedQuestions(): string[] {
  try {
    return JSON.parse(localStorage.getItem(USED_KEY) ?? "[]");
  } catch {
    return [];
  }
}
export function markUsed(texts: string[]) {
  const all = [...usedQuestions().filter((t) => !texts.includes(t)), ...texts];
  localStorage.setItem(USED_KEY, JSON.stringify(all.slice(-USED_MAX)));
}

function shuffle<T>(a: T[]): T[] {
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

/** Quiz rápido: sorteia `count` perguntas do tema (ou de todos, com `theme` vazio), primeiro as
 *  que não saíram nos últimos quizzes, com as alternativas embaralhadas. */
export function quickQuiz(theme: string, count: number, base: Pick<QuizDef, "seconds" | "auto" | "reveal_after" | "next_after">): QuizDef {
  const themes = theme ? QUIZ_THEMES.filter((t) => t.id === theme) : QUIZ_THEMES;
  const used = new Set(usedQuestions());
  const all = themes.flatMap((t) => t.questions);
  const fresh = shuffle(all.filter((q) => !used.has(q[0])));
  const old = shuffle(all.filter((q) => used.has(q[0])));
  const picked = [...fresh, ...old].slice(0, Math.max(1, count));
  const title = theme ? themes[0].title : "Quiz bíblico";
  return { ...base, title, questions: picked.map((q) => build(q, Math.floor(Math.random() * 4))) };
}
