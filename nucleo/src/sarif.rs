//! SARIF 2.1.0: lê o de outras ferramentas e escreve o nosso.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::achados::Candidato;
use crate::comparacao::Produto;
use crate::erro::{regra, Resultado};
use crate::julgamento::Severidade;
use crate::repo::{com_barra, compacto, encurtar, ler_json, Repo};

pub fn exportar(p: &Produto) -> Value {
    let abertos = p.abertos();
    let nota = |s| match s {
        Severidade::Critical => "9.5",
        Severidade::High => "8.0",
        Severidade::Medium => "5.5",
        Severidade::Low => "2.5",
    };
    let mut regras: BTreeMap<&str, Severidade> = BTreeMap::new();
    for i in &abertos {
        let s = regras.entry(&i.classe).or_insert(i.severidade);
        *s = (*s).max(i.severidade);
    }
    let regras: Vec<Value> = regras
        .into_iter()
        .map(|(id, s)| {
            let mut tags = vec!["security".to_string()];
            if id.starts_with("CWE-") {
                tags.push(format!("external/cwe/{}", id.to_lowercase()));
            }
            json!({ "id": id, "shortDescription": { "text": id }, "properties": { "tags": tags, "security-severity": nota(s) } })
        })
        .collect();
    let resultados: Vec<Value> = abertos
        .iter()
        .map(|i| {
            let (arquivo, linha) = i
                .local
                .rsplit_once(':')
                .and_then(|(a, l)| Some((a, l.parse::<usize>().ok()?)))
                .unwrap_or((&i.local, 1));
            json!({
                "ruleId": i.classe,
                "level": if i.severidade >= Severidade::High { "error" } else if i.severidade == Severidade::Medium { "warning" } else { "note" },
                "message": { "text": i.titulo },
                "locations": [{ "physicalLocation": {
                    "artifactLocation": { "uri": codificar(arquivo) },
                    "region": { "startLine": linha.max(1) }
                }}],
                "partialFingerprints": { "sentinela/v1": i.impressao },
                "properties": { "id": i.id, "severity": i.severidade }
            })
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": { "name": "sentinela", "version": crate::VERSAO, "rules": regras } },
            "results": resultados
        }]
    })
}

fn codificar(caminho: &str) -> String {
    let mut s = String::new();
    for b in caminho.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            s.push(b as char);
        } else {
            s += &format!("%{b:02X}");
        }
    }
    s
}

fn decodificar(uri: &str) -> String {
    let b = uri.as_bytes();
    let mut saida = vec![];
    let mut i = 0;
    while i < b.len() {
        let par = b
            .get(i + 1..i + 3)
            .filter(|_| b[i] == b'%')
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match par {
            Some(v) => {
                saida.push(v);
                i += 3;
            }
            None => {
                saida.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&saida).into_owned()
}

/// O caminho relativo à raiz, venha a URI relativa ou como `file:///C:/…`.
fn caminho_da_uri(uri: &str, repo: &Repo) -> String {
    let texto = decodificar(uri);
    let Some(resto) = texto.strip_prefix("file://") else {
        return texto;
    };
    // `/C:/pasta` no Windows
    let local = if resto.as_bytes().get(2) == Some(&b':') {
        &resto[1..]
    } else {
        resto
    };
    dunce::canonicalize(PathBuf::from(local))
        .ok()
        .and_then(|p| p.strip_prefix(&repo.raiz).ok().map(com_barra))
        .unwrap_or(texto)
}

pub fn importar(arquivo: &Path, repo: &Repo) -> Resultado<Vec<Candidato>> {
    let dado: Value = ler_json(arquivo)?;
    let runs = dado["runs"]
        .as_array()
        .ok_or_else(|| regra!("{} não parece um SARIF: falta \"runs\"", arquivo.display()))?;
    let cwe = regex::Regex::new(r"(?i)cwe[-/]?0*(\d+)").expect("regex fixa");
    let mut saida = vec![];
    for run in runs {
        let motor = &run["tool"]["driver"];
        let regras = motor["rules"].as_array().map(Vec::as_slice).unwrap_or_default();
        for r in run["results"].as_array().into_iter().flatten() {
            let id = r["ruleId"].as_str().or(r["rule"]["id"].as_str());
            let regra = regras
                .iter()
                .find(|x| id.is_some() && x["id"].as_str() == id)
                .or_else(|| regras.get(r["ruleIndex"].as_u64()? as usize))
                .unwrap_or(&Value::Null);
            let local = &r["locations"][0]["physicalLocation"];
            let caminho = caminho_da_uri(local["artifactLocation"]["uri"].as_str().unwrap_or_default(), repo);
            let linha = local["region"]["startLine"].as_u64().unwrap_or(1) as usize;
            let mensagem = r["message"]["text"]
                .as_str()
                .or(regra["shortDescription"]["text"].as_str())
                .unwrap_or("sem descrição");
            let onde_ha_cwe = format!(
                "{} {} {} {}",
                regra["properties"],
                regra["relationships"],
                r["properties"],
                id.unwrap_or_default()
            );
            saida.push(Candidato {
                titulo: encurtar(
                    &compacto(regra["shortDescription"]["text"].as_str().unwrap_or(mensagem)),
                    140,
                ),
                trecho: repo.linha(&caminho, linha).unwrap_or_default(),
                cwe: cwe
                    .captures(&onde_ha_cwe)
                    .map_or("CWE-0".into(), |c| format!("CWE-{}", &c[1])),
                caminho: vec![format!("{caminho}:{linha}")],
                cenario: compacto(mensagem),
                recomendacao: encurtar(&compacto(regra["help"]["text"].as_str().unwrap_or_default()), 600),
                origem: format!("{}: {}", motor["name"].as_str().unwrap_or("scanner"), id.unwrap_or("?")),
                arquivo: caminho,
                linha,
                ..Default::default()
            });
        }
    }
    Ok(saida)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn caminho_com_acento_e_espaco_vai_e_volta() {
        let c = "src/não versionado #1.cs";
        assert_eq!(decodificar(&codificar(c)), c);
    }

    #[test]
    fn le_o_formato_do_codeql_com_a_cwe_nas_tags() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("a b.cs"), "x\nvar q = \"select \" + id;\n").unwrap();
        let s = t.path().join("r.sarif");
        std::fs::write(&s, json!({ "runs": [{
            "tool": { "driver": { "name": "CodeQL", "rules": [{ "id": "cs/sql", "shortDescription": { "text": "SQL injection" }, "properties": { "tags": ["external/cwe/cwe-089"] } }] } },
            "results": [{ "ruleIndex": 0, "ruleId": "cs/sql", "message": { "text": "m" }, "locations": [{ "physicalLocation": { "artifactLocation": { "uri": "a%20b.cs" }, "region": { "startLine": 2 } } }] }]
        }]}).to_string()).unwrap();
        let c = importar(&s, &Repo::achar(t.path()).unwrap()).unwrap();
        assert_eq!(
            (c[0].cwe.as_str(), c[0].arquivo.as_str(), c[0].origem.as_str()),
            ("CWE-89", "a b.cs", "CodeQL: cs/sql")
        );
        assert!(c[0].trecho.contains("select"));
    }
}
