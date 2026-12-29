# scan

1. **Abrir**: `sentinela start --mode scan --level <nível> --lang <idioma> [--scope <pasta>]`. A saída informa a pasta da execução, chamada aqui de `<exec>`.
2. **Contexto**: se existir `.sentinela/modelo-de-ameacas.md`, mande o conteúdo ao mapeador e aos caçadores como contexto não verificado.
3. **Especialistas**: rode `sentinela specialists [<pasta>]`. A saída lista os que têm trabalho nesse código, do mais para o menos indicado.
4. **Mapear** (pule no nível `quick`): chame `security-mapper` com a raiz, o escopo, o máximo de áreas e a saída do passo 3. Confira se cada pasta de primeiro nível com código aparece em `areas` ou em `fora`; se faltar alguma, peça só o que falta.
5. **Caçar**: um `security-hunter` por área, em paralelo, com o `resumo`, a área completa e o caminho absoluto dos roteiros dos especialistas dela. No nível `deep`, é um caçador por especialista: cada um recebe só o próprio roteiro e não vê o resultado dos outros. No `quick`, use os três primeiros do passo 3. Se não houver nenhum, use `autorizacao` e `injecao`.
6. **Juntar**: grave todos os `candidatos` em `<exec>/candidatos.json` (uma lista única) e rode `sentinela prepare <exec>`. Ele confere cada trecho no arquivo, corrige a linha, junta repetidos e gera `achados.json` com ids `A1`, `A2`...
7. **Contestar**: divida `achados.json` em lotes de até 5. Para cada lote, chame três `security-skeptic` em paralelo, um por ângulo (`alcance`, `defesa`, `consequencia`). Mande a cada um a seção "Parece falha e não é" dos especialistas que aparecem no lote. Um não recebe o voto do outro. Grave todos os votos em `<exec>/votos.json`.
8. **Cobertura**: grave `<exec>/cobertura.json` conforme `referencias/formatos.md`: o que foi lido e por quais especialistas, o que ficou fora e por quê, dúvidas em aberto e agentes que falharam.
9. **Fechar**: `sentinela report <exec>`. Ele acrescenta segredos e dependências, compara com a execução anterior e grava `relatorio.html`, `.md` e `.sarif`. Se reclamar do formato, corrija a transcrição, nunca o conteúdo.

Ofereça a correção dos confirmados, sem começar por conta própria.
