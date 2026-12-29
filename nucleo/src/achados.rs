//! Do candidato que o modelo apontou ao achado conferido no código.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::erro::{regra, Resultado};
use crate::julgamento::{conferir, decidir, Acesso, Angulo, Impacto, Severidade, Situacao, Voto};
use crate::repo::{compacto, gravar_json, ler_json, sha256, Repo};

/// Ocupa o lugar do valor de um segredo.
pub const MARCA: &str = "***";
/// Classificações em que o trecho contém um segredo.
const CWES_DE_SEGREDO: [&str; 4] = ["CWE-259", "CWE-321", "CWE-540", "CWE-798"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Candidato {
    pub titulo: String,
    /// Relativo à raiz do repositório
    pub arquivo: String,
    /// Onde o problema se concretiza
    pub linha: usize,
    /// Função ou método
    #[serde(default)]
    pub simbolo: String,
    /// A linha copiada do arquivo. Em segredo, `***` no lugar do valor
    pub trecho: String,
    /// Só um, como `CWE-639`
    pub cwe: String,
    /// `arquivo:linha` de cada passo, da entrada até o problema
    #[serde(default)]
    pub caminho: Vec<String>,
    /// Quem ataca, por onde e o que consegue
    pub cenario: String,
    #[serde(default)]
    pub recomendacao: String,
    /// O id do especialista que levou a este candidato, entre os recebidos
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub especialista: String,
    #[serde(default)]
    pub acesso: Option<Acesso>,
    #[serde(default)]
    pub impacto: Option<Impacto>,
    /// A ferramenta de origem, na triagem.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(skip)]
    pub origem: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Achado {
    pub id: String,
    #[serde(flatten)]
    pub dados: Candidato,
    /// Igual entre execuções enquanto a linha não muda (ver docs/decisoes.md, A6).
    pub impressao: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SemAncora {
    pub titulo: String,
    pub arquivo: String,
    pub linha: usize,
    pub motivo: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Julgado {
    #[serde(flatten)]
    pub achado: Achado,
    pub votos: Vec<Voto>,
    pub situacao: Situacao,
    pub severidade: Option<Severidade>,
}

impl Candidato {
    pub fn de_segredo(&self) -> bool {
        CWES_DE_SEGREDO.contains(&self.cwe.as_str())
    }

    /// Rede de proteção: se o modelo copiou o segredo, troca o valor em todos os textos.
    fn mascarado(mut self) -> Self {
        if !self.de_segredo() {
            return self;
        }
        let mut valores = valores_entre_aspas(&self.trecho);
        if let Some(c) = regex::Regex::new(r#"[=:]\s*([^"'`\s;,]{6,})"#)
            .expect("regex fixa")
            .captures(&self.trecho)
        {
            valores.push(c[1].to_string());
        }
        valores.retain(|v| v.len() >= 6 && !v.contains(MARCA));
        valores.sort_by_key(|v| std::cmp::Reverse(v.len()));
        for v in &valores {
            for campo in [
                &mut self.titulo,
                &mut self.trecho,
                &mut self.cenario,
                &mut self.recomendacao,
            ] {
                *campo = campo.replace(v, MARCA);
            }
        }
        self
    }
}

fn valores_entre_aspas(texto: &str) -> Vec<String> {
    let re = regex::Regex::new(r#""((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|`([^`]*)`"#).expect("regex fixa");
    re.captures_iter(texto)
        .filter_map(|c| (1..=3).find_map(|i| c.get(i)).map(|m| m.as_str().to_string()))
        .collect()
}

/// O trecho combina com a linha? `***` vale por qualquer texto.
pub fn combina(trecho: &str, linha: &str) -> bool {
    let trecho = compacto(trecho);
    let partes: Vec<&str> = trecho.split(MARCA).map(str::trim).filter(|p| !p.is_empty()).collect();
    if partes.iter().map(|p| p.len()).sum::<usize>() < 4 {
        return false;
    }
    let linha = compacto(linha);
    let mut resto = linha.as_str();
    for p in partes {
        match resto.find(p) {
            Some(i) => resto = &resto[i + p.len()..],
            None => return false,
        }
    }
    true
}

pub fn primeira_linha(trecho: &str) -> &str {
    trecho.lines().find(|l| !l.trim().is_empty()).unwrap_or("")
}

/// Acha o trecho no arquivo. A linha certa é a mais perto da que o modelo disse.
fn ancorar(c: &Candidato, repo: &Repo) -> Result<(String, usize), &'static str> {
    let (caminho, rel) = repo
        .arquivo(&c.arquivo)
        .ok_or("o arquivo não existe dentro do repositório")?;
    let trecho = primeira_linha(&c.trecho);
    if trecho.is_empty() {
        return Err("sem trecho para conferir");
    }
    let linhas = repo.linhas(&caminho).ok_or("o arquivo não é texto")?;
    linhas
        .iter()
        .enumerate()
        .filter(|(_, l)| combina(trecho, l))
        .map(|(i, _)| i + 1)
        .min_by_key(|n| n.abs_diff(c.linha))
        .map(|n| (rel, n))
        .ok_or("o trecho não aparece no arquivo")
}

pub struct Preparo {
    pub achados: Vec<Achado>,
    pub sem_ancora: Vec<SemAncora>,
    pub repetidos: usize,
}

/// Confere cada candidato no código, corrige a linha e junta os repetidos.
pub fn preparar(brutos: Vec<Candidato>, repo: &Repo) -> Preparo {
    let mut p = Preparo {
        achados: vec![],
        sem_ancora: vec![],
        repetidos: 0,
    };
    for c in brutos {
        let mut c = c.mascarado();
        c.cwe = c.cwe.trim().to_uppercase();
        match ancorar(&c, repo) {
            Err(motivo) => p.sem_ancora.push(SemAncora {
                titulo: c.titulo,
                arquivo: c.arquivo,
                linha: c.linha,
                motivo: motivo.into(),
            }),
            Ok((arquivo, linha)) => {
                let igual = |a: &Achado| a.dados.arquivo == arquivo && a.dados.linha == linha && a.dados.cwe == c.cwe;
                if p.achados.iter().any(igual) {
                    p.repetidos += 1;
                    continue;
                }
                // Em segredo, entra o trecho já mascarado: o hash de um segredo fraco
                // permitiria adivinhá-lo.
                let texto = if c.de_segredo() {
                    compacto(&c.trecho)
                } else {
                    compacto(&repo.linha(&arquivo, linha).unwrap_or_default())
                };
                let impressao = sha256(format!("{arquivo}|{texto}"))[..24].to_string();
                p.achados.push(Achado {
                    id: format!("A{}", p.achados.len() + 1),
                    dados: Candidato { arquivo, linha, ..c },
                    impressao,
                });
            }
        }
    }
    p
}

/// O passo `prepare`, para quem trabalha pelos arquivos da execução.
pub fn preparar_na_pasta(repo: &Repo, pasta: &Path) -> Resultado<Preparo> {
    let arquivo = pasta.join("candidatos.json");
    let brutos: Vec<Candidato> = ler_json(&arquivo)?;
    let erros: Vec<String> = brutos
        .iter()
        .enumerate()
        .filter(|(_, c)| !cwe_valida(&c.cwe) || c.titulo.trim().is_empty())
        .map(|(i, c)| {
            format!(
                "item {}: título vazio ou cwe \"{}\" fora do formato CWE-89",
                i + 1,
                c.cwe
            )
        })
        .collect();
    if !erros.is_empty() {
        return Err(regra!("candidatos.json:\n  {}", erros.join("\n  ")));
    }
    // Regrava sem os segredos que o modelo possa ter copiado.
    let limpos: Vec<Candidato> = brutos.iter().cloned().map(Candidato::mascarado).collect();
    gravar_json(&arquivo, &limpos)?;
    let p = preparar(brutos, repo);
    gravar_json(&pasta.join("achados.json"), &p.achados)?;
    gravar_json(&pasta.join("sem-ancora.json"), &p.sem_ancora)?;
    Ok(p)
}

fn cwe_valida(cwe: &str) -> bool {
    cwe.trim()
        .to_uppercase()
        .strip_prefix("CWE-")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// Junta achados e votos. Voto repetido ou de achado que não existe é erro de transcrição.
pub fn julgar(achados: Vec<Achado>, votos: Vec<Voto>, repo: &Repo) -> Resultado<Vec<Julgado>> {
    let mut vistos: Vec<(&str, Angulo)> = vec![];
    for v in &votos {
        let chave = (v.achado.as_str(), v.angulo);
        if !achados.iter().any(|a| a.id == v.achado) {
            return Err(regra!("votos.json: o achado {} não existe", v.achado));
        }
        if vistos.contains(&chave) {
            return Err(regra!("votos.json: {} tem dois votos de {}", v.achado, v.angulo));
        }
        vistos.push(chave);
    }
    let mut saida: Vec<Julgado> = achados
        .into_iter()
        .map(|achado| {
            let votos: Vec<Voto> = votos
                .iter()
                .filter(|v| v.achado == achado.id)
                .map(|v| conferir(v.clone(), repo))
                .collect();
            let (situacao, severidade) = decidir(&votos);
            Julgado {
                achado,
                votos,
                situacao,
                severidade,
            }
        })
        .collect();
    saida.sort_by_key(|j| std::cmp::Reverse(j.severidade));
    Ok(saida)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn repo() -> (tempfile::TempDir, Repo) {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("src")).unwrap();
        std::fs::write(
            t.path().join("src/a.js"),
            "x\nconst n = db.find(id);\nconst chave = \"supersegredo123\";\nconst n = db.find(id);\n",
        )
        .unwrap();
        let r = Repo::achar(t.path()).unwrap();
        (t, r)
    }

    fn candidato(arquivo: &str, linha: usize, trecho: &str, cwe: &str) -> Candidato {
        Candidato {
            titulo: "t".into(),
            arquivo: arquivo.into(),
            linha,
            trecho: trecho.into(),
            cwe: cwe.into(),
            cenario: "c".into(),
            ..Default::default()
        }
    }

    #[test]
    fn corrige_a_linha_junta_repetidos_e_descarta_o_inventado() {
        let (_t, r) = repo();
        let p = preparar(
            vec![
                candidato("src\\a.js", 5, "db.find(id)", "CWE-639"),
                candidato("src/a.js", 4, "const n =   db.find(id);", "cwe-639"),
                candidato("src/a.js", 1, "não existe", "CWE-1"),
                candidato("../../../etc/passwd", 1, "root:x", "CWE-22"),
            ],
            &r,
        );
        assert_eq!((p.achados.len(), p.repetidos, p.sem_ancora.len()), (1, 1, 2));
        assert_eq!(
            (p.achados[0].dados.arquivo.as_str(), p.achados[0].dados.linha),
            ("src/a.js", 4)
        );
    }

    #[test]
    fn segredo_copiado_pelo_modelo_some_de_todos_os_textos() {
        let (_t, r) = repo();
        let mut c = candidato("src/a.js", 3, "const chave = \"supersegredo123\";", "CWE-798");
        c.cenario = "usa supersegredo123".into();
        let p = preparar(vec![c], &r);
        assert_eq!(p.achados.len(), 1);
        assert!(!serde_json::to_string(&p.achados).unwrap().contains("supersegredo"));
    }

    #[test]
    fn marca_vale_por_qualquer_texto_mas_nao_sozinha() {
        assert!(combina("chave = \"***\";", "  chave = \"abc\";"));
        assert!(!combina("***", "x"));
    }
}
