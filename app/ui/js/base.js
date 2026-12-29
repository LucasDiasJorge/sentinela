// O que todas as telas usam: estado, textos, elementos, ícones e avisos.
"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** O que veio do app. */
let estado = null;
/** Onde você está: { tela, id }. */
let lugar = { tela: "jobs" };
/** Modelos de cada provedor, lidos uma vez ao abrir. */
const modelos = { claude: [], copilot: [] };

// ---------- textos ----------
const coluna = () => ({ pt: 0, es: 2 })[(estado?.idioma ?? navigator.language).slice(0, 2).toLowerCase()] ?? 1;
const t = (chave, troca = {}) =>
  Object.entries(troca).reduce((s, [k, v]) => s.replace(`{${k}}`, v), TEXTOS[chave][coluna()]);
function local() {
  try { return new Intl.Locale(estado.idioma).toString(); } catch { return undefined; }
}

// ---------- elementos ----------
const campo = (rotulo, controle, nota) =>
  h("label", { class: "campo" }, h("span", {}, rotulo), controle, nota && h("span", { class: "pequeno-texto" }, nota));
const segmentado = (rotulo, atual, opcoes, aoEscolher) =>
  h("div", { class: "segmentado", role: "group", "aria-label": rotulo }, opcoes.map(([v, nome]) =>
    h("button", { type: "button", class: v === atual ? "escolhido" : "", "aria-pressed": String(v === atual), onclick: () => aoEscolher(v) }, nome)));
const cartao = (titulo, ...filhos) => h("section", { class: "cartao" }, titulo && h("h2", {}, titulo), filhos);

