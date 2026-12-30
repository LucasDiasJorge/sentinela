// O Chromium é o motor do WebView2, que mostra o app no Windows.
const { defineConfig } = require("@playwright/test");

module.exports = defineConfig({
  testDir: ".",
  globalSetup: "./preparar.js",
  forbidOnly: Boolean(process.env.CI),
  // Um teste que só passa na segunda vez está errado: nada de repetir.
  retries: 0,
  reporter: "list",
  use: { browserName: "chromium", viewport: { width: 1120, height: 740 }, locale: "pt-BR", timezoneId: "America/Sao_Paulo", colorScheme: "light" },
});
