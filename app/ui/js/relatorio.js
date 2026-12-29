// O relatório que se pesquisa e filtra. O app o mostra na página do job, e o relatorio.html
// o leva dentro dele (nucleo/src/painel.rs).
"use strict";
/**
 * Devolve o elemento do relatório.
 * dados: o que `Painel::para_a_tela` manda.
 * acoes.link(texto, url): um elemento que abre a página de um CWE ou aviso.
 * acoes.codigo(arquivo, linha, texto, classe, projeto): um elemento que abre o editor, ou null.
 *   `projeto` é o de `dados.projetos`, no relatório que reúne vários.
 * acoes.vizinho(pasta): o endereço do relatório de outra execução, ou null.
 * acoes.pagina: é a página inteira (relatorio.html). Ganha o panorama, o CSV e os filtros no
 *   endereço.
 */
const montarRelatorio = (() => {
  const POR_VEZ = 100;
  const ABAS = ["aberto", "inconclusivo", "aceito", "rejeitado", "resolvido", "todos"];
  const TIPOS = ["codigo", "segredo", "dependencia"];
  const VAZIO = { busca: "", graus: [], tipos: [], projeto: "", especialista: "", pasta: "", novos: false };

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

  // ---------- cor no código ----------
  const PALAVRAS = new Set(("abstract as async await bool boolean break case catch char class const continue def default defer delete do double dyn elif else enum except export extends extern false final finally float fn for foreach from func function get go if impl implements import in int interface internal is lambda let long loop match mod move mut namespace new nil None not null object or override package params private protected pub public raise readonly record ref return sealed select self Self set short static string struct super switch this throw trait true True try type typeof uint undefined unsafe use using var virtual void where while with yield False " +
    "SELECT FROM WHERE INSERT INTO UPDATE DELETE JOIN ORDER BY AND OR VALUES").split(" "));
  const COM_CERQUILHA = /\.(py|ya?ml|toml|sh|ps1|rb|tf|env)$|dockerfile/i;
  /** Comentário, texto, número e palavra da linguagem. É uma ajuda de leitura, e não um analisador. */
  function colorir(linha, arquivo, palavras) {
    const comentario = COM_CERQUILHA.test(arquivo) ? "(?:^|\\s)#.*" : /\.sql$/i.test(arquivo) ? "--.*" : "\\/\\/.*|\\/\\*.*?(?:\\*\\/|$)|^\\s*\\*\\s.*";
    // Em Rust, a aspa simples também abre um tempo de vida: só vale para um caractere.
    const simplesAspas = /\.rs$/i.test(arquivo) ? "'(?:\\\\.|[^'\\\\])'" : "'(?:\\\\.|[^'\\\\])*'";
    const re = new RegExp(`(?<t>"(?:\\\\.|[^"\\\\])*"|${simplesAspas}|\`(?:\\\\.|[^\`\\\\])*\`)|(?<c>${comentario})|(?<n>\\b\\d[\\w.]*)|(?<p>[A-Za-z_]\\w*)`, "g");
    const saida = [];
    let fim = 0;
    let solto = "";
    const soltar = () => { if (solto) saida.push(realcar(solto, palavras)); solto = ""; };
    for (const m of linha.matchAll(re)) {
      solto += linha.slice(fim, m.index);
      fim = m.index + m[0].length;
      const classe = m.groups.t ? "c-texto" : m.groups.c ? "c-comentario" : m.groups.n ? "c-numero" : PALAVRAS.has(m[0]) ? "c-palavra" : "";
      if (!classe) { solto += m[0]; continue; }
      soltar();
      saida.push(h("span", { class: classe }, realcar(m[0], palavras)));
    }
    solto += linha.slice(fim);
    soltar();
    return saida;
  }

  /** Compara versões número a número: 13.0.1 é maior que 9.0.0. */
  function versao(a, b) {
    const [x, y] = [a, b].map((v) => v.split(/[.+-]/).map((n) => parseInt(n, 10) || 0));
    for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0);
    return 0;
  }
  /** Os avisos por pacote, com a versão que resolve todos (nenhuma, se um deles não tem correção). */
  function porPacote(itens) {
    const grupos = new Map();
    for (const x of itens.filter((x) => x.pacote)) {
      const g = grupos.get(x.chavePacote) ?? { nome: x.pacote.nome, versao: x.pacote.versao, itens: [], ate: "0" };
      g.itens.push(x);
      g.ate = g.ate && x.pacote.corrigida ? (versao(x.pacote.corrigida, g.ate) > 0 ? x.pacote.corrigida : g.ate) : null;
      grupos.set(x.chavePacote, g);
    }
    return grupos;
  }
  const pesoDo = (x) => (x.severidade ? GRAUS.indexOf(x.severidade) : GRAUS.length);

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

  /** Dá a cada item a pasta dele, no nível mais fundo que ainda cabe numa lista curta. */
  function pastas(itens) {
    const MUITAS = 12;
    // Com vários projetos, o primeiro nível é o projeto.
    const partes = (x) => [...(x.doProjeto ? [x.doProjeto] : []), ...x.arquivo.split("/").slice(0, -1)];
    const ate = (n) => itens.map((x) => partes(x).slice(0, n).join("/") || ".");
    let melhor = ate(1);
    for (let n = 2; n <= 6; n++) {
      const tentativa = ate(n);
      if (new Set(tentativa).size > MUITAS) break;
      melhor = tentativa;
    }
    itens.forEach((x, i) => { x.pasta = melhor[i]; });
    return [...new Set(melhor)].sort();
  }

  document.addEventListener("keydown", (e) => {
    const relatorio = document.querySelector(".relatorio");
    if (!relatorio || e.ctrlKey || e.metaKey || e.altKey || e.target.closest("input, select, textarea, dialog")) return;
    if (e.key === "/") {
      e.preventDefault();
      relatorio.querySelector("input[type=search]").focus();
    } else if (relatorio.classList.contains("pagina-inteira") && ["ArrowDown", "ArrowUp", "j", "k"].includes(e.key)) {
      if (relatorio.andar(e.key === "ArrowDown" || e.key === "j" ? 1 : -1)) e.preventDefault();
    }
  });

  return (dados, acoes) => {
    const t = (chave, troca = {}) => Object.entries(troca).reduce((s, [k, v]) => s.replace(`{${k}}`, v), dados.textos[chave] ?? chave);
    const data = (d) => {
      const x = new Date(d.length === 10 ? `${d}T00:00` : d);
      const formato = { day: "numeric", month: "short", year: "numeric" };
      try { return x.toLocaleDateString(dados.idioma, formato); } catch { return x.toLocaleDateString(undefined, formato); }
    };
    const nomeDe = (id) => dados.especialistas[id] ?? "";
    const nomeDaClasse = (x) => dados.classes?.[x.classe] ?? "";
    const comNome = (x) => [x.classe, nomeDaClasse(x)].filter(Boolean).join(": ");
    const lugar = (x) => (x.linha ? `${x.arquivo}:${x.linha}` : x.arquivo);

    // ---------- os itens, prontos para procurar ----------
    const projetos = dados.projetos ?? [];
    const projetoDe = (x) => projetos[x.projeto];
    const itens = dados.itens.map((x) => ({ ...x, doProjeto: projetos[x.projeto]?.nome ?? "" }));
    const todasAsPastas = pastas(itens);
    for (const [i, x] of itens.entries()) {
      x.chave = `${projetos.length ? `${x.projeto}-` : ""}${x.id || `sumiu-${i}`}`;
      x.chavePacote = x.pacote ? `${x.pacote.nome} ${x.pacote.versao}` : "";
      x.aba = x.estado === "corrigido" || x.estado === "sumiu" ? "resolvido" : x.estado;
      // O recuo que todas as linhas têm só empurra o código para fora da vista.
      const recuo = Math.min(...(x.codigo ?? []).filter(([, l]) => l.trim()).map(([, l]) => /^\s*/.exec(l)[0].length));
      if (recuo > 0 && recuo < Infinity) x.codigo = x.codigo.map(([n, l]) => [n, l.slice(recuo)]);
      if (x.tipo === "segredo") x.titulo = nomeDaClasse(x) || x.titulo;
      if (x.pacote) x.titulo = `${x.pacote.nome} ${x.pacote.versao}: ${x.titulo}`;
      // O que aparece com o item fechado, e depois o que só aparece aberto, com o nome do campo.
      x.visivel = [x.id, x.doProjeto, x.titulo, lugar(x), x.classe, nomeDaClasse(x), nomeDe(x.especialista)].join(" ");
      x.campos = [
        ["cenario", x.cenario], ["recomendacao", x.recomendacao], ["codigo_rotulo", (x.codigo ?? []).map(([, l]) => l.trim()).join(" ")],
        ["caminho", (x.caminho ?? []).map((p) => `${p.local} ${p.texto ?? ""}`).join(" ")],
        ["outros_nomes", x.pacote?.outros.join(", ")], ["evidencia", (x.votos ?? []).map((v) => v.evidencia).join(" ")],
        ["origem", [x.simbolo, x.origem, x.commit, x.aceite?.motivo].filter(Boolean).join(" ")],
      ].filter(([, v]) => v);
      x.palheiro = simples([x.visivel, ...x.campos.map(([, v]) => v)].join(" "));
    }

    // ---------- filtros ----------
    const ORDENS = ["por_severidade", "por_projeto", "por_arquivo", "por_pasta", "por_especialista", "por_pacote", "por_data"].filter((o) =>
      o === "por_projeto" ? projetos.length > 1 : o === "por_pacote" ? itens.some((x) => x.pacote) : o === "por_especialista" ? itens.some((x) => x.especialista) : o === "por_pasta" ? todasAsPastas.length > 1 : true);
    const PADRAO = { ...VAZIO, aba: "aberto", ordem: "por_severidade" };
    let f = { ...PADRAO };
    let limite = POR_VEZ;
    let palavras = [];
    const abertos = new Set();
    /** O item no painel ao lado, e se há espaço para ele. */
    let atual = null;
    let ladoALado = false;
    let imprimindo = false;
    const testes = {
      aba: (x) => f.aba === "todos" || x.aba === f.aba,
      graus: (x) => !f.graus.length || f.graus.includes(x.severidade),
      tipos: (x) => !f.tipos.length || f.tipos.includes(x.tipo),
      projeto: (x) => !f.projeto || x.doProjeto === f.projeto,
      especialista: (x) => !f.especialista || x.especialista === f.especialista,
      pasta: (x) => !f.pasta || x.pasta === f.pasta,
      novos: (x) => !f.novos || x.novo,
      busca: (x) => palavras.every((p) => x.palheiro.includes(p)),
    };
    /** Quantos ficam se só este filtro mudar: o número do botão é o que o clique mostra. */
    const conta = (faceta, teste) => itens.filter((x) => teste(x) && Object.entries(testes).every(([nome, ok]) => nome === faceta || ok(x))).length;
    const pacotes = porPacote(itens.filter((x) => x.aba === "aberto"));
    const comAlvo = (g) => `${g.nome} ${g.versao}${g.ate ? ` → ${g.ate}` : ""}`;
    /** O título do grupo de um item, nas ordens que agrupam. */
    const GRUPOS = {
      por_projeto: (x) => x.doProjeto,
      por_arquivo: (x) => [x.doProjeto, x.arquivo].filter(Boolean).join(": "),
      por_pasta: (x) => (x.pasta === "." ? t("raiz") : x.pasta),
      por_especialista: (x) => nomeDe(x.especialista) || (x.tipo === "codigo" ? t("sem_especialista") : t(x.tipo)),
      por_pacote: (x) => (x.pacote ? (pacotes.has(x.chavePacote) ? comAlvo(pacotes.get(x.chavePacote)) : x.chavePacote) : t(x.tipo)),
    };
    const filtrados = () => {
      const grave = (a, b) => pesoDo(a) - pesoDo(b) || (b.novo ?? false) - (a.novo ?? false);
      const passam = itens.filter((x) => Object.values(testes).every((ok) => ok(x)));
      if (f.ordem === "por_data") return passam.sort((a, b) => (b.novo ?? false) - (a.novo ?? false) || (b.desde ?? "").localeCompare(a.desde ?? "") || grave(a, b));
      const grupo = GRUPOS[f.ordem];
      if (!grupo) return passam.sort(grave);
      // O grupo com o item mais grave vem primeiro; dentro dele, idem.
      const pior = new Map();
      for (const x of passam) pior.set(grupo(x), Math.min(pior.get(grupo(x)) ?? 9, pesoDo(x)));
      return passam.sort((a, b) => pior.get(grupo(a)) - pior.get(grupo(b)) || grupo(a).localeCompare(grupo(b)) || grave(a, b) || (a.linha ?? 0) - (b.linha ?? 0));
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
      if (x.doProjeto) linhas.splice(2, 0, `- **${t("projeto")}**: ${md(x.doProjeto)}`);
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

    /** `arquivo:linha`, que abre no editor quando dá. */
    function passo(local, x) {
      const m = /^(.+):(\d+)$/.exec(local);
      return (m && acoes.codigo(m[1], Number(m[2]), local, "fora mono quebra", projetoDe(x))) || h("span", { class: "mono quebra" }, local);
    }

    function corpo(x) {
      const cwe = /^CWE-(\d+)$/.exec(x.classe ?? "");
      const url = cwe ? `https://cwe.mitre.org/data/definitions/${cwe[1]}.html` : x.pacote && `https://osv.dev/vulnerability/${encodeURIComponent(x.classe)}`;
      const fatos = [
        x.classe && x.tipo !== "segredo" && (url ? acoes.link(comNome(x), url) : x.classe),
        x.simbolo && h("span", { class: "mono" }, realcar(x.simbolo, palavras)),
        x.desde && t("visto_desde", { d: data(x.desde) }),
        x.origem && `${t("origem")}: ${x.origem}`,
        x.commit && t("no_commit", { c: x.commit.slice(0, 12) }),
        x.pacote?.dev && t("so_dev"), x.pacote && !x.pacote.com_nota && t("sem_nota"),
      ].filter(Boolean);
      const doPacote = pacotes.get(x.chavePacote);
      const voto = { confirma: "erro", refuta: "ok", incerto: "aviso" };
      return h("div", { class: "corpo" },
        h("div", { class: "meta" }, fatos.map((v) => h("span", {}, v))),
        x.aceite && h("p", { class: "recado" }, h("strong", {}, `${t("aceito_ate", { d: data(x.aceite.ate), p: x.aceite.por || "?" })}. `), x.aceite.motivo),
        x.estado === "inconclusivo" && h("p", { class: "recado" }, t("nota_inconclusivos")),
        x.estado === "rejeitado" && h("p", { class: "recado" }, t("nota_rejeitados")),
        x.cenario && parte(t("cenario"), h("p", {}, realcar(x.cenario, palavras))),
        x.codigo?.length > 0 && parte(t("codigo_rotulo"), h("pre", { class: "trecho" }, x.codigo.map(([n, texto]) =>
          h("span", { class: n === x.linha ? "marcada" : "" }, h("i", {}, String(n)), h("b", {}, texto ? colorir(texto, x.arquivo, palavras) : " "))))),
        x.trecho && parte(t("codigo_rotulo"), h("pre", { class: "trecho" }, h("span", {}, h("i", {}), h("b", {}, x.trecho))), h("p", { class: "pequeno-texto" }, t("trecho_antigo"))),
        x.caminho?.length > 0 && parte(t("caminho"), h("ol", {}, x.caminho.map((p) =>
          h("li", {}, passo(p.local, x), p.texto && h("code", {}, colorir(p.texto, p.local.replace(/:\d+$/, ""), palavras)))))),
        x.pacote && parte(t("pacote"), h("dl", {},
          h("dt", {}, t("atual")), h("dd", {}, x.pacote.versao),
          h("dt", {}, t("corrigida")), h("dd", {}, x.pacote.corrigida ?? t("sem_correcao")),
          doPacote?.ate && doPacote.itens.length > 1 && [h("dt", {}, t("resolve_todos", { n: doPacote.itens.length })), h("dd", {}, doPacote.ate)],
          x.pacote.outros.length > 0 && [h("dt", {}, t("outros_nomes")), h("dd", {}, realcar(x.pacote.outros.join(", "), palavras))])),
        x.acesso && x.impacto && parte(t("por_que"), h("dl", {},
          h("dt", {}, t("quem_ataca")), h("dd", {}, t(x.acesso)), h("dt", {}, t("o_que_consegue")), h("dd", {}, t(x.impacto)))),
        x.recomendacao && parte(t("recomendacao"), h("p", {}, realcar(x.recomendacao, palavras))),
        x.tipo === "segredo" && x.id && h("p", {}, t("nota_segredos")),
        x.pacote && h("p", { class: "pequeno-texto" }, t("nota_dependencias")),
        x.votos?.length > 0 && parte(t("votos"), h("ul", { class: "votos" }, x.votos.map((v) =>
          h("li", {}, h("strong", {}, t(v.angulo)), selo(t(v.voto), voto[v.voto]),
            h("span", { class: "quebra" }, realcar(v.evidencia, palavras), v.era && ` (${t(v.era)}: ${t("sem_linha")})`))))),
        h("div", { class: "botoes" },
          x.aba !== "resolvido" && acoes.codigo(x.arquivo, x.linha ?? 1, t("abrir_codigo"), undefined, projetoDe(x)),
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

    function resumoDoItem(x) {
      const meta = [x.doProjeto && h("strong", {}, realcar(x.doProjeto, palavras)), h("span", { class: "mono quebra" }, realcar(lugar(x), palavras)),
        x.classe && x.tipo !== "segredo" && realcar(nomeDaClasse(x) || x.classe, palavras),
        x.pacote?.corrigida && `${t("corrigida")} ${x.pacote.corrigida}`, x.especialista && realcar(nomeDe(x.especialista), palavras),
        x.aba === "resolvido" && t(x.estado === "corrigido" ? "corrigido" : "nao_reapareceu"),
        f.aba === "todos" && x.aba !== "aberto" && x.aba !== "resolvido" && t(x.aba)].filter(Boolean);
      return [nota(x.severidade),
        h("span", { class: "nome" }, h("span", { class: "titulo" }, x.id && h("span", { class: "id" }, x.id), realcar(x.titulo, palavras)),
          h("span", { class: "meta" }, meta.map((m) => h("span", {}, m))), pista(x)),
        x.novo && selo(t("novo"), "destaque")];
    }

    function linhaDoItem(x) {
      // Lado a lado, a linha só escolhe o que o painel mostra.
      if (ladoALado) {
        return h("button", { type: "button", class: `item linha-item ${x === atual ? "atual" : ""}`, "aria-current": x === atual ? "true" : null, "data-chave": x.chave, onclick: () => escolher(x) }, resumoDoItem(x));
      }
      const encher = (d) => { if (d.children.length === 1) d.append(corpo(x)); };
      const d = h("details", {
        class: "item", open: abertos.has(x),
        ontoggle: (e) => { if (e.target.open) { abertos.add(x); encher(e.target); } else abertos.delete(x); },
      }, h("summary", {}, resumoDoItem(x)));
      if (abertos.has(x)) encher(d);
      return d;
    }

    // ---------- lado a lado ----------
    function escolher(x) {
      atual = x;
      for (const l of partes.itens.querySelectorAll(".linha-item")) {
        const este = l.dataset.chave === x.chave;
        l.classList.toggle("atual", este);
        l.toggleAttribute("aria-current", este);
      }
      desenharPainel();
      guardar();
    }
    function desenharPainel() {
      partes.painel.hidden = !ladoALado || !atual;
      if (partes.painel.hidden) return partes.painel.replaceChildren();
      partes.painel.replaceChildren(h("header", {}, h("div", { class: "botoes" }, nota(atual.severidade), atual.novo && selo(t("novo"), "destaque"), atual.id && h("span", { class: "id" }, atual.id)),
        h("h2", {}, realcar(atual.titulo, palavras)), h("div", { class: "meta" }, atual.doProjeto && h("strong", {}, realcar(atual.doProjeto, palavras)), passo(lugar(atual), atual))), corpo(atual));
      partes.painel.scrollTop = 0;
    }
    /** Vai para o próximo item ou o anterior. Devolve se havia para onde ir. */
    function andar(passos) {
      if (!ladoALado) return false;
      const linhas = [...partes.itens.querySelectorAll(".linha-item")];
      const i = linhas.findIndex((l) => l.dataset.chave === atual?.chave);
      const l = linhas[Math.min(Math.max(i + passos, 0), linhas.length - 1)];
      if (!l) return false;
      escolher(itens.find((x) => x.chave === l.dataset.chave));
      l.focus({ preventScroll: true });
      l.scrollIntoView({ block: "nearest" });
      return true;
    }

    // ---------- os filtros no endereço: recarregar ou mandar o link mantém a vista ----------
    function guardar() {
      if (!acoes.pagina) return;
      const p = new URLSearchParams();
      for (const [k, v] of Object.entries(f)) if (String(v) !== String(PADRAO[k])) p.set(k, String(v));
      if (atual && ladoALado) p.set("item", atual.chave);
      // Numa pré-visualização isolada (chat, e-mail), o navegador não deixa mexer no endereço.
      try { history.replaceState(null, "", `#${p}`); } catch { /* o relatório funciona igual, só não guarda a vista */ }
    }
    function doEndereco() {
      const p = new URLSearchParams(location.hash.slice(1));
      const um = (k, valores) => (valores.includes(p.get(k)) ? p.get(k) : PADRAO[k]);
      const varios = (k, valores) => (p.get(k) ?? "").split(",").filter((v) => valores.includes(v));
      atual = itens.find((x) => x.chave === p.get("item")) ?? null;
      procurar.value = p.get("busca") ?? "";
      return {
        busca: procurar.value, aba: um("aba", ABAS), ordem: um("ordem", ORDENS), graus: varios("graus", GRAUS), tipos: varios("tipos", TIPOS),
        projeto: um("projeto", projetos.map((p) => p.nome)), especialista: um("especialista", itens.map((x) => x.especialista)), pasta: um("pasta", todasAsPastas), novos: p.get("novos") === "true",
      };
    }

    // ---------- planilha ----------
    function csv() {
      const sep = dados.textos.novo === "new" ? "," : ";"; // o Excel em português e em espanhol separa por ponto e vírgula
      // Um texto que começa com = + - @ viraria fórmula ao abrir a planilha.
      const celula = (v) => { const s = String(v ?? "").replace(/\s+/g, " "); return `"${(/^[=+\-@]/.test(s) ? `'${s}` : s).replace(/"/g, '""')}"`; };
      const colunas = [
        ["id", (x) => x.id], ...(projetos.length ? [[t("projeto"), (x) => x.doProjeto]] : []), [t("situacao"), (x) => t(x.aba)], [t("severidade"), (x) => (x.severidade ? t(x.severidade) : "")], [t("novo"), (x) => t(x.novo ? "sim" : "nao")],
        [t("tipo"), (x) => t(x.tipo)], [t("resumo"), (x) => x.titulo], [t("local"), lugar], ["CWE / OSV", comNome],
        [t("especialista"), (x) => nomeDe(x.especialista)], [t("corrigida"), (x) => x.pacote?.corrigida], [t("cenario"), (x) => x.cenario], [t("recomendacao"), (x) => x.recomendacao],
      ];
      return [colunas.map(([n]) => celula(n)), ...filtrados().map((x) => colunas.map(([, v]) => celula(v(x))))].map((l) => l.join(sep)).join("\r\n");
    }
    function baixar() {
      const url = URL.createObjectURL(new Blob(["\ufeff", csv()], { type: "text/csv;charset=utf-8" }));
      h("a", { href: url, download: `${dados.nome || "sentinela"}-${dados.inicio.slice(0, 10)}.csv` }).click();
      setTimeout(() => URL.revokeObjectURL(url), 10000);
    }

    // ---------- a tela ----------
    const partes = Object.fromEntries(["abas", "graus", "filtros", "contagem", "itens", "painel"].map((n) => [n, h("div", { class: `r-${n}` })]));
    partes.painel.tabIndex = -1;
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
      const escolha = (nome, todos, valores, texto, valor = (x) => x[nome]) => valores.length > 1 && lista(f[nome], (v) => mudar({ [nome]: v }),
        [opcao("", t(todos)), valores.map((v) => opcao(v, `${texto(v)} (${conta(nome, (x) => valor(x) === v)})`))], { "aria-label": t(nome), "data-chave": nome });
      const tipos = TIPOS.filter((n) => itens.some((x) => x.tipo === n));
      partes.filtros.replaceChildren(...[
        tipos.length > 1 && h("div", { class: "fichas", role: "group", "aria-label": t("tipo") }, tipos.map((n) =>
          apertar(`tipo-${n}`, f.tipos.includes(n), () => alternar("tipos", n), "ficha", t(n), " ", h("small", {}, String(conta("tipos", (x) => x.tipo === n)))))),
        escolha("projeto", "todos_projetos", projetos.map((p) => p.nome), (v) => v, (x) => x.doProjeto),
        escolha("especialista", "todos_especialistas", comEspecialista, nomeDe),
        // Quando não coube descer além do projeto, este filtro repetiria o de cima.
        todasAsPastas.some((v) => !projetos.some((p) => p.nome === v)) && escolha("pasta", "todas_pastas", todasAsPastas, (v) => (v === "." ? t("raiz") : v)),
        itens.some((x) => x.novo) && marcar(`${t("so_novos")} (${conta("novos", (x) => x.novo)})`, f.novos, (v) => mudar({ novos: v }), { "data-chave": "novos" }),
      ].filter(Boolean));

      const ordens = ORDENS.map((o) => opcao(o, t(o)));
      const limpar = () => { procurar.value = ""; mudar(VAZIO); procurar.focus(); };
      partes.contagem.replaceChildren(h("span", { role: "status" }, t("contagem", { n: achados.length, total: daAba.length })),
        ...[filtrando() && botao(t("limpar"), limpar, "link"),
          achados.length > 0 && botaoDeCopiar("copiar_lista", () => `${achados.map((x) =>
            `- [ ] **${x.severidade ? t(x.severidade) : "?"}** ${[x.id, md(x.titulo)].filter(Boolean).join(" ")} (\`${lugar(x)}\`)`).join("\n")}\n`, "link"),
          acoes.pagina && achados.length > 0 && botao(t("exportar"), baixar, "link"),
          ladoALado && h("span", { class: "teclas" }, t("teclas"))].filter(Boolean),
        lista(f.ordem, (v) => mudar({ ordem: v }), ordens, { "aria-label": t("ordem"), "data-chave": "ordem" }));

      const resto = achados.length - limite;
      const vazio = () => h("p", { class: "nada" }, t(!daAba.length && f.aba === "aberto" ? (dados.com_ia ? "nada_aberto" : "sem_ia") : "nada_no_filtro"));
      if (!achados.includes(atual)) atual = achados[0] ?? null;
      const grupo = GRUPOS[f.ordem];
      const nos = [];
      let ultimo = null;
      for (const x of achados.slice(0, limite)) {
        const g = grupo?.(x);
        if (g !== undefined && g !== ultimo) nos.push(h("h3", { class: "grupo quebra" }, g, " ", h("small", {}, String(achados.filter((y) => grupo(y) === g).length))));
        ultimo = g;
        nos.push(linhaDoItem(x));
      }
      if (!achados.length) nos.push(vazio());
      if (resto > 0) nos.push(botao(t("mostrar_mais", { n: Math.min(resto, POR_VEZ) }), () => { limite += POR_VEZ; desenhar(); }, "secundario mais", { "data-chave": "mais" }));
      partes.itens.replaceChildren(...nos);
      partes.lado.classList.toggle("dois", ladoALado && achados.length > 0);
      desenharPainel();
      guardar();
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

    partes.lado = h("div", { class: "r-lado" }, partes.itens, partes.painel);
    const barra = h("div", { class: "r-barra" }, procurar, partes.filtros, partes.contagem);
    const abertosAgora = itens.filter((x) => x.aba === "aberto");
    const raiz = h("div", { class: `relatorio ${acoes.pagina ? "pagina-inteira" : ""}` },
      acoes.pagina
        ? montarPanorama({ dados, t, data, itens: abertosAgora, pacotes, comAlvo, graus: partes.graus, vizinho: acoes.vizinho, dele: acoes.dele, filtrar: (novo) => { procurar.value = novo.busca ?? ""; mudar({ ...PADRAO, ...novo }); } })
        : [partes.abas, partes.graus],
      acoes.pagina && partes.abas, barra, partes.lado, cobertura());
    raiz.andar = andar;
    // Com espaço para as duas colunas, a leitura é lado a lado.
    const medir = () => { ladoALado = (raiz.clientWidth || (acoes.pagina ? innerWidth - 80 : 0)) >= 1000 && !imprimindo; };
    new ResizeObserver(() => { const antes = ladoALado; medir(); if (ladoALado !== antes) desenhar(); }).observe(raiz);
    // O painel fica logo abaixo da barra, que muda de altura com os filtros.
    new ResizeObserver(() => raiz.style.setProperty("--barra", `${barra.offsetHeight}px`)).observe(barra);
    medir();
    if (acoes.pagina) {
      addEventListener("hashchange", () => mudar(doEndereco()));
      // Para imprimir: tudo o que passou no filtro, aberto e numa coluna só.
      addEventListener("beforeprint", () => { imprimindo = true; medir(); limite = Infinity; filtrados().forEach((x) => abertos.add(x)); desenhar(); });
      addEventListener("afterprint", () => { imprimindo = false; medir(); limite = POR_VEZ; abertos.clear(); desenhar(); });
      mudar(doEndereco());
    } else {
      desenhar();
    }
    return raiz;
  };
})();
