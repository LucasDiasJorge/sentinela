---
nome: Regra de negócio e concorrência | Business logic and concurrency | Regla de negocio y concurrencia
peso: 2
cobre: etapas puladas, valor vindo do cliente, corrida, repetição, limite burlado
codigo: (?i)saldo|balance|desconto|discount|cupom|coupon|estoque|inventory|quota|aprova|approve|SaveChanges|BeginTransaction|IsolationLevel|FOR UPDATE|RowVersion|ConcurrencyCheck|idempot|Interlocked|SemaphoreSlim
---

# Regra de negócio e concorrência

Nenhuma linha está errada sozinha. O problema é a **sequência** que o código permite e a regra não.

## Perguntas que decidem

1. Qual é a regra, em uma frase? Procure-a no nome dos métodos, nos testes e nas mensagens de erro.
2. O servidor recalcula ou acredita no preço, no total, no papel e na data que recebe?
3. O que acontece se a etapa 3 for chamada sem a 2, ou duas vezes?
4. Entre conferir e gravar, outra requisição consegue mudar o que foi conferido?

## Onde costuma falhar

- **Valor do cliente**: preço, desconto, juros, dono ou situação aceitos do corpo quando o servidor já sabe a resposta.
- **Número fora do esperado**: quantidade negativa, zero, valor enorme, arredondamento repetido, moeda trocada.
- **Etapa pulada**: `PUT` que leva direto a "aprovado"; aprovação pela mesma pessoa que pediu; documento cancelado que ainda pode ser alterado.
- **Corrida**: ler o saldo, conferir e gravar sem transação, versão de linha ou atualização condicional. Vale para cupom, estoque, cota, convite e numeração sequencial.
- **Repetição**: cobrança, emissão ou envio refeitos numa nova tentativa, sem chave que identifique a operação.
- **Transação que não cobre tudo**: a chamada externa acontece e o banco volta atrás, ou o contrário.
- **Limite por requisição** e não por conta, burlado com muitas requisições pequenas ou várias contas.
- **Tempo**: prazo conferido no fuso do cliente; validade que ninguém confere no uso.

## Parece falha e não é

- Campo que o cliente envia e o servidor ignora ou sobrescreve antes de gravar.
- Conferência repetida dentro da transação ou garantida por índice único no banco. Procure a migração.
- Transição de situação centralizada num método que recusa as inválidas.
- Permissão ampla de um papel que existe justamente para isso.
- Regra estranha com teste que a descreve: provavelmente é intencional. Leve para dúvidas.

## Prova mínima

A regra que o próprio código demonstra, a sequência exata de chamadas que a quebra e o ganho. Em corrida, as duas linhas entre as quais a outra requisição entra e a ausência de trava no banco.
