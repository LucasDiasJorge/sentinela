"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let estado = null;
let aba = "jobs";
let aberto = null; // id do job expandido
let logAberto = [];

// ---------- ajudantes ----------
const lingua = () => ({ pt: 0, es: 2 })[(estado?.idioma ?? "pt").slice(0, 2).toLowerCase()] ?? 1;
const t = (chave, troca = {}) =>
  Object.entries(troca).reduce((s, [k, v]) => s.replace(`{${k}}`, v), TEXTOS[chave][lingua()]);
const local = () => {
  try { return new Intl.Locale(estado.idioma).toString(); } catch { return undefined; }
};

/** Cria um elemento. Texto entra sempre como texto, nunca como HTML. */
function h(nome, props = {}, ...filhos) {
  const e = document.createElement(nome);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "value" || k === "checked") e[k] = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...filhos.flat(Infinity).filter((f) => f !== null && f !== undefined && f !== false));
  return e;
}
const botao = (texto, onclick, classe) => h("button", { type: "button", class: classe, onclick }, texto);
const opcao = (valor, texto) => h("option", { value: valor }, texto);
function escolha(props, valor, opcoes) {
  const s = h("select", props, opcoes);
  s.value = valor;
  return s;
}
const campo = (rotulo, controle, nota) =>
  h("label", { class: "campo" }, h("span", {}, rotulo), controle, nota && h("small", {}, nota));

function mostrarErro(e) {
  const p = document.getElementById("erro");
  p.textContent = e ? String(e) : "";
  p.hidden = !e;
}
/** Pede algo ao app. O erro aparece no alto e devolve false. */
async function pedir(comando, dados) {
  mostrarErro(null);
  try {
    const r = await invoke(comando, dados);
    await atualizar();
    return r ?? true;
  } catch (e) {
    mostrarErro(e);
    return false;
  }
}

