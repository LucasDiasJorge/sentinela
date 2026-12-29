---
nome: Injeção e entrada hostil | Injection and hostile input | Inyección y entrada hostil
peso: 3
cobre: SQL, comando, template, desserialização, caminho de arquivo, XML, expressão regular
codigo: (?i)FromSqlRaw|ExecuteSqlRaw|SqlQueryRaw|SqlCommand|CommandText|QueryAsync|\bquery\(|sqlx::query|cursor\.execute|\$queryRawUnsafe|Process\.Start|child_process|subprocess|os\.system|Command::new|TypeNameHandling|BinaryFormatter|pickle|yaml\.load|Path\.Combine|path\.join|ZipFile|XmlDocument|XmlReader|XPath|\beval\(|new Function|render_template_string
---

# Injeção e entrada hostil

Procure o ponto em que um dado vira **instrução** para outro interpretador: banco, shell, sistema de arquivos, desserializador, motor de template.

## Perguntas que decidem

1. O dado chega como parâmetro ou como pedaço do texto da instrução?
2. Se há validação, ela é uma lista do que pode ou do que não pode? Acontece antes ou depois de decodificar?
3. O valor veio do banco? Então quem o gravou, e com que cuidado?
4. O nome de tabela, coluna ou ordenação vem do cliente? Parâmetro não protege identificador.

## Onde costuma falhar

- **SQL no .NET**: `FromSqlRaw`, `ExecuteSqlRaw` e `SqlQueryRaw` com `$"..."` ou `+`; `SqlCommand` montado por texto; no Dapper, `$"` dentro da consulta; `ORDER BY` vindo da query string.
- **SQL em outros**: `$queryRawUnsafe` no Prisma; `sqlx::query(&format!(...))`; f-string em `cursor.execute`.
- **NoSQL**: objeto no lugar de texto vira operador (`{"$ne": null}`), porque o tipo do TypeScript não existe em execução.
- **Comando**: `child_process.exec` com template string, `subprocess` com `shell=True`, `Command` chamando `sh -c` ou `cmd /C`, `Process.Start` com `Arguments` concatenado. Mesmo sem shell, um valor iniciado por `-` pode virar opção do programa.
- **Desserialização**: `TypeNameHandling` diferente de `None`, `BinaryFormatter`, `pickle`, `yaml.load` sem carregador seguro, tipo escolhido pela mensagem.
- **Caminho**: `Path.Combine`, `path.join` e `PathBuf::join` descartam a base se a segunda parte for absoluta, e nenhum deles barra `..`. Zip ou tar extraído sem conferir o destino de cada item.
- **XML**: `DtdProcessing.Parse`, `XmlResolver` definido à mão, XPath concatenado.
- **Expressão regular**: repetição dentro de repetição sobre texto do usuário, sem limite de tempo.
- **JavaScript**: junção recursiva de JSON do cliente que aceita `__proto__` e `constructor`.

## Parece falha e não é

- `FromSql` e `FromSqlInterpolated` com `$"..."`: o EF Core transforma cada valor em parâmetro.
- `prisma.$queryRaw` com template marcado e `sqlx::query!`.
- Consulta montada por texto quando todas as partes são constantes do código ou saem de uma lista fechada.
- `XmlDocument` no .NET atual sem `XmlResolver`: não resolve entidade externa por padrão.
- `ProcessStartInfo.ArgumentList` com nome de programa fixo.
- Script de migração ou ferramenta que só o desenvolvedor roda.

## Prova mínima

A entrada controlada por alguém não confiável, cada passo até a instrução e a linha em que ela é montada, mostrando que nada no meio parametriza ou restringe.
