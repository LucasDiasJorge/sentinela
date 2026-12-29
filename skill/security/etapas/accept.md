# accept

Aceitar um risco tira o item dos relatórios até a data de validade. A decisão é do usuário e fica registrada em `.sentinela/riscos-aceitos.json`, que vai para o git.

1. Mostre o item: título, local, severidade e o cenário.
2. Se for crítico ou alto, diga em uma frase o que acontece se o risco se concretizar.
3. Peça o motivo e por quanto tempo vale (até 365 dias; sugira 90). O motivo é do usuário: não escreva por ele.
4. Rode `sentinela accept <exec> <id> --reason "<motivo>" --days <n>`.
5. Lembre que, se for segredo real, aceitar não resolve: a chave precisa ser revogada.
