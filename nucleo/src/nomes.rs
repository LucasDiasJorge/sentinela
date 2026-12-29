//! O nome curto das classes de achado: "CWE-639" sozinho não diz nada a quem lê.

/// Número, português, inglês, espanhol.
const CWES: &[(u16, [&str; 3])] = &[
    (
        20,
        [
            "Entrada sem validação",
            "Improper input validation",
            "Entrada sin validación",
        ],
    ),
    (
        22,
        [
            "Caminho de arquivo manipulado",
            "Path traversal",
            "Ruta de archivo manipulada",
        ],
    ),
    (77, ["Injeção de comando", "Command injection", "Inyección de comando"]),
    (78, ["Injeção de comando", "Command injection", "Inyección de comando"]),
    (
        79,
        [
            "Script injetado na página (XSS)",
            "Cross-site scripting (XSS)",
            "Script inyectado en la página (XSS)",
        ],
    ),
    (89, ["Injeção de SQL", "SQL injection", "Inyección de SQL"]),
    (94, ["Injeção de código", "Code injection", "Inyección de código"]),
    (
        95,
        [
            "Texto executado como código",
            "Eval injection",
            "Texto ejecutado como código",
        ],
    ),
    (117, ["Injeção em log", "Log injection", "Inyección en registros"]),
    (
        119,
        [
            "Acesso fora do limite da memória",
            "Memory buffer overflow",
            "Acceso fuera de los límites de memoria",
        ],
    ),
    (
        120,
        [
            "Cópia sem conferir o tamanho",
            "Unchecked buffer copy",
            "Copia sin verificar el tamaño",
        ],
    ),
    (
        125,
        [
            "Leitura fora do limite",
            "Out-of-bounds read",
            "Lectura fuera de límites",
        ],
    ),
    (
        190,
        ["Estouro de inteiro", "Integer overflow", "Desbordamiento de entero"],
    ),
    (
        200,
        ["Informação exposta", "Information exposure", "Información expuesta"],
    ),
    (
        209,
        [
            "Erro que revela detalhes",
            "Revealing error message",
            "Error que revela detalles",
        ],
    ),
    (
        269,
        [
            "Privilégio mal controlado",
            "Improper privilege management",
            "Privilegios mal controlados",
        ],
    ),
    (
        284,
        [
            "Controle de acesso falho",
            "Improper access control",
            "Control de acceso deficiente",
        ],
    ),
    (
        285,
        ["Autorização falha", "Improper authorization", "Autorización deficiente"],
    ),
    (
        287,
        [
            "Autenticação falha",
            "Improper authentication",
            "Autenticación deficiente",
        ],
    ),
    (
        295,
        [
            "Certificado sem validação",
            "Improper certificate validation",
            "Certificado sin validar",
        ],
    ),
    (
        306,
        [
            "Função crítica sem login",
            "Missing authentication",
            "Función crítica sin autenticación",
        ],
    ),
    (
        307,
        [
            "Tentativas de login sem limite",
            "Unlimited login attempts",
            "Intentos de acceso sin límite",
        ],
    ),
    (
        312,
        [
            "Dado sensível sem cifra",
            "Cleartext storage",
            "Dato sensible sin cifrar",
        ],
    ),
    (
        319,
        [
            "Dado enviado sem cifra",
            "Cleartext transmission",
            "Dato enviado sin cifrar",
        ],
    ),
    (
        321,
        ["Chave fixa no código", "Hard-coded key", "Clave fija en el código"],
    ),
    (327, ["Criptografia fraca", "Weak cryptography", "Criptografía débil"]),
    (328, ["Hash fraco", "Weak hash", "Hash débil"]),
    (
        330,
        ["Aleatório previsível", "Predictable randomness", "Aleatorio predecible"],
    ),
    (
        338,
        ["Aleatório previsível", "Predictable randomness", "Aleatorio predecible"],
    ),
    (
        345,
        [
            "Origem do dado não conferida",
            "Unverified data authenticity",
            "Origen del dato sin verificar",
        ],
    ),
    (
        347,
        [
            "Assinatura mal conferida",
            "Improper signature verification",
            "Firma mal verificada",
        ],
    ),
    (
        352,
        [
            "Ação em nome da vítima (CSRF)",
            "Cross-site request forgery (CSRF)",
            "Acción en nombre de la víctima (CSRF)",
        ],
    ),
    (362, ["Condição de corrida", "Race condition", "Condición de carrera"]),
    (367, ["Condição de corrida", "Race condition", "Condición de carrera"]),
    (384, ["Sessão fixada", "Session fixation", "Sesión fijada"]),
    (
        400,
        [
            "Consumo sem limite",
            "Uncontrolled resource consumption",
            "Consumo sin límite",
        ],
    ),
    (
        416,
        ["Uso de memória liberada", "Use after free", "Uso de memoria liberada"],
    ),
    (
        434,
        [
            "Upload de arquivo perigoso",
            "Dangerous file upload",
            "Carga de archivo peligroso",
        ],
    ),
    (
        502,
        [
            "Desserialização de dado hostil",
            "Deserialization of untrusted data",
            "Deserialización de datos hostiles",
        ],
    ),
    (
        522,
        [
            "Credencial mal protegida",
            "Insufficiently protected credentials",
            "Credencial mal protegida",
        ],
    ),
    (
        532,
        [
            "Dado sensível em log",
            "Sensitive data in logs",
            "Dato sensible en registros",
        ],
    ),
    (601, ["Redirecionamento aberto", "Open redirect", "Redirección abierta"]),
    (
        611,
        [
            "Entidade externa em XML (XXE)",
            "XML external entity (XXE)",
            "Entidad externa en XML (XXE)",
        ],
    ),
    (
        613,
        [
            "Sessão que não expira",
            "Insufficient session expiration",
            "Sesión que no expira",
        ],
    ),
    (
        639,
        [
            "Acesso a registro de outro dono",
            "Access to another owner's record",
            "Acceso a un registro ajeno",
        ],
    ),
    (
        732,
        [
            "Permissão ampla demais",
            "Overly broad permission",
            "Permiso demasiado amplio",
        ],
    ),
    (
        770,
        ["Consumo sem limite", "Allocation without limits", "Consumo sin límite"],
    ),
    (
        787,
        [
            "Escrita fora do limite",
            "Out-of-bounds write",
            "Escritura fuera de límites",
        ],
    ),
    (
        798,
        [
            "Credencial fixa no código",
            "Hard-coded credentials",
            "Credencial fija en el código",
        ],
    ),
    (
        829,
        [
            "Código de origem não confiável",
            "Untrusted code inclusion",
            "Código de origen no confiable",
        ],
    ),
    (
        862,
        ["Autorização ausente", "Missing authorization", "Autorización ausente"],
    ),
    (
        863,
        [
            "Autorização incorreta",
            "Incorrect authorization",
            "Autorización incorrecta",
        ],
    ),
    (
        915,
        [
            "Campo que o cliente não deveria alterar",
            "Mass assignment",
            "Campo que el cliente no debería cambiar",
        ],
    ),
    (
        918,
        [
            "Requisição forjada pelo servidor (SSRF)",
            "Server-side request forgery (SSRF)",
            "Solicitud falsificada por el servidor (SSRF)",
        ],
    ),
    (943, ["Injeção em consulta", "Query injection", "Inyección en consulta"]),
    (
        1321,
        [
            "Protótipo alterado (JavaScript)",
            "Prototype pollution",
            "Prototipo alterado (JavaScript)",
        ],
    ),
    (
        1333,
        [
            "Expressão regular lenta",
            "Inefficient regular expression",
            "Expresión regular lenta",
        ],
    ),
];

