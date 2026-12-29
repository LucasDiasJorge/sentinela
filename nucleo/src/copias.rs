//! Uma cópia de cada relatório numa pasta do usuário (Downloads), arrumada por agendamento e data.
//!
//! ```text
//! Downloads/Sentinela/
//!   Tax/
//!     2026-12-29 15h40/
//!       Relatório geral.html
//!       Projetos/
//!         boleto-api.html
//! ```
//!
//! O original continua no repositório: é ele que o `/security fix` e a comparação leem. A cópia é
//! para guardar e mandar a alguém, e por isso não leva o caminho das pastas desta máquina.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::erro::{regra, Resultado};
use crate::execucao::abrir;
use crate::idioma;
use crate::painel::{Painel, Projeto};
use crate::repo::{com_barra, gravar, nomes_dos_projetos, Repo};
use crate::servico::{Estado, Job, Servico};

/// A pasta dos projetos, quando há mais de um.
const PROJETOS: &str = "Projetos";
/// O Windows recusa caminhos longos: cada nome fica curto.
const MAXIMO_DO_NOME: usize = 60;

pub struct Copias {
    pub raiz: PathBuf,
    /// Dois projetos do mesmo lote que terminam juntos têm de achar a mesma pasta.
    trava: Mutex<()>,
}

impl Copias {
    pub fn em(raiz: PathBuf) -> Self {
        Self {
            raiz,
            trava: Mutex::new(()),
        }
    }
}

