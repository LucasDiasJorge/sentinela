// Roda antes da primeira pintura. O Rust injeta `window.__APARENCIA__` ao criar a janela.
"use strict";
function aplicarAparencia({ tema, modo }) {
  const escuro = modo === "escuro" || (modo === "sistema" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.tema = tema;
  document.documentElement.dataset.modo = escuro ? "escuro" : "claro";
}
let aparencia = window.__APARENCIA__ ?? { tema: "minimo_plus", modo: "sistema" };
aplicarAparencia(aparencia);
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => aplicarAparencia(aparencia));
