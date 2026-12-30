# Sentinela

Revisão de segurança do código com agentes de IA, de dois jeitos:

- **No chat do Copilot**, com `/security`.
- **Agendada**, por um app em Rust que fica nos ícones ocultos do Windows e avisa quando aparece algo novo.

Cada área do código é examinada por [especialistas](#especialistas) no que existe nela. Cada achado passa depois por três agentes que tentam derrubá-lo, cada um por um ângulo. O programa confere se a linha citada existe, conta os votos e calcula a severidade. Nada é corrigido, commitado ou enviado sozinho.

## Uma análise do início ao fim

![Passo a passo no app: criar o agendamento, escolher a pasta e o modelo, rodar, ler o relatório e copiar o comando de correção](docs/prints/analise.gif)

1. Em **Jobs**, clique em **Novo agendamento**.
2. Dê um nome e, em **Adicionar pastas**, escolha a do projeto.
3. Escolha quem analisa: Claude Code ou Copilot.
4. Salve e clique em **Rodar agora**.
5. Abra o job para acompanhar.
6. No relatório, filtre, pesquise e abra um achado.
7. Clique em **Copiar comando de correção** e cole no chat do Copilot, com o projeto aberto. O patch sai em uma cópia separada, e quem aplica é você.

Os dados são de exemplo, e a varredura está acelerada.

## Instalar

1. Baixe o `Sentinela_X.Y.Z_x64-setup.exe` na [última release](https://github.com/LucasDiasJorge/sentinela/releases/latest) e execute. Não pede administrador. O instalador não é assinado, então o SmartScreen avisa: **Mais informações › Executar assim mesmo**.
2. Na primeira abertura, o app instala os comandos no Copilot (em `~/.copilot`) e passa a iniciar com o Windows. As duas coisas se desligam em **Ajustes**.
3. Reabra o VS Code.

Pelo terminal, com o [GitHub CLI](https://cli.github.com):

```powershell
gh release download -R LucasDiasJorge/sentinela -p "*setup.exe" -D $env:TEMP --clobber
& (Get-Item "$env:TEMP\Sentinela_*setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1)
```

**Atualizações:** o app confere ao abrir e a cada 4 horas, baixa a versão nova, valida o hash e se instala quando a janela está fechada e nada está rodando. Para decidir você mesmo quando instalar, desligue em **Ajustes › Atualizações**.

Enquanto o repositório for privado, ele precisa de um acesso ao GitHub, e basta um destes:

- **Token:** em **Ajustes › Atualizações**, clique em **Criar um no GitHub**. A página abre preenchida; escolha só o repositório `sentinela`, com leitura. Cole o token e ele fica no cofre de credenciais do Windows.
- **GitHub CLI:** se o [`gh`](https://cli.github.com) estiver instalado e com login feito, nada a fazer.

Quem valida os certificados é o Windows. Em rede de empresa que inspeciona HTTPS, o app funciona se o navegador funcionar.

Para a varredura **agendada**, você também precisa do CLI do provedor, instalado e com login feito: `npm install -g @anthropic-ai/claude-code` ou `npm install -g @github/copilot`. O `/security` no chat não precisa deles.

## No chat do Copilot

Modo **Agent**, com um modelo Claude no seletor.

| Comando | O que faz |
| --- | --- |
| `/security scan [pastas]` | procura vulnerabilidades no repositório, em uma pasta ou em vários projetos |
| `/security diff [base]` | revisa só o que mudou na branch |
| `/security triage resultado.sarif` | confere achados de outro scanner |
| `/security fix A1` | gera um patch em uma cópia separada, revisado por outro agente |
| `/security threats` | escreve o modelo de ameaças |
| `/security secrets` | acha senhas e chaves nos arquivos e no histórico do git |
| `/security deps` | acha dependências com vulnerabilidade conhecida e verifica se o seu código as usa |
| `/security accept A1` | aceita um risco, com motivo e validade |

`scan` e `diff` aceitam `quick`, `normal` ou `deep`, e um tema: `/security scan src/Api quick, foque em autorização`.

A resposta vem no idioma em que você escreve. Se a mensagem for só o comando, vale o idioma do sistema ou o escolhido nos ajustes.

## Especialistas

Cada caçador trabalha com até três roteiros: o que perguntar, onde costuma falhar, o que parece falha e não é, e a prova mínima. O app e o `/security` usam os mesmos.

| Id | Assunto |
| --- | --- |
| `autorizacao` | quem pode ver e fazer o quê, sessão, separação entre clientes |
| `injecao` | SQL, comando, desserialização, caminho de arquivo, XML |
| `web-cliente` | XSS, CSRF, CORS, Tauri e Electron |
| `dados-e-cripto` | senha, cifra, TLS, dado pessoal em log |
| `integracoes` | SSRF, webhook, upload, fila |
| `regra-de-negocio` | etapa pulada, valor vindo do cliente, corrida |
| `documentos-fiscais` | NF-e, CT-e e NFS-e: assinatura XML, certificado A1, eventos |
| `infra-e-entrega` | GitHub Actions, Docker, Azure, Terraform |
| `memoria-e-nativo` | Rust com `unsafe`, C e C++ |
| `ia-e-agentes` | prompt hostil, ferramenta com poder demais |

O programa vê quais têm trabalho no seu código, e o mapeador distribui por área. No nível `deep`, cada especialista examina a área sozinho. Para escolher você mesmo, marque-os no agendamento, use `--specialist` no terminal ou peça no chat: `/security scan src/Fiscal, só a parte fiscal`.

Os roteiros são arquivos Markdown em [`skill/security/especialistas`](skill/security/especialistas).

## Relatório

O `relatorio.html` é um arquivo só e funciona sem internet. No app, **Abrir no navegador** leva a ele.

![O relatorio.html, com dados de exemplo](docs/prints/relatorio-html.png)

- **Panorama:** quanto há em aberto, a evolução entre execuções, em que pastas os problemas estão e quais pacotes atualizar. Um clique em qualquer número filtra a lista, e uma coluna da evolução abre o relatório daquele dia.
- **Leitura lado a lado:** a lista à esquerda e o item inteiro à direita.
- **Pesquisa** em tudo: título, arquivo, CWE, CVE, pacote, cenário, código e evidência. Não liga para acento nem maiúscula, e diz onde achou. A tecla `/` leva à busca.
- **Filtros** por situação, severidade, tipo, especialista, pasta e "só os novos", e agrupamento por arquivo, pasta, especialista ou pacote. Eles ficam no endereço: recarregar não os perde.
- **Cada item** traz o cenário, o código em volta, o caminho do ataque, por que tem aquela severidade, a recomendação e os votos. Dá para abrir a linha no VS Code e copiar o comando de correção.
- **Para levar:** CSV do que estiver filtrado, Markdown de um item e impressão ou PDF.

No app, a página do job tem a mesma pesquisa, os mesmos filtros e os mesmos itens, e também fica lado a lado com a janela larga:

![Relatório de um job no app, com dados de exemplo](docs/prints/relatorio.png)

**Em Downloads:** o app guarda uma cópia de cada relatório, inclusive dos que já existiam. **Abrir pasta**, no job, leva a ela.

```text
Downloads\Sentinela\
  Tax\                          o agendamento
    2026-12-29 15h40\           a execução
      Relatório geral.html
      Projetos\
        boleto-api.html
        notas-api.html
```

- A cópia é para guardar ou mandar a alguém. Ela não leva o caminho das pastas da sua máquina, e por isso não abre o código no VS Code. **Abrir no navegador** usa o original, que abre.
- Ela descreve falhas do seu código: cuidado com quem recebe.
- Apagar a pasta não apaga o histórico, e o app não a recria sozinho. **Abrir pasta** refaz a daquele job.
- Para desligar: **Ajustes › Relatórios**.

Relatórios de versões passadas ganham a página nova quando você os abre pelo app. Pelo terminal, `sentinela html` refaz todos os do repositório.

## Agendado

Clique no ícone da lanterna, na área de ícones ocultos. Em **Agendamentos**, escolha um ou mais projetos, os dias, a hora, o **provedor** (Claude Code ou Copilot), o **modelo** e o **esforço**. A lista de modelos do Copilot vem do CLI instalado; quais funcionam depende do seu plano.

![Formulário de agendamento](docs/prints/agendamento.png)

- **Vários projetos:** em **Adicionar pastas**, escolha várias de uma vez, ou a pasta que guarda todos os repositórios. Cada um é varrido em separado e mantém o próprio relatório. No fim, um relatório reúne todos, com filtro por projeto, e vem um aviso só. Se um falhar, os outros seguem, e o reunido diz qual faltou.

![Vários projetos em um agendamento, com dados de exemplo](docs/prints/projetos.png)

- Os limites de tempo e de custo valem para cada projeto.
- Se o computador estava desligado na hora, roda ao ligar, até 12 horas depois.
- **Jobs** mostra o que já rodou. Abra um para pesquisar no relatório dele, e ver o custo e o log.

![Aba Jobs, com dados de exemplo](docs/prints/jobs.png)

- Os temas são os do [Crivo](https://github.com/LucasDiasJorge/Crivo), no ícone do pé da lateral.
- O **custo máximo** só funciona com o Claude Code. O Copilot CLI não informa quanto gastou.
- O clique com o botão direito traz **Rodar agora**, **Pausar agendamentos** e **Sair**.

### Velocidade

![Três projetos sendo analisados ao mesmo tempo, com dados de exemplo](docs/prints/velocidade.png)

- **Em paralelo:** escolha quantos projetos (1 a 10) e quantos agentes (1 a 32) trabalham ao mesmo tempo, em **Ajustes** ou no próprio job. Vale na hora, até para o que já está rodando. Diminuir não interrompe quem já trabalha.
- **O que limita** é o seu plano no provedor e a memória da máquina, porque cada agente é um processo. Se o provedor pedir calma, o app espera e tenta de novo.
- **O total de chamadas não muda** com a velocidade. Quem muda é o **nível**, e o formulário mostra quantas chamadas esperar: até 7 por projeto no normal e até 37 no profundo, fora a contestação.
- **Continuar de onde parou:** depois de parar, de uma falha, do prazo ou de o computador desligar, **Continuar** e **Rodar os que faltam** perguntam aos agentes só o que ficou sem resposta. Vale por 14 dias e enquanto o código for o mesmo. Se você mudar o nível ou o modelo do agendamento, valem os novos.
- **Incompleto:** algum agente não respondeu, e parte do código não foi examinada. **Completar** refaz só essa parte.
- **Código igual não gasta IA de novo:** nos horários, se nem o commit nem as opções mudaram em 30 dias, os achados da IA são reaproveitados. Segredos e dependências são conferidos sempre. **Rodar agora** faz tudo de novo.

### Progresso

- **Geral:** a média dos projetos do lote. Aparece no job, na lista, na barra de título e ao passar o mouse no ícone da bandeja.
- **De cada projeto:** a etapa e quantos agentes já terminaram nela, como em "Procurando falhas: 4 de 18".

A porcentagem mede etapas vencidas, e não tempo: o total de chamadas só se conhece no caminho, e um agente pode levar minutos sem a barra andar.

### Voltar e avançar

Como num navegador: as setas na barra de título, `Alt+←` e `Alt+→`, ou os botões laterais do mouse. A tela volta como estava, com os filtros do relatório, a rolagem e o que você escreveu num formulário. No relatório, `/` leva à pesquisa.

Quem conversa com o modelo é o [semantic-kernel-rs](https://github.com/LucasDiasJorge/semantic-kernel-rs).

## No terminal

O `sentinela.exe` fica na pasta do app (`%LOCALAPPDATA%\Sentinela`).

```sh
sentinela scan src --provider claude --model opus --effort high --fail-on high
sentinela scan ../api ../portal --combined todos.html
sentinela scan C:\projetos          # a pasta que guarda os repositórios: varre todos
sentinela scan C:\projetos --jobs 5 --agents 12   # projetos e agentes ao mesmo tempo
sentinela scan --resume             # continua uma análise que parou no meio
sentinela scan --reuse              # não repete a IA se nem o código nem as opções mudaram
sentinela scan --diff main --level quick --max-cost 2
sentinela scan --specialist documentos-fiscais
sentinela specialists               # quais têm trabalho neste código, e onde
sentinela scan --no-ai              # só segredos e dependências, sem gastar token
sentinela secrets --history
sentinela html                      # refaz os relatórios antigos com a página desta versão
sentinela hook install              # o git recusa um commit que acrescente um segredo
sentinela setup --repo              # comandos em .github/, para o time
sentinela doctor
```

`--fail-on` sai com código 3 se houver problema aberto naquela severidade.

## Onde ficam as coisas

| O quê | Onde |
| --- | --- |
| Relatórios (`.html`, `.md`, `.sarif`, `.json`) e patches | `.sentinela/execucoes/` do repositório analisado, ignorado pelo git |
| Riscos aceitos e modelo de ameaças | `.sentinela/` do repositório, para versionar |
| Cópias dos relatórios | `Downloads\Sentinela` |
| Respostas de uma análise que não terminou | `.sentinela/parciais/` do repositório, ignorado pelo git e apagado no fim |
| Agendamentos, histórico, registro, relatórios reunidos e instalador baixado | `%LOCALAPPDATA%\Sentinela` |

## Antes de confiar

- **Agende só repositórios seus.** Os CLIs leem as configurações do projeto analisado, e hooks dele podem executar comandos. Detalhes em [riscos conhecidos](docs/PLANEJAMENTO.md#riscos-conhecidos).
- **O modelo erra**, para mais e para menos. Leia também os inconclusivos e os rejeitados.
- **`deps` envia nome e versão dos pacotes** para o [OSV](https://osv.dev). O trecho de código vai apenas ao provedor de IA que você escolheu.
- Complementa SAST e revisão humana. Não substitui.

## Se algo der errado

1. Abra o job: o motivo e o log ficam nele.
2. **Ajustes › Suporte › Abrir registro** mostra o que o app fez. Ele traz nomes de projetos e caminhos da máquina: leia antes de mandar a alguém.
3. `sentinela doctor` confere o git, os provedores e os comandos instalados.

## Desenvolver

```sh
cargo test                              # núcleo e terminal; não chama modelo nenhum
cargo clippy --workspace --all-targets -- -D warnings
(cd app/testes && npm ci && npx playwright install chromium && npx playwright test)  # as telas
cargo build -p sentinela-cli && cargo run -p sentinela-app
```

O [planejamento](docs/PLANEJAMENTO.md) mostra a arquitetura e as fases. As [decisões](docs/decisoes.md) separam as suas das que a IA tomou.

**Publicar uma versão:** suba `version` no `Cargo.toml`, escreva a seção dela em [NOVIDADES](NOVIDADES.md), leve para a `main` e rode **Actions › Publicar release**. Antes de publicar, o workflow instala o app no Windows e roda um job nele. Depois, instala a versão anterior e confere se ela se atualiza sozinha.

Projeto independente, sem ligação com a Anthropic, a Microsoft ou o GitHub. MIT.
