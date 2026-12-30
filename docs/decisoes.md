# Registro de decisões

Separado por quem decidiu. As da IA são propostas em vigor: se discordar, troque a coluna "Situação" e abra a mudança.

## Decididas por você

| # | Decisão |
| --- | --- |
| V1 | Agendador em Rust, com ícone na área de ícones ocultos |
| V2 | `semantic-kernel-rs` para escolher provedor, modelo e esforço |
| V3 | Comandos em inglês; resposta no idioma do usuário |
| V4 | Tela simples com os jobs que já rodaram |
| V5 | Repositório próprio, com commits no seu nome |
| V6 | Tela com o visual e a navegação do Crivo |
| V7 | Modelo escolhido em uma lista, e não digitado |
| V8 | Atualização automática |
| V9 | Relatório com pesquisa e filtros |
| V10 | O app e a skill com a mesma estrutura de especialistas |
| V11 | Vários projetos por agendamento |
| V12 | Token do GitHub como opção ao `gh` |
| V13 | Análise em paralelo, com a quantidade configurável |
| V14 | Navegação pelas setas: entrou na 0.8 e saiu na 0.9, a seu pedido |
| V15 | Voltar e avançar como no Chrome |
| V16 | Barra de progresso geral e de cada projeto |
| V17 | Relatórios organizados numa pasta em Downloads |

## Decididas pela IA, para você revisar

### A1. Regras em um núcleo Rust, e não no script em Node
- **Por quê:** o app e a skill precisam das mesmas regras. Duas implementações divergiriam na primeira correção. De quebra, o Node deixa de ser requisito.
- **Alternativa:** manter o script e chamá-lo pelo app. Menos código novo, mais uma dependência na máquina.
- **Situação:** em vigor.

### A2. Tauri 2 com HTML, CSS e JS puros
- **Por quê:** é o que você já usa no Crivo, gera instalador e resolve bandeja, notificação e início com o Windows. Sem passo de build no front.
- **Alternativa:** `tray-icon` com egui. Binário menor e sem WebView2, mas o instalador e as telas seriam feitos à mão.
- **Situação:** em vigor.

### A3. Agendador dentro do app, e não no Agendador de Tarefas do Windows
- **Por quê:** fila, progresso ao vivo, botão de parar e recuperação de horário perdido ficam em um lugar só.
- **Custo:** com o app fechado, nada roda. Por isso ele inicia com o Windows, opção que dá para desligar.
- **Situação:** em vigor.

### A4. Dois executáveis: `sentinela` e `sentinela-app`
- **Por quê:** no Windows, um programa de janela não escreve no terminal que o chamou, e um de console abre uma janela preta na bandeja.
- **Situação:** em vigor.

### A5. Decisão por votos com ângulos diferentes
- **Por quê:** três céticos com a mesma pergunta tendem a errar juntos. Cada um olha uma coisa: alcance, defesa ou consequência. Voto sem uma linha que exista vale como "incerto".
- **Custo:** três chamadas a cada cinco achados.
- **Situação:** em vigor.

### A6. A impressão digital do achado ignora a classificação CWE
- **Por quê:** o modelo pode classificar a mesma falha de formas diferentes entre execuções, e ela voltaria a ser "nova". Para **aceitar um risco**, porém, a CWE conta: aceitar uma falha não esconde outra na mesma linha.
- **Situação:** em vigor.

### A7. Arquivos JSON, e não SQLite
- **Por quê:** são poucas centenas de jobs, fáceis de abrir e de apagar. Um banco só se paga se surgirem consultas de verdade.
- **Situação:** em vigor.

### A8. Repositório privado
- **Por quê:** tornar público é um clique; o contrário não desfaz o que já foi copiado.
- **Situação:** em vigor.

### A9. A lista de modelos do Copilot vem do CLI instalado
- **Por quê:** o `copilot help config` traz os modelos daquela versão. Uma lista fixa envelheceria a cada atualização. Se o CLI não responder, vale uma lista curta embutida.
- **Limite:** o CLI lista o que conhece, e não o que o seu plano libera. O Claude Code não tem consulta parecida, então a lista dele é mantida em `nucleo/src/modelos.rs`.
- **Situação:** em vigor.

### A10. CSS copiado do Crivo, sem o tema Vidro
- **Por quê:** tokens, temas e peças são os mesmos arquivos, então os dois apps ficam iguais. O Vidro depende de efeitos da janela que aumentariam a parte específica do Windows.
- **Custo:** uma mudança de estilo no Crivo precisa ser trazida à mão. `crivo.css` só tem o que veio de lá; o resto fica em `sentinela.css`.
- **Situação:** em vigor.

