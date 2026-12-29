//! A oficina de um achado: um worktree separado, e a porta por onde um patch sai.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::achados::{combina, primeira_linha, Julgado};
use crate::comparacao::Produto;
use crate::erro::{regra, Resultado};
use crate::julgamento::Situacao;
use crate::repo::{com_barra, git, gravar, ler_json, sha256, Repo};

#[derive(Debug, Serialize, Deserialize)]
pub struct Parecer {
    pub ok: bool,
    #[serde(default)]
    pub evidencia: String,
}

/// O que o revisor devolve, em `revisoes/<id>.json`.
#[derive(Debug, Serialize, Deserialize)]
pub struct Revisao {
    pub achado: String,
    pub sha: String,
    pub corrige: Parecer,
    pub seguro: Parecer,
    pub comportamento: Parecer,
    #[serde(default)]
    pub testado: bool,
    #[serde(default)]
    pub testes: String,
    #[serde(default)]
    pub objecoes: Vec<String>,
}

pub struct Proposta {
    pub diff: PathBuf,
    pub sha: String,
    pub arquivos: String,
}

pub enum Fecho {
    Aprovado {
        patch: PathBuf,
        aplica: bool,
        testado: bool,
    },
    Recusado(Vec<String>),
}

fn confirmado(pasta: &Path, id: &str) -> Resultado<(Produto, Julgado)> {
    let p: Produto = ler_json(&pasta.join("resultado.json"))?;
    let j = p
        .achados
        .iter()
        .find(|j| j.achado.id == id)
        .cloned()
        .ok_or_else(|| regra!("{id} não está no relatório"))?;
    if j.situacao != Situacao::Confirmado {
        return Err(regra!(
            "{id} não foi confirmado; só achados confirmados recebem correção"
        ));
    }
    Ok((p, j))
}

fn oficina(pasta: &Path, id: &str) -> PathBuf {
    pasta.join("oficina").join(id)
}

/// Cria a oficina no commit que foi varrido. Devolve o caminho e se o arquivo já mudou.
pub fn abrir(repo: &Repo, pasta: &Path, id: &str) -> Resultado<(PathBuf, bool)> {
    let (p, j) = confirmado(pasta, id)?;
    let commit = p
        .execucao
        .commit
        .ok_or_else(|| regra!("gerar patch exige um repositório git com commits"))?;
    let destino = oficina(pasta, id);
    let texto = destino.display().to_string();
    if destino.exists() {
        repo.git(&["worktree", "remove", "--force", &texto])?;
    }
    repo.git(&[
        "-c",
        "core.hooksPath=/dev/null",
        "worktree",
        "add",
        "--detach",
        &texto,
        &commit,
    ])?;
    let d = &j.achado.dados;
    let existe = std::fs::read_to_string(destino.join(&d.arquivo))
        .is_ok_and(|t| t.lines().any(|l| combina(primeira_linha(&d.trecho), l)));
    if !existe {
        repo.git(&["worktree", "remove", "--force", &texto])?;
        return Err(regra!(
            "o código de {id} só existe nas alterações locais. Faça o commit delas e varra de novo antes de corrigir."
        ));
    }
    let mudou = !repo
        .git(&["diff", "--name-only", &commit, "--", &d.arquivo])?
        .is_empty();
    Ok((destino, mudou))
}

/// Grava o diff da oficina e o identifica pelo hash.
pub fn mostrar(pasta: &Path, id: &str) -> Resultado<Proposta> {
    let (p, _) = confirmado(pasta, id)?;
    let oficina = oficina(pasta, id);
    if !oficina.is_dir() {
        return Err(regra!("não há oficina aberta para {id}"));
    }
    let commit = p.execucao.commit.unwrap_or_default();
    let diff = pasta.join("patches").join(format!("{id}.proposta.diff"));
    std::fs::create_dir_all(pasta.join("patches"))?;
    git(&oficina, &["add", "--intent-to-add", "--all"])?;
    let saida = format!("--output={}", diff.display());
    git(
        &oficina,
        &[
            "diff",
            "--binary",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            &saida,
            &commit,
        ],
    )?;
    let dado = std::fs::read(&diff)?;
    if dado.is_empty() {
        return Err(regra!("a oficina de {id} não tem mudanças"));
    }
    Ok(Proposta {
        sha: sha256(&dado),
        arquivos: git(
            &oficina,
            &["-c", "core.quotePath=false", "diff", "--name-status", &commit],
        )?,
        diff,
    })
}

