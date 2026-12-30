// Ajustes e o diálogo de Aparência.
"use strict";
const IDIOMAS = [["pt-BR", "Português"], ["en", "English"], ["es", "Español"]];
/** Cores da miniatura: fundo, lateral, cartão, destaque e os sinais. */
const TEMAS = {
  minimo_plus: ["#ffffff", "#f5f5f5", "#ffffff", "#000000", "#16a34a", "#eab308", "#dc2626"],
  preto_branco: ["#ffffff", "#f5f5f5", "#ffffff", "#000000"],
  aurora: ["#f4f6fb", "#eceff8", "#ffffff", "#6a4fd8"],
};

/** O que foi colado e ainda não foi guardado: a tela se redesenha sozinha enquanto isso. */
let tokenColado = "";
let conferindoToken = false;
/** Só leitura, só o conteúdo e por um ano: https://docs.github.com/authentication */
const CRIAR_TOKEN = `https://github.com/settings/personal-access-tokens/new?${new URLSearchParams({
  name: "Sentinela", description: "Baixar as novas versões da Sentinela", target_name: "LucasDiasJorge", expires_in: "365", contents: "read",
})}`;

function campoDoToken() {
  if (estado.com_token) {
    return h("div", { class: "campo" }, h("span", {}, t("token")), h("p", {}, t("token_ha")),
      h("div", { class: "botoes" }, botao(t("token_remover"), () => pedir("remover_token"))));
  }
  const guardar = async () => {
    conferindoToken = true;
    desenharConteudo();
    const deu = await pedir("guardar_token", { token: tokenColado });
    conferindoToken = false;
    if (deu) { tokenColado = ""; avisar(t("token_guardado")); }
    if (lugar.tela === "ajustes") desenharConteudo();
  };
  return h("div", { class: "campo" }, h("span", {}, t("token")),
    h("span", { class: "junto" },
      h("input", {
        type: "password", autocomplete: "off", spellcheck: "false", placeholder: t("token_ex"), "aria-label": t("token"), value: tokenColado, disabled: conferindoToken,
        oninput: (e) => { tokenColado = e.target.value; }, onkeydown: (e) => { if (e.key === "Enter" && tokenColado.trim()) guardar(); },
      }),
      botao(t(conferindoToken ? "token_conferindo" : "token_guardar"), () => tokenColado.trim() && guardar(), "secundario", { disabled: conferindoToken })),
    h("span", { class: "pequeno-texto" }, t("token_nota")),
    h("span", { class: "pequeno-texto" }, h("button", { type: "button", class: "link", onclick: () => pedir("abrir_link", { url: CRIAR_TOKEN }) }, t("token_criar")), `. ${t("token_como")}`));
}