/** Os ícones do Crivo, e mais quatro no mesmo traço. */
const ICONES = {
  visao: ["M5 4.5h14v15H5z", "M8.5 9h7", "M8.5 12.5h7", "M8.5 16h4"],
  ajustes: ["M4 8h9", "M17 8h3", "M15 6a2 2 0 1 0 0 4a2 2 0 1 0 0-4z", "M4 16h3", "M11 16h9", "M9 14a2 2 0 1 0 0 4a2 2 0 1 0 0-4z"],
  mais: ["M12 5v14", "M5 12h14"],
  voltar: ["M19 12H5.5", "M11.5 5.5L5 12l6.5 6.5"],
  avancar: ["M5 12h13.5", "M12.5 5.5L19 12l-6.5 6.5"],
  tirar: ["M6.5 6.5l11 11", "M17.5 6.5l-11 11"],
  aparencia: ["M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", "M12 4v16", "M12 8h4.5", "M12 12h8", "M12 16h4.5"],
  relogio: ["M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", "M12 7.5V12l3 2"],
  // 10×10, na barra de título
  minimizar: "M0 5.5H10",
  maximizar: "M0.5 0.5H9.5V9.5H0.5Z",
  restaurar: "M2.5 2.5H9.5V9.5H2.5Z M0.5 7.5V0.5H7.5",
  fechar: "M0 0L10 10M10 0L0 10",
};
function icone(nome, tamanho = 18) {
  const ns = "http://www.w3.org/2000/svg";
  const da_barra = typeof ICONES[nome] === "string";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", da_barra ? "0 0 10 10" : "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  if (!da_barra) {
    const traco = { width: tamanho, height: tamanho, fill: "none", stroke: "currentColor", "stroke-width": "1.6", "stroke-linecap": "round", "stroke-linejoin": "round" };
    for (const [k, v] of Object.entries(traco)) svg.setAttribute(k, v);
  }
  for (const d of [ICONES[nome]].flat()) {
    const p = document.createElementNS(ns, "path");
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

// ---------- avisos e diálogos ----------
function avisar(texto, erro = false) {
  const a = h("div", { class: `aviso-toast ${erro ? "erro" : ""}`, role: erro ? "alert" : "status" }, String(texto));
  document.getElementById("avisos").append(a);
  setTimeout(() => a.remove(), erro ? 8000 : 2500);
}
/** Pede algo ao app e atualiza a tela. Se falhar, avisa e devolve false. */
async function pedir(comando, dados) {
  try {
    await invoke(comando, dados);
    await atualizar();
    return true;
  } catch (e) {
    avisar(e, true);
    return false;
  }
}
/** Pergunta antes de algo que não tem volta. */
function confirmar(titulo, texto, acao) {
  const d = document.getElementById("dialogo");
  return new Promise((responder) => {
    d.replaceChildren(h("form", { method: "dialog" }, h("h2", {}, titulo), h("p", { class: "suave-texto" }, texto),
      h("div", { class: "botoes" },
        h("button", { type: "submit", value: "sim", class: "botao primario" }, acao),
        h("button", { type: "submit", value: "nao", class: "botao secundario" }, t("cancelar")))));
    d.returnValue = "";
    d.addEventListener("close", () => responder(d.returnValue === "sim"), { once: true });
    d.showModal();
  });
}

// ---------- datas e nomes ----------
const nomeDaPasta = (p) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
const nomeDoProvedor = (p) => (p === "claude" ? "Claude Code" : "GitHub Copilot");
const nomeDoModelo = (m) => modelos[m.provedor].find((x) => x.id === m.modelo)?.nome ?? m.modelo;
const quem = (m) => [nomeDoProvedor(m.provedor), nomeDoModelo(m), m.esforco].filter(Boolean).join(", ");
const hora = (d) => new Date(d).toLocaleTimeString(local(), { hour: "2-digit", minute: "2-digit" });
const quando = (d) =>
  new Date(d).toLocaleString(local(), { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
function dia(d) {
  const x = new Date(d);
  const hoje = new Date();
  const meiaNoite = (y) => new Date(y.getFullYear(), y.getMonth(), y.getDate()).getTime();
  const n = Math.round((meiaNoite(hoje) - meiaNoite(x)) / 864e5);
  if (n === 0) return t("hoje");
  if (n === 1) return t("ontem");
  return x.toLocaleDateString(local(), { weekday: "long", day: "numeric", month: "long" });
}
function duracao(j) {
  if (!j.inicio) return "";
  const s = Math.max(0, Math.round((new Date(j.fim ?? Date.now()) - new Date(j.inicio)) / 1000));
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${Math.round(s / 60)} min`;
  return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
}
const dinheiro = (v) => v.toLocaleString(local(), { style: "currency", currency: "USD" });
/** Os nomes dos dias, a partir da segunda. 2024-01-01 foi uma segunda. */
const diasDaSemana = (formato) => [0, 1, 2, 3, 4, 5, 6].map((n) =>
  new Date(2024, 0, 1 + n).toLocaleDateString(local(), { weekday: formato }));
const ativo = (j) => j.estado === "rodando" || j.estado === "fila";

// ---------- velocidade ----------
/** Projetos e agentes ao mesmo tempo. */
const RITMOS = { leve: [1, 3], equilibrada: [3, 6], rapida: [5, 12] };
/** Vale na hora, inclusive para o que já está rodando. */
function controleDoRitmo() {
  const { projetos, agentes } = estado.config.ritmo;
  const mudar = (p, a) => pedir("mudar_ritmo", { ritmo: { projetos: p, agentes: a } });
  const atual = Object.keys(RITMOS).find((r) => String(RITMOS[r]) === String([projetos, agentes]));
  const contador = (rotulo, valor, maximo, aoMudar) => h("div", { class: "campo" }, h("span", {}, rotulo),
    h("div", { class: "contador", role: "group", "aria-label": rotulo },
      h("button", { type: "button", "aria-label": `${t("menos")}: ${rotulo}`, disabled: valor <= 1, onclick: () => aoMudar(valor - 1) }, "−"),
      h("output", {}, String(valor)),
      h("button", { type: "button", "aria-label": `${t("mais")}: ${rotulo}`, disabled: valor >= maximo, onclick: () => aoMudar(valor + 1) }, "+")));
  return h("div", { class: "linha" },
    h("div", { class: "campo" }, h("span", {}, t("velocidade")), segmentado(t("velocidade"), atual, Object.keys(RITMOS).map((r) => [r, t(r)]), (r) => mudar(...RITMOS[r]))),
    contador(t("ao_mesmo_tempo_p"), projetos, 10, (n) => mudar(n, agentes)),
    contador(t("ao_mesmo_tempo_a"), agentes, 32, (n) => mudar(projetos, n)));
}

// ---------- andamento ----------
/** Para baixo: 100% só quando acabou. */
const porCento = (parte) => `${Math.floor(parte * 100)}%`;
/** Quanto de um job já foi feito, de 0 a 1. O que acabou, bem ou mal, não tem mais o que andar. */
const parteDo = (j) => (ativo(j) ? j.andamento?.parte ?? 0 : 1);
/** Em que etapa o job está, com a contagem quando há mais de um para contar. */
function etapaDo(j) {
  const a = j.andamento;
  if (!a) return t(j.estado);
  return a.total > 1 && a.etapa !== "conferindo" ? `${t(a.etapa)}: ${t("n_de_total", { n: a.feitos, total: a.total })}` : t(a.etapa);
}
/** `rotulo` fica à esquerda, em cima da barra. */
function barraDeProgresso(rotulo, parte, classe = "") {
  const cheia = h("span", { class: "cheia" });
  cheia.style.width = `${parte * 100}%`;
  // A tela se refaz a cada linha do log: o brilho segue de onde estava.
  cheia.style.setProperty("--desde", `-${Date.now() % 2200}ms`);
  return h("div", { class: `progresso ${classe}` },
    h("div", { class: "progresso-texto" }, h("span", {}, rotulo), h("strong", {}, porCento(parte))),
    h("div", { class: "trilho", role: "progressbar", "aria-label": rotulo, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": Math.floor(parte * 100) }, cheia));
}