/// O patch só sai se o revisor aprovou tudo, com evidência, e o diff ainda é o revisado.
pub fn fechar(repo: &Repo, pasta: &Path, id: &str) -> Resultado<Fecho> {
    let (_, j) = confirmado(pasta, id)?;
    let r: Revisao = ler_json(&pasta.join("revisoes").join(format!("{id}.json")))?;
    let proposta = mostrar(pasta, id)?;
    let patch = pasta.join("patches").join(format!("{id}.patch"));
    let nota = pasta.join("patches").join(format!("{id}.md"));
    let _ = std::fs::remove_file(&patch);

    let mut motivos = vec![];
    if r.achado != id {
        motivos.push(format!("a revisão é de {}, não de {id}", r.achado));
    }
    if r.sha != proposta.sha {
        motivos.push("o diff mudou depois da revisão".into());
    }
    let pareceres = [
        ("corrige", &r.corrige),
        ("seguro", &r.seguro),
        ("comportamento", &r.comportamento),
    ];
    for (nome, p) in pareceres {
        match (p.ok, p.evidencia.trim()) {
            (false, e) => motivos.push(format!("{nome}: {}", if e.is_empty() { "sem aprovação" } else { e })),
            (true, "") => motivos.push(format!("{nome}: aprovado sem evidência")),
            _ => {}
        }
    }
    let cabecalho = format!("# {id}. {}\n\n", j.achado.dados.titulo);
    if !motivos.is_empty() {
        motivos.extend(r.objecoes);
        gravar(
            &nota,
            &format!("{cabecalho}**Patch recusado.**\n\n- {}\n", motivos.join("\n- ")),
        )?;
        return Ok(Fecho::Recusado(motivos));
    }
    std::fs::rename(&proposta.diff, &patch)?;
    let aplica = repo.git(&["apply", "--check", &patch.display().to_string()]).is_ok();
    let relativo = patch.strip_prefix(&repo.raiz).map(com_barra).unwrap_or_default();
    let sim_nao = |b: bool, nao: &str| if b { "sim".to_string() } else { format!("não, {nao}") };
    let evidencias: Vec<String> = pareceres
        .iter()
        .map(|(n, p)| format!("- **{n}**: {}", p.evidencia))
        .collect();
    gravar(
        &nota,
        &format!(
            "{cabecalho}- **Aplicar**, na raiz do repositório: `git apply {relativo}`\n- **Aplica no checkout atual**: {}\n- **Coberto por teste do projeto**: {}\n- **Testes**: {}\n\n{}\n",
            sim_nao(aplica, "o código mudou desde a varredura"),
            sim_nao(r.testado, "a aprovação se baseia só em leitura"),
            if r.testes.is_empty() { "nenhum" } else { &r.testes },
            evidencias.join("\n")
        ),
    )?;
    Ok(Fecho::Aprovado {
        patch,
        aplica,
        testado: r.testado,
    })
}

/// Remove só as oficinas desta execução.
pub fn limpar(repo: &Repo, pasta: &Path) -> Resultado<usize> {
    let base = pasta.join("oficina");
    let Ok(itens) = std::fs::read_dir(&base) else {
        return Ok(0);
    };
    let mut n = 0;
    for i in itens.flatten() {
        repo.git(&["worktree", "remove", "--force", &i.path().display().to_string()])?;
        n += 1;
    }
    let _ = std::fs::remove_dir(base);
    Ok(n)
}
