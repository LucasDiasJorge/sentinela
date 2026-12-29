---
nome: Dados pessoais e criptografia | Personal data and cryptography | Datos personales y criptografía
peso: 2
cobre: senha, chave, cifra, aleatoriedade, TLS, dado pessoal em log e em resposta
codigo: (?i)MD5|SHA1|SHA256|\bAes\b|TripleDES|CipherMode|RNGCryptoServiceProvider|new Random|Math\.random|bcrypt|argon2|Rfc2898|createCipher|createHash|ServerCertificateCustomValidationCallback|rejectUnauthorized|verify\s*=\s*False|danger_accept_invalid_certs|\bcpf\b|\bsenha\b|password_?hash|KeyVault|user-secrets
---

# Dados pessoais e criptografia

Cifra errada raramente aparece em teste: o sistema funciona. Procure **para que** cada operação serve, e só depois se o algoritmo dá conta.

## Perguntas que decidem

1. O hash protege senha, confere integridade ou só identifica um conteúdo? A exigência muda em cada caso.
2. De onde sai a chave, quem consegue lê-la e o que acontece quando ela precisa ser trocada?
3. O número aleatório protege alguma coisa (token, senha temporária, código)?
4. Que campo pessoal sai para log, resposta de API, planilha exportada ou ferramenta de terceiros?

## Onde costuma falhar

- **Senha** com hash rápido (MD5, SHA-1, SHA-256 direto), sem sal, ou cifrada de forma reversível.
- **Aleatório previsível** em token ou código: `new Random()`, `Math.random()`, `random` do Python, GUID tratado como segredo.
- **Cifra**: modo ECB, vetor inicial fixo ou zerado, CBC sem autenticação em dado que o cliente devolve, chave no código ou derivada de texto fixo.
- **Comparação** de assinatura ou token com `==` em rota pública, em vez de comparação em tempo constante.
- **TLS** que aceita qualquer certificado: callback que devolve `true`, `rejectUnauthorized: false`, `verify=False`, `danger_accept_invalid_certs`.
- **Log** com corpo inteiro da requisição, cabeçalho `Authorization`, CPF, senha ou token. Vale para rastreamento e para mensagem de exceção.
- **Resposta larga**: entidade do banco serializada inteira, levando hash de senha, campo interno ou dado de outra pessoa.
- **Cache e arquivo temporário** com dado pessoal sem prazo ou com permissão ampla.

## Parece falha e não é

- MD5 ou SHA-1 para nome de arquivo, ETag, chave de cache ou deduplicação sem adversário.
- SHA-1 exigido por um padrão externo, como a assinatura XML da NF-e. A troca não depende do projeto.
- `Random` em simulação, sorteio visual, espera entre tentativas ou dado de teste.
- Validação de certificado desligada só em código que não vai para produção. Confirme a condição que a liga.
- Chave lida de variável de ambiente ou cofre.
- CPF ou CNPJ mostrado a quem tem direito de vê-lo.

## Prova mínima

O dado protegido, a linha da operação e o que o atacante ganha com a fraqueza: qual valor ele prevê, decifra, forja ou lê.
