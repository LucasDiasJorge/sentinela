# threats

1. Chame `security-mapper` com o repositório inteiro e até 8 áreas.
2. Pergunte ao usuário, de uma vez, só o que o código não responde. Exemplos: o serviço fica exposto à internet ou só na rede interna? Quem tem conta? Qual dado seria o pior de vazar? O que está à frente dele (gateway, WAF, VPN)?
3. Mostre o rascunho na conversa e grave em `.sentinela/modelo-de-ameacas.md` só depois do "sim".

Estrutura:

- **Sistema**: o que é e onde roda.
- **Ativos**, do mais ao menos crítico.
- **Atacantes**: quem são, com que acesso começam, o que querem.
- **Fronteiras de confiança**: origem, destino e o controle que existe (`arquivo:linha`).
- **Ameaças**: para cada fronteira, percorra STRIDE (falsificação de identidade, adulteração, repúdio, vazamento, negação de serviço, elevação de privilégio). Só registre as que fazem sentido, com o controle atual e a lacuna.
- **Premissas**: separe "visto no código" de "informado pelo usuário", com data.

Uma premissa errada pode esconder falhas nas próximas varreduras. Peça revisão quando a arquitetura mudar.
