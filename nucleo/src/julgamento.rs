//! Votos, decisão e severidade. As tabelas são as de `skill/security/referencias/formatos.md`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::repo::Repo;

/// O que o atacante precisa ter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Acesso {
    Anonimo,
    Autenticado,
    Condicionado,
    Privilegiado,
}

/// O pior resultado plausível.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Impacto {
    Total,
    Alto,
    Parcial,
    Minimo,
}

/// Em ordem crescente: dá para comparar com `<`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severidade {
    Low,
    Medium,
    High,
    Critical,
}
crate::execucao::por_nome!(Severidade);

impl Severidade {
    pub const TODAS: [Severidade; 4] = [Self::Critical, Self::High, Self::Medium, Self::Low];

    pub fn de(acesso: Acesso, impacto: Impacto) -> Self {
        use Severidade::*;
        let linha = match acesso {
            Acesso::Anonimo => [Critical, High, Medium, Low],
            Acesso::Autenticado => [High, High, Medium, Low],
            Acesso::Condicionado => [High, Medium, Medium, Low],
            Acesso::Privilegiado => [Medium, Medium, Low, Low],
        };
        linha[impacto as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Angulo {
    Alcance,
    Defesa,
    Consequencia,
}

impl Angulo {
    pub const TODOS: [Angulo; 3] = [Self::Alcance, Self::Defesa, Self::Consequencia];
}
crate::execucao::por_nome!(Angulo);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Escolha {
    Confirma,
    Refuta,
    Incerto,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Voto {
    /// O id do achado, como `A1`
    pub achado: String,
    pub angulo: Angulo,
    pub voto: Escolha,
    /// O que decide o voto, citando `arquivo:linha`
    pub evidencia: String,
    #[serde(default)]
    pub acesso: Option<Acesso>,
    #[serde(default)]
    pub impacto: Option<Impacto>,
    /// Preenchido pela Sentinela quando o voto perde o valor por falta de evidência.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub era: Option<Escolha>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Situacao {
    Confirmado,
    Inconclusivo,
    Rejeitado,
}

/// Confirmar ou refutar pede uma linha que exista. Sem ela, o voto vale como incerto.
pub fn conferir(mut voto: Voto, repo: &Repo) -> Voto {
    let sem_nota = voto.voto == Escolha::Confirma && (voto.acesso.is_none() || voto.impacto.is_none());
    if voto.voto != Escolha::Incerto && (sem_nota || !tem_evidencia(&voto.evidencia, repo)) {
        voto.era = Some(voto.voto);
        voto.voto = Escolha::Incerto;
    }
    voto
}

fn tem_evidencia(texto: &str, repo: &Repo) -> bool {
    let re = regex::Regex::new(r#"([^\s:()\[\]`'",;]+):(\d+)"#).expect("regex fixa");
    let achou = re
        .captures_iter(texto)
        .any(|c| c[2].parse().ok().and_then(|n| repo.linha(&c[1], n)).is_some());
    achou
}

/// Dois votos iguais decidem. A severidade é a mediana de quem confirmou; em empate, a menor.
pub fn decidir(votos: &[Voto]) -> (Situacao, Option<Severidade>) {
    let conta = |e: Escolha| votos.iter().filter(|v| v.voto == e).count();
    let situacao = if conta(Escolha::Confirma) >= 2 {
        Situacao::Confirmado
    } else if conta(Escolha::Refuta) >= 2 {
        Situacao::Rejeitado
    } else {
        Situacao::Inconclusivo
    };
    let mut notas: Vec<Severidade> = votos
        .iter()
        .filter(|v| situacao != Situacao::Confirmado || v.voto == Escolha::Confirma)
        .filter_map(|v| Some(Severidade::de(v.acesso?, v.impacto?)))
        .collect();
    notas.sort();
    let severidade = (!notas.is_empty()).then(|| notas[(notas.len() - 1) / 2]);
    (situacao, severidade)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn voto(voto: Escolha, acesso: Acesso, impacto: Impacto) -> Voto {
        Voto {
            achado: "A1".into(),
            angulo: Angulo::Alcance,
            voto,
            evidencia: String::new(),
            acesso: Some(acesso),
            impacto: Some(impacto),
            era: None,
        }
    }

    #[test]
    fn severidade_e_a_mediana_de_quem_confirmou_e_a_menor_no_empate() {
        use {Acesso::*, Escolha::*, Impacto::*};
        let r = decidir(&[
            voto(Confirma, Autenticado, Alto),
            voto(Confirma, Anonimo, Total),
            voto(Refuta, Autenticado, Minimo),
        ]);
        assert_eq!(r, (Situacao::Confirmado, Some(Severidade::High)));
        let r = decidir(&[
            voto(Confirma, Anonimo, Total),
            voto(Confirma, Anonimo, Total),
            voto(Confirma, Privilegiado, Minimo),
        ]);
        assert_eq!(r.1, Some(Severidade::Critical));
    }

    #[test]
    fn um_voto_so_nao_decide() {
        let r = decidir(&[voto(Escolha::Confirma, Acesso::Anonimo, Impacto::Total)]);
        assert_eq!(r.0, Situacao::Inconclusivo);
        assert_eq!(decidir(&[]), (Situacao::Inconclusivo, None));
    }

    /// A documentação que o modelo lê e a conta feita aqui não podem divergir.
    #[test]
    fn a_tabela_da_documentacao_e_a_do_codigo() {
        let texto = include_str!("../../skill/security/referencias/formatos.md");
        let re = regex::Regex::new(r"(?m)^\| \*\*(\w+)\*\* \| (\w+) \| (\w+) \| (\w+) \| (\w+) \|").unwrap();
        let mut linhas = 0;
        for c in re.captures_iter(texto) {
            linhas += 1;
            let acesso: Acesso = serde_json::from_value(c[1].into()).unwrap();
            for (i, impacto) in [Impacto::Total, Impacto::Alto, Impacto::Parcial, Impacto::Minimo]
                .into_iter()
                .enumerate()
            {
                assert_eq!(
                    Severidade::de(acesso, impacto).to_string(),
                    c[i + 2].to_lowercase(),
                    "{acesso:?} {impacto:?}"
                );
            }
        }
        assert_eq!(linhas, 4);
    }
}
