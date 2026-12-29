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
/** Cria um elemento. Texto entra sempre como texto, nunca como HTML. */
function h(nome, props = {}, ...filhos) {
  const e = document.createElement(nome);
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "value" || k === "checked") e[k] = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...filhos.flat(Infinity).filter((f) => f !== null && f !== undefined && f !== false));
  return e;
}
const botao = (texto, onclick, classe = "secundario", props = {}) =>
  h("button", { type: "button", class: `botao ${classe}`, onclick, ...props }, texto);
const opcao = (valor, texto) => h("option", { value: valor }, texto);
function lista(valor, aoMudar, opcoes, props = {}) {
  const s = h("select", { onchange: (e) => aoMudar(e.target.value), ...props }, opcoes);
  s.value = valor;
  return s;
}
const campo = (rotulo, controle, nota) =>
  h("label", { class: "campo" }, h("span", {}, rotulo), controle, nota && h("span", { class: "pequeno-texto" }, nota));
const marcar = (texto, marcado, aoMudar) =>
  h("label", { class: "marcar" }, h("input", { type: "checkbox", checked: marcado, onchange: (e) => aoMudar(e.target.checked) }), texto);
const segmentado = (rotulo, atual, opcoes, aoEscolher) =>
  h("div", { class: "segmentado", role: "group", "aria-label": rotulo }, opcoes.map(([v, nome]) =>
    h("button", { type: "button", class: v === atual ? "escolhido" : "", "aria-pressed": String(v === atual), onclick: () => aoEscolher(v) }, nome)));
const cartao = (titulo, ...filhos) => h("section", { class: "cartao" }, titulo && h("h2", {}, titulo), filhos);

/** Os ícones do Crivo, e mais três no mesmo traço. */
const ICONES = {
  visao: ["M5 4.5h14v15H5z", "M8.5 9h7", "M8.5 12.5h7", "M8.5 16h4"],
  ajustes: ["M4 8h9", "M17 8h3", "M15 6a2 2 0 1 0 0 4a2 2 0 1 0 0-4z", "M4 16h3", "M11 16h9", "M9 14a2 2 0 1 0 0 4a2 2 0 1 0 0-4z"],
  mais: ["M12 5v14", "M5 12h14"],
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
