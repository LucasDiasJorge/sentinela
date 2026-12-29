# fix

Só achados **confirmados** (`A1`, `A2`...) em um relatório existente. Sem id no pedido, mostre a lista do relatório mais recente em `.sentinela/execucoes/` e pergunte quais. Relatórios de varreduras agendadas também servem.

Itens `S` (segredo) e `D` (dependência) não passam por aqui. Segredo se resolve revogando a chave no provedor e tirando-a do código. Dependência se resolve atualizando a versão: mostre a versão corrigida do relatório e o comando do gerenciador de pacotes, e deixe o usuário rodar.

Para cada achado (vários podem correr em paralelo, um por oficina):

1. **Oficina**: `sentinela patch open <exec> <id>`. Cria um worktree separado no commit que foi varrido. Se avisar que o arquivo mudou desde a varredura, conte ao usuário e pergunte se quer varrer de novo.
2. **Corrigir**: chame `security-fixer` com o achado inteiro e o caminho da oficina. Se voltar `precisa_de_decisao`, apresente as opções e espere a escolha. Se voltar `nao_reproduz`, registre e passe ao próximo.
3. **Congelar**: `sentinela patch show <exec> <id>`. Grava o diff e imprime o `sha`.
4. **Revisar**: chame `security-reviewer` com o achado, a oficina, o arquivo do diff e o `sha`. Não mande a explicação do corretor. Grave a resposta em `<exec>/revisoes/<id>.json`.
5. **Fechar**: `sentinela patch close <exec> <id>`. Só sai um `.patch` se as três perguntas foram aprovadas e o diff ainda for o que foi revisado. Se reprovar, devolva as objeções ao corretor **uma** vez e repita desde o passo 3. Na segunda reprovação, pare e explique.
6. No fim, `sentinela clean <exec>` remove as oficinas.

Entregue os caminhos dos patches e, para cada um, o que muda e se algum teste do projeto cobriu a alteração. Para aplicar: `git apply <arquivo>`. **Não aplique sozinho.** Quem decide é o usuário.

Se houve decisão de arquitetura, ofereça registrá-la separando o que o usuário decidiu do que a IA propôs.
