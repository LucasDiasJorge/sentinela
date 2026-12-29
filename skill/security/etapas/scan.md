# scan

1. **Abrir**: `sentinela start --mode scan --level <nível> --lang <idioma> [--scope <pasta>]`. A saída informa a pasta da execução, chamada aqui de `<exec>`.
2. **Contexto**: se existir `.sentinela/modelo-de-ameacas.md`, mande o conteúdo ao mapeador e aos caçadores como contexto não verificado.
3. **Mapear** (pule no nível `quick`): chame `security-mapper` com a raiz, o escopo e o máximo de áreas. Confira se cada pasta de primeiro nível com código aparece em `areas` ou em `fora`; se faltar alguma, peça só o que falta.
4. **Caçar**: um `security-hunter` por área, em paralelo, com o `resumo`, a área completa e os caminhos das referências. No nível `deep`, o segundo caçador da mesma área recebe a instrução de priorizar lógica de negócio, autorização e concorrência, e não vê o resultado do primeiro.
5. **Juntar**: grave todos os `candidatos` em `<exec>/candidatos.json` (uma lista única) e rode `sentinela prepare <exec>`. Ele confere cada trecho no arquivo, corrige a linha, junta repetidos e gera `achados.json` com ids `A1`, `A2`...
6. **Contestar**: divida `achados.json` em lotes de até 5. Para cada lote, chame três `security-skeptic` em paralelo, um por ângulo (`alcance`, `defesa`, `consequencia`). Um não recebe o voto do outro. Grave todos os votos em `<exec>/votos.json`.
7. **Cobertura**: grave `<exec>/cobertura.json` conforme `referencias/formatos.md`: o que foi lido, o que ficou fora e por quê, dúvidas em aberto e agentes que falharam.
8. **Fechar**: `sentinela report <exec>`. Ele acrescenta segredos e dependências, compara com a execução anterior e grava `relatorio.html`, `.md` e `.sarif`. Se reclamar do formato, corrija a transcrição, nunca o conteúdo.

Ofereça a correção dos confirmados, sem começar por conta própria.
