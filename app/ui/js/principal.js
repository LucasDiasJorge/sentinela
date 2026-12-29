// A moldura: barra de título, lateral e qual tela mostrar.
"use strict";
let maximizada = false;

const TELAS = { jobs: telaDeJobs, job: telaDoJob, lote: telaDoLote, agendas: telaDeAgendas, agenda: telaDaAgenda, ajustes: telaDeAjustes };

/** `sub`: uma frase ou um elemento. */
function pagina(titulo, sub, ...corpo) {
  return h("div", { class: "pagina" }, h("header", { class: "cabecalho" }, h("h1", {}, titulo),
    typeof sub === "string" ? h("p", { class: "suave-texto" }, sub) : sub), corpo);
}
const rodape = (esquerda, direita) =>
  h("footer", { class: "rodape-etapa" }, h("div", { class: "esquerda" }, esquerda), h("div", { class: "direita" }, direita));

const mostraJob = () => ["job", "lote"].includes(lugar.tela);

async function irPara(tela, id) {
  if (tela === "agenda" || lugar.tela === "agenda") rascunho = null;
  lugar = { tela, id };
  if (mostraJob()) {
    doJob = { id, log: [], relatorio: null };
    await carregarJob();
  }
  desenhar();
  document.getElementById("conteudo").scrollTop = 0;
}

function desenharBarra() {
  const c = estado.config;
  const secao = { job: "jobs", lote: "jobs", agenda: "agendas" }[lugar.tela];
  const aberto = mostraJob() && estado.jobs.find((j) => j.id === lugar.id || j.lote === lugar.id);
  const nome = mostraJob() ? [aberto?.nome, lugar.tela === "job" && aberto?.lote && nomeDaPasta(aberto.tarefa.pasta)].filter(Boolean).join(" › ")
    : lugar.tela === "agenda" ? (c.agendas.find((a) => a.id === lugar.id)?.nome ?? t("nova")) : t(lugar.tela);
  const roda = estado.jobs.find((j) => j.estado === "rodando");
  const proxima = estado.proximas.map(([, q]) => q).sort((a, b) => new Date(a) - new Date(b))[0];
  const pilula = c.pausado
    ? h("button", { type: "button", class: "pilula pausada", onclick: () => pedir("pausar", { pausado: false }) }, h("span", { class: "ponto" }), t("pausado"), h("strong", {}, t("retomar")))
    : roda ? h("button", { type: "button", class: "pilula rodando", onclick: () => (roda.lote ? irPara("lote", roda.lote) : irPara("job", roda.id)) }, h("span", { class: "ponto" }), `${t("rodando")}: ${roda.nome}${roda.lote ? ` (${nomeDaPasta(roda.tarefa.pasta)})` : ""}`)
      : proxima && h("button", { type: "button", class: "pilula", onclick: () => irPara("agendas") }, h("span", { class: "ponto" }), t("proxima", { q: quando(proxima) }));
  const janela = async (acao) => {
    maximizada = await invoke("janela", { acao }).catch((e) => { avisar(e, true); return maximizada; });
    if (acao === "alternar") desenharBarra();
  };
  const controle = (qual, texto, acao) => h("button", { type: "button", class: qual === "fechar" ? "fechar" : "", title: texto, "aria-label": texto, onclick: () => janela(acao) }, icone(qual));
  document.getElementById("barra-titulo").replaceChildren(
    h("div", { class: "marca" }, h("span", { class: "ponto" }), "Sentinela"),
    h("div", { class: "barra-meio" }, h("div", { class: "lugar" }, secao && [t(secao), " › "], h("strong", {}, nome)), pilula || ""),
    h("div", { class: "controles-janela" },
      controle("minimizar", t("minimizar"), "minimizar"),
      controle(maximizada ? "restaurar" : "maximizar", t(maximizada ? "restaurar" : "maximizar"), "alternar"),
      controle("fechar", t("fechar"), "fechar")));
}

