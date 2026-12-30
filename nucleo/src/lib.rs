//! As regras da Sentinela, sem saber de tela nem de terminal.
//!
//! O que dá para calcular não é pedido ao modelo: ele lê, procura e argumenta; aqui se
//! confere a linha citada, contam-se os votos, calcula-se a severidade e decide-se se um
//! patch pode sair.

#![forbid(unsafe_code)]

pub mod achados;
pub mod agenda;
pub mod andamento;
pub mod atualizacao;
pub mod comparacao;
pub mod copias;
pub mod dependencias;
pub mod diario;
pub mod erro;
pub mod especialistas;
pub mod execucao;
pub mod idioma;
pub mod instalacao;
pub mod julgamento;
pub mod modelos;
pub mod nomes;
pub mod painel;
pub mod parciais;
pub mod patch;
pub mod rede;
pub mod relatorio;
pub mod repo;
pub mod ritmo;
pub mod sarif;
pub mod segredos;
pub mod servico;
pub mod varredura;

pub use erro::{Erro, Resultado, Travar};
pub use semantic_kernel_rs::Controle;

/// A versão do pacote, a mesma no terminal, no app e nos comandos instalados.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
