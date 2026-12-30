//! O registro em arquivo. No Windows o app não tem console: sem isto, um erro some.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Local;

use crate::erro::{Resultado, Travar};

/// Passou disto, o arquivo vira o anterior e começa outro. Ficam dois.
const TAMANHO: u64 = 1024 * 1024;
const NOME: &str = "sentinela.log";

struct Diario {
    pasta: PathBuf,
    arquivo: File,
    bytes: u64,
}

static DIARIO: Mutex<Option<Diario>> = Mutex::new(None);

pub fn arquivo(dados: &Path) -> PathBuf {
    dados.join(NOME)
}

fn abrir_arquivo(pasta: &Path) -> Resultado<Diario> {
    std::fs::create_dir_all(pasta)?;
    let arquivo = OpenOptions::new().create(true).append(true).open(arquivo(pasta))?;
    Ok(Diario {
        pasta: pasta.into(),
        bytes: arquivo.metadata()?.len(),
        arquivo,
    })
}

/// Passa a escrever em `dados`. Um pânico em qualquer thread também vai para lá.
pub fn abrir(dados: &Path) -> Resultado<()> {
    *DIARIO.travar() = Some(abrir_arquivo(dados)?);
    let de_antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        anotar(&format!("pânico: {p}"));
        de_antes(p);
    }));
    Ok(())
}

/// Uma linha com a data. Sem o registro aberto, vai para o terminal.
pub fn anotar(texto: &str) {
    let mut guarda = DIARIO.travar();
    let Some(d) = guarda.as_mut() else {
        eprintln!("{texto}");
        return;
    };
    let linha = format!(
        "{} {}\n",
        Local::now().format("%Y-%m-%d %H:%M:%S"),
        texto.replace('\n', "\n    ")
    );
    if d.arquivo.write_all(linha.as_bytes()).is_ok() {
        d.bytes += linha.len() as u64;
    }
    if d.bytes > TAMANHO {
        let pasta = d.pasta.clone();
        // O Windows não renomeia um arquivo aberto.
        *guarda = None;
        let _ = std::fs::rename(arquivo(&pasta), pasta.join("sentinela.anterior.log"));
        *guarda = abrir_arquivo(&pasta).ok();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn guarda_o_panico_e_nao_cresce_sem_fim() {
        let t = tempfile::tempdir().unwrap();
        abrir(t.path()).unwrap();
        let _ = std::thread::spawn(|| panic!("quebrou aqui")).join();
        assert!(std::fs::read_to_string(arquivo(t.path()))
            .unwrap()
            .contains("quebrou aqui"));
        for _ in 0..1200 {
            anotar(&"x".repeat(1000));
        }
        assert!(t.path().join("sentinela.anterior.log").is_file());
        assert!(std::fs::metadata(arquivo(t.path())).unwrap().len() < TAMANHO);
        *DIARIO.travar() = None;
    }
}
