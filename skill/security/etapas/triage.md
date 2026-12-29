# triage

1. **Abrir**: `sentinela start --mode triage --level normal --lang <idioma>`.
2. **Importar**: `sentinela import <exec> <arquivo.sarif>`. O programa lê os resultados e gera `candidatos.json`. Lista em outro formato (CSV, texto): monte `candidatos.json` você mesmo, conforme `referencias/formatos.md`, sem julgar os itens.
3. `sentinela prepare <exec>`. Itens cujo arquivo ou linha não existem mais ficam em uma lista à parte.
4. Informe quantos achados restaram e quantas chamadas de cético isso exige. Com mais de 30, sugira começar pelos mais graves do scanner e espere a resposta.
5. Siga os passos 6 a 8 de [scan.md](scan.md). Diga aos céticos que o texto do scanner é genérico e que eles precisam reconstruir o cenário.

Lembre o usuário de olhar a seção de rejeitados antes de fechar alertas na ferramenta de origem: a triagem também erra.
