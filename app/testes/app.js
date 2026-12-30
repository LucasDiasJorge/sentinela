// Abre a interface de verdade com o lado Rust simulado.
const { test: base, expect } = require("@playwright/test");
const { readFileSync } = require("node:fs");
const { extname, join, normalize } = require("node:path");

const UI = join(__dirname, "..", "ui");
const CSP = JSON.parse(readFileSync(join(__dirname, "..", "tauri.conf.json"), "utf8")).app.security.csp;
const TIPOS = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const relatorio = (nome) => JSON.parse(readFileSync(join(__dirname, "gerado", nome, "dados.json"), "utf8"));

const AGORA = Date.parse("2026-12-30T10:00:00-03:00");
const em = (minutos) => new Date(AGORA + minutos * 60000).toISOString();
const RESUMO = { critical: 1, high: 2, medium: 0, low: 1, novos: 2, corrigidos: 0, aceitos: 0, inconclusivos: 0 };

const tarefa = (pasta, mais = {}) => ({
  pasta, modo: "scan", base: "", nivel: "normal", foco: "", especialistas: [], ia: true, reaproveitar: true, segredos: true, dependencias: true,
  motor: { provedor: "copilot", modelo: "", esforco: "" }, limite_minutos: 60, limite_usd: 0, ...mais,
});
const job = (id, mais = {}) => ({
  id, agenda: "a1", nome: "Tax", agendado: true, tarefa: tarefa(`C:\\projetos\\${id}`), estado: "concluido", criado: em(-60), inicio: em(-60), fim: em(-50),
  erro: null, resumo: RESUMO, gasto: { custo_usd: 0, tokens: 0, chamadas: 9 }, relatorio: "x", log: ["09:00:00 Contestando: defesa"], ...mais,
});
/** Do último para o primeiro, como o app manda. */
const lote = (id, jobs) => jobs.map((j) => ({ ...j, lote: id })).reverse();
const andando = (id, etapa, feitos, total, parte) => job(id, { estado: "rodando", fim: null, resumo: null, relatorio: null, inicio: em(-5), criado: em(-5), andamento: { etapa, feitos, total, parte } });
const naFila = (id) => job(id, { estado: "fila", inicio: null, fim: null, resumo: null, relatorio: null, criado: em(-5) });

const estado = (jobs = [], mais = {}) => ({
  config: {
    idioma: "auto", pausado: false, avisar: "novos", ritmo: { projetos: 3, agentes: 6 }, aparencia: { tema: "minimo_plus", modo: "claro" },
    atualizar_sozinho: true, copiar_relatorios: true, apresentado: true,
    agendas: [{ id: "a1", nome: "Tax", ativa: true, dias: [0, 1, 2, 3, 4], hora: "12:30", outras: [], tarefa: tarefa("C:\\projetos\\notas-api"), atendida: em(-600) }],
  },
  idioma: "pt-BR", jobs, proximas: [["a1", em(150)]], provedores: [["claude", true], ["copilot", true]], comandos: "sim", com_o_sistema: true, versao: "1.0.0",
  atualizacao: { tipo: "emdia", em: em(-10) }, com_token: false, pasta_dos_relatorios: "C:\\Users\\ana\\Downloads\\Sentinela",
  especialistas: [{ id: "autorizacao", nome: "Autorização e sessão" }, { id: "injecao", nome: "Injeção e entrada hostil" }, { id: "integracoes", nome: "Integrações e APIs" }],
  ...mais,
});

const test = base.extend({
  /** `abrir(estado, respostas)`: a página pronta. `respostas[comando]` é o que o Rust devolveria. */
  abrir: async ({ page }, usar) => {
    const erros = [];
    page.on("pageerror", (e) => erros.push(String(e)));
    page.on("console", (m) => m.type() === "error" && erros.push(m.text()));
    await page.route("http://app.teste/**", (r) => {
      const caminho = normalize(new URL(r.request().url()).pathname);
      if (caminho.includes("..")) return r.abort();
      try {
        return r.fulfill({ body: readFileSync(join(UI, caminho)), headers: { "content-type": `${TIPOS[extname(caminho)]}; charset=utf-8`, "content-security-policy": CSP } });
      } catch { return r.fulfill({ status: 404, body: "" }); }
    });
    await page.clock.setFixedTime(AGORA);
    await usar(async (inicial, respostas = {}) => {
      await page.addInitScript(([e, r]) => {
        window.__APARENCIA__ = e.config.aparencia;
        window.simulado = { estado: e, respostas: r, chamadas: [], avisar: () => {} };
        window.__TAURI__ = {
          core: { invoke: async (comando, dados) => {
            const s = window.simulado;
            s.chamadas.push([comando, dados]);
            if (comando === "estado") return structuredClone(s.estado);
            if (comando in s.respostas) {
              const x = s.respostas[comando];
              if (x?.erro) throw x.erro;
              return structuredClone(x);
            }
            return { log: ["09:00:00 Mapeando o repositório"], modelos: [], janela: false }[comando] ?? null;
          } },
          event: { listen: (_, f) => { window.simulado.avisar = f; } },
        };
      }, [inicial, respostas]);
      await page.goto("http://app.teste/index.html");
      await page.locator(".lateral-item").first().waitFor();
      return page;
    });
    expect(erros, "a tela não pode dar erro no console").toEqual([]);
  },
});
/** O que a tela pediu ao Rust com este comando. */
const pedidos = (page, comando) => page.evaluate((c) => window.simulado.chamadas.filter(([x]) => x === c).map(([, d]) => d), comando);
/** Muda o estado, como quando um job anda, e avisa a tela. */
const mudar = (page, novo) => page.evaluate((e) => { window.simulado.estado = e; window.simulado.avisar(); }, novo);

module.exports = { test, expect, relatorio, job, lote, andando, naFila, estado, em, pedidos, mudar };
