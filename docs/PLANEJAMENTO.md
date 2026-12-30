# Planejamento

## Objetivo

Encontrar vulnerabilidades no código com agentes de IA, de dois jeitos que usam o mesmo motor de regras:

1. **Na hora**, com `/security` no chat do Copilot.
2. **Agendado**, por um app que fica nos ícones ocultos do Windows, roda sozinho e só chama a atenção quando aparece algo novo.

## O que foi pedido e onde ficou

| Pedido | Entrega |
| --- | --- |
| Instalação mais fácil | Um instalador. O app instala os comandos no Copilot na primeira abertura; pelo terminal, `sentinela setup`. O Node deixou de ser necessário |
| Comandos em inglês | `/security scan`, `diff`, `triage`, `fix`, `threats`, `secrets`, `deps`, `accept` |
| Resposta no idioma do usuário | No chat, o idioma em que você escreve. No agendado, o idioma do sistema, ou o escolhido nos ajustes |
| Mais recursos de segurança | Segredos (arquivos e histórico do git), dependências vulneráveis (OSV), comparação com a varredura anterior, riscos aceitos com validade, trava de commit para segredos, foco por tema |
| Agendador em Rust na bandeja | `app/`, em Tauri 2 |
| Tela dos jobs | Aba **Jobs**: situação, duração, custo, achados novos, relatório e log |
| Relatório pesquisável e com filtros | A mesma tela no app e no `relatorio.html` |
| Vários projetos | Um agendamento com várias pastas, um job por projeto e um relatório que reúne todos |
| Análise em paralelo e configurável | Projetos e agentes ao mesmo tempo, com ajuste durante a execução |
| Análise mais rápida | Além do paralelo: rodar só os que faltam e não repetir a IA em código igual |
| Voltar e avançar como no Chrome | Barra de título, `Alt+←` e `Alt+→`, botões laterais do mouse |
| Relatórios organizados em Downloads | Uma pasta por agendamento e uma por execução, com o geral e o de cada projeto |
| Barra de progresso | A geral, do lote, e a de cada projeto |
| 1.0 em qualidade de produção | Continuar de onde parou, desempenho medido, registro, testes das telas e uso real no Windows antes de publicar |
| App mais especialista | Dez roteiros por assunto, usados pelo app e pelo `/security` |
| Provedor, modelo e esforço | `semantic-kernel-rs`, com os motores Claude Code e Copilot |

## Arquitetura

```text
        Copilot no VS Code                    Bandeja do Windows
   /security (skill + agentes)             app (Tauri 2, tela em HTML)
              │                                       │
              │ chama                                 │ usa
              ▼                                       ▼
      cli  ──────────────▶  nucleo  ◀──────────  agendador
                              │
         ┌────────────────────┼──────────────────────┐
         ▼                    ▼                      ▼
   regras fixas        varredura com IA        arquivos locais
   votos, severidade   semantic-kernel-rs      .sentinela/ do repositório
   segredos, OSV       ├─ Claude Code          configuração e histórico
   patches, SARIF      └─ Copilot CLI          na pasta do usuário
```

Uma regra orienta a divisão: **o que dá para calcular não é pedido ao modelo.** O modelo lê, procura e argumenta. O núcleo confere se a linha citada existe, conta votos, calcula severidade, compara com a execução anterior e decide se um patch pode sair.

| Parte | Responsabilidade |
| --- | --- |
| `nucleo` | Toda a regra de negócio, sem saber de tela nem de terminal |
| `cli` | Traduz argumentos em chamadas do núcleo. É o que a skill executa |
| `app` | Bandeja, janela, notificações e o relógio do agendador |
| `skill` | Os prompts. São os mesmos no Copilot e na varredura agendada, embutidos no binário |

## Fluxo de um job agendado

1. O relógio confere a cada 20 segundos se algum agendamento venceu. Rodam ao mesmo tempo quantos projetos os ajustes permitirem; os outros esperam.
2. Regras fixas primeiro, sem gastar token: segredos e dependências.
3. Com IA: ver quais especialistas têm trabalho no código, mapear as áreas, caçar com os roteiros de cada uma e contestar. Três céticos votam em cada achado, cada um por um ângulo.
4. O núcleo decide, compara com a execução anterior e grava o relatório.
5. Notificação só se houver achado novo ou se o job falhar.

Limites por agendamento: prazo em minutos e custo máximo em dólar. O custo só é medido no Claude Code; o Copilot CLI não o informa ao kernel.

## Fases

| Fase | Conteúdo | Situação |
| --- | --- | --- |
| 1 | Núcleo em Rust no lugar do script em Node, comandos em inglês, `setup` | nesta versão |
| 2 | Segredos, dependências, riscos aceitos, comparação entre execuções | nesta versão |
| 3 | Varredura pelo semantic-kernel-rs, agendador, bandeja e tela | nesta versão |
| 4 | Uso real por algumas semanas: medir falso positivo e custo por nível | próxima |
| 5 | Kernel: opções extras nos motores, para isolar a varredura do repositório analisado ([riscos](#riscos-conhecidos)) | próxima |
| 6 | Motor HTTP (Azure OpenAI, Ollama) no kernel, para rodar sem os CLIs | a decidir |
| 7 | Comentário em pull request pelo GitHub Actions | a decidir |

## Riscos conhecidos

- **Repositório hostil.** O motor do Claude Code carrega as configurações do projeto analisado, inclusive hooks, que executam comandos. O do Copilot roda com `--allow-all`, negando só escrita e terminal: leitura fora da pasta e acesso a URLs continuam liberados. Agende apenas repositórios em que você confia. A correção é no kernel (fase 5).
- **O modelo erra.** Duas varreduras do mesmo código podem divergir. Por isso o relatório separa "corrigido" de "não reapareceu".
- **Dependências consultam a internet.** Nome e versão de cada pacote vão para `api.osv.dev`. O código não vai.
- **Instalador sem assinatura.** O SmartScreen avisa na primeira execução.
