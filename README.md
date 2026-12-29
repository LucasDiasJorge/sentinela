# Sentinela

Revisão de segurança do código com agentes de IA, de dois jeitos:

- **No chat do Copilot**, com `/security`.
- **Agendada**, por um app em Rust que fica nos ícones ocultos do Windows e avisa quando aparece algo novo.

Cada achado passa por três agentes que tentam derrubá-lo, cada um por um ângulo. O programa confere se a linha citada existe, conta os votos e calcula a severidade. Nada é corrigido, commitado ou enviado sozinho.

![Aba Jobs, com dados de exemplo](docs/prints/jobs.png)

## Instalar

1. Baixe o `Sentinela_X.Y.Z_x64-setup.exe` na [última release](https://github.com/LucasDiasJorge/sentinela/releases/latest) e execute. Não pede administrador. O instalador não é assinado, então o SmartScreen avisa: **Mais informações › Executar assim mesmo**.
2. Na primeira abertura, o app instala os comandos no Copilot (em `~/.copilot`) e passa a iniciar com o Windows. As duas coisas se desligam em **Ajustes**.
3. Reabra o VS Code.

Pelo terminal, com o [GitHub CLI](https://cli.github.com):

```powershell
gh release download -R LucasDiasJorge/sentinela -p "*setup.exe" -D $env:TEMP --clobber
& (Get-Item "$env:TEMP\Sentinela_*setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1)
```

**Atualizações:** o app confere ao abrir e a cada 4 horas, baixa a versão nova, valida o hash e se instala quando a janela está fechada e nada está rodando. Enquanto o repositório for privado, ele baixa com o login do [GitHub CLI](https://cli.github.com): rode `gh auth login` uma vez. Para decidir você mesmo quando instalar, desligue em **Ajustes › Atualizações**.

Para a varredura **agendada**, você também precisa do CLI do provedor, instalado e com login feito: `npm install -g @anthropic-ai/claude-code` ou `npm install -g @github/copilot`. O `/security` no chat não precisa deles.

## No chat do Copilot

Modo **Agent**, com um modelo Claude no seletor.

| Comando | O que faz |
| --- | --- |
| `/security scan [pasta]` | procura vulnerabilidades no repositório ou em uma pasta |
| `/security diff [base]` | revisa só o que mudou na branch |
| `/security triage resultado.sarif` | confere achados de outro scanner |
| `/security fix A1` | gera um patch em uma cópia separada, revisado por outro agente |
| `/security threats` | escreve o modelo de ameaças |
| `/security secrets` | acha senhas e chaves nos arquivos e no histórico do git |
| `/security deps` | acha dependências com vulnerabilidade conhecida e verifica se o seu código as usa |
| `/security accept A1` | aceita um risco, com motivo e validade |

`scan` e `diff` aceitam `quick`, `normal` ou `deep`, e um tema: `/security scan src/Api quick, foque em autorização`.

A resposta vem no idioma em que você escreve. Se a mensagem for só o comando, vale o idioma do sistema ou o escolhido nos ajustes.

## Agendado

Clique no ícone da lanterna, na área de ícones ocultos. Em **Agendamentos**, escolha a pasta, os dias, a hora, o **provedor** (Claude Code ou Copilot), o **modelo** e o **esforço**. A lista de modelos do Copilot vem do CLI instalado; quais funcionam depende do seu plano.

![Formulário de agendamento](docs/prints/agendamento.png)

- Roda um job por vez. Se o computador estava desligado na hora, roda ao ligar, até 12 horas depois.
- **Jobs** mostra o que já rodou. Abra um para ver os problemas, o que é novo, o custo, o log e o relatório.
- Os temas são os do [Crivo](https://github.com/LucasDiasJorge/Crivo), no ícone do pé da lateral.
- O **custo máximo** só funciona com o Claude Code. O Copilot CLI não informa quanto gastou.
- O clique com o botão direito traz **Rodar agora**, **Pausar agendamentos** e **Sair**.

Quem conversa com o modelo é o [semantic-kernel-rs](https://github.com/LucasDiasJorge/semantic-kernel-rs).

## No terminal

O `sentinela.exe` fica na pasta do app (`%LOCALAPPDATA%\Sentinela`).

```sh
sentinela scan src --provider claude --model opus --effort high --fail-on high
sentinela scan --diff main --level quick --max-cost 2
sentinela scan --no-ai              # só segredos e dependências, sem gastar token
sentinela secrets --history
sentinela hook install              # o git recusa um commit que acrescente um segredo
sentinela setup --repo              # comandos em .github/, para o time
sentinela doctor
```

`--fail-on` sai com código 3 se houver problema aberto naquela severidade.

## Onde ficam as coisas

| O quê | Onde |
| --- | --- |
| Relatórios (`.html`, `.md`, `.sarif`) e patches | `.sentinela/execucoes/` do repositório analisado, ignorado pelo git |
| Riscos aceitos e modelo de ameaças | `.sentinela/` do repositório, para versionar |
| Agendamentos, histórico e instalador baixado | `%LOCALAPPDATA%\Sentinela` |

## Antes de confiar

- **Agende só repositórios seus.** Os CLIs leem as configurações do projeto analisado, e hooks dele podem executar comandos. Detalhes em [riscos conhecidos](docs/PLANEJAMENTO.md#riscos-conhecidos).
- **O modelo erra**, para mais e para menos. Leia também os inconclusivos e os rejeitados.
- **`deps` envia nome e versão dos pacotes** para o [OSV](https://osv.dev). O trecho de código vai apenas ao provedor de IA que você escolheu.
- Complementa SAST e revisão humana. Não substitui.

## Desenvolver

```sh
cargo test                              # núcleo e terminal; não chama modelo nenhum
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p sentinela-cli && cargo run -p sentinela-app
```

O [planejamento](docs/PLANEJAMENTO.md) mostra a arquitetura e as fases. As [decisões](docs/decisoes.md) separam as suas das que a IA tomou.

**Publicar uma versão:** suba `version` no `Cargo.toml`, leve para a `main` e rode **Actions › Publicar release**. Depois de publicar, o workflow instala a versão anterior e confere se ela se atualiza sozinha.

Projeto independente, sem ligação com a Anthropic, a Microsoft ou o GitHub. MIT.
