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
  const doTeclado = peloTeclado;
  peloTeclado = false;
  if (navegaveis().includes(document.activeElement)) focos[JSON.stringify(lugar)] = identidade(document.activeElement);
  if (tela === "agenda" || lugar.tela === "agenda") rascunho = null;
  lugar = { tela, id };
  if (mostraJob()) {
    doJob = { id, log: [], relatorio: null };
    await carregarJob();
  }
  desenhar();
  document.getElementById("conteudo").scrollTop = 0;
  // Quem veio pelas setas continua por elas: na linha de onde saiu, ou na primeira.
  const linhas = navegaveis();
  if (doTeclado) focar(linhas.find((x) => identidade(x) === focos[JSON.stringify(lugar)]) ?? linhas[0]);
}

// ---------- setas ----------
/** Onde o foco estava em cada tela, para voltar ao mesmo lugar. */
const focos = {};
let peloTeclado = false;
/** O que as setas percorrem: as linhas que abrem algo e os itens do relatório. */
const navegaveis = () => [...document.querySelectorAll("#conteudo :is(tr.abre .titulo, .item > summary, .linha-item)")];
function focar(e) {
  if (!e) return;
  e.focus({ preventScroll: true });
  (e.closest("tr") ?? e).scrollIntoView({ block: "nearest" });
}
/** Abre como o clique abriria, e lembra que foi pelo teclado. */
function abrirPeloTeclado(e) {
  peloTeclado = true;
  e.click();
  peloTeclado = false;
}
function voltar() {
  const j = estado.jobs.find((x) => x.id === lugar.id);
  const para = { job: j?.lote ? ["lote", j.lote] : ["jobs"], lote: ["jobs"] }[lugar.tela];
  if (!para) return focar(document.querySelector(".lateral-item.ativo"));
  peloTeclado = true;
  irPara(...para);
}
function aoTeclar(e) {
  if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || !estado || document.getElementById("dialogo").open) return;
  const alvo = e.target;
  const conteudo = document.getElementById("conteudo");
  const passo = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  const itens = navegaveis();
  const mover = (lista, i) => { const x = lista[Math.min(Math.max(i, 0), lista.length - 1)]; focar(x); if (x?.classList.contains("linha-item")) x.click(); };

  if (alvo.matches("input[type=search]")) {
    // Da busca, a seta desce para o primeiro resultado.
    if (e.key !== "ArrowDown") return;
    mover(itens, itens.findIndex((x) => x.closest(".relatorio")));
  } else if (alvo.closest("input, select, textarea, .contador")) {
    return;
  } else if (alvo.closest(".lateral")) {
    const lateral = [...document.querySelectorAll(".lateral-item")];
    if (passo) mover(lateral, lateral.indexOf(alvo) + passo);
    else if (e.key === "ArrowRight") mover(itens, 0);
    else return;
  } else if (alvo.closest(".r-painel")) {
    // Dentro do painel, para cima e para baixo rolam o texto dele.
    if (e.key !== "ArrowLeft" && e.key !== "Escape") return;
    focar(document.querySelector(".linha-item.atual"));
  } else if (passo) {
    const i = itens.indexOf(alvo);
    if (!itens.length) conteudo.scrollBy({ top: 80 * passo });
    else if (i >= 0) mover(itens, i + passo);
    // Sem nada escolhido: a primeira linha, ou o item que o painel já mostra.
    else mover(itens, Math.max(0, itens[0].matches(".linha-item") ? itens.findIndex((x) => x.classList.contains("atual")) + passo : 0));
  } else if (e.key === "Home" || e.key === "End") {
    if (!itens.length) return;
    mover(itens, e.key === "Home" ? 0 : itens.length - 1);
  } else if (e.key === "ArrowRight") {
    if (alvo.matches(".linha-item")) document.querySelector(".r-painel").focus();
    else if (alvo.matches("summary") && !alvo.parentElement.open) alvo.click();
    else if (alvo.matches(".titulo")) abrirPeloTeclado(alvo);
    else return;
  } else if (e.key === "Enter" && alvo.matches(".titulo")) {
    abrirPeloTeclado(alvo);
  } else if (e.key === "ArrowLeft" || e.key === "Escape") {
    // Num formulário, voltar jogaria fora o que foi escrito.
    if (lugar.tela === "agenda") return;
    if (alvo.matches(".item > summary") && alvo.parentElement.open) alvo.click();
    else voltar();
  } else {
    return;
  }
  e.preventDefault();
}
document.addEventListener("keydown", aoTeclar);

