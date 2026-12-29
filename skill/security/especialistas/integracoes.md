---
nome: Integrações e APIs | Integrations and APIs | Integraciones y APIs
peso: 2
cobre: SSRF, webhook, upload, fila, chamada a terceiros, consumo sem limite
codigo: (?i)HttpClient|WebClient|axios|\bfetch\(|requests\.(get|post)|reqwest|webhook|IFormFile|multer|upload|ServiceBus|RabbitMQ|IConsumer|BlobServiceClient|S3Client|\bgrpc\b|SignalR|WebSocket|RateLimit|callback_?url
---

# Integrações e APIs

O sistema confia em algo que vem de fora, ou faz um pedido em nome de alguém de fora.

## Perguntas que decidem

1. Quem escolhe o destino da chamada: o código, a configuração ou o usuário?
2. Como o sistema sabe que o webhook ou a mensagem veio mesmo de quem diz?
3. O que acontece se a mesma mensagem chegar duas vezes, fora de ordem ou dias depois?
4. Quanto custa a maior requisição que alguém sem conta consegue enviar?

## Onde costuma falhar

- **SSRF**: URL do usuário em `HttpClient`, `fetch` ou `requests`; validação do host antes de seguir redirecionamento; bloqueio por texto que esquece IPv6, decimal e nome que resolve para rede interna. Na nuvem, o alvo é o endereço de metadados, que entrega credencial.
- **Webhook** sem conferir assinatura, com assinatura calculada sobre o corpo já reinterpretado, ou sem barrar repetição.
- **Upload**: tipo decidido pela extensão ou pelo `Content-Type` enviado; nome original usado no caminho; arquivo servido do mesmo domínio da aplicação; sem limite de tamanho.
- **Fila**: mensagem tratada como confiável só porque chegou por dentro. Veja quem consegue publicar.
- **Arquivo na nuvem**: endereço assinado com validade longa ou permissão de escrita desnecessária; contêiner público.
- **Consumo**: paginação sem teto, exportação sem limite, operação cara em rota anônima, consulta cuja profundidade o cliente escolhe.
- **Resposta de terceiro** usada sem conferir: valor monetário, papel ou endereço que volta de outra API.
- **WebSocket e SignalR**: conexão autenticada, mas método ou grupo sem checagem por mensagem.

## Parece falha e não é

- URL vinda de configuração do operador ou de lista fechada.
- Chamada a host fixo em que só o caminho ou a query variam, com o valor codificado.
- Falta de limite de requisições quando há gateway que o aplica e isso está no repositório. Se não estiver, registre como dúvida.
- Serviço que só escuta em `localhost`, sem túnel nem proxy configurado.
- Mensagem repetida que o consumidor já trata pelo id.

## Prova mínima

Quem controla o destino ou a mensagem, a linha que a usa e o que se alcança: um recurso interno, uma ação duplicada ou um serviço parado para todos.