const nomeDaPasta = (p) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
const hora = (d) => new Date(d).toLocaleTimeString(local(), { hour: "2-digit", minute: "2-digit" });
function dia(d) {
  const data = new Date(d);
  const hoje = new Date();
  const meiaNoite = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const n = Math.round((meiaNoite(hoje) - meiaNoite(data)) / 864e5);
  if (n === 0) return t("hoje");
  if (n === 1) return t("ontem");
  return data.toLocaleDateString(local(), { weekday: "long", day: "numeric", month: "long" });
}
const quando = (d) =>
  new Date(d).toLocaleString(local(), { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const data = (d) => new Date(d).toLocaleDateString(local(), { weekday: "short", day: "numeric", month: "short" });
function duracao(j) {
  if (!j.inicio) return "";
  const s = Math.max(0, Math.round((new Date(j.fim ?? Date.now()) - new Date(j.inicio)) / 1000));
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${Math.round(s / 60)} min`;
  return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
}
const quem = (m) => [m.provedor === "claude" ? "Claude Code" : "Copilot", m.modelo, m.esforco].filter(Boolean).join(", ");

// ---------- jobs ----------
const GRAUS = ["critical", "high", "medium", "low"];

function placar(r) {
  if (GRAUS.every((g) => !r[g])) return h("span", { class: "limpo" }, t("limpo"));
  return h("span", { class: "placar" }, GRAUS.map((g) =>
    h("span", { class: r[g] ? `grau ${g}` : "grau zero", title: t(g), "aria-label": `${t(g)}: ${r[g]}` }, String(r[g]))));
}

function linhaDoJob(j) {
  const expandido = aberto === j.id;
  const ativo = j.estado === "rodando" || j.estado === "fila";
  const resultado = j.resumo ? placar(j.resumo) : h("span", { class: `estado ${j.estado}` }, t(j.estado));
  const novos = j.resumo?.novos;
  const cabeca = h("button", {
    type: "button", class: "job", "aria-expanded": String(expandido),
    onclick: async () => {
      aberto = expandido ? null : j.id;
      logAberto = [];
      if (aberto) logAberto = await invoke("log", { id: j.id }).catch(() => []);
      desenhar();
    },
  },
    h("time", { datetime: j.criado }, hora(j.inicio ?? j.criado)),
    h("span", { class: "nome" }, h("strong", {}, j.nome),
      h("span", { class: "fraco" }, ativo && j.log[0] ? j.log[0].slice(9) : nomeDaPasta(j.tarefa.pasta))),
    h("span", { class: "novos" }, novos ? (novos === 1 ? t("novo1") : t("novos", { n: novos })) : ""),
    resultado,
    h("span", { class: "duracao" }, duracao(j)));
  return h("li", { class: `ativo-${ativo}` }, cabeca,
    ativo && botao(t("parar"), () => pedir("parar", { id: j.id }), "parar"),
    expandido && detalhe(j, ativo));
}

function detalhe(j, ativo) {
  const r = j.resumo;
  const custo = j.gasto.custo_usd > 0
    ? j.gasto.custo_usd.toLocaleString(local(), { style: "currency", currency: "USD" })
    : t("sem_custo");
  const fatos = [
    [t("pasta"), j.tarefa.pasta],
    [t("origem"), t(j.agendado ? "pelo_relogio" : "pelo_botao")],
    j.tarefa.ia && [t("quem"), `${quem(j.tarefa.motor)} (${t(j.tarefa.nivel).toLowerCase()})`],
    j.gasto.chamadas > 0 && [t("custo"), custo],
    r?.corrigidos > 0 && [t("corrigidos"), r.corrigidos],
    r?.inconclusivos > 0 && [t("inconclusivos"), r.inconclusivos],
    r?.aceitos > 0 && [t("aceitos"), r.aceitos],
  ].filter(Boolean);
  return h("div", { class: "detalhe" },
    j.erro && h("p", { class: "falha" }, j.erro),
    h("dl", {}, fatos.map(([a, b]) => [h("dt", {}, a), h("dd", {}, String(b))])),
    h("div", { class: "acoes" },
      j.relatorio && botao(t("abrir"), () => pedir("abrir_relatorio", { id: j.id }), "principal"),
      !ativo && botao(t("apagar"), () => pedir("apagar_job", { id: j.id }))),
    logAberto.length > 0 && h("details", { open: ativo || j.estado === "falhou" }, h("summary", {}, t("log")),
      h("pre", {}, logAberto.join("\n"))));
}

function telaDeJobs() {
  if (!estado.jobs.length) {
    const sem = estado.config.agendas.length === 0;
    return h("div", { class: "vazio" }, h("p", {}, sem ? t("sem_agendas") : t("sem_jobs")),
      sem ? botao(t("nova"), () => formulario(), "principal") : botao(t("agendas"), () => irPara("agendas"), "principal"));
  }
  const grupos = new Map();
  for (const j of estado.jobs) {
    const d = dia(j.criado);
    grupos.set(d, [...(grupos.get(d) ?? []), j]);
  }
  const graus = h("div", { class: "graus", "aria-hidden": "true" }, GRAUS.map((g) => h("span", {}, t(g))));
  return [...grupos].map(([d, jobs], i) => h("section", {},
    h("div", { class: "cabeca" }, h("h2", {}, d), i === 0 && graus),
    h("ul", { class: "jobs" }, jobs.map(linhaDoJob))));
}

// ---------- agendamentos ----------
/** As letras dos dias no idioma, começando na segunda. 2024-01-01 foi uma segunda. */
const letras = (formato) => [0, 1, 2, 3, 4, 5, 6].map((n) =>
  new Date(2024, 0, 1 + n).toLocaleDateString(local(), { weekday: formato }));

function telaDeAgendas() {
  const proximas = new Map(estado.proximas);
  const curtas = letras("narrow");
  const longas = letras("long");
  const itens = estado.config.agendas.map((a) => {
    const ocupada = estado.jobs.some((j) => j.agenda === a.id && (j.estado === "rodando" || j.estado === "fila"));
    return h("li", { class: a.ativa ? "" : "desligada" },
      h("div", { class: "nome" }, h("strong", {}, a.nome), h("span", { class: "fraco" }, nomeDaPasta(a.tarefa.pasta))),
      h("div", { class: "semana", "aria-label": a.dias.map((d) => longas[d]).join(", ") },
        curtas.map((l, d) => h("span", { class: a.dias.includes(d) ? "sim" : "", "aria-hidden": "true" }, l))),
      h("div", { class: "quando" }, h("strong", {}, a.hora),
        h("span", { class: "fraco" }, !a.ativa ? t("desligada")
          : proximas.has(a.id) ? t("proxima", { q: data(proximas.get(a.id)) }) : t("pausado"))),
      h("div", { class: "acoes" },
        h("button", { type: "button", disabled: ocupada, onclick: async () => { if (await pedir("rodar_agora", { id: a.id })) irPara("jobs"); } }, t("rodar")),
        botao(t("editar"), () => formulario(a))));
  });
  if (!itens.length) {
    return h("div", { class: "vazio" }, h("p", {}, t("sem_agendas")), botao(t("nova"), () => formulario(), "principal"));
  }
  return [h("div", { class: "topo" }, botao(t("nova"), () => formulario(), "principal")), h("ul", { class: "agendas" }, itens)];
}

const nova = () => ({
  id: "", nome: "", ativa: true, dias: [0, 1, 2, 3, 4], hora: "12:30",
  tarefa: {
    pasta: "", modo: "scan", base: "", nivel: "normal", foco: "", ia: true, segredos: true, dependencias: true,
    motor: { provedor: (estado.provedores.find(([, ok]) => ok) ?? ["claude"])[0], modelo: "", esforco: "" },
    limite_minutos: 60, limite_usd: 0,
  },
});

const MODELOS = { claude: ["haiku", "sonnet", "opus", "fable"], copilot: [] };
const ESFORCOS = ["low", "medium", "high", "xhigh", "max"];

function formulario(existente) {
  const a = structuredClone(existente ?? nova());
  const x = a.tarefa;
  const d = document.getElementById("dialogo");
  const erro = h("p", { class: "falha", role: "alert", hidden: true });
  const texto = (props, obj, chave) => h("input", { type: "text", ...props, value: obj[chave], oninput: (e) => { obj[chave] = e.target.value; } });
  const marca = (rotulo, obj, chave, depois) => h("label", { class: "marca" },
    h("input", { type: "checkbox", checked: obj[chave], onchange: (e) => { obj[chave] = e.target.checked; depois?.(); } }), rotulo);

  const pasta = texto({ required: true, spellcheck: "false" }, x, "pasta");
  const sugestoes = h("datalist", { id: "modelos" });
  const notaDoTeto = h("small", {}, t("teto_copilot"));
  const base = campo(t("base"), texto({ placeholder: t("base_ex"), spellcheck: "false" }, x, "base"));
  const daIa = h("fieldset", { class: "grade" });
  const ajustar = () => {
    sugestoes.replaceChildren(...MODELOS[x.motor.provedor].map((m) => opcao(m, m)));
    notaDoTeto.hidden = x.motor.provedor !== "copilot";
    base.hidden = x.modo !== "diff";
    daIa.disabled = !x.ia;
  };
  daIa.append(
    campo(t("provedor"), escolha({ onchange: (e) => { x.motor.provedor = e.target.value; ajustar(); } }, x.motor.provedor,
      estado.provedores.map(([p, ok]) => {
        const nome = p === "claude" ? "Claude Code" : "GitHub Copilot";
        return opcao(p, ok ? nome : t("nao_instalado", { p: nome }));
      }))),
    campo(t("modelo"), texto({ list: "modelos", placeholder: t("padrao"), spellcheck: "false" }, x.motor, "modelo")),
    campo(t("esforco"), escolha({ onchange: (e) => { x.motor.esforco = e.target.value; } }, x.motor.esforco,
      [opcao("", t("padrao")), ...ESFORCOS.map((e) => opcao(e, e))])),
    campo(t("nivel"), escolha({ onchange: (e) => { x.nivel = e.target.value; } }, x.nivel,
      ["quick", "normal", "deep"].map((n) => opcao(n, t(n))))),
    campo(t("prazo"), h("input", { type: "number", min: 1, max: 720, value: x.limite_minutos, oninput: (e) => { x.limite_minutos = e.target.valueAsNumber; } })),
    campo(t("teto"), h("input", {
      type: "number", min: 0, step: "0.5", placeholder: t("sem_limite"), value: x.limite_usd || "",
      oninput: (e) => { x.limite_usd = e.target.valueAsNumber || 0; },
    })),
    notaDoTeto,
    h("div", { class: "largo" }, campo(t("foco"), texto({ placeholder: t("foco_ex") }, x, "foco"))));

  const longas = letras("long");
  const f = h("form", {
    onsubmit: async (e) => {
      e.preventDefault();
      try {
        await invoke("salvar_agenda", { agenda: a });
        d.close();
        await atualizar();
        irPara("agendas");
      } catch (motivo) {
        erro.textContent = String(motivo);
        erro.hidden = false;
      }
    },
  },
    h("h2", {}, existente ? existente.nome : t("nova")),
    campo(t("nome"), texto({ required: true, placeholder: t("nome_ex"), maxlength: 60 }, a, "nome")),
    campo(t("pasta"), h("span", { class: "junto" }, pasta,
      botao(t("escolher"), async () => {
        const p = await invoke("escolher_pasta");
        if (p) { x.pasta = p; pasta.value = p; }
      })), t("confianca")),
    h("div", { class: "junto quando" },
      h("fieldset", { class: "dias" }, h("legend", {}, t("dias")), letras("narrow").map((l, n) =>
        h("label", { title: longas[n] }, h("input", {
          type: "checkbox", checked: a.dias.includes(n), "aria-label": longas[n],
          onchange: (e) => { a.dias = e.target.checked ? [...a.dias, n].sort() : a.dias.filter((o) => o !== n); },
        }), h("span", { "aria-hidden": "true" }, l)))),
      campo(t("hora"), h("input", { type: "time", required: true, value: a.hora, oninput: (e) => { a.hora = e.target.value; } }))),
    h("div", { class: "grade" },
      campo(t("o_que"), escolha({ onchange: (e) => { x.modo = e.target.value; ajustar(); } }, x.modo,
        [opcao("scan", t("modo_scan")), opcao("diff", t("modo_diff"))])),
      base),
    h("fieldset", { class: "marcas" }, h("legend", {}, t("checagens")),
      marca(t("ia"), x, "ia", ajustar), marca(t("segredos"), x, "segredos"), marca(t("dependencias"), x, "dependencias")),
    daIa, sugestoes,
    h("div", { class: "acoes rodape" }, erro,
      h("button", { type: "submit", class: "principal" }, t("salvar")),
      botao(t("cancelar"), () => d.close()),
      existente && marca(t("desligada"), { get v() { return !a.ativa; }, set v(n) { a.ativa = !n; } }, "v"),
      existente && botao(t("remover"), async () => { if (await pedir("remover_agenda", { id: a.id })) d.close(); }, "perigo")));
  ajustar();
  d.replaceChildren(f);
  d.showModal();
}

// ---------- ajustes ----------
function telaDeAjustes() {
  const c = estado.config;
  const mudar = (novo) => pedir("ajustar", { idioma: c.idioma, avisar: c.avisar, ...novo });
  const idiomas = [["auto", t("do_sistema")], ["pt-BR", "Português"], ["en", "English"], ["es", "Español"]];
  if (!idiomas.some(([v]) => v === c.idioma)) idiomas.push([c.idioma, c.idioma]);
  const frase = { sim: "copilot_sim", nao: "copilot_nao", outraversao: "copilot_outra" }[estado.comandos];
  const instalar = { claude: "npm install -g @anthropic-ai/claude-code", copilot: "npm install -g @github/copilot" };
  return h("div", { class: "ajustes" },
    campo(t("idioma"), escolha({ onchange: (e) => mudar({ idioma: e.target.value }) }, c.idioma, idiomas.map(([v, n]) => opcao(v, n)))),
    campo(t("avisar"), escolha({ onchange: (e) => mudar({ avisar: e.target.value }) }, c.avisar,
      ["novos", "sempre", "nunca"].map((v) => opcao(v, t(`avisar_${v}`))))),
    h("div", { class: "campo" }, h("label", { class: "marca" }, h("input", {
      type: "checkbox", checked: estado.com_o_sistema,
      onchange: (e) => pedir("iniciar_com_o_sistema", { ligado: e.target.checked }),
    }), t("com_o_sistema")), h("small", {}, t("com_o_sistema_nota"))),
    h("div", { class: "campo" }, h("span", {}, t("copilot")), h("p", {}, t(frase)),
      h("div", { class: "acoes" },
        estado.comandos !== "sim" && botao(t(estado.comandos === "nao" ? "instalar" : "atualizar"), () => pedir("comandos_no_copilot", { instalar: true }), "principal"),
        estado.comandos !== "nao" && botao(t("desinstalar"), () => pedir("comandos_no_copilot", { instalar: false })))),
    h("div", { class: "campo" }, h("span", {}, t("provedores")),
      estado.provedores.map(([p, ok]) => h("p", {}, `${p === "claude" ? "Claude Code" : "GitHub Copilot CLI"}: ${ok ? t("encontrado") : t("instale", { c: instalar[p] })}`))),
    h("p", { class: "fraco" }, t("versao", { v: estado.versao })));
}

// ---------- tela ----------
const TELAS = { jobs: telaDeJobs, agendas: telaDeAgendas, ajustes: telaDeAjustes };

function irPara(qual) {
  aba = qual;
  desenhar();
}

function desenhar() {
  if (!estado) return;
  document.documentElement.lang = estado.idioma;
  document.getElementById("abas").replaceChildren(...Object.keys(TELAS).map((k) =>
    h("button", { type: "button", "aria-current": aba === k ? "page" : undefined, onclick: () => irPara(k) }, t(k))));
  const s = document.getElementById("situacao");
  if (estado.config.pausado) {
    s.replaceChildren(t("pausado"), " ", botao(t("retomar"), () => pedir("pausar", { pausado: false })));
  } else {
    const p = estado.proximas.map(([, q]) => q).sort((a, b) => new Date(a) - new Date(b))[0];
    s.replaceChildren(p ? t("proxima", { q: quando(p) }) : "");
  }
  const tela = document.getElementById("tela");
  // Redesenhar não pode tirar o foco nem a posição de quem está usando.
  const rolagem = tela.scrollTop;
  const focaveis = () => [...tela.querySelectorAll("button, select, input, summary")];
  const foco = focaveis().indexOf(document.activeElement);
  const fechados = tela.querySelector("details")?.open;
  tela.replaceChildren(...[TELAS[aba]()].flat());
  const log = tela.querySelector("details");
  if (log && fechados !== undefined) log.open = fechados;
  tela.scrollTop = rolagem;
  if (foco >= 0) focaveis()[foco]?.focus({ preventScroll: true });
}

async function atualizar() {
  estado = await invoke("estado");
  if (aberto) logAberto = await invoke("log", { id: aberto }).catch(() => []);
  // Um menu aberto fecharia no meio da escolha.
  if (document.activeElement?.tagName !== "SELECT" || aba === "ajustes") desenhar();
}

listen("mudou", () => atualizar().catch(mostrarErro));
// Durações e "hoje" envelhecem mesmo sem nada mudar.
setInterval(() => aba === "jobs" && desenhar(), 30000);
atualizar().catch(mostrarErro);
