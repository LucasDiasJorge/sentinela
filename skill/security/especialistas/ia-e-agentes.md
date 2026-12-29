---
nome: IA e agentes | AI and agents | IA y agentes
peso: 3
cobre: texto hostil no prompt, ferramenta com poder demais, saída do modelo usada como confiável, custo
codigo: (?i)semantic_?kernel|KernelFunction|openai|anthropic|\bclaude\b|ollama|langchain|llama_?index|ChatCompletion|system_?prompt|tool_choice|function_?call|embedding|\bmcp\b|copilot
---

# IA e agentes

Trate o modelo como um **usuário não confiável** que lê textos de estranhos e pode repetir o que eles mandarem.

## Perguntas que decidem

1. Que texto de terceiros chega ao modelo: página, e-mail, documento, código, resposta de ferramenta, conteúdo de outro usuário?
2. Na mesma execução, ele consegue ler algo privado **e** enviar algo para fora?
3. O que cada ferramenta faz se o pior argumento possível chegar? A checagem está no código ou só no prompt?
4. A saída vira comando, consulta, HTML, caminho ou decisão sem passar por validação?

## Onde costuma falhar

- **Ferramenta com poder demais**: função que recebe SQL, comando, URL ou caminho livre; ação que altera ou apaga sem confirmação de uma pessoa.
- **Permissão emprestada**: a ferramenta usa a credencial do serviço, e não a do usuário que perguntou. Um usuário comum lê o que não poderia.
- **Busca em documentos**: trechos recuperados sem filtrar por cliente ou permissão; qualquer pessoa grava documento que os outros vão consultar.
- **Saída executada**: resposta do modelo em `eval`, shell, SQL ou `innerHTML`; caminho sugerido por ele usado para gravar arquivo.
- **Vazamento**: imagem ou link em Markdown que o cliente carrega sozinho, com dado na URL; histórico de uma pessoa reaproveitado para outra; prompt com dado pessoal em log.
- **Segredo no prompt**: chave, senha ou regra de acesso escrita nas instruções.
- **Custo**: rota aberta que chama o modelo sem limite; agente que chama outro sem teto de voltas.
- **Servidor MCP** local sem autenticação, ou pacote de terceiro com acesso ao disco inteiro.
- **Agente de código** que roda em repositório de estranho com terminal, rede ou configurações do projeto ativas.

## Parece falha e não é

- "O modelo pode ser convencido a dizer algo impróprio", sem efeito em dado ou ação.
- Prompt de sistema visível, se não houver segredo nele.
- Texto do próprio usuário influenciando a resposta dele mesmo, sem ferramenta que passe dos seus direitos.
- Ferramenta só de leitura sobre dado que esse usuário já pode ver.
- Resposta validada por schema **e** com os valores conferidos no código antes do uso.

## Prova mínima

Por onde entra o texto hostil, a ferramenta ou a saída que ele alcança, a linha sem checagem no código e o resultado: que dado sai ou que ação acontece.
