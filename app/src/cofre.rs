//! O token do GitHub no cofre do sistema: no Windows, o Gerenciador de Credenciais.
//!
//! Ele nunca vai para a tela, para um arquivo da Sentinela nem para o log.

use keyring::{Entry, Error};
use sentinela_nucleo::{Erro, Resultado};

fn entrada() -> Resultado<Entry> {
    Entry::new("Sentinela", "github").map_err(erro)
}

fn erro(e: Error) -> Erro {
    Erro::Regra(format!("não consegui usar o cofre de credenciais do sistema: {e}"))
}

pub fn ler() -> Option<String> {
    entrada().ok()?.get_password().ok()
}

pub fn guardar(token: &str) -> Resultado<()> {
    entrada()?.set_password(token).map_err(erro)
}

pub fn remover() -> Resultado<()> {
    match entrada()?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(erro(e)),
    }
}

#[cfg(all(test, windows))]
mod testes {
    use super::*;

    /// Só no Windows do CI: numa máquina de verdade, mexeria no token de quem roda o teste.
    #[test]
    fn guarda_le_e_remove() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        remover().unwrap();
        assert_eq!(ler(), None);
        guardar("github_pat_teste").unwrap();
        assert_eq!(ler().as_deref(), Some("github_pat_teste"));
        remover().unwrap();
        remover().unwrap();
        assert_eq!(ler(), None);
    }
}