/// Um nome que o Windows aceita. `C:\x` ou `../x` num nome de agendamento não vira caminho.
fn nome_de_arquivo(nome: &str) -> String {
    let trocado: String = nome
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .take(MAXIMO_DO_NOME)
        .collect();
    let limpo = trocado.trim().trim_matches('.').trim();
    let raiz = limpo.split('.').next().unwrap_or_default().trim().to_uppercase();
    let numerado = |p: &str| {
        raiz.strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    let reservado = ["CON", "PRN", "AUX", "NUL"].contains(&raiz.as_str()) || numerado("COM") || numerado("LPT");
    match limpo {
        "" => "Sentinela".into(),
        _ if reservado => format!("_{limpo}"),
        _ => limpo.into(),
    }
}

/// O nome do arquivo de cada projeto, sem repetir. O Windows não separa maiúscula de minúscula.
fn arquivos(jobs: &[Job]) -> Vec<String> {
    let pastas: Vec<PathBuf> = jobs.iter().map(|j| j.tarefa.pasta.clone()).collect();
    let mut usados: Vec<String> = vec![];
    nomes_dos_projetos(&pastas)
        .iter()
        .map(|n| {
            let base = nome_de_arquivo(n);
            let livre = (1..)
                .map(|i| if i == 1 { base.clone() } else { format!("{base} ({i})") })
                .find(|x| !usados.contains(&x.to_lowercase()))
                .unwrap_or_default();
            usados.push(livre.to_lowercase());
            format!("{livre}.html")
        })
        .collect()
}

impl Servico {
    /// O repositório e a pasta da execução de um job terminado.
    pub fn execucao(&self, id: &str) -> Resultado<(Repo, PathBuf)> {
        let sem = || regra!("este job não tem relatório");
        let relatorio = self.job(id)?.relatorio.ok_or_else(sem)?;
        let (repo, pasta, _) = abrir(relatorio.parent().ok_or_else(sem)?)?;
        Ok((repo, pasta))
    }

    /// Os projetos de um lote num relatório só.
    pub fn reunir(&self, id: &str) -> Resultado<Painel> {
        let jobs = self.lote(id);
        let nome = jobs
            .first()
            .ok_or_else(|| regra!("esse job não existe mais"))?
            .nome
            .clone();
        let pastas: Vec<PathBuf> = jobs.iter().map(|j| j.tarefa.pasta.clone()).collect();
        let partes = jobs
            .into_iter()
            .zip(nomes_dos_projetos(&pastas))
            .map(|(j, nome)| {
                let lido = self
                    .execucao(&j.id)
                    .and_then(|(repo, pasta)| Ok((repo.raiz.clone(), Painel::da_pasta(&repo, &pasta)?, pasta)));
                let mut projeto = Projeto {
                    nome,
                    job: j.id,
                    ..Default::default()
                };
                match lido {
                    Ok((raiz, painel, pasta)) => {
                        projeto.raiz = com_barra(&raiz);
                        projeto.relatorio = Some(com_barra(&pasta.join("relatorio.html")));
                        (projeto, Some(painel))
                    }
                    Err(e) => {
                        projeto.erro = Some(j.erro.unwrap_or_else(|| e.to_string()));
                        (projeto, None)
                    }
                }
            })
            .collect();
        Ok(Painel::juntar(&nome, &self.idioma(), partes))
    }

    fn juntos(&self, id: &str) -> Resultado<Vec<Job>> {
        let lote = match self.job(id) {
            Ok(j) if j.lote.is_empty() => return Ok(vec![j]),
            Ok(j) => j.lote,
            Err(_) => id.to_string(),
        };
        let jobs = self.lote(&lote);
        if jobs.is_empty() {
            return Err(regra!("esse job não existe mais"));
        }
        Ok(jobs)
    }

    /// A pasta da data. A de quem já copiou, ou uma nova, que não é a de outra execução.
    fn pasta_da_copia(raiz: &Path, jobs: &[Job]) -> PathBuf {
        if let Some(p) = jobs.iter().find_map(|j| j.copia.clone()) {
            return p;
        }
        let cima = raiz.join(nome_de_arquivo(&jobs[0].nome));
        let data = jobs[0].criado.format("%Y-%m-%d %Hh%M").to_string();
        (1..)
            .map(|i| cima.join(if i == 1 { data.clone() } else { format!("{data} ({i})") }))
            .find(|p| !p.exists())
            .unwrap_or(cima)
    }

    /// Copia o relatório de um job e, se for o último do lote, também o geral. Devolve a pasta.
    pub fn copiar(&self, id: &str) -> Resultado<PathBuf> {
        let copias = self
            .copias
            .as_ref()
            .ok_or_else(|| regra!("não achei a pasta de downloads"))?;
        let _um_por_vez = copias.trava.lock().unwrap_or_else(|e| e.into_inner());
        let jobs = self.juntos(id)?;
        let pasta = Self::pasta_da_copia(&copias.raiz, &jobs);
        let nomes = arquivos(&jobs);
        let varios = jobs.len() > 1;
        for (j, nome) in jobs.iter().zip(&nomes) {
            if j.estado != Estado::Concluido || (j.id != id && j.lote != id) {
                continue;
            }
            let destino = if varios {
                pasta.join(PROJETOS).join(nome)
            } else {
                pasta.join(nome)
            };
            // Um que foi apagado do repositório não impede os outros do lote.
            match self
                .execucao(&j.id)
                .and_then(|(repo, da_execucao)| Painel::da_pasta(&repo, &da_execucao))
            {
                Ok(painel) => {
                    gravar(&destino, &painel.html())?;
                    self.guardar_copia(&j.id, &pasta)?;
                }
                Err(e) if j.id == id => return Err(e),
                Err(_) => {}
            }
        }
        let prontos = jobs.iter().any(|j| j.estado == Estado::Concluido);
        if varios && prontos && !jobs.iter().any(Job::ativo) {
            let mut geral = self.reunir(&jobs[0].lote)?;
            for (p, nome) in geral.projetos.iter_mut().zip(&nomes) {
                p.raiz.clear();
                p.job.clear();
                p.relatorio = p.relatorio.take().map(|_| format!("{PROJETOS}/{nome}"));
            }
            let nome = idioma::t("relatorio_geral", &self.idioma());
            gravar(&pasta.join(format!("{nome}.html")), &geral.html())?;
        }
        Ok(pasta)
    }

    /// Os relatórios de antes desta função existir, ou de quando ela estava desligada.
    /// O que já foi copiado uma vez não volta: se sumiu, foi o usuário que apagou.
    pub fn copiar_pendentes(&self) -> usize {
        if self.copias.is_none() || !self.config().copiar_relatorios {
            return 0;
        }
        let falta = |j: &&Job| {
            j.estado == Estado::Concluido && j.copia.is_none() && j.relatorio.as_ref().is_some_and(|r| r.is_file())
        };
        let mut ids: Vec<String> = vec![];
        for j in self.jobs().iter().rev().filter(falta) {
            let id = if j.lote.is_empty() { &j.id } else { &j.lote };
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids.iter().filter(|id| self.copiar(id).is_ok()).count()
    }

    /// A pasta com as cópias de um job ou de um lote. Se foi apagada, é feita de novo.
    pub fn pasta_das_copias(&self, id: &str) -> Resultado<PathBuf> {
        let feita = self.juntos(id)?.into_iter().find_map(|j| j.copia);
        match feita {
            Some(p) if p.is_dir() => Ok(p),
            _ => {
                let jobs = self.juntos(id)?;
                let todos = if jobs[0].lote.is_empty() {
                    &jobs[0].id
                } else {
                    &jobs[0].lote
                };
                self.copiar(todos)
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_de_agendamento_nao_escapa_da_pasta_nem_quebra_no_windows() {
        for (dado, esperado) in [
            ("Tax", "Tax"),
            ("NF-e: diária", "NF-e- diária"),
            ("../../etc", "-..-etc"),
            ("..", "Sentinela"),
            (" . ", "Sentinela"),
            ("C:\\x", "C--x"),
            ("con", "_con"),
            ("COM1.txt", "_COM1.txt"),
            ("Comercial", "Comercial"),
            ("final.", "final"),
        ] {
            assert_eq!(nome_de_arquivo(dado), esperado, "{dado}");
        }
        assert_eq!(nome_de_arquivo(&"é".repeat(200)).chars().count(), MAXIMO_DO_NOME);
    }
}
