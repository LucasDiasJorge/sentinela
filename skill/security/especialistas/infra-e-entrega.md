---
nome: Infraestrutura e entrega | Infrastructure and delivery | Infraestructura y entrega
peso: 2
cobre: GitHub Actions, Docker, Terraform, Azure, Kubernetes, configuração de produção
arquivos: (?i)(^|/)\.github/workflows/|dockerfile|docker-compose|compose\.ya?ml$|\.(tf|bicep)$|azure-pipelines|appsettings.*\.json$|(^|/)(k8s|helm|charts)/|nginx.*\.conf$|\.env(\.|$)|release.*\.(ya?ml|sh|ps1)$
codigo: (?i)pull_request_target|AuthorizationLevel\.Anonymous|UseDeveloperExceptionPage|DefaultAzureCredential|privileged:\s*true|docker\.sock
---

# Infraestrutura e entrega

Quem altera o que constrói ou publica o sistema não precisa de falha no código.

## Perguntas que decidem

1. Que gatilho roda com segredo, e quem de fora consegue acioná-lo?
2. Que texto escrito por outra pessoa entra em um comando do pipeline?
3. O que esta identidade consegue fazer além do que precisa?
4. O serviço está acessível de onde? Compare a porta aberta com quem deveria usá-la.

## Onde costuma falhar

- **GitHub Actions**: `pull_request_target` ou `workflow_run` que baixa e executa o código do PR; `${{ github.event.* }}`, título, nome de branch ou comentário dentro de `run:`; `permissions` ausente ou `write-all`; action de terceiro presa a tag móvel em job com segredo; executor próprio em repositório público; cache ou artefato de PR usado em job de publicação.
- **Docker**: segredo em `ARG`, `ENV` ou camada copiada; `docker.sock` montado; `privileged`; porta de banco publicada em todas as interfaces; `COPY .` sem `.dockerignore`, levando `.git` e `.env`.
- **Azure**: identidade com `Owner` ou `Contributor` na assinatura; armazenamento com acesso público; função com `AuthorizationLevel.Anonymous` que altera dado; SAS longa; Key Vault sem restrição de rede nem de papel; conexão com senha onde a identidade gerenciada serviria.
- **Terraform e Bicep**: `0.0.0.0/0` em porta administrativa; estado com segredo em lugar compartilhado.
- **Kubernetes**: contêiner como root com `hostPath`; conta de serviço com permissão no cluster inteiro; segredo em `ConfigMap`.
- **Configuração**: página de erro detalhada, Swagger ou painel administrativo ativos em produção; `appsettings.json` com senha real; `AllowedHosts` aberto quando o host decide algo.
- **Túnel** (Tailscale Funnel, ngrok, Cloudflare Tunnel) para serviço escrito para a rede interna, sem login próprio.
- **Atualização do produto**: instalador ou script baixado sem conferir assinatura nem hash.

## Parece falha e não é

- `pull_request` comum: de fork, roda sem segredo e com token só de leitura.
- `${{ }}` com valor que só o dono define, ou passado por `env:` e usado entre aspas.
- Senha de exemplo em compose de desenvolvimento, com porta em `127.0.0.1`.
- Action oficial do GitHub presa a versão principal.
- Swagger ativo sob condição de ambiente de desenvolvimento.
- Imagem sem tag fixa: é higiene, e não vulnerabilidade.

## Prova mínima

Quem aciona, a linha onde o controle é perdido e o que se alcança: um segredo, uma publicação ou um recurso da nuvem. Em permissão ampla, a ação perigosa concreta que ela libera.
