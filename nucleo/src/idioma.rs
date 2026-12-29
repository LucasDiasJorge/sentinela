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
    // A tela do relatório (app/ui/js/relatorio.js)
    (
        "procurar",
        ["Procurar no relatório", "Search the report", "Buscar en el informe"],
    ),
    (
        "procurar_ex",
        [
            "Título, arquivo, CWE, pacote, cenário…",
            "Title, file, CWE, package, scenario…",
            "Título, archivo, CWE, paquete, escenario…",
        ],
    ),
    ("contagem", ["{n} de {total}", "{n} of {total}", "{n} de {total}"]),
    ("limpar", ["Limpar filtros", "Clear filters", "Limpiar filtros"]),
    ("copiar_lista", ["Copiar lista", "Copy list", "Copiar lista"]),
    ("copiado", ["Copiado", "Copied", "Copiado"]),
    ("so_novos", ["Só os novos", "New only", "Solo los nuevos"]),
    (
        "todos_especialistas",
        ["Todos os especialistas", "All specialists", "Todos los especialistas"],
    ),
    ("todas_pastas", ["Todas as pastas", "All folders", "Todas las carpetas"]),
    ("raiz", ["(raiz)", "(root)", "(raíz)"]),
    ("especialista", ["Especialista", "Specialist", "Especialista"]),
    ("pasta", ["Pasta", "Folder", "Carpeta"]),
    ("ordem", ["Ordem", "Order", "Orden"]),
    (
        "por_severidade",
        ["Mais graves primeiro", "Most severe first", "Más graves primero"],
    ),
    ("por_arquivo", ["Por arquivo", "By file", "Por archivo"]),
    (
        "por_data",
        ["Mais recentes primeiro", "Newest first", "Más recientes primero"],
    ),
    ("situacao", ["Situação", "Status", "Situación"]),
    ("aberto", ["Em aberto", "Open", "Abiertos"]),
    ("aceito", ["Aceitos", "Accepted", "Aceptados"]),
    ("inconclusivo", ["Inconclusivos", "Inconclusive", "No concluyentes"]),
    ("rejeitado", ["Rejeitados", "Rejected", "Rechazados"]),
    ("resolvido", ["Sumiram", "Gone", "Desaparecidos"]),
    ("todos", ["Tudo", "All", "Todo"]),
    ("codigo", ["Código", "Code", "Código"]),
    ("segredo", ["Segredos", "Secrets", "Secretos"]),
    ("dependencia", ["Dependências", "Dependencies", "Dependencias"]),
    ("sem_severidade", ["Sem severidade", "No severity", "Sin severidad"]),
    (
        "nada_no_filtro",
        [
            "Nada corresponde aos filtros.",
            "Nothing matches the filters.",
            "Nada coincide con los filtros.",
        ],
    ),
    (
        "nada_aberto",
        [
            "Nada em aberto. Isso não prova que o código está seguro: veja a cobertura.",
            "Nothing open. That does not prove the code is safe: see the coverage.",
            "Nada abierto. Eso no prueba que el código sea seguro: vea la cobertura.",
        ],
    ),
    (
        "sem_ia",
        [
            "Os agentes de IA não rodaram: só segredos e dependências foram conferidos.",
            "The AI agents did not run: only secrets and dependencies were checked.",
            "Los agentes de IA no se ejecutaron: solo se revisaron secretos y dependencias.",
        ],
    ),
    ("mostrar_mais", ["Mostrar mais {n}", "Show {n} more", "Mostrar {n} más"]),
    (
        "abrir_codigo",
        ["Abrir no VS Code", "Open in VS Code", "Abrir en VS Code"],
    ),
    (
        "copiar_correcao",
        [
            "Copiar comando de correção",
            "Copy fix command",
            "Copiar comando de corrección",
        ],
    ),
    (
        "copiar_achado",
        ["Copiar em Markdown", "Copy as Markdown", "Copiar en Markdown"],
    ),
    ("visto_desde", ["visto desde {d}", "seen since {d}", "visto desde {d}"]),
    (
        "aceito_ate",
        [
            "Aceito até {d}, por {p}",
            "Accepted until {d}, by {p}",
            "Aceptado hasta {d}, por {p}",
        ],
    ),
    (
        "encontrado_em",
        ["Encontrado em {campo}:", "Found in {campo}:", "Encontrado en {campo}:"],
    ),
    (
        "trecho_antigo",
        [
            "A linha já não está assim no arquivo.",
            "The line is no longer like this in the file.",
            "La línea ya no está así en el archivo.",
        ],
    ),
    ("codigo_rotulo", ["Código", "Code", "Código"]),
    (
        "votos",
        ["Votos dos céticos", "Skeptics' votes", "Votos de los escépticos"],
    ),
    ("atual", ["Instalada", "Installed", "Instalada"]),
    (
        "sem_correcao",
        ["ainda sem correção", "no fix yet", "aún sin corrección"],
    ),
    (
        "so_dev",
        ["só no desenvolvimento", "development only", "solo en desarrollo"],
    ),
    (
        "outros_nomes",
        ["Também conhecida como", "Also known as", "También conocida como"],
    ),
    (
        "no_commit",
        [
            "Só no histórico do git, commit {c}",
            "Only in the git history, commit {c}",
            "Solo en el historial de git, commit {c}",
        ],
    ),
    (
        "precisa_js",
        [
            "Esta página precisa de JavaScript. O mesmo relatório, em texto, está em relatorio.md.",
            "This page needs JavaScript. The same report, as text, is in relatorio.md.",
            "Esta página necesita JavaScript. El mismo informe, en texto, está en relatorio.md.",
        ],
    ),
    ("evolucao", ["Evolução", "Trend", "Evolución"]),
    (
        "ultimas",
        ["últimas {n} execuções", "last {n} runs", "últimas {n} ejecuciones"],
    ),
    ("total_n", ["{n} em aberto", "{n} open", "{n} abiertos"]),
    ("esta", ["esta execução", "this run", "esta ejecución"]),
    (
        "mais_que_antes",
        [
            "{n} a mais que na anterior",
            "{n} more than the previous run",
            "{n} más que en la anterior",
        ],
    ),
    (
        "menos_que_antes",
        [
            "{n} a menos que na anterior",
            "{n} fewer than the previous run",
            "{n} menos que en la anterior",
        ],
    ),
    (
        "igual_a_antes",
        ["igual à anterior", "same as the previous run", "igual que la anterior"],
    ),
    (
        "primeira",
        [
            "Primeira execução deste alvo. A evolução aparece a partir da próxima.",
            "First run for this target. The trend appears from the next one on.",
            "Primera ejecución de este objetivo. La evolución aparece a partir de la próxima.",
        ],
    ),
    ("onde", ["Onde estão", "Where they are", "Dónde están"]),
    (
        "mais_pastas",
        ["e mais {n} pastas", "and {n} more folders", "y {n} carpetas más"],
    ),
    (
        "atualizar",
        [
            "Pacotes para atualizar",
            "Packages to update",
            "Paquetes por actualizar",
        ],
    ),
    ("avisos_n", ["{n} avisos", "{n} advisories", "{n} avisos"]),
    ("aviso_1", ["1 aviso", "1 advisory", "1 aviso"]),
    (
        "resolve_todos",
        [
            "Resolve os {n} avisos do pacote",
            "Fixes all {n} advisories",
            "Resuelve los {n} avisos del paquete",
        ],
    ),
    (
        "mais_pacotes",
        ["e mais {n} pacotes", "and {n} more packages", "y {n} paquetes más"],
    ),
    (
        "por_especialista",
        ["Por especialista", "By specialist", "Por especialista"],
    ),
    ("por_pacote", ["Por pacote", "By package", "Por paquete"]),
    ("por_pasta", ["Por pasta", "By folder", "Por carpeta"]),
    ("sem_especialista", ["Outros", "Other", "Otros"]),
    ("exportar", ["Exportar CSV", "Export CSV", "Exportar CSV"]),
    (
        "imprimir",
        ["Imprimir ou salvar PDF", "Print or save PDF", "Imprimir o guardar PDF"],
    ),
    ("tema_escuro", ["Tema escuro", "Dark theme", "Tema oscuro"]),
    ("tema_claro", ["Tema claro", "Light theme", "Tema claro"]),
    (
        "por_que",
        ["Por que essa severidade", "Why this severity", "Por qué esta severidad"],
    ),
    ("quem_ataca", ["Quem ataca", "Who attacks", "Quién ataca"]),
    ("o_que_consegue", ["O que consegue", "What they get", "Qué consigue"]),
    (
        "anonimo",
        [
            "qualquer pessoa na rede, sem conta",
            "anyone on the network, no account",
            "cualquiera en la red, sin cuenta",
        ],
    ),
    (
        "autenticado",
        [
            "quem tem uma conta comum",
            "anyone with a regular account",
            "quien tiene una cuenta común",
        ],
    ),
    (
        "condicionado",
        [
            "depende de a vítima agir ou de uma condição rara",
            "needs the victim to act or a rare condition",
            "depende de que la víctima actúe o de una condición rara",
        ],
    ),
    (
        "privilegiado",
        [
            "só quem já tem acesso de administrador",
            "only someone who already has admin access",
            "solo quien ya tiene acceso de administrador",
        ],
    ),
    (
        "total",
        [
            "executar código, assumir contas ou ler e alterar a base inteira",
            "run code, take over accounts, or read and change the whole database",
            "ejecutar código, tomar cuentas o leer y cambiar toda la base",
        ],
    ),
    (
        "alto",
        [
            "ler ou alterar dados de outras pessoas, ou derrubar o serviço",
            "read or change other people's data, or take the service down",
            "leer o cambiar datos de otras personas, o tumbar el servicio",
        ],
    ),
    (
        "parcial",
        [
            "alcançar dados limitados ou degradar uma função",
            "reach limited data or degrade a feature",
            "alcanzar datos limitados o degradar una función",
        ],
    ),
    (
        "minimo",
        [
            "ver detalhes técnicos",
            "see technical details",
            "ver detalles técnicos",
        ],
    ),
    (
        "teclas",
        [
            "setas para navegar, / para pesquisar",
            "arrows to move, / to search",
            "flechas para navegar, / para buscar",
        ],
    ),
    ("sim", ["sim", "yes", "sí"]),
    ("nao", ["não", "no", "no"]),
    ("n_projetos", ["{n} projetos", "{n} projects", "{n} proyectos"]),
    ("projeto", ["Projeto", "Project", "Proyecto"]),
    ("projetos", ["Projetos", "Projects", "Proyectos"]),
    (
        "todos_projetos",
        ["Todos os projetos", "All projects", "Todos los proyectos"],
    ),
    ("por_projeto", ["Por projeto", "By project", "Por proyecto"]),
    (
        "sem_resultado",
        [
            "a varredura não terminou",
            "the scan did not finish",
            "el análisis no terminó",
        ],
    ),
    ("nao_terminou", ["não terminou", "did not finish", "no terminó"]),
    (
        "mais_projetos",
        ["e mais {n} projetos", "and {n} more projects", "y {n} proyectos más"],
    ),
    (
        "abrir_o_dele",
        ["abrir o relatório dele", "open its report", "abrir su informe"],
    ),
    (
        "reaproveitada",
        [
            "achados da IA de {d}: o código é o mesmo",
            "AI findings from {d}: the code is the same",
            "hallazgos de la IA de {d}: el código es el mismo",
        ],
    ),
];

/// Todos os textos num idioma, para a tela do relatório.
pub fn todos(idioma: &str) -> std::collections::BTreeMap<&'static str, &'static str> {
    TEXTOS.iter().map(|(c, t)| (*c, t[coluna(idioma)])).collect()
}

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
        let re = regex::Regex::new(r#"\bt\("(\w+)""#).unwrap();
        for fonte in [
            include_str!("relatorio.rs"),
            include_str!("../../app/ui/js/relatorio.js"),
            include_str!("../../app/ui/js/panorama.js"),
            include_str!("../../app/ui/js/relatorio-avulso.js"),
        ] {
            for c in re.captures_iter(fonte) {
                assert_ne!(t(&c[1], "pt"), "?", "{}", &c[1]);
            }
        }
        let mut chaves: Vec<_> = TEXTOS.iter().map(|(c, _)| c).collect();
        chaves.sort();
        chaves.dedup();
        assert_eq!(chaves.len(), TEXTOS.len(), "chave repetida");
    }
}
