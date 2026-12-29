// Os agendamentos: a lista e a página de um.
"use strict";
const ESFORCOS = ["low", "medium", "high", "xhigh", "max"];
/** O que está sendo editado. Só vai para o app no Salvar. */
let rascunho = null;

const agendaNova = () => ({
  id: "", nome: "", ativa: true, dias: [0, 1, 2, 3, 4], hora: "12:30",
  tarefa: {
    pasta: "", modo: "scan", base: "", nivel: "normal", foco: "", especialistas: [], ia: true, reaproveitar: true, segredos: true, dependencias: true,
    motor: { provedor: (estado.provedores.find(([, ok]) => ok) ?? ["claude"])[0], modelo: "", esforco: "" },
    limite_minutos: 60, limite_usd: 0,
  },
  outras: [],
});
const pastasDe = (a) => [a.tarefa.pasta, ...(a.outras ?? [])];
const alvoDe = (a) => (a.outras?.length ? t("n_projetos", { n: a.outras.length + 1 }) : nomeDaPasta(a.tarefa.pasta));
const emAndamento = (a) => estado.jobs.some((j) => j.agenda === a.id && ativo(j));
const proximaDe = (a) => estado.proximas.find(([id]) => id === a.id)?.[1];
const situacaoDaAgenda = (a) =>
  !a.ativa ? t("desligada") : estado.config.pausado ? t("pausado") : proximaDe(a) ? quando(proximaDe(a)) : "";

async function rodarAgora(a) {
  if (await pedir("rodar_agora", { id: a.id })) irPara("jobs");
}

function telaDeAgendas() {
  const nova = botao(t("nova"), () => irPara("agenda"), "primario");
  const agendas = estado.config.agendas;
  if (!agendas.length) {
    return pagina(t("agendas"), null, h("section", { class: "cartao estado-vazio" }, h("p", { class: "suave-texto" }, t("sem_agendas")), nova));
  }
  const curtos = diasDaSemana("narrow");
  const longos = diasDaSemana("long");
  return pagina(t("agendas"), t("agendas_sub"),
    h("div", { class: "botoes" }, nova),
    h("div", { class: "tabela-envoltorio" }, h("table", { class: "tabela" },
      h("thead", {}, h("tr", {}, h("th", {}, t("nome")), h("th", {}, t("dias")), h("th", {}, t("hora")), h("th", {}, t("proxima", { q: "" }).replace(/:\s*$/, "")), h("th", {}))),
      h("tbody", {}, agendas.map((a) => h("tr", { class: "abre", onclick: () => irPara("agenda", a.id) },
        h("td", {}, h("button", { type: "button", class: "titulo", "data-id": a.id, onclick: (e) => { e.stopPropagation(); irPara("agenda", a.id); } }, a.nome),
          h("span", { class: "pequeno-texto", title: pastasDe(a).join("\n") }, `${alvoDe(a)}${a.tarefa.ia ? `, ${quem(a.tarefa.motor)}` : ""}`)),
        h("td", {}, h("span", { class: "semana", role: "img", "aria-label": a.dias.map((d) => longos[d]).join(", ") },
          curtos.map((l, d) => h("span", { class: a.dias.includes(d) ? "sim" : "" }, l)))),
        h("td", { class: "hora" }, a.hora),
        h("td", { class: "hora" }, situacaoDaAgenda(a)),
        h("td", { class: "direita" }, botao(t("rodar"), (e) => { e.stopPropagation(); rodarAgora(a); }, "secundario pequeno", { disabled: emAndamento(a) }))))))));
}

/** Quantas chamadas a IA pode fazer: é o que decide a duração e o consumo do plano. */
function estimativa(tarefa, projetos) {
  const escolhidos = tarefa.especialistas.length;
  const n = { quick: Math.max(1, Math.ceil(escolhidos / 3)), normal: 1 + 6 * Math.max(1, Math.ceil(escolhidos / 3)), deep: 1 + 12 * (escolhidos || 3) }[tarefa.nivel];
  return projetos > 1 ? t("estimativa_n", { n, total: (n * projetos).toLocaleString(local()) }) : t("estimativa", { n });
}

