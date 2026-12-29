---
nome: Memória e código nativo | Memory and native code | Memoria y código nativo
peso: 3
cobre: Rust com unsafe, C, C++, FFI, limites, estouro aritmético, pânico em serviço
arquivos: (?i)\.(c|cc|cpp|cxx|h|hpp)$
codigo: \bunsafe\b|from_raw_parts|transmute|get_unchecked|extern "C"|\b(strcpy|strcat|sprintf|gets|memcpy|malloc|alloca)\s*\(|DllImport|LibraryImport|stackalloc|Marshal\.|from_[bl]e_bytes|TcpListener|tokio::net|\baxum::
---

# Memória e código nativo

Todo tamanho, índice e ponteiro que veio de fora é suspeito até alguém conferi-lo **antes** do uso.

## Perguntas que decidem

1. De onde vem cada tamanho, e qual é o maior valor que ele pode ter?
2. A conta que calcula o tamanho pode dar a volta?
3. Quem é o dono da memória, quando ela é liberada e quem ainda guarda o ponteiro?
4. Se isto entrar em pânico, cai uma requisição ou o serviço?

## Onde costuma falhar

- **C e C++**: cópia sem limite (`strcpy`, `sprintf`, `gets`); `memcpy` com tamanho do pacote; erro de um no laço; formato vindo de fora em `printf`; uso após liberar; liberação dupla no caminho de erro; `malloc` sem conferir o retorno.
- **Aritmética**: multiplicação de tamanho sem checagem; mistura de inteiro com e sem sinal; em Rust, estouro que dá a volta em release e `as` que trunca.
- **Rust com unsafe**: `from_raw_parts` com tamanho recebido; `get_unchecked` com índice externo; `transmute` para enum ou referência; `Send` ou `Sync` implementado à mão; função segura que só é segura se quem chama respeitar algo não escrito.
- **FFI**: ponteiro nulo não conferido; texto sem terminador; pânico que atravessa a fronteira; em C#, `DllImport` com buffer menor que o prometido.
- **Pânico**: `unwrap`, `expect`, índice direto ou divisão sobre dado remoto, quando derruba thread única, envenena um `Mutex` compartilhado ou encerra o processo.
- **Alocação**: tamanho declarado no cabeçalho reservado antes de ler o corpo; recursão sem limite em dado aninhado.
- **Protocolo binário**: campo de tamanho aceito sem comparar com o que chegou.

## Parece falha e não é

- Bloco `unsafe` com a condição conferida logo acima. Leia a condição, e não a palavra.
- `unwrap` sobre constante, sobre algo que acabou de ser conferido ou em teste.
- Pânico dentro de tarefa isolada por requisição, em que o servidor segue atendendo. É, no máximo, baixo impacto.
- `memcpy` com `sizeof` do destino.
- Aviso de ferramenta sobre função "proibida" com tamanho correto.

## Prova mínima

O valor externo, a conta ou cópia e o limite ultrapassado, com números: que entrada produz que tamanho e quanto passa do buffer.