### A11. Atualização pelo instalador da release, com hash, em vez do atualizador do Tauri
- **Por quê:** o do Tauri exige um par de chaves de assinatura e um endereço público. Com o repositório privado, o app baixa com um token (A18) ou com o `gh` da máquina. É o caminho do Crivo, com a instalação feita sozinha.
- **O que protege:** a versão só anda para a frente, e o instalador é conferido com o `SHA256SUMS.txt` ao baixar e de novo ao executar.
- **O que não protege:** quem puder publicar release no seu repositório publica também o hash. Uma assinatura com chave fora do GitHub fecharia isso, e vale a pena se o repositório ficar público ou ganhar outros colaboradores.
- **Quando instala:** janela fechada, nenhum job na fila e nenhum horário nos próximos 3 minutos. Uma versão que não pegou não é tentada sozinha de novo.
- **Situação:** em vigor.

### A12. Dez especialistas, escolhidos pelo que existe no código
- **Por quê:** um caçador que procura de tudo passa por cima do que é próprio de cada assunto. Com um roteiro curto, ele responde a perguntas concretas, e o cético recebe os enganos comuns daquele assunto.
- **Como escolhe:** expressões regulares dizem quais assuntos aparecem e onde, sem gastar token. O mapeador lê e distribui até três por área. Se ele não escolher, vale a ordem dos indícios.
- **Alternativa:** um agente por especialista em toda área. É o que o nível `deep` faz, e custa até três vezes mais chamadas de caça.
- **Situação:** em vigor.

### A13. Roteiros próprios, e não os do plugin Claude Security
- **Por quê:** a licença do plugin não permite usar nenhuma parte dele com um produto que não seja da Anthropic, e a Sentinela roda no Copilot. Os roteiros foram escritos do zero, a partir de conhecimento público de segurança (CWE, OWASP e o leiaute da NF-e).
- **Consequência:** nada do plugin pode ser copiado ou adaptado para cá, nem em mudanças futuras.
- **Situação:** em vigor.

### A14. Uma tela de relatório só, no app e no HTML
- **Por quê:** duas telas divergiriam na primeira mudança. O `relatorio.js` do app vai embutido no `relatorio.html`, com os dados em JSON.
- **Segurança:** o relatório mostra texto de modelo e de código alheio. Tudo entra como texto, e a política da página só deixa rodar os scripts com o hash certo. Segredos nas linhas em volta de um achado saem como `***`.
- **O que é só do HTML:** o panorama, o CSV e os filtros no endereço. A leitura lado a lado aparece nos dois, quando há largura.
- **Custo:** o HTML precisa de JavaScript. Para ler sem ele, há o `relatorio.md`.
- **Situação:** em vigor.

### A15. A evolução só compara execuções iguais
- **Por quê:** se uma execução não olhou dependências, o total cai sem que nada tenha melhorado. Entram na evolução as do mesmo alvo que fizeram as mesmas checagens, até 14.
- **Limite:** o nível (`quick`, `normal`, `deep`) não separa. Uma varredura mais funda pode subir o total só por ter procurado mais.
- **Situação:** em vigor.

### A16. Um job por projeto, reunidos por lote
- **Por quê:** a comparação com a execução anterior, os riscos aceitos e o `/security fix` dependem do repositório. Varrer todos como um só perderia isso. Cada projeto tem o próprio job, e os disparados juntos levam o mesmo `lote`.
- **Relatório reunido:** é montado na hora, a partir do de cada projeto, e fica na pasta de dados do app. Ele leva o caminho dos repositórios, para abrir o código no VS Code: tire-o antes de mandar o arquivo para alguém, ou mande o de cada projeto, que não leva.
- **Um por vez:** valeu até a 0.7. Desde a 0.8, projetos rodam em paralelo (A19).
- **Situação:** em vigor.

### A17. Certificados validados pelo sistema, e não por uma lista embutida
- **Por quê:** a lista embutida recusava a rede de empresa que inspeciona HTTPS, com o erro `UnknownIssuer`. A autoridade dela está instalada no Windows, e é nele que o navegador e o `gh` confiam. Vale para a atualização e para a consulta ao OSV.
- **Não foi feito:** uma opção de ignorar certificado. Ela deixaria qualquer um na rede trocar o instalador.
- **Limite:** quem controla a autoridade instalada na máquina pode ler e alterar esse tráfego, inclusive o hash que confere o instalador. É a mesma confiança que você já dá à rede ao usar o navegador nela.
- **Como se prova:** o CI cria uma autoridade, confere que o app a recusa, instala-a no Windows e confere que passa a aceitar.
- **Situação:** em vigor.

