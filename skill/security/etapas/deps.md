# deps

1. Rode `sentinela deps`. O programa lê os lockfiles e projetos (Cargo, npm, NuGet, PyPI) e consulta o OSV. Só o nome e a versão dos pacotes saem da máquina. Se ele listar formatos que não leu, conte ao usuário.
2. Comece pelos críticos e altos. Para cada um, procure no código se a parte vulnerável é usada: que função o aviso cita, quem a chama e se um atacante controla a entrada. Diga o que achou, com `arquivo:linha`, ou que não deu para concluir.
3. Entregue em ordem: usado e alcançável, usado sem alcance claro, sem uso aparente. Traga a versão corrigida e o comando de atualização.
4. Se a correção pular de versão principal, avise que pode quebrar o código e cite o que conferir.

Não atualize nada sozinho.