/** Um caminho por projeto. A primeira linha existe sempre, para quem prefere digitar. */
function campoDosProjetos(a, redesenhar) {
  const p = a.pastas;
  const adicionar = async () => {
    const vieram = await invoke("escolher_pastas").catch((e) => { avisar(e, true); return []; });
    if (!vieram.length) return;
    const tinha = p.filter((x) => x.trim());
    const novos = vieram.filter((x) => !tinha.includes(x));
    a.pastas = [...tinha, ...novos];
    avisar(!novos.length ? t("ja_estavam") : novos.length === 1 ? t("adicionado1") : t("adicionados", { n: novos.length }));
    redesenhar();
  };
  return h("div", { class: "campo" }, h("span", {}, t("projetos")),
    h("div", { class: "projetos" }, p.map((caminho, n) => h("span", { class: "junto" },
      h("input", { type: "text", value: caminho, spellcheck: "false", "aria-label": t("projeto_n", { n: n + 1 }), oninput: (e) => { p[n] = e.target.value; } }),
      p.length > 1 && h("button", { type: "button", class: "icone-botao", title: t("tirar", { p: nomeDaPasta(caminho) }), "aria-label": t("tirar", { p: nomeDaPasta(caminho) }), onclick: () => { p.splice(n, 1); redesenhar(); } }, icone("tirar", 16))))),
    h("div", {}, botao(t("add_pastas"), adicionar)),
    h("span", { class: "pequeno-texto" }, `${t("projetos_nota")} ${t("confianca")}`));
}

/** Automático ou só os marcados. Marcar nenhum vale como automático. */
function campoDosEspecialistas(tarefa, redesenhar) {
  const escolhidos = tarefa.especialistas;
  const manual = tarefa.escolhendo ?? escolhidos.length > 0;
  return h("div", { class: "campo" }, h("span", {}, t("especialistas")),
    segmentado(t("especialistas"), manual, [[false, t("esp_auto")], [true, t("esp_escolher")]], (v) => {
      tarefa.escolhendo = v;
      if (!v) tarefa.especialistas = [];
      redesenhar();
    }),
    manual && h("div", { class: "especialistas" }, estado.especialistas.map((e) => marcar(e.nome, escolhidos.includes(e.id), (v) => {
      tarefa.especialistas = v ? [...tarefa.especialistas, e.id] : tarefa.especialistas.filter((o) => o !== e.id);
      redesenhar();
    }))),
    h("span", { class: "pequeno-texto" }, t(manual ? "esp_escolher_nota" : "esp_auto_nota")));
}

/** A lista de modelos do provedor, com a saída para um que não está nela. */
function campoDoModelo(motor, redesenhar) {
  const DIGITAR = "\u0000digitar";
  if (motor.digitando) {
    const entrada = h("input", {
      type: "text", spellcheck: "false", value: motor.modelo, placeholder: t("id_do_modelo"),
      oninput: (e) => { motor.modelo = e.target.value.trim(); },
    });
    return h("div", { class: "campo" }, h("span", {}, t("modelo")), h("span", { class: "junto" }, entrada,
      botao(t("voltar_lista"), () => { motor.digitando = false; motor.modelo = ""; redesenhar(); }, "secundario pequeno")));
  }
  const grupos = new Map();
  for (const m of modelos[motor.provedor]) grupos.set(m.familia, [...(grupos.get(m.familia) ?? []), m]);
  const conhecido = !motor.modelo || modelos[motor.provedor].some((m) => m.id === motor.modelo);
  return campo(t("modelo"), lista(motor.modelo, (v) => {
    if (v === DIGITAR) { motor.digitando = true; motor.modelo = ""; redesenhar(); } else motor.modelo = v;
  }, [
    opcao("", t("padrao")),
    !conhecido && opcao(motor.modelo, motor.modelo),
    [...grupos].sort(([a], [b]) => (a === "Outros") - (b === "Outros")).map(([familia, itens]) => h("optgroup", { label: { "": t("mais_recente"), Outros: t("outros") }[familia] ?? familia }, itens.map((m) => opcao(m.id, m.nome)))),
    opcao(DIGITAR, t("outro_modelo")),
  ].flat(Infinity)));
}

