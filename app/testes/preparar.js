// Os relatórios de exemplo saem do código Rust: se o formato mudar, o teste vê.
const { execFileSync } = require("node:child_process");
const { join } = require("node:path");

module.exports = () => {
  for (const [nome, itens] of [["pequeno", 12], ["grande", 5000]]) {
    execFileSync("cargo", ["run", "-q", "--locked", "-p", "sentinela-nucleo", "--example", "painel_de_exemplo", "--", join(__dirname, "gerado", nome), String(itens)],
      { cwd: join(__dirname, "..", ".."), stdio: "inherit" });
  }
};