### A18. O token fica no cofre do sistema e só vai para a API do GitHub
- **Por quê:** no `config.json`, ele estaria em texto puro. No Gerenciador de Credenciais do Windows, fica cifrado com a sua conta. A tela só sabe se há um token, e não qual.
- **Ordem:** token, sem login e `gh`. Se um falhar, o seguinte é tentado.
- **Cuidados:** ele é conferido no GitHub antes de ser guardado. O endereço para onde vai é montado pelo programa, e não lido da resposta, e um redirecionamento não o leva junto.
- **O que pedir ao GitHub:** só leitura, só deste repositório e com validade. O link dos Ajustes já abre assim.
- **Situação:** em vigor.

### A19. Uma fila só de agentes para todos os projetos, com preferência para o mais antigo
- **Por quê:** se cada projeto tivesse a própria cota, mais projetos multiplicariam os processos na máquina. O limite de agentes vale para tudo o que roda.
- **Preferência:** a vaga livre vai para o projeto que começou antes. Assim um termina e mostra resultado, em vez de todos andarem devagar juntos.
- **Prazo:** o relógio de cada projeto só conta enquanto há agente dele trabalhando; esperar vaga não gasta o tempo. Mapear e caçar usam até 75% do prazo, e o resto fica para contestar o que foi achado.
- **Limite do provedor:** quando ele pede calma, a chamada espera de 20 segundos a 5 minutos e tenta de novo. Cota do mês esgotada não é tentada de novo.
- **Padrão:** 3 projetos e 6 agentes. É um palpite: falta medir com uso real.
- **Situação:** em vigor.

### A20. Código igual reaproveita os achados da IA, só nos horários
- **Quando:** mesmo commit, sem mudança local, as mesmas opções (modelo, esforço, nível, especialistas, foco e versão dos prompts), execução completa e com menos de 30 dias. Qualquer diferença refaz tudo.
- **Por quê não no Rodar agora:** quem clica quer uma análise nova, e outra passada do modelo pode achar o que a primeira não achou.
- **O que se perde:** essa segunda chance, nos horários. Dá para desligar em cada agendamento.
- **O relatório diz** quando os achados vieram de uma execução anterior, e de qual.
- **Situação:** em vigor.

### A21. A barra conta etapas vencidas, e não prevê tempo
- **Por quê:** o total de chamadas só se sabe aos poucos, e a duração de cada uma varia demais para prometer um horário. Cada etapa ocupa uma faixa fixa (conferir até 5%, mapear até 15%, procurar até 75%, contestar até 99%) e, dentro dela, a barra anda com o que terminou de verdade.
- **Geral:** a média dos projetos, cada um com o mesmo peso. Um que falhou ou foi parado conta como vencido.
- **Limite:** projetos grandes demoram mais e pesam igual. As faixas são um palpite: falta medir com uso real.
- **Situação:** em vigor.

### A22. As setas saíram também do `relatorio.html`
- **Por quê:** o pedido foi excluir a navegação por setas, e ter um comportamento no app e outro no arquivo confundiria. Ficou só a `/`, que leva à pesquisa.
- **Situação:** em vigor.

### A23. Em Downloads fica uma cópia, e não o original
- **Por quê:** a comparação com a execução anterior, o `/security fix` e a abertura do código no VS Code leem o original dentro do repositório. Mudá-lo de lugar quebraria os três.
- **Organização:** agendamento, data e, com mais de um projeto, a pasta `Projetos`. O geral fica sozinho em cima, para não se perder entre os outros.
- **Sem caminhos da máquina:** a cópia é a que se manda para alguém.
- **Ligada por padrão**, e copia também os relatórios que já existiam. O que você apagar de lá não volta sozinho.
- **Situação:** em vigor.

### A24. As respostas dos agentes ficam guardadas até a análise terminar
- **Por quê:** no profundo são dezenas de chamadas por projeto. Refazer todas por causa de uma falha gasta o plano à toa.
- **Quando vale:** só ao continuar. **Rodar agora** apaga o que havia e pergunta tudo. A resposta só serve para a mesma pergunta, com o mesmo modelo, e enquanto nenhum arquivo do alvo tiver mudado de tamanho ou de data.
- **Onde:** `.sentinela/parciais/` do repositório, fora do git, como os relatórios. Some quando a análise termina ou depois de 14 dias.
- **Situação:** em vigor.

### A25. "Incompleto" é um resultado à parte
- **Por quê:** um relatório sem achados em que metade dos agentes não respondeu parecia um projeto sem problemas.
- **Situação:** em vigor.

### A26. O registro fica só na máquina
- **O que guarda:** abertura, começo e fim de cada job, erros da tela e falhas internas. Nem código nem achados. São dois arquivos de até 1 MB.
- **O que não faz:** não envia nada a ninguém.
- **Situação:** em vigor.
