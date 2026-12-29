# diff

1. **Base**: use a que o usuário indicou. Sem indicação, omita `--base`: o programa usa a branch padrão do remoto e avisa se não achar. Para revisar só o último commit, a base é `HEAD~1`.
2. **Abrir**: `sentinela start --mode diff --level <nível> --lang <idioma> [--base <ref>]`. O programa grava `<exec>/mudanca.diff`, da base comum até os arquivos atuais, incluindo o que ainda não foi commitado. Arquivos novos fora do git não entram no diff: ele os lista, e você manda a lista aos caçadores.
3. **Repartir**: diff pequeno (até uns 10 arquivos) vai inteiro para um caçador. Acima disso, agrupe por funcionalidade respeitando o limite de áreas do nível. O mapeador não é necessário.
4. **Caçar**: mande a cada `security-hunter` o caminho do diff, os arquivos do grupo e a regra de reportar só o que a mudança cria, expõe ou piora. No nível `deep`, o segundo caçador olha o que foi **removido** e quem dependia disso.
5. Siga os passos 5 a 8 de [scan.md](scan.md).
