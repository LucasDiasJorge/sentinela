//! O idioma das respostas e dos textos fixos.
//!
//! Os rótulos existem em português, inglês e espanhol. O texto do modelo sai em qualquer
//! idioma; nos outros, os rótulos ficam em inglês.

/// Resolve `auto` pelo idioma do sistema.
pub fn resolver(escolhido: Option<&str>) -> String {
    match escolhido.map(str::trim) {
        Some(i) if !i.is_empty() && !i.eq_ignore_ascii_case("auto") => i.to_string(),
        _ => sys_locale::get_locale()
            // LANG=C num servidor
            .filter(|l| l.chars().take_while(|c| c.is_ascii_alphabetic()).count() >= 2)
            .unwrap_or_else(|| "en".into()),
    }
}

/// Como pedir o idioma ao modelo.
pub fn instrucao(idioma: &str) -> String {
    format!("Escreva todos os textos livres no idioma \"{idioma}\" (código BCP 47). Não traduza nomes de campos, valores fixos, caminhos nem código.")
}

pub(crate) fn coluna(idioma: &str) -> usize {
    match idioma
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "pt" => 0,
        "es" => 2,
        _ => 1,
    }
}

/// Os textos fixos do relatório: chave, português, inglês, espanhol.
const TEXTOS: &[(&str, [&str; 3])] = &[
    (
        "titulo",
        ["Relatório de segurança", "Security report", "Informe de seguridad"],
    ),
    ("alvo", ["Alvo", "Target", "Objetivo"]),
    (
        "tudo",
        ["repositório inteiro", "whole repository", "repositorio completo"],
    ),
    ("mudancas_desde", ["mudanças desde", "changes since", "cambios desde"]),
    ("commit", ["Commit", "Commit", "Commit"]),
    ("sem_git", ["sem git", "no git", "sin git"]),
    (
        "locais",
        ["com alterações locais", "with local changes", "con cambios locales"],
    ),
    ("inicio", ["Início", "Started", "Inicio"]),
    ("critical", ["Crítica", "Critical", "Crítica"]),
    ("high", ["Alta", "High", "Alta"]),
    ("medium", ["Média", "Medium", "Media"]),
    ("low", ["Baixa", "Low", "Baja"]),
    ("novos", ["Novos", "New", "Nuevos"]),
    ("novo", ["novo", "new", "nuevo"]),
    ("inconclusivos", ["Inconclusivos", "Inconclusive", "No concluyentes"]),
    ("rejeitados", ["Rejeitados", "Rejected", "Rechazados"]),
    (
        "confirmados",
        [
            "Vulnerabilidades no código",
            "Vulnerabilities in the code",
            "Vulnerabilidades en el código",
        ],
    ),
    (
        "nenhum",
        [
            "Nada confirmado. Isso não prova que o código está seguro: veja a cobertura.",
            "Nothing confirmed. That does not prove the code is safe: see the coverage.",
            "Nada confirmado. Eso no prueba que el código sea seguro: vea la cobertura.",
        ],
    ),
    (
        "divergencia",
        ["houve divergência", "reviewers disagreed", "hubo divergencia"],
    ),
    (
        "omitido",
        [
            "Trecho omitido por conter um segredo.",
            "Snippet left out because it holds a secret.",
            "Fragmento omitido por contener un secreto.",
        ],
    ),
    ("cenario", ["Cenário", "Scenario", "Escenario"]),
    ("caminho", ["Caminho", "Path", "Recorrido"]),
    ("recomendacao", ["Recomendação", "Recommendation", "Recomendación"]),
    ("origem", ["Origem", "Source", "Origen"]),
    ("angulo", ["Ângulo", "Angle", "Ángulo"]),
    ("voto", ["Voto", "Vote", "Voto"]),
    ("evidencia", ["Evidência", "Evidence", "Evidencia"]),
    ("alcance", ["alcance", "reach", "alcance"]),
    ("defesa", ["defesa", "defense", "defensa"]),
    ("consequencia", ["consequência", "consequence", "consecuencia"]),
    ("confirma", ["confirma", "confirms", "confirma"]),
    ("refuta", ["refuta", "refutes", "refuta"]),
    ("incerto", ["incerto", "unsure", "incierto"]),
    ("sem_linha", ["sem linha válida", "no valid line", "sin línea válida"]),
    ("sem_voto", ["não respondeu", "no answer", "no respondió"]),
    (
        "nota_inconclusivos",
        [
            "Faltou voto ou evidência para decidir. Vale um olhar humano.",
            "Votes or evidence were missing. Worth a human look.",
            "Faltó voto o evidencia para decidir. Vale una mirada humana.",
        ],
    ),
    (
        "nota_rejeitados",
        [
            "Pelo menos dois céticos apontaram a linha que impede o ataque. Eles também erram.",
            "At least two skeptics pointed to the line that stops the attack. They can be wrong too.",
            "Al menos dos escépticos señalaron la línea que impide el ataque. También se equivocan.",
        ],
    ),
    ("segredos", ["Segredos", "Secrets", "Secretos"]),
    (
        "nota_segredos",
        [
            "Revogue a chave antes de apagar a linha: ela continua no histórico do git.",
            "Revoke the key before deleting the line: it stays in the git history.",
            "Revoque la clave antes de borrar la línea: sigue en el historial de git.",
        ],
    ),
    (
        "no_historico",
        ["só no histórico", "history only", "solo en el historial"],
    ),
    (
        "dependencias",
        [
            "Dependências vulneráveis",
            "Vulnerable dependencies",
            "Dependencias vulnerables",
        ],
    ),
    (
        "nota_dependencias",
        [
            "Avisos do OSV. O aviso não prova que o seu código usa a parte vulnerável.",
            "OSV advisories. An advisory does not prove your code uses the vulnerable part.",
            "Avisos de OSV. El aviso no prueba que su código use la parte vulnerable.",
        ],
    ),
    ("pacote", ["Pacote", "Package", "Paquete"]),
    ("versao", ["Versão", "Version", "Versión"]),
    ("corrigida", ["Corrigida em", "Fixed in", "Corregida en"]),
    ("severidade", ["Severidade", "Severity", "Severidad"]),
    ("sem_nota", ["sem nota", "unrated", "sin nota"]),
    ("resumo", ["Resumo", "Summary", "Resumen"]),
    (
        "mudou",
        [
            "Desde a última execução",
            "Since the last run",
            "Desde la última ejecución",
        ],
    ),
    ("corrigido", ["corrigido", "fixed", "corregido"]),
    (
        "nao_reapareceu",
        [
            "não reapareceu, mas o código continua igual",
            "not reported again, but the code is unchanged",
            "no reapareció, pero el código sigue igual",
        ],
    ),
    ("aceitos", ["Riscos aceitos", "Accepted risks", "Riesgos aceptados"]),
    ("cobertura", ["Cobertura", "Coverage", "Cobertura"]),
    ("examinado", ["Examinado", "Examined", "Examinado"]),
    ("fora", ["Fora", "Left out", "Fuera"]),
    ("limites", ["Limites", "Limits", "Límites"]),
    ("duvidas", ["Dúvidas em aberto", "Open questions", "Dudas abiertas"]),
    ("local", ["Local", "Location", "Ubicación"]),
    ("tipo", ["Tipo", "Type", "Tipo"]),
    (
        "descartado",
        ["candidato descartado", "candidate dropped", "candidato descartado"],
    ),
];

pub fn t(chave: &str, idioma: &str) -> &'static str {
    TEXTOS
        .iter()
        .find(|(c, _)| *c == chave)
        .map(|(_, t)| t[coluna(idioma)])
        .unwrap_or("?")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn idioma_escolhido_vence_o_do_sistema_e_o_desconhecido_cai_no_ingles() {
        assert_eq!(resolver(Some("es-MX")), "es-MX");
        assert!(resolver(Some("auto")).len() >= 2);
        assert_eq!(t("high", "pt-BR"), "Alta");
        assert_eq!(t("titulo", "es"), "Informe de seguridad");
        assert_eq!(t("titulo", "de-DE"), "Security report");
    }

    /// Uma chave escrita errada apareceria como "?" no relatório.
    #[test]
    fn todas_as_chaves_usadas_no_relatorio_existem() {
        let fonte = include_str!("relatorio.rs");
        let re = regex::Regex::new(r#"\bt\("(\w+)"\)"#).unwrap();
        let usadas: Vec<_> = re.captures_iter(fonte).map(|c| c[1].to_string()).collect();
        assert!(usadas.len() > 30);
        for c in usadas {
            assert_ne!(t(&c, "pt"), "?", "{c}");
        }
    }
}
