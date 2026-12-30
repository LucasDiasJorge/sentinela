// A lista dos jobs e a página de um job.
"use strict";
/** O que só a página de um job precisa: o log e o relatório, montado uma vez só. */
let doJob = { id: null, log: [], relatorio: null };

const seloDeNovos = (n) => n > 0 && selo(n === 1 ? t("novo1") : t("novos", { n }), "destaque");
const seloDoEstado = (j) => selo(t(j.estado).split(":")[0], { falhou: "erro", interrompido: "aviso", rodando: "ok" }[j.estado]);

/** Parou, falhou ou ficou com agentes sem resposta: dá para continuar. */
const falta = (j) => !ativo(j) && (j.estado !== "concluido" || Boolean(j.incompleto));
const seloDeIncompleto = (j) => j.incompleto && !ativo(j) && selo(t("incompleto"), "aviso");

/** Os jobs disparados juntos, na ordem em que rodam. */
const doLote = (id) => estado.jobs.filter((j) => j.lote === id).reverse();
/** Um lote visto como um job só: a soma do que terminou. */
function somar(jobs) {
  const prontos = jobs.filter((j) => j.resumo);
  const rodam = jobs.filter((j) => j.estado === "rodando");
  const algum = (e) => jobs.some((j) => j.estado === e);
  return {
    ...jobs[0], id: jobs[0].lote, jobs, rodam,
    faltam: jobs.filter(falta).length,
    incompleto: jobs.some((j) => j.incompleto && !ativo(j)),
    estado: jobs.some(ativo) ? (rodam.length || prontos.length ? "rodando" : "fila") : ["falhou", "interrompido", "parado"].find((e) => algum(e) && !prontos.length) ?? "concluido",
    falharam: jobs.filter((j) => j.estado === "falhou").length,
    parte: jobs.reduce((n, j) => n + parteDo(j), 0) / jobs.length,
    acabaram: jobs.filter((j) => !ativo(j)).length,
    inicio: jobs.map((j) => j.inicio).filter(Boolean).sort()[0] ?? null,
    fim: jobs.some(ativo) ? null : jobs.map((j) => j.fim).filter(Boolean).sort().pop() ?? null,
    resumo: prontos.length ? Object.fromEntries([...GRAUS, "novos"].map((k) => [k, prontos.reduce((n, j) => n + j.resumo[k], 0)])) : null,
    gasto: { custo_usd: jobs.reduce((n, j) => n + j.gasto.custo_usd, 0), chamadas: jobs.reduce((n, j) => n + j.gasto.chamadas, 0) },
  };
}
const seloDeFalhas = (n) => n > 0 && selo(n === 1 ? t("falhou1") : t("n_falharam", { n }), "erro");

/** Com anos de histórico, desenhar tudo a cada mudança deixaria a tela lenta. */
const POR_PAGINA = 60;
let aMostrar = POR_PAGINA;
const temMais = (jobs, quantos) => new Set(jobs.map((j) => j.lote || j.id)).size > quantos;

function telaDeJobs() {
  const jobs = estado.jobs;
  if (!jobs.length) {
    const sem = !estado.config.agendas.length;
    return pagina(t("jobs"), null, h("section", { class: "cartao estado-vazio" },
      h("p", { class: "suave-texto" }, t(sem ? "sem_agendas" : "sem_jobs")),
      sem ? botao(t("nova"), () => irPara("agenda"), "primario") : botao(t("agendas"), () => irPara("agendas"))));
  }
  const linhas = [];
  const vistos = new Set();
  let ultimo = null;
  let quantos = 0;
  for (let j of jobs) {
    if (quantos === aMostrar) break;
    if (j.lote) {
      if (vistos.has(j.lote)) continue;
      vistos.add(j.lote);
      j = somar(doLote(j.lote));
    }
    const d = dia(j.criado);
    if (d !== ultimo) linhas.push(h("tr", {}, h("td", { class: "separa", colspan: 7 }, d)));
    ultimo = d;
    linhas.push(linhaDoJob(j));
    quantos += 1;
  }
  return pagina(t("jobs"), t("jobs_sub"), [tabelaDeJobs(t("job"), linhas),
    temMais(jobs, quantos) && h("div", { class: "botoes" }, botao(t("mostrar_mais"), () => { aMostrar += POR_PAGINA; desenharConteudo(); }))]);
}
const tabelaDeJobs = (coluna, linhas) => h("div", { class: "tabela-envoltorio" }, h("table", { class: "tabela" },
  h("thead", {}, h("tr", {}, h("th", {}, t("hora")), h("th", {}, coluna),
    GRAUS.map((g) => h("th", { class: "numero" }, t(g))), h("th", { class: "direita" }, t("duracao")))),
  h("tbody", {}, linhas)));

