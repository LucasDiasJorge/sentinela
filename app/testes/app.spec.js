const { test, expect, relatorio, job, lote, andando, naFila, estado, em, pedidos, mudar } = require("./app");

const lugar = (page) => page.locator(".lugar");
const barra = (page, i) => page.locator(".navegar button").nth(i);
const comLote = () => estado(lote("L1", [
  job("feito"), andando("boleto-api", "procurando", 4, 18, 0.283), andando("portal", "contestando", 7, 9, 0.937), naFila("legado"),
]));

test("o progresso geral e o de cada projeto", async ({ abrir }) => {
  const page = await abrir(comLote());
  // (1 + 0,283 + 0,937 + 0) / 4
  await expect(page.locator(".pilula")).toHaveText("Rodando: Tax (2), 55%");
  await page.locator("tr.abre").first().click();
  await expect(page.locator(".cartao .progresso").first()).toContainText("Progresso geral55%");
  await expect(page.locator("tr", { hasText: "boleto-api" }).locator(".progresso")).toHaveText("Procurando falhas: 4 de 1828%");
  await expect(page.getByRole("progressbar", { name: "Contestando achados: 7 de 9" })).toHaveAttribute("aria-valuenow", "93");
  await expect(page.locator("tr", { hasText: "legado" }).locator(".progresso")).toHaveCount(0);
});

test("a velocidade muda na hora", async ({ abrir }) => {
  const page = await abrir(comLote());
  await page.locator("tr.abre").first().click();
  await page.getByRole("button", { name: "Rápida" }).click();
  await page.getByRole("button", { name: "Mais: Agentes ao mesmo tempo" }).click();
  expect(await pedidos(page, "mudar_ritmo")).toEqual([{ ritmo: { projetos: 5, agentes: 12 } }, { ritmo: { projetos: 3, agentes: 7 } }]);
});

test("continuar um lote conta o que parou e o que ficou incompleto", async ({ abrir }) => {
  const page = await abrir(estado(lote("L1", [job("feito"), job("metade", { incompleto: true }), job("parado", { estado: "parado", resumo: null, relatorio: null }), job("falhou", { estado: "falhou", resumo: null, erro: "sem login" })])));
  await expect(page.locator("tr.abre").first()).toContainText("Incompleto");
  await page.locator("tr.abre").first().click();
  await page.getByRole("button", { name: "Rodar os 3 que faltam" }).click();
  expect(await pedidos(page, "retomar")).toEqual([{ id: "L1" }]);
  await page.getByRole("button", { name: "metade", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Incompleto" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Completar" })).toBeVisible();
});

test.describe("voltar e avançar", () => {
  test("botões, teclado e mouse, até o fim de cada lado", async ({ abrir }) => {
    const page = await abrir(estado([job("notas-api")]));
    await expect(barra(page, 0)).toBeDisabled();
    await page.getByRole("button", { name: "Ajustes" }).click();
    await page.getByRole("navigation").getByRole("button", { name: "Agendamentos" }).click();
    await page.keyboard.press("Alt+ArrowLeft");
    await expect(lugar(page)).toHaveText("Ajustes");
    await barra(page, 0).click();
    await expect(lugar(page)).toHaveText("Jobs");
    await expect(barra(page, 0)).toBeDisabled();
    const mouse = await page.context().newCDPSession(page);
    const apertar = async (button, buttons) => {
      for (const type of ["mousePressed", "mouseReleased"]) await mouse.send("Input.dispatchMouseEvent", { type, x: 600, y: 400, button, buttons, clickCount: 1 });
    };
    await apertar("forward", 16);
    await expect(lugar(page)).toHaveText("Ajustes");
    await apertar("back", 8);
    await expect(lugar(page)).toHaveText("Jobs");
  });

  test("setas soltas não navegam", async ({ abrir }) => {
    const page = await abrir(estado([job("notas-api")]));
    await page.getByRole("button", { name: "Ajustes" }).click();
    for (const tecla of ["ArrowLeft", "ArrowRight", "ArrowDown", "Escape"]) await page.keyboard.press(tecla);
    await expect(lugar(page)).toHaveText("Ajustes");
  });

  test("o relatório e o formulário voltam como estavam", async ({ abrir }) => {
    const page = await abrir(estado([job("notas-api")]), { relatorio: relatorio("pequeno") });
    await page.locator("tr.abre").click();
    await page.getByRole("searchbox").fill("consulta 2");
    await page.locator(".item summary").first().click();
    await page.getByRole("button", { name: "Novo agendamento" }).click();
    await page.getByLabel("Nome").fill("Meio escrito");
    await page.keyboard.press("Alt+ArrowLeft");
    await expect(page.getByRole("searchbox")).toHaveValue("consulta 2");
    await expect(page.locator(".item[open]")).toHaveCount(1);
    await page.keyboard.press("Alt+ArrowRight");
    await expect(page.getByLabel("Nome")).toHaveValue("Meio escrito");
  });

  test("um job apagado sai da trilha", async ({ abrir }) => {
    const page = await abrir(estado([job("notas-api")]), { relatorio: relatorio("pequeno") });
    await page.getByRole("button", { name: "Ajustes" }).click();
    await page.getByRole("navigation").getByRole("button", { name: "Jobs" }).click();
    await page.locator("tr.abre").click();
    await page.evaluate(() => { window.simulado.estado.jobs = []; });
    await page.getByRole("button", { name: "Apagar do histórico" }).click();
    await expect(lugar(page)).toHaveText("Jobs");
    await page.keyboard.press("Alt+ArrowLeft");
    await expect(lugar(page)).toHaveText("Ajustes");
  });
});