/// As regras de segredo cujo nome não é uma marca.
const REGRAS: &[(&str, [&str; 3])] = &[
    ("private-key", ["Chave privada", "Private key", "Clave privada"]),
    ("url-password", ["Senha em URL", "Password in URL", "Contraseña en URL"]),
    (
        "connection-string",
        [
            "Senha em string de conexão",
            "Password in connection string",
            "Contraseña en cadena de conexión",
        ],
    ),
    (
        "generic",
        [
            "Segredo escrito no código",
            "Hard-coded secret",
            "Secreto escrito en el código",
        ],
    ),
];

/// O nome de `CWE-639` ou de uma regra de segredo, se for um dos conhecidos.
pub fn da_classe(classe: &str, idioma: &str) -> Option<&'static str> {
    let nomes = match classe.strip_prefix("CWE-") {
        Some(n) => {
            let n: u16 = n.parse().ok()?;
            &CWES[CWES.binary_search_by_key(&n, |(n, _)| *n).ok()?].1
        }
        None => &REGRAS.iter().find(|(id, _)| *id == classe)?.1,
    };
    Some(nomes[crate::idioma::coluna(idioma)])
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_o_nome_no_idioma() {
        assert!(CWES.is_sorted_by_key(|(n, _)| *n), "a busca é binária");
        assert_eq!(da_classe("CWE-89", "pt-BR"), Some("Injeção de SQL"));
        assert_eq!(da_classe("CWE-1333", "de"), Some("Inefficient regular expression"));
        assert_eq!(da_classe("CWE-9999", "pt"), None);
        assert_eq!(da_classe("GHSA-x", "pt"), None);
        assert_eq!(da_classe("generic", "pt"), Some("Segredo escrito no código"));
    }
}
