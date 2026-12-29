// O relatorio.html: o relatório numa página só, fora do app.
"use strict";
(() => {
  const dados = JSON.parse(document.getElementById("dados").textContent);
  const t = (chave) => dados.textos[chave] ?? chave;
  // O arquivo mora dentro do repositório: o caminho dele diz onde está o código.
  const repositorio = /^(.*)\/\.sentinela\/execucoes\/[^/]+\/[^/]+$/.exec(location.pathname)?.[1];
  // Fora de lá (anexado num e-mail, por exemplo), não há código nem outras execuções por perto.
  const emCasa = repositorio !== undefined && location.protocol === "file:";
  // `C:/projetos/a` ou `/home/ana/a`, com cada parte escapada.
  const endereco = (caminho) => caminho.replace(/^\/?/, "/").split("/").map((p) => (/^[A-Za-z]:$/.test(p) ? p : encodeURIComponent(p))).join("/");
  const local = location.protocol === "file:";
  const acoes = {
    pagina: true,
    // Na cópia de Downloads, o de cada projeto está ao lado e o caminho é relativo.
    dele: ({ relatorio }) => (!local ? null : /^([A-Za-z]:)?\//.test(relatorio) ? `file://${endereco(relatorio)}` : relatorio.split("/").map(encodeURIComponent).join("/")),
    vizinho: (pasta) => (emCasa ? `../${encodeURIComponent(pasta)}/relatorio.html` : null),
    link: (texto, url) => h("a", { href: url, target: "_blank", rel: "noreferrer" }, texto),
    codigo: (arquivo, linha, texto, classe = "botao secundario pequeno", projeto = undefined) => {
      const raiz = projeto ? local && projeto.raiz !== "" && endereco(projeto.raiz) : emCasa && repositorio;
      return raiz !== false && h("a", { class: classe, href: `vscode://file${raiz}/${arquivo.split("/").map(encodeURIComponent).join("/")}:${linha}` }, texto);
    },
  };
  const quando = new Date(dados.inicio);
  const formato = { dateStyle: "long", timeStyle: "short" };
  let data;
  try { data = quando.toLocaleString(dados.idioma, formato); } catch { data = quando.toLocaleString(undefined, formato); }
  document.title = `${dados.nome}: ${t("titulo")}`;
  const escuro = () => document.documentElement.dataset.modo === "escuro";
  const tema = botao("", () => { aparencia = { ...aparencia, modo: escuro() ? "claro" : "escuro" }; aplicarAparencia(aparencia); nomear(); }, "fantasma");
  const nomear = () => { tema.textContent = t(escuro() ? "tema_claro" : "tema_escuro"); };
  nomear();
  document.getElementById("relatorio").replaceChildren(
    h("header", {},
      h("div", {}, h("h1", {}, dados.nome), h("p", { class: "meta" }, [t("titulo"), data, ...dados.sobre].map((x) => h("span", {}, x)))),
      h("div", { class: "botoes" }, tema, botao(t("imprimir"), () => print(), "secundario"))),
    montarRelatorio(dados, acoes));
})();