function desenharLateral() {
  const item = (nome, tela, ativa) => h("button", { type: "button", class: `lateral-item ${ativa ? "ativo" : ""}`, "aria-current": ativa ? "page" : undefined, onclick: () => irPara(tela) },
    icone(nome, 16), h("span", { class: "nome" }, t(tela)));
  const agendas = estado.config.agendas;
  document.getElementById("lateral").replaceChildren(
    h("div", { class: "lateral-corpo" },
      h("nav", { class: "lateral-grupo" },
        item("visao", "jobs", ["jobs", "job", "lote"].includes(lugar.tela)),
        item("relogio", "agendas", lugar.tela === "agendas"),
        item("ajustes", "ajustes", lugar.tela === "ajustes")),
      h("div", { class: "lateral-grupo" },
        h("div", { class: "lateral-titulo" }, h("span", {}, t("agendas")),
          h("button", { type: "button", class: "icone-botao", title: t("nova"), "aria-label": t("nova"), onclick: () => irPara("agenda") }, icone("mais", 16))),
        agendas.map((a) => h("button", { type: "button", class: `lateral-item ${lugar.tela === "agenda" && lugar.id === a.id ? "ativo" : ""}`, title: pastasDe(a).join("\n"), onclick: () => irPara("agenda", a.id) },
          h("span", { class: "duas-linhas" }, h("span", { class: "nome" }, a.nome),
            emAndamento(a) ? h("span", { class: "etapa-mini rodando" }, t("rodando")) : h("span", { class: "etapa-mini" }, situacaoDaAgenda(a))))))),
    h("div", { class: "lateral-pe" },
      estado.atualizacao.tipo === "pronta" && h("div", { class: "lateral-atualizacao" },
        h("span", {}, t("at_pronta", { v: estado.atualizacao.versao })),
        h("button", { type: "button", class: "link", onclick: instalarVersao }, t("reiniciar"))),
      h("div", { class: "lateral-icones" },
      h("button", { type: "button", class: "icone-botao", title: t("aparencia"), "aria-label": t("aparencia"), onclick: abrirAparencia }, icone("aparencia")),
      h("span", { class: "lateral-versao" }, `v${estado.versao}`))));
}

/** Redesenha sem tirar o foco, a rolagem nem o que está aberto. */
function desenharConteudo() {
  const c = document.getElementById("conteudo");
  const rolagem = c.scrollTop;
  const focaveis = () => [...c.querySelectorAll("button, select, input, summary")];
  const foco = focaveis().indexOf(document.activeElement);
  const aberto = c.dataset.lugar === JSON.stringify(lugar) ? c.querySelector("details.log")?.open : undefined;
  c.replaceChildren(...[TELAS[lugar.tela]()].flat());
  c.dataset.lugar = JSON.stringify(lugar);
  const detalhes = c.querySelector("details.log");
  if (detalhes && aberto !== undefined) detalhes.open = aberto;
  c.scrollTop = rolagem;
  if (foco >= 0) focaveis()[foco]?.focus({ preventScroll: true });
}

function desenhar() {
  document.documentElement.lang = estado.idioma;
  desenharBarra();
  desenharLateral();
  desenharConteudo();
}

async function atualizar() {
  // Um relatório aberto não muda mais: outro job andando não mexe em quem está lendo.
  const lendo = mostraJob() && doJob.id === lugar.id && doJob.relatorio;
  estado = await invoke("estado");
  if (mostraJob() && !lendo) await carregarJob();
  desenharBarra();
  desenharLateral();
  if (lendo && estado.jobs.some((j) => j.id === lugar.id || j.lote === lugar.id)) return;
  // Um formulário em edição ou uma lista aberta não se redesenham por baixo de quem usa.
  const listaAberta = document.activeElement?.tagName === "SELECT" && lugar.tela !== "ajustes";
  if (lugar.tela !== "agenda" && !listaAberta) desenharConteudo();
}

addEventListener("resize", async () => {
  const agora = await invoke("janela", { acao: "" }).catch(() => maximizada);
  if (agora !== maximizada && estado) {
    maximizada = agora;
    desenharBarra();
  }
});
listen("mudou", () => atualizar().catch((e) => avisar(e, true)));
// Durações e "hoje" envelhecem mesmo sem nada mudar.
setInterval(() => estado && lugar.tela === "jobs" && desenharConteudo(), 30000);

(async () => {
  estado = await invoke("estado");
  desenhar();
  // A lista do Copilot vem do CLI instalado e pode demorar: a tela não espera.
  await Promise.all(Object.keys(modelos).map(async (p) => {
    modelos[p] = await invoke("modelos", { provedor: p }).catch(() => []);
  }));
  desenharConteudo();
})().catch((e) => avisar(e, true));
