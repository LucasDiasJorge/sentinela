// O relatorio.html, como o usuário o abre: direto do disco.
const { test, expect } = require("@playwright/test");
const { join } = require("node:path");
const { pathToFileURL } = require("node:url");

const abrir = async (page, nome) => {
  const erros = [];
  page.on("pageerror", (e) => erros.push(String(e)));
  page.on("console", (m) => m.type() === "error" && erros.push(m.text()));
  page.on("dialog", () => erros.push("um texto do relatório virou código"));
  await page.goto(pathToFileURL(join(__dirname, "gerado", nome, "relatorio.html")).href);
  await page.locator(".r-barra").waitFor();
  return erros;
};

test("pesquisa, filtra e lembra no endereço", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  const erros = await abrir(page, "pequeno");
  await page.keyboard.press("/");
  await page.keyboard.type("Servico2.cs");
  await expect(page.locator(".item")).toHaveCount(1);
  await page.locator(".item summary").click();
  await expect(page.locator(".corpo")).toContainText("Filtre pelo cliente da sessão.");
  await page.reload();
  await expect(page.getByRole("searchbox")).toHaveValue("Servico2.cs");
  await expect(page.locator(".item")).toHaveCount(1);
  expect(erros).toEqual([]);
});

test("lado a lado em tela larga, e uma coluna na estreita", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const erros = await abrir(page, "pequeno");
  await page.locator(".linha-item").nth(1).click();
  const titulo = await page.locator(".linha-item").nth(1).innerText();
  await expect(page.locator(".r-painel h2")).toHaveText(new RegExp(/Consulta \d+/.exec(titulo)[0]));
  await page.setViewportSize({ width: 700, height: 900 });
  await expect(page.locator(".linha-item")).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(erros).toEqual([]);
});

test("cinco mil itens abrem e filtram rápido", async ({ page }) => {
  const inicio = Date.now();
  const erros = await abrir(page, "grande");
  const abriu = Date.now() - inicio;
  const filtrou = await page.evaluate(async () => {
    const busca = document.querySelector("input[type=search]");
    const t = performance.now();
    busca.value = "Servico4999";
    busca.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok)));
    return performance.now() - t;
  });
  console.log(`5000 itens: abriu em ${abriu} ms, filtrou em ${filtrou.toFixed(0)} ms`);
  await expect(page.locator(".r-barra")).toContainText("1 de");
  expect(abriu).toBeLessThan(5000);
  expect(filtrou).toBeLessThan(700);
  expect(erros).toEqual([]);
});