function telaDaAgenda() {
  const existente = estado.config.agendas.find((a) => a.id === lugar.id);
  if (lugar.id && !existente) return telaDeAgendas();
  rascunho ??= structuredClone(existente ?? agendaNova());
  const a = rascunho;
  a.pastas ??= pastasDe(a);
  const x = a.tarefa;
  const redesenhar = () => desenharConteudo();
  const texto = (obj, chave, props = {}) =>
    h("input", { type: "text", ...props, value: obj[chave], oninput: (e) => { obj[chave] = e.target.value; } });
  const curtos = diasDaSemana("narrow");
  const longos = diasDaSemana("long");
  const falha = h("span", { class: "falha", role: "alert" });

  const salvar = async (e) => {
    e.preventDefault();
    // O que é só da tela fica de fora.
    const { digitando, ...motor } = x.motor;
    const { escolhendo, ...tarefa } = x;
    const { pastas, ...agenda } = a;
    const [pasta = "", ...outras] = pastas.map((p) => p.trim()).filter(Boolean);
    try {
      await invoke("salvar_agenda", { agenda: { ...agenda, outras, tarefa: { ...tarefa, pasta, motor } } });
      rascunho = null;
      await atualizar();
      avisar(t("salvo"));
      await irPara("agendas", undefined, true);
      esquecerRascunhos(a.id || undefined);
    } catch (motivo) {
      falha.textContent = String(motivo);
    }
  };
  const remover = async () => {
    if (await confirmar(`${t("remover")}?`, t("remover_certeza"), t("remover")) && await pedir("remover_agenda", { id: a.id })) irPara("agendas", undefined, true);
  };

  return h("form", { onsubmit: salvar, novalidate: true },
    pagina(existente ? existente.nome : t("nova"), null, [
      cartao(t("onde"),
        campo(t("nome"), texto(a, "nome", { placeholder: t("nome_ex"), maxlength: 60 })),
        campoDosProjetos(a, redesenhar),
        h("div", { class: "linha" },
          h("div", { class: "campo" }, h("span", {}, t("alcance")),
            segmentado(t("alcance"), x.modo, [["scan", t("modo_scan")], ["diff", t("modo_diff")]], (v) => { x.modo = v; redesenhar(); })),
          x.modo === "diff" && campo(t("base"), texto(x, "base", { placeholder: t("base_ex"), spellcheck: "false" }))),
        h("div", { class: "campo" }, h("span", {}, t("checagens")), h("div", { class: "linha" },
          marcar(t("ia"), x.ia, (v) => { x.ia = v; redesenhar(); }),
          marcar(t("segredos"), x.segredos, (v) => { x.segredos = v; }),
          marcar(t("dependencias"), x.dependencias, (v) => { x.dependencias = v; })))),
      cartao(t("quando"), h("div", { class: "linha" },
        h("div", { class: "campo", role: "group", "aria-label": t("dias") }, h("span", {}, t("dias")), h("div", { class: "semana" }, curtos.map((l, n) =>
          h("label", { title: longos[n] }, h("input", {
            type: "checkbox", checked: a.dias.includes(n), "aria-label": longos[n],
            onchange: (e) => { a.dias = e.target.checked ? [...a.dias, n].sort() : a.dias.filter((o) => o !== n); },
          }), h("span", { "aria-hidden": "true" }, l))))),
        campo(t("hora"), h("input", { type: "time", value: a.hora, oninput: (e) => { a.hora = e.target.value; } })),
        marcar(t("ligado"), a.ativa, (v) => { a.ativa = v; })),
        x.ia && h("div", { class: "campo" }, marcar(t("reaproveitar"), x.reaproveitar, (v) => { x.reaproveitar = v; }), h("span", { class: "pequeno-texto" }, t("reaproveitar_nota")))),
      cartao(t("com_quem"), h("p", { class: "suave-texto" }, t("com_quem_sub")),
        h("fieldset", { disabled: !x.ia },
          h("div", { class: "campos" },
            campo(t("provedor"), lista(x.motor.provedor, (v) => { x.motor = { provedor: v, modelo: "", esforco: x.motor.esforco }; redesenhar(); },
              estado.provedores.map(([p, ok]) => opcao(p, ok ? nomeDoProvedor(p) : t("nao_instalado", { p: nomeDoProvedor(p) }))))),
            campoDoModelo(x.motor, redesenhar),
            campo(t("esforco"), lista(x.motor.esforco, (v) => { x.motor.esforco = v; }, [opcao("", t("padrao")), ...ESFORCOS.map((e) => opcao(e, e))])),
            campo(t("nivel"), lista(x.nivel, (v) => { x.nivel = v; redesenhar(); }, ["quick", "normal", "deep"].map((n) => opcao(n, t(n))))),
            campo(t("prazo"), h("input", { type: "number", min: 1, max: 720, value: x.limite_minutos, oninput: (e) => { x.limite_minutos = e.target.valueAsNumber || 0; } })),
            x.motor.provedor === "claude" && campo(t("teto"), h("input", {
              type: "number", min: 0, step: "0.5", placeholder: t("sem_limite"), value: x.limite_usd || "",
              oninput: (e) => { x.limite_usd = e.target.valueAsNumber || 0; },
            }))),
          x.motor.provedor === "copilot" && h("p", { class: "pequeno-texto" }, `${t("modelos_do_plano")} ${t("teto_copilot")}`),
          h("p", { class: "pequeno-texto" }, estimativa(x, a.pastas.length)),
          a.pastas.length > 1 && h("p", { class: "pequeno-texto" }, t("por_projeto_nota")),
          campoDosEspecialistas(x, redesenhar),
          campo(t("foco"), texto(x, "foco", { placeholder: t("foco_ex") })))),
    ]),
    rodape(
      [botao(`← ${t("agendas")}`, () => irPara("agendas"), "fantasma"),
        existente && botao(t("remover"), remover, "fantasma excluir")],
      [falha, h("span", { class: "pequeno-texto" }, t("vale_proxima")),
        h("button", { type: "submit", class: "botao primario" }, t("salvar"))]));
}
