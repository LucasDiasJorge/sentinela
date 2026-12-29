// Cria elementos. Usado pelo app e pelo relatorio.html.
"use strict";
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
const marcar = (texto, marcado, aoMudar, props = {}) =>
  h("label", { class: "marcar" }, h("input", { type: "checkbox", checked: marcado, onchange: (e) => aoMudar(e.target.checked), ...props }), texto);
const selo = (texto, tom = "", props = {}) => h("span", { class: `selo ${tom}`, ...props }, texto);
/** A cor diz o quanto preocupa; o nome diz qual é. */
const GRAUS = ["critical", "high", "medium", "low"];
const TOM = { critical: "erro", high: "erro", medium: "aviso", low: "" };
