// A lista dos jobs e a página de um job.
"use strict";
const GRAUS = ["critical", "high", "medium", "low"];
/** A cor diz o quanto preocupa; o nome da coluna diz qual é. */
const TOM = { critical: "erro", high: "erro", medium: "aviso", low: "" };
/** O que só a página de um job precisa: log e problemas. */
let doJob = { id: null, log: [], problemas: [] };

const selo = (texto, tom = "", props = {}) => h("span", { class: `selo ${tom}`, ...props }, texto);
const seloDeNovos = (n) => n > 0 && selo(n === 1 ? t("novo1") : t("novos", { n }), "destaque");
const seloDoEstado = (j) => selo(t(j.estado).split(":")[0], { falhou: "erro", interrompido: "aviso", rodando: "ok" }[j.estado]);

function telaDeJobs() {
  const jobs = estado.jobs;
  if (!jobs.length) {
    const sem = !estado.config.agendas.length;
    return pagina(t("jobs"), null, h("section", { class: "cartao estado-vazio" },
      h("p", { class: "suave-texto" }, t(sem ? "sem_agendas" : "sem_jobs")),
      sem ? botao(t("nova"), () => irPara("agenda"), "primario") : botao(t("agendas"), () => irPara("agendas"))));
  }
  const linhas = [];
  let ultimo = null;
  for (const j of jobs) {
    const d = dia(j.criado);
    if (d !== ultimo) linhas.push(h("tr", {}, h("td", { class: "separa", colspan: 7 }, d)));
    ultimo = d;
    linhas.push(linhaDoJob(j));
  }
  return pagina(t("jobs"), t("jobs_sub"), h("div", { class: "tabela-envoltorio" }, h("table", { class: "tabela" },
    h("thead", {}, h("tr", {}, h("th", {}, t("hora")), h("th", {}, t("job")),
      GRAUS.map((g) => h("th", { class: "numero" }, t(g))), h("th", { class: "direita" }, t("duracao")))),
    h("tbody", {}, linhas))));
}

function linhaDoJob(j) {
  const abrir = () => irPara("job", j.id);
  const andamento = ativo(j) && j.log[0];
  return h("tr", { class: "abre", onclick: abrir },
    h("td", { class: "hora" }, hora(j.inicio ?? j.criado)),
    h("td", {}, h("div", { class: "cartao-topo" },
      h("div", {},
        h("button", { type: "button", class: "titulo", onclick: (e) => { e.stopPropagation(); abrir(); } }, j.nome),
        h("span", { class: "pequeno-texto" }, andamento ? j.log[0].slice(9) : nomeDaPasta(j.tarefa.pasta))),
      seloDeNovos(j.resumo?.novos))),
    j.resumo
      ? GRAUS.map((g) => h("td", { class: "numero" }, j.resumo[g] ? selo(String(j.resumo[g]), TOM[g]) : h("span", { class: "zero" }, "0")))
      : h("td", { colspan: 4, class: "numero" }, seloDoEstado(j)),
    h("td", { class: "direita" }, duracao(j)));
}

function telaDoJob() {
  const j = estado.jobs.find((x) => x.id === lugar.id);
  if (!j) return telaDeJobs();
  const r = j.resumo;
  const m = j.tarefa.motor;
  const fatos = [
    quando(j.inicio ?? j.criado), duracao(j), t(j.agendado ? "pelo_relogio" : "pelo_botao"),
    j.tarefa.ia && `${quem(m)}, ${t(j.tarefa.nivel).toLowerCase()}`,
    j.gasto.chamadas > 0 && (j.gasto.custo_usd > 0 ? dinheiro(j.gasto.custo_usd) : `${t("custo")}: ${t("sem_custo")}`),
  ].filter(Boolean);
  const visiveis = doJob.problemas.slice(0, 50);
  const corpo = [
    ativo(j) && h("section", { class: "cartao destaque" },
      h("div", { class: "cartao-topo" }, h("h2", {}, t(j.estado)), botao(t("parar"), () => pedir("parar", { id: j.id }))),
      j.log[0] && h("p", { class: "suave-texto quebra" }, j.log[0].slice(9))),
    j.erro && h("section", { class: "cartao atencao" }, h("h2", {}, t("por_que_falhou")), h("p", { class: "quebra" }, j.erro)),
    !ativo(j) && !r && !j.erro && h("section", { class: "cartao" }, h("p", { class: "suave-texto" }, t(j.estado))),
    r && h("section", { class: "cartao" },
      h("div", { class: "cartao-topo" }, h("h2", {}, t("resultado")), h("div", { class: "botoes" },
        seloDeNovos(r.novos),
        r.corrigidos > 0 && selo(t("corrigidos_n", { n: r.corrigidos }), "ok"),
        r.inconclusivos > 0 && selo(t("inconclusivos_n", { n: r.inconclusivos }), "aviso"),
        r.aceitos > 0 && selo(t("aceitos_n", { n: r.aceitos })))),
      h("div", { class: "numeros" }, GRAUS.map((g) => h("div", {}, h("strong", { class: r[g] ? "" : "zero" }, String(r[g])), h("span", {}, t(g))))),
      GRAUS.every((g) => !r[g]) && h("p", { class: "suave-texto" }, t("nada"))),
    visiveis.length > 0 && h("section", { class: "cartao" }, h("h2", {}, t("problemas")),
      h("div", { class: "tabela-envoltorio" }, h("table", { class: "tabela" },
        h("thead", {}, h("tr", {}, h("th", {}), h("th", {}, t("severidade")), h("th", {}, t("problema")), h("th", {}, t("local")))),
        h("tbody", {}, visiveis.map((p) => h("tr", {},
          h("td", { class: "mono" }, p.id),
          h("td", {}, selo(t(p.severidade), TOM[p.severidade])),
          h("td", {}, p.titulo, " ", p.novo && selo(t("novo"), "destaque")),
          h("td", { class: "mono quebra" }, p.local)))))),
      doJob.problemas.length > 50 && h("p", { class: "pequeno-texto" }, t("mais_no_relatorio", { n: doJob.problemas.length - 50 }))),
    doJob.log.length > 0 && h("details", { class: "cartao", open: ativo(j) || j.estado === "falhou" },
      h("summary", {}, t("log")), h("pre", { class: "saida" }, doJob.log.join("\n"))),
  ];
  return [
    pagina(j.nome, h("div", { class: "meta" }, h("span", { class: "mono quebra" }, j.tarefa.pasta), fatos.map((f) => h("span", {}, f))), corpo),
    rodape(
      [botao(`← ${t("jobs")}`, () => irPara("jobs"), "fantasma"),
        !ativo(j) && botao(t("apagar"), async () => { if (await pedir("apagar_job", { id: j.id })) irPara("jobs"); }, "fantasma excluir")],
      [j.relatorio && botao(t("abrir"), () => pedir("abrir_relatorio", { id: j.id }), "primario")]),
  ];
}

/** Busca o log e os problemas do job aberto. */
async function carregarJob(id) {
  const [log, problemas] = await Promise.all([
    invoke("log", { id }).catch(() => []),
    // O relatório pode ter sido apagado do repositório: o resumo continua valendo.
    invoke("problemas", { id }).catch(() => []),
  ]);
  if (lugar.id === id) doJob = { id, log, problemas };
}
