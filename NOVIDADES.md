# Novidades

O workflow de publicação usa a seção da versão como texto da release.

## 1.0.0

A primeira versão estável. O que mudou desde a 0.10:

**Uma análise interrompida continua de onde parou**
- As respostas de cada agente ficam guardadas até a análise terminar. **Continuar** e **Rodar os que faltam** perguntam só o que ficou sem resposta. Vale depois de parar, de uma falha, do prazo ou de o computador desligar. Se o código mudou, a análise recomeça.
- Um projeto em que algum agente não respondeu aparece como **Incompleto**, e **Completar** refaz só aquela parte. Antes ele passava por concluído.
- No terminal, `sentinela scan --resume`.

**Mais rápido e mais leve**
- A busca de segredos e a escolha dos especialistas leem o código em paralelo e com um filtro novo. Num repositório de 10 mil arquivos e 122 MB, a parte sem IA caiu de 7,1 s para 1,4 s, e a memória, de 222 MB para 47 MB, com os mesmos resultados.
- O código dos projetos não fica mais na memória durante a análise.
- O histórico longo não pesa mais na tela: ela mostra 60 jobs e busca os antigos quando você pede.

**Mais firme**
- Sair do app encerra os agentes e espera por eles. Antes podiam continuar sozinhos, gastando o seu plano.
- Parar vale também durante a busca de segredos.
- Os erros vão para um registro: **Ajustes › Suporte › Abrir registro**.
- Os arquivos de configuração e histórico resistem a uma queda de energia no meio da gravação.
- Uma falha interna em um job não derruba mais os outros.

**Conferido a cada mudança**
- As telas têm testes próprios, no Linux e no Windows.
- O instalador é usado de verdade antes de publicar: um agendamento vence, o job roda e a cópia tem de aparecer em Downloads.
- As dependências são auditadas toda semana.
