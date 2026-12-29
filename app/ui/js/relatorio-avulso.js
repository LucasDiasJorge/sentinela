// O relatorio.html: o relatório numa página só, fora do app.
"use strict";
(() => {
  const dados = JSON.parse(document.getElementById("dados").textContent);
  const t = (chave) => dados.textos[chave] ?? chave;
  // O arquivo mora dentro do repositório: o caminho dele diz onde está o código.
  const repositorio = /^(.*)\/\.sentinela\/execucoes\/[^/]+\/[^/]+$/.exec(location.pathname)?.[1];
  const acoes = {
    link: (texto, url) => h("a", { href: url, target: "_blank", rel: "noreferrer" }, texto),
    codigo: (arquivo, linha, texto) => repositorio !== undefined && location.protocol === "file:" &&
      h("a", { class: "botao secundario pequeno", href: `vscode://file${repositorio}/${arquivo.split("/").map(encodeURIComponent).join("/")}:${linha}` }, texto),
  };
  const quando = new Date(dados.inicio);
  const formato = { dateStyle: "long", timeStyle: "short" };
  let data;
  try { data = quando.toLocaleString(dados.idioma, formato); } catch { data = quando.toLocaleString(undefined, formato); }
  document.title = `${dados.nome}: ${t("titulo")}`;
  const relatorio = montarRelatorio(dados, acoes);
  document.getElementById("relatorio").replaceChildren(
    h("header", {}, h("h1", {}, dados.nome), h("p", { class: "meta" }, [t("titulo"), data, ...dados.sobre].map((x) => h("span", {}, x)))),
    relatorio);
  addEventListener("beforeprint", relatorio.abrirTudo);
})();
