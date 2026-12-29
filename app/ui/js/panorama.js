// O panorama do relatorio.html: quanto há, se melhorou, onde está e o que atualizar.
"use strict";
function montarPanorama({ dados, t, data, itens, pacotes, comAlvo, graus, filtrar, vizinho }) {
  const bloco = (titulo, sub, ...filhos) => h("section", {}, h("h2", {}, titulo, sub && h("small", {}, sub)), filhos);
  const total = (r) => GRAUS.reduce((n, g) => n + r[g], 0);

  /** Uma coluna por execução, com a severidade mais grave na base. */
  function evolucao() {
    const pontos = dados.evolucao ?? [];
    if (pontos.length < 2) return bloco(t("evolucao"), null, h("p", { class: "suave-texto" }, t("primeira")));
    const maior = Math.max(1, ...pontos.map((p) => total(p)));
    const dica = h("p", { class: "dica", "aria-live": "polite" });
    const [antes, agora] = pontos.slice(-2).map(total);
    const n = Math.abs(agora - antes);
    const comparado = n ? t(agora > antes ? "mais_que_antes" : "menos_que_antes", { n }) : t("igual_a_antes");
    const contar = (p) => { dica.textContent = p ? textoDo(p) : comparado; };
    const textoDo = (p) => [p.pasta ? data(p.inicio) : t("esta"), ...GRAUS.filter((g) => p[g]).map((g) => `${t(g).toLowerCase()}: ${p[g]}`), total(p) ? null : t("total_n", { n: 0 })].filter(Boolean).join(", ");
    contar(null);
    const colunas = pontos.map((p) => {
      const pilha = h("span", { class: "pilha" }, GRAUS.filter((g) => p[g]).map((g) => {
        const s = h("i", { class: g });
        s.style.flexGrow = p[g];
        return s;
      }));
      pilha.style.height = `${(total(p) / maior) * 100}%`;
      const props = { class: `coluna ${p.pasta ? "" : "agora"}`, "aria-label": textoDo(p), onmouseenter: () => contar(p), onmouseleave: () => contar(null), onfocus: () => contar(p), onblur: () => contar(null) };
      const href = p.pasta && vizinho(p.pasta);
      return h(href ? "a" : "span", { ...props, ...(href ? { href } : { tabindex: 0, role: "img" }) }, !p.pasta && h("b", {}, String(total(p))), pilha);
    });
    return bloco(t("evolucao"), t("ultimas", { n: pontos.length }), h("div", { class: "colunas" }, colunas), dica,
      h("p", { class: "legenda" }, GRAUS.map((g) => h("span", {}, h("i", { class: g }), t(g)))));
  }

  /** Pasta × severidade. Cada número filtra a lista. */
  function onde() {
    const linhas = new Map();
    for (const x of itens) {
      const l = linhas.get(x.pasta) ?? { pasta: x.pasta, critical: 0, high: 0, medium: 0, low: 0 };
      if (x.severidade) l[x.severidade]++;
      linhas.set(x.pasta, l);
    }
    if (!linhas.size) return null;
    const peso = (l) => [l.critical, l.high, l.medium, l.low];
    const ordem = [...linhas.values()].sort((a, b) => peso(b).reduce((r, v, i) => r || v - peso(a)[i], 0));
    const resto = ordem.length - 5;
    const ir = (texto, filtro, props = {}) => h("button", { type: "button", onclick: () => filtrar(filtro), ...props }, texto);
    return bloco(t("onde"), null, h("table", {},
      h("thead", {}, h("tr", {}, h("th", {}), GRAUS.map((g) => h("th", { scope: "col" }, t(g))))),
      h("tbody", {}, ordem.slice(0, 5).map((l) => {
        const nome = l.pasta === "." ? t("raiz") : l.pasta;
        return h("tr", {}, h("th", { scope: "row" }, ir(nome, { pasta: l.pasta }, { class: "mono", title: nome })),
          GRAUS.map((g) => h("td", {}, l[g] ? ir(String(l[g]), { pasta: l.pasta, graus: [g] }, { class: `n ${g}`, "aria-label": `${nome}, ${t(g)}: ${l[g]}` }) : h("span", { class: "zero" }, "0"))));
      }))), resto > 0 && h("p", { class: "pequeno-texto" }, t("mais_pastas", { n: resto })));
  }

  /** Um pacote costuma ter vários avisos, e uma atualização só resolve todos. */
  function atualizar() {
    const pior = (g) => Math.min(...g.itens.map((x) => (x.severidade ? GRAUS.indexOf(x.severidade) : GRAUS.length)));
    const ordem = [...pacotes.values()].sort((a, b) => pior(a) - pior(b) || b.itens.length - a.itens.length);
    if (!ordem.length) return null;
    const resto = ordem.length - 5;
    return bloco(t("atualizar"), null, h("ul", {}, ordem.slice(0, 5).map((g) => h("li", {},
      h("i", { class: GRAUS[pior(g)] ?? "low", title: t(GRAUS[pior(g)] ?? "sem_severidade") }),
      h("button", { type: "button", class: "quebra", onclick: () => filtrar({ tipos: ["dependencia"], busca: `${g.nome} ${g.versao}` }) }, comAlvo(g)),
      h("span", {}, g.itens.length === 1 ? t("aviso_1") : t("avisos_n", { n: g.itens.length }))))),
    resto > 0 && h("button", { type: "button", class: "pequeno-texto", onclick: () => filtrar({ tipos: ["dependencia"], ordem: "por_pacote" }) }, t("mais_pacotes", { n: resto })));
  }

  return h("div", { class: "r-panorama" }, graus, evolucao(), onde(), atualizar());
}
