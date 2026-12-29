//! Quanto de uma varredura já foi feito.
//!
//! O total de chamadas só se sabe aos poucos: o mapa diz quantas são de procura, e a procura
//! diz quantas são de contestação. Por isso cada etapa ocupa uma faixa fixa da barra e, dentro
//! dela, conta o que terminou de verdade.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Etapa {
    /// Segredos e dependências, sem IA.
    Conferindo,
    Mapeando,
    Procurando,
    Contestando,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Andamento {
    pub etapa: Etapa,
    /// O que terminou nesta etapa, de quantos.
    pub feitos: usize,
    pub total: usize,
    /// Da varredura inteira, de 0 a 1. Só chega a 1 quando o relatório está gravado.
    pub parte: f64,
}

impl Andamento {
    pub fn novo(etapa: Etapa, feitos: usize, total: usize, com_ia: bool) -> Self {
        let (de, ate) = match etapa {
            Etapa::Conferindo if !com_ia => (0.0, 0.99),
            Etapa::Conferindo => (0.0, 0.05),
            Etapa::Mapeando => (0.05, 0.15),
            Etapa::Procurando => (0.15, 0.75),
            Etapa::Contestando => (0.75, 0.99),
        };
        let nesta = if total == 0 {
            1.0
        } else {
            feitos.min(total) as f64 / total as f64
        };
        Self {
            etapa,
            feitos,
            total,
            parte: de + (ate - de) * nesta,
        }
    }
}

/// O que uma varredura conta enquanto trabalha.
#[derive(Clone, Copy, Debug)]
pub enum Recado<'a> {
    Linha(&'a str),
    Andamento(Andamento),
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_etapas_se_emendam_e_nunca_chegam_ao_fim_sozinhas() {
        let etapas = [
            Etapa::Conferindo,
            Etapa::Mapeando,
            Etapa::Procurando,
            Etapa::Contestando,
        ];
        let mut antes = 0.0;
        for e in etapas {
            assert!((Andamento::novo(e, 0, 7, true).parte - antes).abs() < 1e-9);
            antes = Andamento::novo(e, 7, 7, true).parte;
        }
        assert!(antes < 1.0);
        assert!(Andamento::novo(Etapa::Conferindo, 2, 2, false).parte < 1.0);
        // Nada para contestar é etapa vencida, e não divisão por zero.
        assert_eq!(Andamento::novo(Etapa::Contestando, 0, 0, true).parte, antes);
    }
}
