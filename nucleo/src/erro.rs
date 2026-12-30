//! O erro único do núcleo.

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    /// Uso errado ou uma regra que não deixou seguir.
    #[error("{0}")]
    Regra(String),
    #[error("{0}")]
    Kernel(#[from] semantic_kernel_rs::Erro),
    #[error("erro de arquivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Resultado<T> = Result<T, Erro>;

impl Erro {
    /// O usuário mandou parar?
    pub fn parado(&self) -> bool {
        matches!(self, Erro::Kernel(semantic_kernel_rs::Erro::Parado))
    }
}

/// Cria um `Erro::Regra` com `format!`.
macro_rules! regra {
    ($($arg:tt)*) => { $crate::erro::Erro::Regra(format!($($arg)*)) };
}
pub(crate) use regra;

/// Uma thread que quebrou com a trava na mão não pode levar o app junto: o que está dentro
/// continua valendo.
pub trait Travar<T: ?Sized> {
    fn travar(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T: ?Sized> Travar<T> for std::sync::Mutex<T> {
    fn travar(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
