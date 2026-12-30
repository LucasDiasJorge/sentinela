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

// ---------- voltar e avançar, como num navegador ----------
/** As telas visitadas, na ordem. Cada parada guarda a rolagem, o formulário e o relatório como ficaram. */
let trilha = [{ lugar }];
let posicao = 0;
const MAXIMO_DE_PARADAS = 50;
const mesmo = (a, b) => a.tela === b.tela && a.id === b.id;

/** O que foi apagado depois da visita não é mais lugar para onde ir. */
const existe = ({ tela, id }) => ({
  job: () => estado.jobs.some((j) => j.id === id),
  lote: () => estado.jobs.some((j) => j.lote === id),
  agenda: () => !id || estado.config.agendas.some((a) => a.id === id),
}[tela]?.() ?? true);
/** A parada anterior (-1) ou a seguinte (1), ou -1 se não há. */
function vizinha(passo) {
  for (let i = posicao + passo; trilha[i]; i += passo) if (existe(trilha[i].lugar) && !mesmo(trilha[i].lugar, lugar)) return i;
  return -1;
}
/** Muda quando o job roda de novo: o relatório guardado deixa de valer. */
const versaoDoJob = (id) => estado.jobs.filter((j) => j.id === id || j.lote === id).map((j) => `${j.estado}${j.fim}`).join();

function guardarParada() {
  const c = document.getElementById("conteudo");
  // Se a tela ainda está carregando, o que se vê é a anterior.
  if (c.dataset.lugar !== JSON.stringify(lugar)) return;
  Object.assign(trilha[posicao], { rolagem: c.scrollTop, rascunho, doJob: mostraJob() && doJob.relatorio ? doJob : null, versao: versaoDoJob(lugar.id) });
}
async function abrirParada() {
  const parada = trilha[posicao];
  lugar = parada.lugar;
  rascunho = parada.rascunho ?? null;
  if (mostraJob()) {
    doJob = parada.doJob && parada.versao === versaoDoJob(lugar.id) ? parada.doJob : { id: lugar.id, log: [], relatorio: null };
    await carregarJob();
    if (trilha[posicao] !== parada) return;
  }
  desenhar();
  document.getElementById("conteudo").scrollTop = parada.rolagem ?? 0;
}

/** `trocar`: a tela de agora sai da trilha. Voltar não leva a um formulário já salvo. */
async function irPara(tela, id, trocar = false) {
  const nova = { lugar: { tela, id } };
  guardarParada();
  trilha = [...trilha.slice(0, posicao + (trocar || mesmo(lugar, nova.lugar) ? 0 : 1)), nova].slice(-MAXIMO_DE_PARADAS);
  posicao = trilha.length - 1;
  await abrirParada();
}
async function navegar(passo) {
  const i = vizinha(passo);
  if (i < 0 || document.getElementById("dialogo").open) return;
  guardarParada();
  posicao = i;
  await abrirParada();
}
/** O agendamento mudou: um formulário guardado dele traria de volta o que era antes. */
const esquecerRascunhos = (id) => trilha.forEach((x) => { if (x.lugar.tela === "agenda" && x.lugar.id === id) x.rascunho = null; });

