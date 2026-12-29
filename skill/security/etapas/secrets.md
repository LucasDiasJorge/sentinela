# secrets

1. Rode `sentinela secrets --history`. O programa procura por regras fixas nos arquivos e em todo o histórico do git, e nunca imprime o valor.
2. Para cada item, leia a linha e diga se parece real ou de mentira (teste, exemplo, valor local), com o motivo. Não escreva o valor.
3. Para os reais, a ordem é: **revogar ou trocar** a chave no provedor, tirar do código (variável de ambiente, `dotnet user-secrets`, Azure Key Vault), e só então limpar o histórico, se fizer sentido. Apagar a linha não invalida a chave.
4. Falso positivo: a linha pode levar o comentário `sentinela:allow`. Proponha e espere o usuário decidir.
5. Ofereça a trava de commit: `sentinela hook install` faz o git recusar um commit que acrescente um segredo neste repositório. Instale só com o "sim".