/** `projeto`: dentro de um lote, o nome é o do projeto, e não o do agendamento. */
function linhaDoJob(j, projeto = "") {
  const abrir = () => irPara(j.jobs ? "lote" : "job", j.id);
  const linhaDoLog = j.log[0]?.slice(9);
  const sub = j.jobs
    ? [ativo(j) ? `${t("n_de_total", { n: j.acabaram, total: j.jobs.length })}${j.rodam.length ? `, ${j.rodam.slice(0, 3).map((x) => nomeDaPasta(x.tarefa.pasta)).join(", ")}${j.rodam.length > 3 ? "…" : ""}` : ""}` : t("n_projetos", { n: j.jobs.length })]
    : [ativo(j) && linhaDoLog ? linhaDoLog : projeto ? j.tarefa.pasta : nomeDaPasta(j.tarefa.pasta)];
  return h("tr", { class: "abre", onclick: abrir },
    h("td", { class: "hora" }, j.inicio || !projeto ? hora(j.inicio ?? j.criado) : ""),
    h("td", {}, h("div", { class: "cartao-topo" },
      h("div", {},
        h("button", { type: "button", class: "titulo", "data-id": j.id, onclick: (e) => { e.stopPropagation(); abrir(); } }, projeto || j.nome),
        h("span", { class: "pequeno-texto quebra" }, sub),
        j.estado === "rodando" && barraDeProgresso(j.jobs ? t("progresso_geral") : etapaDo(j), j.jobs ? j.parte : parteDo(j), "mini")),
      h("span", { class: "botoes" }, j.jobs && ativo(j) && j.resumo && seloDoEstado(j), seloDeFalhas(j.falharam), seloDeIncompleto(j), seloDeNovos(j.resumo?.novos)))),
    j.resumo
      ? GRAUS.map((g) => h("td", { class: "numero" }, j.resumo[g] ? selo(String(j.resumo[g]), TOM[g]) : h("span", { class: "zero" }, "0")))
      : h("td", { colspan: 4, class: "numero" }, seloDoEstado(j)),
    h("td", { class: "direita" }, duracao(j)));
}

/** O que não terminou volta para a fila. O relatório aberto deixa de valer: virá outro. */
async function retomar(id) {
  doJob.relatorio = null;
  await pedir("retomar", { id });
}

/** As cópias em Downloads, se estiverem ligadas. */
const botaoDaPasta = (id) => estado.config.copiar_relatorios && botao(t("abrir_pasta"), () => pedir("abrir_pasta", { id }));

/** Os fatos que um job e um lote têm em comum. */
const fatosDo = (j) => [
  quando(j.inicio ?? j.criado), duracao(j), t(j.agendado ? "pelo_relogio" : "pelo_botao"),
  j.tarefa.ia && `${quem(j.tarefa.motor)}, ${t(j.tarefa.nivel).toLowerCase()}`,
  j.gasto.chamadas > 0 && (j.gasto.custo_usd > 0 ? dinheiro(j.gasto.custo_usd) : `${t("custo")}: ${t("sem_custo")}`),
].filter(Boolean);

function telaDoLote() {
  const jobs = doLote(lugar.id);
  if (!jobs.length) return telaDeJobs();
  const l = somar(jobs);
  const corpo = [
    ativo(l) && h("section", { class: "cartao destaque" },
      h("div", { class: "cartao-topo" }, h("h2", {}, `${t(l.estado)}: ${t("n_de_total", { n: l.acabaram, total: jobs.length })}`), botao(t("parar_tudo"), () => pedir("parar", { id: l.id }))),
      barraDeProgresso(t("progresso_geral"), l.parte),
      h("p", { class: "suave-texto" }, t("reunido_depois")), controleDoRitmo()),
    tabelaDeJobs(t("projetos"), jobs.map((j) => linhaDoJob(j, nomeDaPasta(j.tarefa.pasta)))),
    doJob.relatorio,
  ];
  return [
    pagina(l.nome, h("div", { class: "meta" }, [t("n_projetos", { n: jobs.length }), ...fatosDo(l)].map((f) => h("span", {}, f))), corpo),
    rodape(
      [botao(`← ${t("jobs")}`, () => irPara("jobs"), "fantasma"),
        !ativo(l) && botao(t("apagar"), async () => { if (await pedir("apagar_job", { id: l.id })) irPara("jobs", undefined, true); }, "fantasma excluir")],
      [!ativo(l) && l.faltam > 0 && botao(l.faltam === 1 ? t("falta1") : t("faltam_n", { n: l.faltam }), () => retomar(l.id), "secundario"),
        jobs.some((j) => j.estado === "concluido") && botaoDaPasta(l.id),
        jobs.some((j) => j.relatorio) && botao(t("abrir"), () => pedir("abrir_relatorio", { id: l.id }), "primario")]),
  ];
}