document.addEventListener("keydown", (e) => {
  const alt = e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey;
  const passo = e.key === "BrowserBack" || (alt && e.key === "ArrowLeft") ? -1 : e.key === "BrowserForward" || (alt && e.key === "ArrowRight") ? 1 : 0;
  if (!passo || !estado) return;
  e.preventDefault();
  if (!e.repeat) navegar(passo);
});
// Os botões laterais do mouse.
for (const tipo of ["mousedown", "mouseup"]) document.addEventListener(tipo, (e) => {
  if (e.button !== 3 && e.button !== 4) return;
  e.preventDefault();
  if (tipo === "mouseup" && estado) navegar(e.button === 3 ? -1 : 1);
});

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
    : roda ? h("button", { type: "button", class: "pilula rodando", onclick: () => (roda.lote ? irPara("lote", roda.lote) : irPara("job", roda.id)) }, h("span", { class: "ponto" }), `${t("rodando")}: ${roda.nome}${rodam.length > 1 ? ` (${rodam.length})` : roda.lote ? ` (${nomeDaPasta(roda.tarefa.pasta)})` : ""}, ${porCento(roda.lote ? somar(doLote(roda.lote)).parte : parteDo(roda))}`)
      : proxima && h("button", { type: "button", class: "pilula", onclick: () => irPara("agendas") }, h("span", { class: "ponto" }), t("proxima", { q: quando(proxima) }));
  const janela = async (acao) => {
    maximizada = await invoke("janela", { acao }).catch((e) => { avisar(e, true); return maximizada; });
    if (acao === "alternar") desenharBarra();
  };
  const controle = (qual, texto, acao) => h("button", { type: "button", class: qual === "fechar" ? "fechar" : "", title: texto, "aria-label": texto, onclick: () => janela(acao) }, icone(qual));
  const seta = (qual, passo) => h("button", { type: "button", class: "icone-botao", title: `${t(qual)} (Alt+${passo < 0 ? "←" : "→"})`, "aria-label": t(qual), disabled: vizinha(passo) < 0, onclick: () => navegar(passo) }, icone(qual));
  const barra = document.getElementById("barra-titulo");
  mantendoFoco(barra, () => barra.replaceChildren(
    h("div", { class: "marca" }, h("span", { class: "ponto" }), "Sentinela"),
    h("div", { class: "barra-meio" }, h("div", { class: "navegar" }, seta("voltar", -1), seta("avancar", 1)), h("div", { class: "lugar" }, secao && [t(secao), " › "], h("strong", {}, nome)), pilula || ""),
    h("div", { class: "controles-janela" },
      controle("minimizar", t("minimizar"), "minimizar"),
      controle(maximizada ? "restaurar" : "maximizar", t(maximizada ? "restaurar" : "maximizar"), "alternar"),
      controle("fechar", t("fechar"), "fechar"))));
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

let pedido = 0;
async function atualizar() {
  const este = ++pedido;
  // Um relatório aberto não muda mais: outro job andando não mexe em quem está lendo.
  const lendo = mostraJob() && doJob.id === lugar.id && doJob.relatorio;
  const novo = await invoke("estado");
  // Duas respostas podem chegar trocadas: a mais velha não apaga a mais nova.
  if (este < pedido) return;
  estado = novo;
  if (mostraJob() && !lendo) await carregarJob();
  desenharBarra();
  desenharLateral();
  if (lendo && estado.jobs.some((j) => j.id === lugar.id || j.lote === lugar.id)) return;
  // Um formulário em edição ou uma lista aberta não se redesenham por baixo de quem usa.
  const listaAberta = document.activeElement?.tagName === "SELECT" && lugar.tela !== "ajustes";
  // Quem está copiando um trecho do log não perde a seleção.
  const s = getSelection();
  const copiando = !s.isCollapsed && document.getElementById("conteudo").contains(s.anchorNode);
  if (lugar.tela !== "agenda" && !listaAberta && !copiando) desenharConteudo();
}

addEventListener("resize", async () => {
  const agora = await invoke("janela", { acao: "" }).catch(() => maximizada);
  if (agora !== maximizada && estado) {
    maximizada = agora;
    desenharBarra();
  }
});
// A tela não se refaz com o mouse apertado: o clique se perderia se o botão fosse trocado antes de
// soltar. Só por 1 s, porque arrastar a janela pode engolir o aviso de que o botão foi solto.
let espera = null;
let apertadoEm = 0;
function atualizarLogo() {
  espera ??= setTimeout(() => {
    espera = null;
    if (Date.now() - apertadoEm < 1000) atualizarLogo();
    else atualizar().catch((e) => avisar(e, true));
  }, 120);
}
addEventListener("pointerdown", () => { apertadoEm = Date.now(); }, true);
for (const fim of ["pointerup", "pointercancel", "blur"]) addEventListener(fim, () => { apertadoEm = 0; }, true);
listen("mudou", atualizarLogo);
addEventListener("error", (e) => invoke("anotar_erro", { texto: `${e.message} (${e.filename}:${e.lineno})` }));
addEventListener("unhandledrejection", (e) => invoke("anotar_erro", { texto: String(e.reason?.stack ?? e.reason) }));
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
