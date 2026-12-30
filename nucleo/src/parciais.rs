//! As respostas dos agentes, guardadas até a análise terminar.
//!
//! Uma análise parada no meio, por escolha, falha, prazo ou queda de energia, continua daqui: só
//! as perguntas sem resposta voltam ao modelo. Vale enquanto o código for exatamente o mesmo.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::erro::Resultado;
use crate::execucao::Execucao;
use crate::repo::{gravar, gravar_json, ler_json, sha256, Repo};

/// O que ninguém retomou nesse tempo é apagado.
const VALIDADE: Duration = Duration::from_secs(14 * 24 * 3600);

pub struct Parciais {
    pasta: PathBuf,
}

impl Parciais {
    /// `continuar`: aproveita o que há. Sem isso, começa do zero.
    pub fn abrir(repo: &Repo, e: &Execucao, continuar: bool) -> Resultado<Self> {
        let raiz = repo.raiz.join(".sentinela").join("parciais");
        let alvo = format!("{:?}", (e.modo, &e.escopo, &e.base_commit, &e.commit));
        // Tamanho e data de cada arquivo: não depende do git, e vê a mudança que não teve commit.
        let assinatura = repo.assinatura(&e.escopo);
        let pasta = raiz.join(&sha256(format!("{alvo}|{assinatura}"))[..16]);
        if !continuar {
            let _ = std::fs::remove_dir_all(&pasta);
        }
        for velha in std::fs::read_dir(&raiz).into_iter().flatten().flatten() {
            let idade = velha
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| SystemTime::now().duration_since(m).ok());
            if velha.path().is_dir() && idade.is_some_and(|i| i > VALIDADE) {
                let _ = std::fs::remove_dir_all(velha.path());
            }
        }
        std::fs::create_dir_all(&pasta)?;
        gravar(&raiz.join(".gitignore"), "*\n")?;
        Ok(Self { pasta })
    }

    fn arquivo(&self, pergunta: &str) -> PathBuf {
        self.pasta.join(format!("{}.json", &sha256(pergunta)[..32]))
    }

    /// Um arquivo cortado no meio não serve: a pergunta é feita de novo.
    pub fn ler<T: DeserializeOwned>(&self, pergunta: &str) -> Option<T> {
        ler_json(&self.arquivo(pergunta)).ok()
    }

    /// Não conseguir guardar não estraga a análise de agora.
    pub fn guardar(&self, pergunta: &str, resposta: &impl Serialize) {
        let _ = gravar_json(&self.arquivo(pergunta), resposta);
    }

    /// Tudo respondido: não há mais o que continuar.
    pub fn apagar(self) {
        let _ = std::fs::remove_dir_all(self.pasta);
    }
}