function telaDoJob() {
  const j = estado.jobs.find((x) => x.id === lugar.id);
  if (!j) return telaDeJobs();
  const r = j.resumo;
  const corpo = [
    ativo(j) && h("section", { class: "cartao destaque" },
      h("div", { class: "cartao-topo" }, h("h2", {}, t(j.estado)), botao(t("parar"), () => pedir("parar", { id: j.id }))),
      j.estado === "rodando" && barraDeProgresso(etapaDo(j), parteDo(j)),
      j.estado === "rodando" && j.lote && barraDeProgresso(t("progresso_de", { nome: j.nome }), somar(doLote(j.lote)).parte, "mini"),
      j.log[0] && h("p", { class: "suave-texto quebra" }, j.log[0].slice(9)), controleDoRitmo()),
    j.erro && h("section", { class: "cartao atencao" }, h("h2", {}, t("por_que_falhou")), h("p", { class: "quebra" }, j.erro)),
    !ativo(j) && !r && !j.erro && h("section", { class: "cartao" }, h("p", { class: "suave-texto" }, t(j.estado))),
    seloDeIncompleto(j) && j.estado === "concluido" && h("section", { class: "cartao atencao" }, h("h2", {}, t("incompleto")), h("p", {}, t("incompleto_nota"))),
    r && !doJob.relatorio && h("section", { class: "cartao" }, h("p", { class: "suave-texto" }, t("sem_relatorio"))),
    doJob.relatorio,
    doJob.log.length > 0 && h("details", { class: "cartao log", open: ativo(j) || j.estado === "falhou" },
      h("summary", {}, t("log")), h("pre", { class: "saida" }, doJob.log.join("\n"))),
  ];
  return [
    pagina(j.lote ? nomeDaPasta(j.tarefa.pasta) : j.nome, h("div", { class: "meta" }, h("span", { class: "mono quebra" }, j.tarefa.pasta), fatosDo(j).map((f) => h("span", {}, f))), corpo),
    rodape(
      [j.lote ? botao(`← ${j.nome}`, () => irPara("lote", j.lote), "fantasma") : botao(`← ${t("jobs")}`, () => irPara("jobs"), "fantasma"),
        !ativo(j) && botao(t("apagar"), async () => { if (await pedir("apagar_job", { id: j.id })) irPara(j.lote ? "lote" : "jobs", j.lote || undefined, true); }, "fantasma excluir")],
      [falta(j) && botao(t(j.estado === "concluido" ? "completar" : "continuar"), () => retomar(j.id), "secundario"),
        j.relatorio && j.estado === "concluido" && botaoDaPasta(j.id),
        j.relatorio && j.estado === "concluido" && botao(t("abrir"), () => pedir("abrir_relatorio", { id: j.id }), "primario")]),
  ];
}

/** No app, o que sai da tela passa pelo Rust: ele confere o endereço e o arquivo. */
const acoesDoRelatorio = (id) => ({
  link: (texto, url) => h("button", { type: "button", class: "fora", onclick: () => pedir("abrir_link", { url }) }, texto),
  // No relatório de um lote, cada projeto diz de que job veio.
  codigo: (arquivo, linha, texto, classe = "botao secundario pequeno", projeto = undefined) =>
    h("button", { type: "button", class: classe, onclick: () => pedir("abrir_codigo", { id: projeto?.job ?? id, arquivo, linha }) }, texto),
});

/** Busca o log e o relatório do job aberto. O de um lote só existe quando todos acabam. */
async function carregarJob() {
  const { tela, id } = lugar;
  const pronto = doJob.id === id && doJob.relatorio;
  const cedo = tela === "lote" && doLote(id).some(ativo);
  const [log, dados] = await Promise.all([
    tela === "lote" ? [] : invoke("log", { id }).catch(() => []),
    // O relatório pode ter sido apagado do repositório: o resto da página continua valendo.
    pronto || cedo ? null : invoke("relatorio", { id }).catch(() => null),
  ]);
  if (lugar.id === id) doJob = { id, log, relatorio: pronto || (dados && montarRelatorio(dados, acoesDoRelatorio(id))) };
}
