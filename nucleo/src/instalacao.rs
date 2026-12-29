//! Põe os comandos `/security` no Copilot. Os arquivos vêm dentro do executável.

use std::path::{Path, PathBuf};

use crate::erro::{regra, Resultado};
use crate::repo::{gravar, Repo};

/// Trocada pelo jeito de chamar o `sentinela` nesta máquina.
const LUGAR: &str = "{{SENTINELA}}";

macro_rules! arquivos {
    ($($nome:literal),* $(,)?) => { &[$(($nome, include_str!(concat!("../../skill/", $nome)))),*] };
}

const AGENTES: &[(&str, &str)] = arquivos![
    "agents/security-mapper.agent.md",
    "agents/security-hunter.agent.md",
    "agents/security-skeptic.agent.md",
    "agents/security-fixer.agent.md",
    "agents/security-reviewer.agent.md",
];
const SKILL: &[(&str, &str)] = arquivos![
    "security/SKILL.md",
    "security/etapas/scan.md",
    "security/etapas/diff.md",
    "security/etapas/triage.md",
    "security/etapas/fix.md",
    "security/etapas/threats.md",
    "security/etapas/secrets.md",
    "security/etapas/deps.md",
    "security/etapas/accept.md",
    "security/referencias/formatos.md",
];
/// Arquivos de versões passadas, que uma atualização tira.
const APOSENTADOS: &[&str] = &["security/referencias/pistas-por-stack.md"];

/// Todos os da skill, com os roteiros dos especialistas.
fn da_skill() -> impl Iterator<Item = (String, &'static str)> {
    let especialistas = crate::especialistas::FONTES
        .iter()
        .map(|(id, texto)| (format!("security/especialistas/{id}.md"), *texto));
    SKILL
        .iter()
        .map(|(nome, texto)| (nome.to_string(), *texto))
        .chain(especialistas)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Instalada {
    Nao,
    OutraVersao,
    Sim,
}

/// A pasta do Copilot do usuário.
pub fn pasta_do_usuario() -> Resultado<PathBuf> {
    Ok(dirs::home_dir()
        .ok_or_else(|| regra!("não achei a pasta do usuário"))?
        .join(".copilot"))
}

/// Dentro de um repositório, para o time inteiro.
pub fn pasta_do_repositorio(pasta: &Path) -> Resultado<PathBuf> {
    Ok(Repo::achar(pasta)?.raiz.join(".github"))
}

/// Como o Copilot chama o executável. No Windows o terminal dele é o PowerShell, que
/// precisa do `&` para rodar um caminho entre aspas.
pub fn chamada(executavel: &Path) -> String {
    let caminho = executavel.display();
    if cfg!(windows) {
        format!("& \"{caminho}\"")
    } else {
        format!("\"{caminho}\"")
    }
}

/// Instala ou atualiza. Devolve quantos arquivos escreveu.
pub fn instalar(destino: &Path, chamada: &str) -> Resultado<usize> {
    for (nome, texto) in AGENTES {
        gravar(&destino.join(nome), texto)?;
    }
    let mut n = 1; // o versao.txt
    for (nome, texto) in da_skill() {
        gravar(&destino.join("skills").join(nome), &texto.replace(LUGAR, chamada))?;
        n += 1;
    }
    for nome in APOSENTADOS {
        let _ = std::fs::remove_file(destino.join("skills").join(nome));
    }
    gravar(
        &destino.join("skills/security/versao.txt"),
        &format!("{}\n", crate::VERSAO),
    )?;
    Ok(AGENTES.len() + n)
}

pub fn situacao(destino: &Path) -> Instalada {
    match std::fs::read_to_string(destino.join("skills/security/versao.txt")) {
        Ok(v) if v.trim() == crate::VERSAO => Instalada::Sim,
        Ok(_) => Instalada::OutraVersao,
        Err(_) => Instalada::Nao,
    }
}

/// Remove só o que `instalar` escreveu.
pub fn remover(destino: &Path) -> Resultado<()> {
    if situacao(destino) == Instalada::Nao {
        return Ok(());
    }
    for (nome, _) in AGENTES {
        let _ = std::fs::remove_file(destino.join(nome));
    }
    let skill = destino.join("skills");
    for (nome, _) in da_skill() {
        let _ = std::fs::remove_file(skill.join(nome));
    }
    let _ = std::fs::remove_file(skill.join("security/versao.txt"));
    // Só saem se ficaram vazias: um arquivo seu dentro delas continua lá.
    for pasta in [
        "security/etapas",
        "security/referencias",
        "security/especialistas",
        "security",
    ] {
        let _ = std::fs::remove_dir(skill.join(pasta));
    }
    Ok(())
}

/// O kit antigo, em português e com Node. Convive com este, mas duplica comandos.
pub fn kit_antigo(destino: &Path) -> bool {
    destino.join("skills/seguranca/scripts/sentinela.mjs").is_file()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn instala_com_o_caminho_do_executavel_e_remove_sem_levar_o_que_e_seu() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(situacao(t.path()), Instalada::Nao);
        instalar(t.path(), "\"/opt/sentinela\"").unwrap();
        assert_eq!(situacao(t.path()), Instalada::Sim);
        assert!(t
            .path()
            .join("skills/security/especialistas/documentos-fiscais.md")
            .is_file());
        let skill = std::fs::read_to_string(t.path().join("skills/security/SKILL.md")).unwrap();
        assert!(skill.contains("\"/opt/sentinela\"") && !skill.contains(LUGAR));
        let meu = t.path().join("skills/security/notas.md");
        std::fs::write(&meu, "x").unwrap();
        remover(t.path()).unwrap();
        assert!(meu.exists());
        assert!(!t.path().join("agents/security-hunter.agent.md").exists());
        assert_eq!(situacao(t.path()), Instalada::Nao);
    }

    #[test]
    fn a_skill_apresenta_todos_os_especialistas() {
        for e in crate::especialistas::todos() {
            let linha = format!("| [`{0}`](especialistas/{0}.md) | {1} |", e.id, e.cobre);
            assert!(SKILL[0].1.contains(&linha), "{linha}");
        }
    }

    /// O Copilot ignora em silêncio uma skill com cabeçalho inválido.
    #[test]
    fn cabecalhos_seguem_o_formato_do_copilot() {
        for (arquivo, texto) in AGENTES.iter().chain(&SKILL[..1]) {
            let cabecalho = texto
                .strip_prefix("---\n")
                .and_then(|t| t.split_once("\n---\n"))
                .unwrap()
                .0;
            let campo = |c: &str| {
                cabecalho
                    .lines()
                    .find_map(|l| l.strip_prefix(c)?.strip_prefix(": "))
                    .unwrap_or_else(|| panic!("{arquivo}: falta {c}"))
            };
            let nome = campo("name");
            assert!(arquivo.contains(nome), "{arquivo}: {nome}");
            assert!(nome.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
            let descricao = campo("description");
            assert!(descricao.len() <= 1024);
            // Dois-pontos com espaço, sem aspas, quebra o YAML.
            assert!(!descricao.contains(": "), "{arquivo}");
        }
    }
}
