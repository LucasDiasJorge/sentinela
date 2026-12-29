---
nome: Documentos fiscais | Brazilian tax documents | Documentos fiscales
peso: 4
cobre: NF-e, NFC-e, CT-e e NFS-e, assinatura XML, certificado A1, eventos, comunicação com a SEFAZ
arquivos: (^|[/_.\-a-z])(NFC?e|Nfc?e|CTe|Cte|NFSe|Nfse)([A-Z/_.\-]|$)|(^|[/_.\-])(nfc?e|cte|nfse)([/_.\-]|$)|(?i:sefaz|danfe|fiscal)
codigo: (?i)infNFe|infEvento|chNFe|chave_?de_?acesso|chaveAcesso|SignedXml|X509Certificate2|\.pfx\b|\btpAmb\b|\bcStat\b|\bnProt\b|NFeAutorizacao|RecepcaoEvento|distDFe|\bDANFE\b|\bCFOP\b
---

# Documentos fiscais

Um documento fiscal tem valor legal e leva o dado comercial de duas empresas. As falhas que importam: **emitir ou cancelar em nome de outro**, **ler nota de quem não é seu cliente** e **aceitar XML forjado**.

## Perguntas que decidem

1. O CNPJ do emitente é conferido contra o cliente logado, ou vem do XML ou do corpo da requisição?
2. Ao receber XML de terceiros, o sistema valida a assinatura, confere **qual** elemento ela cobre e lê o dado desse mesmo elemento?
3. Que certificado assina cada pedido, quem escolhe e onde estão o arquivo e a senha?
4. Um evento repetido (cancelamento, carta de correção, manifestação) é reconhecido como repetido?
5. O que separa produção (`tpAmb` 1) de homologação (`tpAmb` 2), e quem consegue trocar?

## Onde costuma falhar

- **Consulta por chave de acesso** sem filtrar a empresa. A chave não é segredo: ela está impressa no DANFE, e boa parte é previsível (UF, mês, CNPJ, modelo, série, número).
- **XML, PDF ou DANFE** por endereço público, com a chave ou um id sequencial como única barreira.
- **Certificado A1**: `.pfx` ou a senha no repositório, em tabela sem cifra ou em log; certificado de um cliente usado para outro por cache com chave errada; `X509Certificate2` gravado em disco e não removido.
- **Assinatura XML**: `CheckSignature()` sem informar o certificado, que só prova que a assinatura combina com a chave que veio dentro do próprio XML; cadeia ICP-Brasil não conferida; `Reference` que aponta para um `Id` diferente do elemento lido, ou dois elementos com o mesmo `Id`.
- **XML recebido** com DTD habilitada, sem limite de tamanho ou lido por posição em vez de namespace.
- **Autorização forjada**: aceitar `cStat` e `nProt` do arquivo enviado, sem consultar a SEFAZ ou validar o `protNFe`.
- **Eventos**: `nSeqEvento` escolhido pelo cliente; cancelamento sem conferir prazo, situação e dono; nova tentativa que gera outro evento após tempo esgotado, sem consultar o anterior.
- **Numeração**: série e número calculados com `MAX + 1` sem trava.
- **Log** com o XML inteiro: leva CPF, endereço, itens e preços.

## Parece falha e não é

- RSA com SHA-1 na assinatura do documento: é o que o padrão da NF-e pede. O projeto não pode trocar sozinho.
- Chave de acesso com letras: o CNPJ alfanumérico vale desde julho de 2026. Uma validação que só aceita dígitos é defeito de compatibilidade, e não vulnerabilidade.
- Chave de acesso em log ou URL interna, sem o conteúdo da nota.
- `tpAmb` fixo em homologação dentro de teste.
- XSD oficial ou certificado de exemplo público no repositório.
- Comunicação com certificado de cliente (mTLS) à SEFAZ: é obrigatória.

## Prova mínima

De quem é o documento, a linha que o busca, altera ou assina e a falta da conferência de empresa ou de assinatura. Em XML forjado, o elemento que a assinatura cobre e o elemento que o código lê.
