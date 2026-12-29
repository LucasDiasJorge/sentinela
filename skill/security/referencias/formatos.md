# Formatos

Tudo fica em `.sentinela/execucoes/<data-hora>/`, pasta que o git ignora.

## `acesso`: o que o atacante precisa ter

| Valor | Significado |
| --- | --- |
| `anonimo` | alcança pela rede, sem conta e sem ajuda de ninguém |
| `autenticado` | precisa de uma conta comum |
| `condicionado` | depende de a vítima agir, de configuração não padrão ou de corrida difícil |
| `privilegiado` | precisa de conta administrativa ou de acesso local à máquina |

## `impacto`: o pior resultado plausível

| Valor | Significado |
| --- | --- |
| `total` | executa código, assume qualquer conta ou lê/altera a base inteira |
| `alto` | lê ou altera dados sensíveis de terceiros, ou derruba o serviço para todos |
| `parcial` | alcança dados limitados ou degrada uma função |
| `minimo` | revela detalhe técnico ou incomoda |

## Severidade (calculada pela Sentinela)

| | total | alto | parcial | minimo |
| --- | --- | --- | --- | --- |
| **anonimo** | CRITICAL | HIGH | MEDIUM | LOW |
| **autenticado** | HIGH | HIGH | MEDIUM | LOW |
| **condicionado** | HIGH | MEDIUM | MEDIUM | LOW |
| **privilegiado** | MEDIUM | MEDIUM | LOW | LOW |

Vale a mediana dos votos que confirmaram; em empate, a menor.

## Decisão (calculada pela Sentinela)

- **confirmado**: 2 ou 3 céticos confirmaram. Se um refutou com evidência, o relatório mostra a divergência.
- **rejeitado**: 2 ou 3 refutaram, apontando uma linha que existe.
- **inconclusivo**: qualquer outra combinação, inclusive voto que faltou.

## `candidatos.json`

Lista de objetos com `titulo`, `arquivo`, `linha`, `simbolo`, `trecho`, `cwe`, `especialista`, `caminho`, `cenario`, `recomendacao`, `acesso`, `impacto`. `arquivo` é relativo à raiz do repositório. `especialista` é o id do roteiro que levou à falha, ou vazio. Em segredos, `trecho` leva `***` no lugar do valor.

## `votos.json`

Lista de objetos com `achado`, `angulo` (`alcance`, `defesa`, `consequencia`), `voto` (`confirma`, `refuta`, `incerto`), `evidencia`, `acesso`, `impacto`.

## `cobertura.json`

```json
{
  "examinado": [{ "area": "API de contas", "caminhos": ["src/Contas"], "especialistas": ["autorizacao", "injecao"] }],
  "fora": [{ "caminho": "docs", "motivo": "documentação" }],
  "limites": ["o caçador da área Relatórios falhou duas vezes"],
  "duvidas": ["src/Fila.cs:10: não dá para saber quem publica"]
}
```
