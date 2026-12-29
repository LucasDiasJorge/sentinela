# Pistas por stack

Pontos de partida para busca. Encontrar um deles não é um achado: falta provar que um atacante chega lá.

## C# / .NET

- **SQL**: `FromSqlRaw`, `ExecuteSqlRaw` e `SqlCommand` com concatenação ou interpolação. `FromSqlInterpolated` e `FromSql` parametrizam. No Dapper, procure `$"` no texto da consulta.
- **Autorização**: controller ou endpoint de minimal API sem `[Authorize]`/`RequireAuthorization`; `[AllowAnonymous]` herdado; `FallbackPolicy` ausente; busca por id sem filtrar o tenant; `IgnoreQueryFilters`.
- **Mass assignment**: entidade do EF recebida direto no `[FromBody]`.
- **Desserialização**: `TypeNameHandling` diferente de `None`, `BinaryFormatter`, `XmlSerializer` com tipo escolhido pela entrada.
- **XML e notas fiscais**: `DtdProcessing.Parse`, `XmlResolver` definido, XPath concatenado. Em XML assinado, `CheckSignature` sem conferir **qual** elemento a referência cobre e se é o mesmo lido depois.
- **Arquivos**: `Path.Combine` com nome vindo do cliente (um caminho absoluto descarta a base); extração de zip sem checar o destino.
- **SSRF**: `HttpClient` com URL do usuário; redirecionamento seguido automaticamente.
- **JWT**: `ValidateIssuer`, `ValidateAudience` ou `ValidateLifetime` em `false`; chave fixa no código; `ReadJwtToken` usado como se validasse.
- **TLS**: `ServerCertificateCustomValidationCallback` que devolve `true`.
- **Outros**: `Process.Start` com argumento montado por texto, `Html.Raw`, `Random` para token, exceção detalhada fora de desenvolvimento, dados pessoais em log.

## TypeScript / JavaScript

- **Execução**: `eval`, `new Function`, `child_process.exec` com template string.
- **XSS**: `innerHTML`, `dangerouslySetInnerHTML`, `v-html`, URL `javascript:` em `href`.
- **Protótipo**: merge recursivo de JSON do cliente; chaves `__proto__` e `constructor`.
- **Tipos não validam entrada**: `req.body as Tipo` não checa nada em execução. Em NoSQL, um objeto no lugar de string vira operador (`{"$ne": null}`).
- **Servidor**: server actions e rotas de API sem checar a sessão; variável `NEXT_PUBLIC_`/`VITE_` com segredo; CORS que reflete a origem com credenciais.
- **Regex**: grupos repetidos aninhados sobre texto do usuário.

## Rust

- `unsafe` com tamanho ou índice vindo de fora; `from_raw_parts`, `transmute`, `get_unchecked`; FFI sem checar ponteiro nulo.
- `unwrap`, `expect` e indexação sobre entrada remota: só é negação de serviço se o pânico derrubar algo compartilhado.
- Estouro aritmético em release (dá a volta sem erro) antes de alocar ou indexar; `as` que trunca.
- `format!` em SQL com `sqlx::query`; `Command` chamando `sh -c`/`cmd /C`; `PathBuf::join` com caminho absoluto.
- Em axum/actix: rota adicionada depois do `.layer()` de autenticação fica sem ele; corpo sem limite.

## Python

- `pickle`, `yaml.load` sem `SafeLoader`, `subprocess` com `shell=True`, `render_template_string` com entrada, `tarfile` sem filtro, `assert` como controle de acesso.

## Infraestrutura

- **GitHub Actions**: `pull_request_target` que faz checkout do código do PR; `${{ github.event.* }}` dentro de `run`; action de terceiro presa a tag; `permissions` amplas.
- **Azure**: SAS longa ou com permissão demais, blob público, connection string no repositório, identidade gerenciada com `Contributor`, function com `AuthorizationLevel.Anonymous`.
- **Docker/Compose**: segredo em `ARG`/`ENV`, porta de banco publicada, `privileged`, socket do Docker montado.
- **Exposição por túnel** (Tailscale Funnel, ngrok): serviço escrito para rede interna que ficou público.

## Lógica de negócio (qualquer stack)

- Operação em etapas que pode ser chamada fora de ordem ou repetida (sem idempotência).
- Checar e depois agir sem transação: saldo, estoque, cota, cupom.
- Valor, papel ou dono vindo do cliente quando o servidor já sabe a resposta.
- Webhook sem validar assinatura ou sem proteção contra repetição.
