# diff

1. **Base**: use a que o usuário indicou. Sem indicação, omita `--base`: o programa usa a branch padrão do remoto e avisa se não achar. Para revisar só o último commit, a base é `HEAD~1`.
2. **Abrir**: `sentinela start --mode diff --level <nível> --lang <idioma> [--base <ref>]`. O programa grava `<exec>/mudanca.diff`, da base comum até os arquivos atuais, incluindo o que ainda não foi commitado. Arquivos novos fora do git não entram no diff: ele os lista, e você manda a lista aos caçadores.
3. **Especialistas**: rode `sentinela specialists <arquivos do diff>` e use até três por grupo, na ordem que sair.
4. **Repartir**: diff pequeno (até uns 10 arquivos) vai inteiro para um caçador. Acima disso, agrupe por funcionalidade respeitando o limite de áreas do nível. O mapeador não é necessário.
5. **Caçar**: mande a cada `security-hunter` o caminho do diff, os arquivos do grupo, os roteiros dos especialistas e a regra de reportar só o que a mudança cria, expõe ou piora. Peça também atenção ao que foi **removido** e a quem dependia disso. No nível `deep`, é um caçador por especialista.
6. Siga os passos 6 a 9 de [scan.md](scan.md).
