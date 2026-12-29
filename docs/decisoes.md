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