test.describe("a tela se refaz enquanto os jobs andam", () => {
  test("sem roubar o foco, nem passar o foco para o botão Parar", async ({ abrir }) => {
    const page = await abrir(comLote());
    const linha = page.locator("tr.abre .titulo").first();
    await linha.focus();
    await mudar(page, { ...comLote(), versao: "1.0.1" });
    await expect(page.locator(".lateral-versao")).toHaveText("v1.0.1");
    await expect(linha).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("button", { name: "Parar tudo" })).toBeVisible();
    await page.keyboard.press("Enter");
    expect(await pedidos(page, "parar")).toEqual([]);
  });

  test("sem perder um clique lento", async ({ abrir }) => {
    const page = await abrir(comLote());
    await page.locator("tr.abre .titulo").first().hover();
    await page.mouse.down();
    await mudar(page, comLote());
    await page.waitForTimeout(300);
    await page.mouse.up();
    await expect(lugar(page)).toContainText("Tax");
  });

  test("sem mexer em quem lê um relatório ou escreve num formulário", async ({ abrir }) => {
    const e = () => estado([andando("portal", "mapeando", 0, 1, 0.05), job("notas-api")]);
    const page = await abrir(e(), { relatorio: relatorio("pequeno") });
    await page.locator("tr.abre", { hasText: "notas-api" }).click();
    await page.locator(".item summary").first().click();
    await mudar(page, { ...e(), versao: "1.0.1" });
    await expect(page.locator(".lateral-versao")).toHaveText("v1.0.1");
    await expect(page.locator(".item[open]")).toHaveCount(1);
    await page.getByRole("button", { name: "Novo agendamento" }).click();
    await page.getByLabel("Nome").fill("Abc");
    await mudar(page, e());
    await expect(page.locator(".lateral-versao")).toHaveText("v1.0.0");
    await expect(page.getByLabel("Nome")).toHaveValue("Abc");
  });
});

test("o formulário salva o que mostra e mostra o erro do app", async ({ abrir }) => {
  const page = await abrir(estado(), { escolher_pastas: ["C:\\p\\um", "C:\\p\\dois"], salvar_agenda: { erro: "a pasta não existe" } });
  await page.getByRole("button", { name: "Novo agendamento" }).first().click();
  await page.getByLabel("Nome").fill("Tudo");
  await page.getByRole("button", { name: "Adicionar pastas" }).click();
  await expect(page.getByText("Até 7 chamadas ao modelo por projeto")).toContainText("14 no total");
  await page.getByRole("button", { name: "Salvar" }).click();
  await expect(page.getByRole("alert")).toHaveText("a pasta não existe");
  await page.evaluate(() => { window.simulado.respostas.salvar_agenda = null; });
  await page.getByRole("button", { name: "Salvar" }).click();
  await expect(lugar(page)).toHaveText("Agendamentos");
  const { agenda } = (await pedidos(page, "salvar_agenda")).pop();
  expect([agenda.nome, agenda.tarefa.pasta, agenda.outras]).toEqual(["Tudo", "C:\\p\\um", ["C:\\p\\dois"]]);
});

test("ajustes: cópias, registro e nada do token na tela", async ({ abrir }) => {
  const page = await abrir(estado([], { com_token: true }));
  await page.getByRole("button", { name: "Ajustes" }).click();
  await page.getByLabel("Guardar uma cópia em Downloads").click();
  await page.getByRole("button", { name: "Abrir registro" }).click();
  expect(await pedidos(page, "copiar_relatorios")).toEqual([{ ligado: false }]);
  expect(await pedidos(page, "abrir_registro")).toHaveLength(1);
  await expect(page.locator("input[type=password]")).toHaveCount(0);
});

for (const [idioma, titulo] of [["en", "Settings"], ["es", "Ajustes"], ["de-DE", "Settings"]]) {
  test(`idioma ${idioma}: nenhum texto falta`, async ({ abrir }) => {
    const page = await abrir({ ...comLote(), idioma });
    await page.locator("tr.abre").first().click();
    await page.locator(".lateral-item", { hasText: titulo }).click();
    await expect(page.locator("h1")).toHaveText(titulo);
    await expect(page.locator("body")).not.toContainText("undefined");
  });
}

test("com histórico cheio a tela continua leve", async ({ abrir }) => {
  const cheio = estado([...comLote().jobs, ...Array.from({ length: 496 }, (_, i) => job(`p${i}`, { criado: em(-60 * i), inicio: em(-60 * i) }))]);
  const page = await abrir(cheio);
  const linhas = page.locator("tr.abre");
  await expect(linhas).toHaveCount(60);
  await page.getByRole("button", { name: "Mostrar mais antigos" }).click();
  await expect(linhas).toHaveCount(120);
  const ms = await page.evaluate(async () => {
    const t = performance.now();
    for (let i = 0; i < 10; i++) await atualizar();
    return (performance.now() - t) / 10;
  });
  console.log(`uma atualização com 500 jobs: ${ms.toFixed(0)} ms`);
  expect(ms).toBeLessThan(150);
});
