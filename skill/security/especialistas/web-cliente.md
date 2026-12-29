---
nome: Navegador e interface web | Browser and web interface | Navegador e interfaz web
peso: 2
cobre: XSS, CSRF, CORS, armazenamento no navegador, mensagens entre janelas, apps Tauri e Electron
arquivos: (?i)\.(tsx|jsx|vue|svelte|cshtml|razor|html)$|tauri\.conf\.json$|manifest\.json$
codigo: (?i)innerHTML|dangerouslySetInnerHTML|v-html|Html\.Raw|MarkupString|bypassSecurityTrust|insertAdjacentHTML|postMessage|localStorage|AddCors|Access-Control-Allow|cors\(|NEXT_PUBLIC_|VITE_|use server|tauri::command|BrowserWindow|chrome\.runtime
---

# Navegador e interface web

Aqui o atacante escreve algo que **outra pessoa** abre, ou faz o navegador da vítima agir por ela.

## Perguntas que decidem

1. Quem grava o texto e quem o vê? Se só a própria pessoa vê, o impacto é outro.
2. Em que contexto o valor cai: texto, atributo, URL, script ou estilo? A proteção é diferente em cada um.
3. A autenticação vai por cookie? Só assim outro site consegue agir em nome da vítima.
4. A origem de uma mensagem ou requisição é comparada por igualdade ou por trecho?

## Onde costuma falhar

- **HTML cru**: `innerHTML`, `insertAdjacentHTML`, `dangerouslySetInnerHTML`, `v-html`, `Html.Raw`, `MarkupString`. Inclui Markdown convertido sem limpeza e mensagem de erro que ecoa a entrada.
- **URL**: `href` ou `src` com valor do usuário aceitando `javascript:`; redirecionamento depois do login para endereço de fora.
- **CORS**: origem refletida com credenciais; comparação por `endsWith` ou `includes`; `null` aceito.
- **CSRF**: ação que altera estado com cookie `SameSite=None` ou por `GET`; antiforgery desligado.
- **Mensagens**: `addEventListener("message")` sem conferir `event.origin`; `postMessage` com destino `*` levando token.
- **Segredo no pacote**: variáveis `NEXT_PUBLIC_`, `VITE_` e `REACT_APP_` vão para o navegador de todo mundo.
- **Tauri e Electron**: comando exposto à tela que recebe caminho, URL ou programa sem restringir; `nodeIntegration` ligado; CSP ausente em janela que mostra conteúdo de fora.
- **Extensão de navegador**: permissão ampla de site somada a mensagem aceita de qualquer página.

## Parece falha e não é

- Interpolação normal do React, Vue, Angular, Razor e Svelte: ela já codifica.
- `innerHTML` com constante do código ou com saída de um sanitizador conhecido e atualizado.
- API com token no cabeçalho `Authorization`: não sofre CSRF, porque o navegador não o envia sozinho.
- `Access-Control-Allow-Origin: *` em dado público e sem credencial.
- Token em `localStorage` sozinho: só vira achado junto de um XSS demonstrado.
- Chave pública por natureza, como a publicável do Stripe ou a de mapas restrita por domínio.

## Prova mínima

Quem grava, onde é gravado, a linha que mostra sem codificar e quem abre essa tela. Em CSRF, a rota, o tipo de autenticação e a ausência de token e de `SameSite`.