function desenharBarra() {
  const c = estado.config;
  const secao = { job: "jobs", lote: "jobs", agenda: "agendas" }[lugar.tela];
  const aberto = mostraJob() && estado.jobs.find((j) => j.id === lugar.id || j.lote === lugar.id);
  const nome = mostraJob() ? [aberto?.nome, lugar.tela === "job" && aberto?.lote && nomeDaPasta(aberto.tarefa.pasta)].filter(Boolean).join(" › ")
    : lugar.tela === "agenda" ? (c.agendas.find((a) => a.id === lugar.id)?.nome ?? t("nova")) : t(lugar.tela);
  const rodam = estado.jobs.filter((j) => j.estado === "rodando");
  const roda = rodam[0];
  const proxima = estado.proximas.map(([, q]) => q).sort((a, b) => new Date(a) - new Date(b))[0];
  const pilula = c.pausado
    ? h("button", { type: "button", class: "pilula pausada", onclick: () => pedir("pausar", { pausado: false }) }, h("span", { class: "ponto" }), t("pausado"), h("strong", {}, t("retomar")))
    : roda ? h("button", { type: "button", class: "pilula rodando", onclick: () => (roda.lote ? irPara("lote", roda.lote) : irPara("job", roda.id)) }, h("span", { class: "ponto" }), `${t("rodando")}: ${roda.nome}${rodam.length > 1 ? ` (${rodam.length})` : roda.lote ? ` (${nomeDaPasta(roda.tarefa.pasta)})` : ""}`)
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
  const lateral = document.getElementById("lateral");
  mantendoFoco(lateral, () => lateral.replaceChildren(
    h("div", { class: "lateral-corpo" },
      h("nav", { class: "lateral-grupo" },
        item("visao", "jobs", ["jobs", "job", "lote"].includes(lugar.tela)),
        item("relogio", "agendas", lugar.tela === "agendas"),
        item("ajustes", "ajustes", lugar.tela === "ajustes")),
      h("div", { class: "lateral-grupo" },
        h("div", { class: "lateral-titulo" }, h("span", {}, t("agendas")),
          h("button", { type: "button", class: "icone-botao", title: t("nova"), "aria-label": t("nova"), onclick: () => irPara("agenda") }, icone("mais", 16))),
        agendas.map((a) => h("button", { type: "button", "data-id": a.id, class: `lateral-item ${lugar.tela === "agenda" && lugar.id === a.id ? "ativo" : ""}`, title: pastasDe(a).join("\n"), onclick: () => irPara("agenda", a.id) },
          h("span", { class: "duas-linhas" }, h("span", { class: "nome" }, a.nome),
            emAndamento(a) ? h("span", { class: "etapa-mini rodando" }, t("rodando")) : h("span", { class: "etapa-mini" }, situacaoDaAgenda(a))))))),
    h("div", { class: "lateral-pe" },
      estado.atualizacao.tipo === "pronta" && h("div", { class: "lateral-atualizacao" },
        h("span", {}, t("at_pronta", { v: estado.atualizacao.versao })),
        h("button", { type: "button", class: "link", onclick: instalarVersao }, t("reiniciar"))),
      h("div", { class: "lateral-icones" },
      h("button", { type: "button", class: "icone-botao", title: t("aparencia"), "aria-label": t("aparencia"), onclick: abrirAparencia }, icone("aparencia")),
      h("span", { class: "lateral-versao" }, `v${estado.versao}`)))));
}

/** Quem é o elemento, sem depender da posição: as listas mudam enquanto os jobs andam. */
const identidade = (e) => e.dataset.id
  ?? [e.tagName, e.getAttribute("aria-label") ?? (e.matches("input, select") && e.closest("label, .campo")?.querySelector("span") || e).textContent].join("|");
/** Redesenha e devolve o foco ao mesmo elemento. Se ele não existe mais, a ninguém: outro botão no lugar dele receberia um Enter que não era para ele. */
function mantendoFoco(raiz, redesenhar, mesmoLugar = true) {
  const iguais = (id) => [...raiz.querySelectorAll("button, select, input, summary")].filter((x) => identidade(x) === id);
  const atual = mesmoLugar && raiz.contains(document.activeElement) ? document.activeElement : undefined;
  const id = atual && identidade(atual);
  const posicao = atual && iguais(id).indexOf(atual);
  redesenhar();
  if (posicao >= 0) iguais(id)[posicao]?.focus({ preventScroll: true });
}

/** Redesenha sem tirar o foco, a rolagem nem o que está aberto. */
function desenharConteudo() {
  const c = document.getElementById("conteudo");
  const rolagem = c.scrollTop;
  const mesmoLugar = c.dataset.lugar === JSON.stringify(lugar);
  const aberto = mesmoLugar ? c.querySelector("details.log")?.open : undefined;
  mantendoFoco(c, () => c.replaceChildren(...[TELAS[lugar.tela]()].flat()), mesmoLugar);
  c.dataset.lugar = JSON.stringify(lugar);
  const detalhes = c.querySelector("details.log");
  if (detalhes && aberto !== undefined) detalhes.open = aberto;
  c.scrollTop = rolagem;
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
