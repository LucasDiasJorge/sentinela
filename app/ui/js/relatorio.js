// O relatório que se pesquisa e filtra. O app o mostra na página do job, e o relatorio.html
// o leva dentro dele (nucleo/src/painel.rs).
"use strict";
/**
 * Devolve o elemento do relatório.
 * dados: o que `Painel::para_a_tela` manda.
 * acoes.link(texto, url): um elemento que abre a página de um CWE ou aviso.
 * acoes.codigo(arquivo, linha): um elemento que abre o editor, ou null.
 */
const montarRelatorio = (() => {
  const POR_VEZ = 100;
  const ABAS = ["aberto", "inconclusivo", "aceito", "rejeitado", "resolvido", "todos"];
  const TIPOS = ["codigo", "segredo", "dependencia"];
  const VAZIO = { busca: "", graus: [], tipos: [], especialista: "", pasta: "", novos: false };

  const simples = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

  /** O texto em pedaços, com as palavras da busca marcadas. Acento e maiúscula não importam. */
  function realcar(texto, palavras) {
    if (!palavras.length) return texto;
    let plano = "";
    const onde = []; // posição no texto simples → posição no original
    let i = 0;
    for (const c of texto) {
      const s = simples(c);
      for (let k = 0; k < s.length; k++) onde.push(i);
      plano += s;
      i += c.length;
    }
    onde.push(texto.length);
    const marcado = new Array(texto.length).fill(false);
    for (const p of palavras) {
      for (let a = plano.indexOf(p); a >= 0; a = plano.indexOf(p, a + 1)) marcado.fill(true, onde[a], onde[a + p.length]);
    }
    const saida = [];
    for (let a = 0; a < texto.length;) {
      let b = a;
      while (b < texto.length && marcado[b] === marcado[a]) b++;
      saida.push(marcado[a] ? h("mark", {}, texto.slice(a, b)) : texto.slice(a, b));
      a = b;
    }
    return saida;
  }

  /** Texto do modelo dentro de Markdown: nada nele vira marcação. */
  const md = (s) => s.replace(/\s+/g, " ").replace(/[\\`*_[\]<>|]/g, "\\$&");

  async function copiar(texto) {
    try {
      await navigator.clipboard.writeText(texto);
    } catch {
      // Sem permissão para a área de transferência, o jeito antigo ainda funciona.
      const a = h("textarea", { value: texto });
      document.body.append(a);
      a.select();
      document.execCommand("copy");
      a.remove();
    }
  }

  /** A primeira pasta em que os arquivos se separam: `src/Notas` e `src/Contas`, e não só `src`. */
  function pastas(itens) {
    const partes = itens.map((x) => x.arquivo.split("/").slice(0, -1));
    let comum = partes[0]?.length ?? 0;
    for (const p of partes) {
      let i = 0;
      while (i < comum && p[i] === partes[0][i]) i++;
      comum = i;
    }
    itens.forEach((x, i) => { x.pasta = partes[i].slice(0, comum + 1).join("/") || "."; });
    return [...new Set(itens.map((x) => x.pasta))].sort();
  }

  document.addEventListener("keydown", (e) => {
    const procurar = document.querySelector(".relatorio input[type=search]");
    if (e.key !== "/" || !procurar || e.ctrlKey || e.metaKey || e.altKey || e.target.closest("input, select, textarea, dialog")) return;
    e.preventDefault();
    procurar.focus();
  });

  return (dados, acoes) => {
    const t = (chave, troca = {}) => Object.entries(troca).reduce((s, [k, v]) => s.replace(`{${k}}`, v), dados.textos[chave] ?? chave);
    const data = (d) => {
      const x = new Date(d.length === 10 ? `${d}T00:00` : d);
      const formato = { day: "numeric", month: "short", year: "numeric" };
      try { return x.toLocaleDateString(dados.idioma, formato); } catch { return x.toLocaleDateString(undefined, formato); }
    };
    const nomeDe = (id) => dados.especialistas[id] ?? "";
    const lugar = (x) => (x.linha ? `${x.arquivo}:${x.linha}` : x.arquivo);

    // ---------- os itens, prontos para procurar ----------
    const itens = dados.itens.map((x) => ({ ...x }));
    const todasAsPastas = pastas(itens);
    for (const x of itens) {
      x.aba = x.estado === "corrigido" || x.estado === "sumiu" ? "resolvido" : x.estado;
      if (x.pacote) x.titulo = `${x.pacote.nome} ${x.pacote.versao}: ${x.titulo}`;
      // O que aparece com o item fechado, e depois o que só aparece aberto, com o nome do campo.
      x.visivel = [x.id, x.titulo, lugar(x), x.classe, nomeDe(x.especialista)].join(" ");
      x.campos = [
        ["cenario", x.cenario], ["recomendacao", x.recomendacao], ["codigo_rotulo", (x.codigo ?? []).map(([, l]) => l.trim()).join(" ")],
        ["caminho", (x.caminho ?? []).map((p) => `${p.local} ${p.texto ?? ""}`).join(" ")],
        ["outros_nomes", x.pacote?.outros.join(", ")], ["evidencia", (x.votos ?? []).map((v) => v.evidencia).join(" ")],
        ["origem", [x.simbolo, x.origem, x.commit, x.aceite?.motivo].filter(Boolean).join(" ")],
      ].filter(([, v]) => v);
      x.palheiro = simples([x.visivel, ...x.campos.map(([, v]) => v)].join(" "));
    }

    // ---------- filtros ----------
    let f = { ...VAZIO, aba: "aberto", ordem: "por_severidade" };
    let limite = POR_VEZ;
    let palavras = [];
    const abertos = new Set();
    const testes = {
      aba: (x) => f.aba === "todos" || x.aba === f.aba,
      graus: (x) => !f.graus.length || f.graus.includes(x.severidade),
      tipos: (x) => !f.tipos.length || f.tipos.includes(x.tipo),
      especialista: (x) => !f.especialista || x.especialista === f.especialista,
      pasta: (x) => !f.pasta || x.pasta === f.pasta,
      novos: (x) => !f.novos || x.novo,
      busca: (x) => palavras.every((p) => x.palheiro.includes(p)),
    };
    /** Quantos ficam se só este filtro mudar: o número do botão é o que o clique mostra. */
    const conta = (faceta, teste) => itens.filter((x) => teste(x) && Object.entries(testes).every(([nome, ok]) => nome === faceta || ok(x))).length;
    const filtrados = () => {
      const grau = (x) => (x.severidade ? GRAUS.indexOf(x.severidade) : GRAUS.length);
      const local = (a, b) => a.arquivo.localeCompare(b.arquivo) || (a.linha ?? 0) - (b.linha ?? 0);
      const grave = (a, b) => grau(a) - grau(b) || (b.novo ?? false) - (a.novo ?? false);
      const ordens = {
        por_severidade: grave,
        por_arquivo: local,
        por_data: (a, b) => (b.novo ?? false) - (a.novo ?? false) || (b.desde ?? "").localeCompare(a.desde ?? "") || grave(a, b),
      };
      return itens.filter((x) => Object.values(testes).every((ok) => ok(x))).sort(ordens[f.ordem]);
    };
    const filtrando = () => Object.entries(VAZIO).some(([k, v]) => String(f[k]) !== String(v));
    function mudar(novo) {
      f = { ...f, ...novo };
      palavras = simples(f.busca).split(/\s+/).filter(Boolean);
      limite = POR_VEZ;
      desenhar();
    }
    const alternar = (nome, v) => mudar({ [nome]: f[nome].includes(v) ? f[nome].filter((o) => o !== v) : [...f[nome], v] });

    // ---------- um item ----------
    const nota = (s) => (s ? selo(t(s), TOM[s]) : selo("?", "", { title: t("sem_severidade") }));
    const parte = (titulo, ...filhos) => h("section", {}, h("h3", {}, titulo), filhos);

    function emMarkdown(x) {
      const linhas = [`### ${[x.id, md(x.titulo)].filter(Boolean).join(". ")}`, "",
        `- **${t("severidade")}**: ${x.severidade ? t(x.severidade) : "?"}`, `- **${t("local")}**: \`${lugar(x)}\``];
      if (x.classe) linhas.push(`- **${t("tipo")}**: ${md(x.classe)}`);
      if (x.pacote) linhas.push(`- **${t("corrigida")}**: ${x.pacote.corrigida ?? t("sem_correcao")}`);
      for (const [chave, v] of [["cenario", x.cenario], ["recomendacao", x.recomendacao]]) if (v) linhas.push("", `**${t(chave)}.** ${md(v)}`);
      return `${linhas.join("\n")}\n`;
    }
    function botaoDeCopiar(chave, texto, classe = "secundario pequeno") {
      const b = botao(t(chave), async () => {
        await copiar(texto());
        b.textContent = t("copiado");
        setTimeout(() => { b.textContent = t(chave); }, 1500);
      }, classe);
      return b;
    }

    function corpo(x) {
      const cwe = /^CWE-(\d+)$/.exec(x.classe ?? "");
      const url = cwe ? `https://cwe.mitre.org/data/definitions/${cwe[1]}.html` : x.pacote && `https://osv.dev/vulnerability/${encodeURIComponent(x.classe)}`;
      const fatos = [
        x.classe && (url ? acoes.link(x.classe, url) : x.classe),
        x.simbolo && h("span", { class: "mono" }, realcar(x.simbolo, palavras)),
        x.desde && t("visto_desde", { d: data(x.desde) }),
        x.origem && `${t("origem")}: ${x.origem}`,
        x.commit && t("no_commit", { c: x.commit.slice(0, 12) }),
        x.pacote?.dev && t("so_dev"), x.pacote && !x.pacote.com_nota && t("sem_nota"),
      ].filter(Boolean);
      const voto = { confirma: "erro", refuta: "ok", incerto: "aviso" };
      return h("div", { class: "corpo" },
        h("div", { class: "meta" }, fatos.map((v) => h("span", {}, v))),
        x.aceite && h("p", { class: "recado" }, h("strong", {}, `${t("aceito_ate", { d: data(x.aceite.ate), p: x.aceite.por || "?" })}. `), x.aceite.motivo),
        x.estado === "inconclusivo" && h("p", { class: "recado" }, t("nota_inconclusivos")),
        x.estado === "rejeitado" && h("p", { class: "recado" }, t("nota_rejeitados")),
        x.cenario && parte(t("cenario"), h("p", {}, realcar(x.cenario, palavras))),
        x.codigo?.length > 0 && parte(t("codigo_rotulo"), h("pre", { class: "trecho" }, x.codigo.map(([n, texto]) =>
          h("span", { class: n === x.linha ? "marcada" : "" }, h("i", {}, String(n)), h("b", {}, realcar(texto, palavras) || " "))))),
        x.trecho && parte(t("codigo_rotulo"), h("pre", { class: "trecho" }, h("span", {}, h("i", {}), h("b", {}, x.trecho))), h("p", { class: "pequeno-texto" }, t("trecho_antigo"))),
        x.caminho?.length > 0 && parte(t("caminho"), h("ol", {}, x.caminho.map((p) =>
          h("li", {}, h("span", { class: "mono quebra" }, p.local), p.texto && h("code", {}, p.texto))))),
        x.pacote && parte(t("pacote"), h("dl", {},
          h("dt", {}, t("atual")), h("dd", {}, x.pacote.versao),
          h("dt", {}, t("corrigida")), h("dd", {}, x.pacote.corrigida ?? t("sem_correcao")),
          x.pacote.outros.length > 0 && [h("dt", {}, t("outros_nomes")), h("dd", {}, realcar(x.pacote.outros.join(", "), palavras))])),
        x.recomendacao && parte(t("recomendacao"), h("p", {}, realcar(x.recomendacao, palavras))),
        x.tipo === "segredo" && x.id && h("p", {}, t("nota_segredos")),
        x.pacote && h("p", { class: "pequeno-texto" }, t("nota_dependencias")),
        x.votos?.length > 0 && parte(t("votos"), h("ul", { class: "votos" }, x.votos.map((v) =>
          h("li", {}, h("strong", {}, t(v.angulo)), selo(t(v.voto), voto[v.voto]),
            h("span", { class: "quebra" }, realcar(v.evidencia, palavras), v.era && ` (${t(v.era)}: ${t("sem_linha")})`))))),
        h("div", { class: "botoes" },
          x.aba !== "resolvido" && acoes.codigo(x.arquivo, x.linha ?? 1, t("abrir_codigo")),
          x.tipo === "codigo" && x.estado === "aberto" && botaoDeCopiar("copiar_correcao", () => `/security fix ${x.id}`),
          botaoDeCopiar("copiar_achado", () => emMarkdown(x))));
    }

    /** Um item fechado que casou por algo que não se vê diz onde foi. */
    function pista(x) {
      const visivel = simples(x.visivel);
      const falta = palavras.find((p) => !visivel.includes(p));
      const campo = falta && x.campos.find(([, v]) => simples(v).includes(falta));
      if (!campo) return null;
      const [chave, texto] = campo;
      const a = Math.max(0, simples(texto).indexOf(falta) - 30);
      const recorte = `${a ? "…" : ""}${texto.slice(a, a + 110)}${texto.length > a + 110 ? "…" : ""}`;
      return h("span", { class: "pista" }, `${t("encontrado_em", { campo: t(chave).toLowerCase() })} `, realcar(recorte, palavras));
    }

    function linhaDoItem(x) {
      const meta = [h("span", { class: "mono quebra" }, realcar(lugar(x), palavras)), x.classe && realcar(x.classe, palavras),
        x.pacote?.corrigida && `${t("corrigida")} ${x.pacote.corrigida}`, x.especialista && realcar(nomeDe(x.especialista), palavras),
        x.aba === "resolvido" && t(x.estado === "corrigido" ? "corrigido" : "nao_reapareceu"),
        f.aba === "todos" && x.aba !== "aberto" && x.aba !== "resolvido" && t(x.aba)].filter(Boolean);
      const encher = (d) => { if (d.children.length === 1) d.append(corpo(x)); };
      const d = h("details", {
        class: "item", open: abertos.has(x),
        ontoggle: (e) => { if (e.target.open) { abertos.add(x); encher(e.target); } else abertos.delete(x); },
      }, h("summary", {}, nota(x.severidade),
        h("span", { class: "nome" }, h("span", { class: "titulo" }, x.id && h("span", { class: "id" }, x.id), realcar(x.titulo, palavras)),
          h("span", { class: "meta" }, meta.map((m) => h("span", {}, m))), pista(x)),
        x.novo && selo(t("novo"), "destaque")));
      if (abertos.has(x)) encher(d);
      return d;
    }

    // ---------- a tela ----------
    const partes = Object.fromEntries(["abas", "graus", "filtros", "contagem", "itens"].map((n) => [n, h("div", { class: `r-${n}` })]));
    const procurar = h("input", {
      type: "search", placeholder: t("procurar_ex"), "aria-label": t("procurar"), spellcheck: "false", autocomplete: "off",
      oninput: (e) => mudar({ busca: e.target.value }),
      onkeydown: (e) => { if (e.key === "Escape") { e.target.value = ""; mudar({ busca: "" }); } },
    });
    const apertar = (chave, ligado, aoClicar, classe, ...filhos) =>
      h("button", { type: "button", class: `${classe} ${ligado ? "escolhido" : ""}`, "aria-pressed": String(ligado), "data-chave": chave, onclick: aoClicar }, filhos);

    function desenhar() {
      const foco = raiz.contains(document.activeElement) ? document.activeElement.dataset.chave : null;
      const achados = filtrados();
      const daAba = itens.filter(testes.aba);

      partes.abas.replaceChildren(h("div", { class: "segmentado", role: "group", "aria-label": t("situacao") }, ABAS
        .filter((a) => a === "aberto" || a === "todos" || itens.some((x) => x.aba === a))
        .map((a) => apertar(`aba-${a}`, f.aba === a, () => mudar({ aba: a }), "", t(a), " ", h("small", {}, String(conta("aba", (x) => a === "todos" || x.aba === a)))))));

      partes.graus.replaceChildren(...GRAUS.map((g) => {
        const n = conta("graus", (x) => x.severidade === g);
        return apertar(`grau-${g}`, f.graus.includes(g), () => alternar("graus", g), `grau ${n ? TOM[g] : "zero"}`, h("strong", {}, String(n)), h("span", {}, t(g)));
      }));

      const comEspecialista = [...new Set(itens.map((x) => x.especialista).filter(Boolean))].sort((a, b) => nomeDe(a).localeCompare(nomeDe(b)));
      const escolha = (nome, todos, valores, texto) => valores.length > 1 && lista(f[nome], (v) => mudar({ [nome]: v }),
        [opcao("", t(todos)), valores.map((v) => opcao(v, `${texto(v)} (${conta(nome, (x) => x[nome] === v)})`))], { "aria-label": t(nome), "data-chave": nome });
      const tipos = TIPOS.filter((n) => itens.some((x) => x.tipo === n));
      partes.filtros.replaceChildren(...[
        tipos.length > 1 && h("div", { class: "fichas", role: "group", "aria-label": t("tipo") }, tipos.map((n) =>
          apertar(`tipo-${n}`, f.tipos.includes(n), () => alternar("tipos", n), "ficha", t(n), " ", h("small", {}, String(conta("tipos", (x) => x.tipo === n)))))),
        escolha("especialista", "todos_especialistas", comEspecialista, nomeDe),
        escolha("pasta", "todas_pastas", todasAsPastas, (v) => (v === "." ? t("raiz") : v)),
        itens.some((x) => x.novo) && marcar(`${t("so_novos")} (${conta("novos", (x) => x.novo)})`, f.novos, (v) => mudar({ novos: v }), { "data-chave": "novos" }),
      ].filter(Boolean));

      const ordens = ["por_severidade", "por_arquivo", "por_data"].map((o) => opcao(o, t(o)));
      const limpar = () => { procurar.value = ""; mudar(VAZIO); procurar.focus(); };
      partes.contagem.replaceChildren(h("span", { role: "status" }, t("contagem", { n: achados.length, total: daAba.length })),
        ...[filtrando() && botao(t("limpar"), limpar, "link"),
          achados.length > 0 && botaoDeCopiar("copiar_lista", () => `${achados.map((x) =>
            `- [ ] **${x.severidade ? t(x.severidade) : "?"}** ${[x.id, md(x.titulo)].filter(Boolean).join(" ")} (\`${lugar(x)}\`)`).join("\n")}\n`, "link")].filter(Boolean),
        lista(f.ordem, (v) => mudar({ ordem: v }), ordens, { "aria-label": t("ordem"), "data-chave": "ordem" }));

      const resto = achados.length - limite;
      const vazio = () => h("p", { class: "nada" }, t(!daAba.length && f.aba === "aberto" ? (dados.com_ia ? "nada_aberto" : "sem_ia") : "nada_no_filtro"));
      partes.itens.replaceChildren(...(achados.length ? achados.slice(0, limite).map(linhaDoItem) : [vazio()]),
        ...(resto > 0 ? [botao(t("mostrar_mais", { n: Math.min(resto, POR_VEZ) }), () => { limite += POR_VEZ; desenhar(); }, "secundario mais", { "data-chave": "mais" })] : []));
      if (foco) raiz.querySelector(`[data-chave="${CSS.escape(foco)}"]`)?.focus({ preventScroll: true });
    }

    function cobertura() {
      const c = dados.cobertura;
      const grupos = [
        ["limites", c.limites.map((x) => x)],
        ["duvidas", c.duvidas.map((x) => x)],
        ["examinado", c.examinado.map((x) => [h("strong", {}, x.area), x.especialistas?.length > 0 && `: ${x.especialistas.map(nomeDe).filter(Boolean).join(", ")}`,
          h("span", { class: "mono quebra caminhos" }, x.caminhos.join(", "))])],
        ["fora", c.fora.map((x) => [h("span", { class: "mono" }, x.caminho), `: ${x.motivo}`])],
      ].filter(([, l]) => l.length);
      if (!grupos.length) return null;
      // Um limite quer dizer que faltou olhar algo: já aparece aberto.
      return h("details", { class: "r-cobertura", open: c.limites.length > 0 },
        h("summary", {}, h("h2", {}, t("cobertura")), h("span", { class: "meta" }, grupos.map(([n, l]) => h("span", {}, `${t(n)}: ${l.length}`)))),
        grupos.map(([n, l]) => parte(t(n), h("ul", {}, l.map((x) => h("li", { class: "quebra" }, x))))));
    }

    const raiz = h("div", { class: "relatorio" }, partes.abas, partes.graus,
      h("div", { class: "r-barra" }, procurar, partes.filtros, partes.contagem), partes.itens, cobertura());
    /** Para imprimir: tudo o que passou no filtro, aberto. */
    raiz.abrirTudo = () => { limite = Infinity; filtrados().forEach((x) => abertos.add(x)); desenhar(); };
    desenhar();
    return raiz;
  };
})();