function telaDeAjustes() {
  const c = estado.config;
  const mudar = (novo) => pedir("ajustar", { idioma: c.idioma, avisar: c.avisar, ...novo });
  const idiomas = [["auto", t("do_sistema")], ...IDIOMAS];
  if (!idiomas.some(([v]) => v === c.idioma)) idiomas.push([c.idioma, c.idioma]);
  const frase = { sim: "copilot_sim", nao: "copilot_nao", outraversao: "copilot_outra" }[estado.comandos];
  const instalar = { claude: "npm install -g @anthropic-ai/claude-code", copilot: "npm install -g @github/copilot" };
  return pagina(t("ajustes"), null, [
    cartao(t("geral"),
      campo(t("idioma"), lista(c.idioma, (idioma) => mudar({ idioma }), idiomas.map(([v, n]) => opcao(v, n)))),
      campo(t("avisar"), lista(c.avisar, (v) => mudar({ avisar: v }), ["novos", "sempre", "nunca"].map((v) => opcao(v, t(`avisar_${v}`))))),
      h("div", { class: "campo" }, marcar(t("com_o_sistema"), estado.com_o_sistema, (ligado) => pedir("iniciar_com_o_sistema", { ligado })),
        h("span", { class: "pequeno-texto" }, t("com_o_sistema_nota"))),
      h("div", { class: "botoes" }, botao(t("aparencia"), abrirAparencia))),
    cartao(t("velocidade"), controleDoRitmo(), h("p", { class: "pequeno-texto" }, t("velocidade_nota"))),
    cartao(t("relatorios"),
      h("div", { class: "campo" }, marcar(t("copiar_relatorios"), c.copiar_relatorios, (ligado) => pedir("copiar_relatorios", { ligado })),
        h("span", { class: "pequeno-texto" }, t("copiar_nota")),
        h("span", { class: "pequeno-texto mono quebra" }, estado.pasta_dos_relatorios)),
      h("div", { class: "botoes" }, botao(t("abrir_pasta"), () => pedir("abrir_pasta", { id: null })))),
    cartao(t("atualizacoes"),
      h("p", { class: "suave-texto quebra" }, situacaoDaVersao()),
      h("div", { class: "campo" }, marcar(t("atualizar_sozinho"), c.atualizar_sozinho, (ligado) => pedir("atualizar_sozinho", { ligado })),
        h("span", { class: "pequeno-texto" }, t("atualizar_sozinho_nota"))),
      h("div", { class: "botoes" }, estado.atualizacao.tipo === "pronta"
        ? botao(t("reiniciar"), instalarVersao, "primario")
        : botao(t("conferir_agora"), () => pedir("conferir_atualizacao"), "secundario", { disabled: ["conferindo", "baixando"].includes(estado.atualizacao.tipo) })),
      campoDoToken()),
    cartao(t("copilot"), h("p", { class: "suave-texto" }, t(frase)), h("div", { class: "botoes" },
      estado.comandos !== "sim" && botao(t(estado.comandos === "nao" ? "instalar" : "atualizar"), () => pedir("comandos_no_copilot", { instalar: true }), "primario"),
      estado.comandos !== "nao" && botao(t("desinstalar"), () => pedir("comandos_no_copilot", { instalar: false })))),
    cartao(t("provedores"), estado.provedores.map(([p, ok]) => h("div", { class: "cartao-topo" },
      h("span", {}, nomeDoProvedor(p), !ok && h("span", { class: "pequeno-texto" }, ` ${instalar[p]}`)),
      selo(t(ok ? "encontrado" : "nao_achado"), ok ? "ok" : "aviso")))),
    cartao(t("suporte"), h("p", { class: "pequeno-texto" }, t("registro_nota")), h("div", { class: "botoes" }, botao(t("abrir_registro"), () => pedir("abrir_registro")))),
  ]);
}

function situacaoDaVersao() {
  const a = estado.atualizacao;
  return t(`at_${a.tipo}`, { v: a.versao ?? "", m: a.motivo ?? "", q: a.em ? quando(a.em) : "" });
}
async function instalarVersao() {
  if (estado.jobs.some(ativo) && !await confirmar(t("reiniciar"), t("para_os_jobs"), t("reiniciar"))) return;
  pedir("instalar_atualizacao");
}

function abrirAparencia() {
  const d = document.getElementById("dialogo");
  const mudar = async (parte) => {
    aparencia = { ...aparencia, ...parte };
    aplicarAparencia(aparencia); // as cores mudam na hora
    desenhar();
    await pedir("mudar_aparencia", { aparencia });
  };
  const desenhar = () => d.replaceChildren(h("form", { method: "dialog" },
    h("h2", {}, t("aparencia")),
    h("div", { class: "temas" }, Object.keys(TEMAS).map((id) => h("button", {
      type: "button", class: `tema-opcao ${aparencia.tema === id ? "escolhido" : ""}`, "aria-pressed": String(aparencia.tema === id), onclick: () => mudar({ tema: id }),
    }, miniatura(TEMAS[id]), h("strong", {}, t(id)), h("span", { class: "pequeno-texto" }, t(`${id}_sub`))))),
    h("div", { class: "campo" }, h("span", {}, t("modo")),
      segmentado(t("modo"), aparencia.modo, ["sistema", "claro", "escuro"].map((m) => [m, t(m)]), (modo) => mudar({ modo }))),
    h("div", { class: "botoes" }, h("button", { type: "submit", class: "botao primario" }, t("pronto")))));
  desenhar();
  d.showModal();
}

function miniatura([fundo, lateral, cartaoCor, destaque, ...sinais]) {
  const cor = (classe, valor, ...filhos) => {
    const e = h("span", { class: classe }, filhos);
    e.style.background = valor;
    return e;
  };
  return cor("miniatura", fundo, cor("mini-lateral", lateral), h("span", { class: "mini-conteudo" },
    cor("mini-cartao", cartaoCor, cor("mini-botao", destaque), sinais.map((s) => cor("mini-sinal", s)))));
}
