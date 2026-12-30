//! A pasta de uma execução: `.sentinela/execucoes/<data-hora>/`.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::erro::{regra, Resultado};
use crate::repo::{git, gravar, gravar_json, ler_json, Repo};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    /// O repositório ou uma pasta.
    #[default]
    Scan,
    /// O que mudou em relação a uma base.
    Diff,
    /// Achados que vieram de outra ferramenta.
    Triage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Nivel {
    Quick,
    #[default]
    Normal,
    Deep,
}

impl Nivel {
    pub fn areas(self) -> usize {
        match self {
            Nivel::Quick => 1,
            Nivel::Normal => 6,
            Nivel::Deep => 12,
        }
    }

    /// No profundo, cada especialista examina a área sozinho, com a atenção toda no assunto.
    pub fn um_por_especialista(self) -> bool {
        self == Nivel::Deep
    }
}

macro_rules! por_nome {
    ($tipo:ty) => {
        impl std::str::FromStr for $tipo {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                serde_json::from_value(serde_json::Value::String(s.to_lowercase()))
                    .map_err(|_| format!("valor desconhecido: {s}"))
            }
        }
        impl std::fmt::Display for $tipo {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                let v = serde_json::to_value(self).map_err(|_| std::fmt::Error)?;
                f.pad(v.as_str().unwrap_or_default())
            }
        }
    };
}
pub(crate) use por_nome;
por_nome!(Modo);
por_nome!(Nivel);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Execucao {
    pub modo: Modo,
    pub nivel: Nivel,
    /// Relativo à raiz; `.` = tudo.
    pub escopo: String,
    pub idioma: String,
    pub inicio: DateTime<Local>,
    pub commit: Option<String>,
    #[serde(default)]
    pub alteracoes_locais: bool,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub base_commit: Option<String>,
    /// Só no modo diff.
    #[serde(default)]
    pub arquivos: Vec<String>,
    /// Novos, ainda fora do git: não aparecem no diff.
    #[serde(default)]
    pub fora_do_git: Vec<String>,
    /// O que mais decide o resultado além do código: nível, modelo, roteiros. Vazia nas
    /// execuções que não usaram a IA do app.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub receita: String,
    /// De quando são os achados da IA, se vieram de uma execução anterior do mesmo código.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaproveitada: Option<DateTime<Local>>,
    /// Continua uma análise que ficou pela metade.
    #[serde(default)]
    pub continua: bool,
}

pub fn raiz_das_execucoes(repo: &Repo) -> PathBuf {
    repo.raiz.join(".sentinela").join("execucoes")
}

pub fn iniciar(
    repo: &Repo,
    modo: Modo,
    nivel: Nivel,
    escopo: &str,
    base: Option<&str>,
    idioma: &str,
) -> Resultado<(PathBuf, Execucao)> {
    let commit = repo.commit();
    let mut e = Execucao {
        modo,
        nivel,
        escopo: escopo.to_string(),
        idioma: idioma.to_string(),
        inicio: Local::now(),
        // As pastas da própria Sentinela não são o código.
        alteracoes_locais: commit.is_some()
            && !repo
                .git(&["status", "--porcelain", "--", ".", ":(exclude).sentinela"])?
                .is_empty(),
        commit,
        base: None,
        base_commit: None,
        arquivos: vec![],
        fora_do_git: vec![],
        receita: String::new(),
        reaproveitada: None,
        continua: false,
    };
    if modo == Modo::Diff {
        if e.commit.is_none() {
            return Err(regra!("revisar mudanças exige um repositório git com commits"));
        }
        let base = match base {
            Some(b) if b.starts_with('-') || b.is_empty() => return Err(regra!("base inválida: {b}")),
            Some(b) => b.to_string(),
            None => repo
                .git(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
                .map_err(|_| regra!("não descobri a branch padrão; informe a base"))?,
        };
        e.base_commit = Some(repo.git(&["merge-base", &base, "HEAD"])?);
        e.base = Some(base);
    }

    let execucoes = raiz_das_execucoes(repo);
    let carimbo = e.inicio.format("%Y%m%d-%H%M%S").to_string();
    std::fs::create_dir_all(&execucoes)?;
    gravar(&execucoes.join(".gitignore"), "*\n")?;
    // `create_dir` falha se já existe: duas execuções no mesmo segundo não se misturam.
    let pasta = (1..100)
        .map(|n| {
            execucoes.join(if n == 1 {
                carimbo.clone()
            } else {
                format!("{carimbo}-{n}")
            })
        })
        .find(|p| std::fs::create_dir(p).is_ok())
        .ok_or_else(|| regra!("não consegui criar a pasta da execução em {}", execucoes.display()))?;

    if let Some(desde) = e.base_commit.clone() {
        let saida = format!("--output={}", pasta.join("mudanca.diff").display());
        let seco = ["diff", "--no-ext-diff", "--no-textconv"];
        let com = |extra: &[&str]| -> Resultado<String> {
            let mut a = vec!["-c", "core.quotePath=false"];
            a.extend(seco);
            a.extend(extra);
            a.extend([desde.as_str(), "--", escopo]);
            repo.git(&a)
        };
        com(&[&saida])?;
        e.arquivos = linhas(&com(&["--name-only"])?);
        e.fora_do_git = linhas(&repo.git(&[
            "-c",
            "core.quotePath=false",
            "ls-files",
            "--others",
            "--exclude-standard",
            "--",
            escopo,
        ])?);
        e.fora_do_git.retain(|a| !a.starts_with(".sentinela/"));
    }
    gravar_json(&pasta.join("execucao.json"), &e)?;
    Ok((pasta, e))
}

fn linhas(texto: &str) -> Vec<String> {
    texto.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Abre uma execução que veio da linha de comando e acha o repositório dela.
pub fn abrir(caminho: &Path) -> Resultado<(Repo, PathBuf, Execucao)> {
    let invalida = || regra!("não é uma execução da Sentinela: {}", caminho.display());
    let pasta = dunce::canonicalize(caminho).map_err(|_| invalida())?;
    let raiz = pasta.ancestors().nth(3).ok_or_else(invalida)?;
    let repo = Repo::achar(raiz)?;
    if pasta.parent() != Some(raiz_das_execucoes(&repo).as_path()) {
        return Err(invalida());
    }
    let e = ler_json(&pasta.join("execucao.json"))?;
    Ok((repo, pasta, e))
}

/// As pastas de execução, da mais nova para a mais velha.
pub fn listar(repo: &Repo) -> Vec<PathBuf> {
    let Ok(itens) = std::fs::read_dir(raiz_das_execucoes(repo)) else {
        return vec![];
    };
    let mut saida: Vec<PathBuf> = itens.flatten().map(|i| i.path()).filter(|p| p.is_dir()).collect();
    saida.sort();
    saida.reverse();
    saida
}

/// Existe a referência no repositório?
pub fn referencia_existe(pasta: &Path, nome: &str) -> bool {
    !nome.starts_with('-') && git(pasta, &["rev-parse", "--verify", "--quiet", nome]).is_ok()
}
