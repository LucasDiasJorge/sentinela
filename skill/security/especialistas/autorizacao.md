---
nome: Autorização e sessão | Authorization and sessions | Autorización y sesión
peso: 3
cobre: quem pode ver e fazer o quê, login, token, sessão, separação entre clientes
arquivos: (?i)(controller|endpoint|route|router|middleware|auth|login|session|policy|guard)
codigo: (?i)\[Authorize|\[AllowAnonymous|RequireAuthorization|AddJwtBearer|JwtSecurityToken|jsonwebtoken|IgnoreQueryFilters|\[Http(Get|Post|Put|Delete|Patch)|Map(Get|Post|Put|Delete)\(|(app|router)\.(get|post|put|delete|patch)\(|\bRouter::new|getServerSession|@login_required
---

# Autorização e sessão

A pergunta deste especialista é sempre a mesma: **quem está pedindo pode fazer isto com este registro?** Estar logado responde só a primeira metade.

## Perguntas que decidem

1. De onde sai a identidade usada na consulta: do token validado ou de algo que o cliente enviou (corpo, query, cabeçalho)?
2. A busca pelo registro inclui o dono (cliente, empresa, usuário) ou só o id?
3. Todas as ações do mesmo recurso têm a mesma checagem? Compare listar, obter, alterar, excluir e exportar lado a lado. A que falta costuma ser a mais nova.
4. O que acontece com uma rota sem anotação nenhuma: nega ou libera?
5. Um token revogado, expirado ou de outro ambiente ainda entra?

## Onde costuma falhar

- **Registro de outro dono**: `FindAsync(id)`, `findById(id)`, `WHERE id = ?` sem o cliente. Vale também para id em lote, em arquivo importado e em mensagem de fila.
- **Função administrativa** protegida só no front, ou por um papel lido do corpo da requisição.
- **ASP.NET**: `[AllowAnonymous]` na classe anula o `[Authorize]` dos métodos; endpoint de minimal API fora do grupo com `RequireAuthorization`; `FallbackPolicy` ausente; `IgnoreQueryFilters` que derruba o filtro de cliente; ordem de `UseAuthentication` e `UseAuthorization`.
- **JWT**: `ValidateIssuer`, `ValidateAudience`, `ValidateLifetime` ou `ValidateIssuerSigningKey` em `false`; `ReadJwtToken` ou `jwt.decode` usados como se validassem; algoritmo aceito a partir do próprio token; chave fixa no código.
- **Node**: rota registrada antes do middleware de sessão; server action ou route handler que confia na página que a chama.
- **Rust**: em axum, rota adicionada depois do `.layer()` de autenticação fica sem ele.
- **Alteração em massa**: entidade do banco recebida direto do corpo, deixando o cliente escrever `Papel`, `ClienteId` ou `Aprovado`.
- **Sessão**: id de sessão que não muda no login; redefinição de senha com token previsível, reutilizável ou sem prazo; resposta que diz se o e-mail existe.

## Parece falha e não é

- Rota sem anotação quando há política padrão que nega. Confira o registro na inicialização antes de reportar.
- Id sequencial na URL, se a consulta também filtra pelo dono.
- Endpoint de saúde, métricas ou login anônimo por natureza, desde que não entregue dado.
- Filtro de cliente aplicado de forma global no ORM ou no repositório base. Procure `HasQueryFilter` e equivalentes.
- `403` em vez de `404`: só importa se a existência do registro for sensível.

## Prova mínima

A linha da rota, a linha da consulta sem o dono e a confirmação de que nenhum middleware, filtro ou política no caminho faz essa checagem.
