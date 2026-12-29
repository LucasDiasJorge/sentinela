//! Dependências com vulnerabilidade conhecida, pelo banco aberto OSV (osv.dev).
//!
//! Só o nome e a versão de cada pacote saem da máquina.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::erro::{regra, Resultado};
use crate::julgamento::Severidade;
use crate::repo::{compacto, encurtar, sha256, Repo};

/// O OSV aceita até mil pacotes por consulta.
const POR_CONSULTA: usize = 1000;
/// Cada vulnerabilidade é uma consulta. Acima disto, o relatório avisa que cortou.
const MAXIMO_DE_DETALHES: usize = 300;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pacote {
    pub ecossistema: &'static str,
    pub nome: String,
    pub versao: String,
    pub arquivo: String,
    /// Só usado no desenvolvimento.
    pub dev: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vulneravel {
    pub id: String,
    pub pacote: String,
    pub versao: String,
    pub ecossistema: String,
    pub arquivo: String,
    #[serde(default)]
    pub dev: bool,
    /// O id no OSV e os outros nomes (CVE).
    pub aviso: String,
    pub outros: Vec<String>,
    pub resumo: String,
    pub severidade: Severidade,
    /// A severidade veio do banco, ou é um chute por falta de nota?
    pub com_nota: bool,
    /// A menor versão corrigida acima da atual, se houver.
    pub corrigida: Option<String>,
    pub impressao: String,
}

#[derive(Debug, Default)]
pub struct Consulta {
    pub pacotes: usize,
    pub vulneraveis: Vec<Vulneravel>,
    pub avisos: Vec<String>,
}

/// Quem fala com o OSV. Separado para testar sem rede.
pub trait Fonte: Sync {
    fn pedir(&self, caminho: &str, corpo: Option<Value>) -> Resultado<Value>;
}

pub struct Osv {
    agente: ureq::Agent,
}

impl Osv {
    pub fn novo() -> Self {
        let agente = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("sentinela/", env!("CARGO_PKG_VERSION")))
            .try_proxy_from_env(true)
            .build();
        Self { agente }
    }
}

impl Default for Osv {
    fn default() -> Self {
        Self::novo()
    }
}

impl Fonte for Osv {
    fn pedir(&self, caminho: &str, corpo: Option<Value>) -> Resultado<Value> {
        let url = format!("https://api.osv.dev{caminho}");
        let resposta = match corpo {
            Some(c) => self.agente.post(&url).send_json(c),
            None => self.agente.get(&url).call(),
        };
        let resposta = resposta.map_err(|e| regra!("não consegui consultar o OSV: {e}"))?;
        Ok(resposta.into_json()?)
    }
}

/// Lê os pacotes dos arquivos que fixam versões.
pub fn pacotes(repo: &Repo, escopo: &str) -> (Vec<Pacote>, Vec<String>) {
    let mut saida = vec![];
    let mut avisos = vec![];
    let arquivos = repo.arquivos(escopo);
    let mut centrais: Vec<(String, BTreeMap<String, String>)> = vec![];
    for a in arquivos.iter().filter(|a| nome_de(a) == "Directory.Packages.props") {
        if let Some(t) = texto(repo, a) {
            centrais.push((pasta_de(a).to_string(), versoes_centrais(&t)));
        }
    }
    for a in &arquivos {
        let nome = nome_de(a);
        let lidos = match nome {
            "Cargo.lock" => texto(repo, a).map(|t| do_toml(&t, "crates.io", a)),
            "uv.lock" | "poetry.lock" => texto(repo, a).map(|t| do_toml(&t, "PyPI", a)),
            "package-lock.json" => texto(repo, a).map(|t| do_npm(&t, a)),
            "packages.lock.json" => texto(repo, a).map(|t| do_nuget(&t, a)),
            "requirements.txt" => texto(repo, a).map(|t| do_requirements(&t, a)),
            _ if nome.ends_with(".csproj") => {
                let trava = format!("{}packages.lock.json", pasta_de(a));
                if arquivos.contains(&trava) {
                    continue; // a trava já lista tudo, com as indiretas
                }
                let centrais = centrais
                    .iter()
                    .filter(|(p, _)| a.starts_with(p.as_str()))
                    .max_by_key(|(p, _)| p.len());
                texto(repo, a).map(|t| do_csproj(&t, a, centrais.map(|c| &c.1)))
            }
            "yarn.lock" | "pnpm-lock.yaml" | "go.sum" | "Gemfile.lock" | "composer.lock" | "pom.xml" => {
                avisos.push(format!("{a}: formato ainda não lido"));
                continue;
            }
            _ => continue,
        };
        match lidos {
            Some(Ok(p)) => saida.extend(p),
            Some(Err(e)) => avisos.push(format!("{a}: {e}")),
            None => avisos.push(format!("{a}: não consegui ler")),
        }
    }
    saida.sort();
    saida.dedup();
    (saida, avisos)
}

/// Lockfiles passam fácil do limite de um arquivo de código: aqui não há limite.
fn texto(repo: &Repo, rel: &str) -> Option<String> {
    std::fs::read_to_string(repo.arquivo(rel)?.0).ok()
}

fn nome_de(caminho: &str) -> &str {
    caminho.rsplit('/').next().unwrap_or(caminho)
}

/// Com a barra no fim, ou vazio na raiz.
fn pasta_de(caminho: &str) -> &str {
    &caminho[..caminho.len() - nome_de(caminho).len()]
}

fn do_toml(texto: &str, ecossistema: &'static str, arquivo: &str) -> Resultado<Vec<Pacote>> {
    let v: toml::Value = texto.parse().map_err(|e| regra!("TOML inválido: {e}"))?;
    let campo = |p: &toml::Value, c: &str| p.get(c).and_then(|x| x.as_str()).map(str::to_string);
    Ok(v.get("package")
        .and_then(|p| p.as_array())
        .into_iter()
        .flatten()
        // No Cargo.lock, só os que vêm do registro: um pacote seu pode ter o nome de um público.
        .filter(|p| ecossistema != "crates.io" || campo(p, "source").is_some_and(|s| s.starts_with("registry+")))
        .filter_map(|p| {
            Some(Pacote {
                ecossistema,
                nome: campo(p, "name")?,
                versao: campo(p, "version")?,
                arquivo: arquivo.into(),
                dev: false,
            })
        })
        .collect())
}

fn do_npm(texto: &str, arquivo: &str) -> Resultado<Vec<Pacote>> {
    let v: Value = serde_json::from_str(texto)?;
    let itens = v["packages"]
        .as_object()
        .ok_or_else(|| regra!("lockfile antigo; atualize com npm 7 ou mais novo"))?;
    Ok(itens
        .iter()
        .filter(|(_, p)| p["link"] != true)
        .filter_map(|(caminho, p)| {
            let (_, instalado) = caminho.rsplit_once("node_modules/")?;
            Some(Pacote {
                ecossistema: "npm",
                nome: p["name"].as_str().unwrap_or(instalado).to_string(),
                versao: p["version"].as_str()?.to_string(),
                arquivo: arquivo.into(),
                dev: p["dev"] == true,
            })
        })
        .collect())
}

fn do_nuget(texto: &str, arquivo: &str) -> Resultado<Vec<Pacote>> {
    let v: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}'))?;
    Ok(v["dependencies"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, pacotes)| pacotes.as_object())
        .flatten()
        .filter_map(|(nome, p)| {
            Some(Pacote {
                ecossistema: "NuGet",
                nome: nome.clone(),
                versao: p["resolved"].as_str()?.to_string(),
                arquivo: arquivo.into(),
                dev: false,
            })
        })
        .collect())
}

fn atributo(tag: &str, nome: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?i)\b{nome}\s*=\s*"([^"]*)""#)).expect("regex fixa");
    re.captures(tag).map(|c| c[1].trim().to_string())
}

fn versoes_centrais(texto: &str) -> BTreeMap<String, String> {
    let re = Regex::new(r"(?is)<PackageVersion\b[^>]*>").expect("regex fixa");
    re.find_iter(texto)
        .filter_map(|m| {
            Some((
                atributo(m.as_str(), "Include")?.to_lowercase(),
                atributo(m.as_str(), "Version")?,
            ))
        })
        .collect()
}

fn do_csproj(texto: &str, arquivo: &str, centrais: Option<&BTreeMap<String, String>>) -> Resultado<Vec<Pacote>> {
    // A versão pode vir como atributo ou como elemento de dentro.
    let re = Regex::new(r"(?is)<PackageReference\b([^>]*?)(?:/>|>(.*?)</PackageReference>)").expect("regex fixa");
    let interna = Regex::new(r"(?is)<Version>\s*([^<]+?)\s*</Version>").expect("regex fixa");
    Ok(re
        .captures_iter(texto)
        .filter_map(|c| {
            let nome = atributo(&c[1], "Include")?;
            let versao = atributo(&c[1], "VersionOverride")
                .or_else(|| atributo(&c[1], "Version"))
                .or_else(|| Some(interna.captures(c.get(2)?.as_str())?[1].to_string()))
                .or_else(|| centrais?.get(&nome.to_lowercase()).cloned())?;
            // Faixa ou variável não diz qual versão foi instalada.
            versao.starts_with(|c: char| c.is_ascii_digit()).then(|| Pacote {
                ecossistema: "NuGet",
                nome,
                versao: versao.trim_end_matches(".*").to_string(),
                arquivo: arquivo.into(),
                dev: false,
            })
        })
        .collect())
}

fn do_requirements(texto: &str, arquivo: &str) -> Resultado<Vec<Pacote>> {
    let re = Regex::new(r"(?m)^\s*([A-Za-z0-9._-]+)(?:\[[^\]]*\])?\s*==\s*([A-Za-z0-9.!+_-]+)").expect("regex fixa");
    Ok(re
        .captures_iter(texto)
        .map(|c| Pacote {
            ecossistema: "PyPI",
            nome: c[1].to_string(),
            versao: c[2].to_string(),
            arquivo: arquivo.into(),
            dev: false,
        })
        .collect())
}

/// Consulta o OSV e monta a lista de vulneráveis.
pub fn consultar(repo: &Repo, escopo: &str, fonte: &dyn Fonte) -> Resultado<Consulta> {
    let (pacotes, avisos) = pacotes(repo, escopo);
    let mut saida = Consulta {
        pacotes: pacotes.len(),
        avisos,
        ..Default::default()
    };
    // (pacote, id do aviso)
    let mut pares: Vec<(&Pacote, String)> = vec![];
    for lote in pacotes.chunks(POR_CONSULTA) {
        let consultas: Vec<Value> = lote
            .iter()
            .map(|p| json!({ "package": { "name": p.nome, "ecosystem": p.ecossistema }, "version": p.versao }))
            .collect();
        let r = fonte.pedir("/v1/querybatch", Some(json!({ "queries": consultas })))?;
        let resultados = r["results"]
            .as_array()
            .ok_or_else(|| regra!("resposta inesperada do OSV"))?;
        for (p, item) in lote.iter().zip(resultados) {
            for v in item["vulns"].as_array().into_iter().flatten() {
                if let Some(id) = v["id"].as_str() {
                    pares.push((p, id.to_string()));
                }
            }
        }
    }
    let mut ids: Vec<String> = pares.iter().map(|(_, id)| id.clone()).collect();
    ids.sort();
    ids.dedup();
    if ids.len() > MAXIMO_DE_DETALHES {
        saida.avisos.push(format!(
            "{} avisos no OSV; detalhei os primeiros {MAXIMO_DE_DETALHES}",
            ids.len()
        ));
        ids.truncate(MAXIMO_DE_DETALHES);
    }
    let detalhes: BTreeMap<String, Value> =
        crate::varredura::em_paralelo(&ids, 6, |id| fonte.pedir(&format!("/v1/vulns/{id}"), None))
            .into_iter()
            .zip(&ids)
            .filter_map(|(r, id)| match r {
                Ok(v) => Some((id.clone(), v)),
                Err(e) => {
                    saida.avisos.push(format!("{id}: {e}"));
                    None
                }
            })
            .collect();

    // O mesmo problema costuma ter um aviso no GitHub e outro no banco da linguagem.
    let mut vistos: HashSet<(String, String, String, String)> = HashSet::new();
    for (p, id) in pares {
        let Some(v) = detalhes.get(&id) else { continue };
        if v["withdrawn"].is_string() {
            continue;
        }
        let outros: Vec<String> = v["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(str::to_string))
            .collect();
        let chave = |nome: &String| (p.nome.clone(), p.versao.clone(), p.arquivo.clone(), nome.clone());
        let nomes: Vec<&String> = std::iter::once(&id).chain(&outros).collect();
        let repetido = nomes.iter().any(|n| vistos.contains(&chave(n)));
        vistos.extend(nomes.iter().map(|n| chave(n)));
        if repetido {
            continue;
        }
        let nota = severidade_de(v);
        let resumo = v["summary"].as_str().or(v["details"].as_str()).unwrap_or_default();
        saida.vulneraveis.push(Vulneravel {
            id: String::new(),
            pacote: p.nome.clone(),
            versao: p.versao.clone(),
            ecossistema: p.ecossistema.into(),
            arquivo: p.arquivo.clone(),
            dev: p.dev,
            impressao: sha256(format!("{}|{}|{id}", p.arquivo, p.nome))[..24].to_string(),
            corrigida: versao_corrigida(v, p),
            aviso: id,
            outros,
            resumo: encurtar(&compacto(resumo), 200),
            severidade: nota.unwrap_or(Severidade::Medium),
            com_nota: nota.is_some(),
        });
    }
    saida
        .vulneraveis
        .sort_by(|a, b| (b.severidade, &a.pacote, &a.aviso).cmp(&(a.severidade, &b.pacote, &b.aviso)));
    for (i, v) in saida.vulneraveis.iter_mut().enumerate() {
        v.id = format!("D{}", i + 1);
    }
    Ok(saida)
}

fn severidade_de(v: &Value) -> Option<Severidade> {
    // "Sem manutenção" é um aviso para planejar a troca, e não uma falha explorável.
    let so_aviso = v["affected"].as_array().is_some_and(|a| {
        a.iter().any(|a| {
            matches!(
                a["database_specific"]["informational"].as_str(),
                Some("unmaintained" | "notice")
            )
        })
    });
    if so_aviso {
        return Some(Severidade::Low);
    }
    let palavra = match v["database_specific"]["severity"].as_str() {
        Some("LOW") => Some(Severidade::Low),
        Some("MODERATE" | "MEDIUM") => Some(Severidade::Medium),
        Some("HIGH") => Some(Severidade::High),
        Some("CRITICAL") => Some(Severidade::Critical),
        _ => None,
    };
    palavra.or_else(|| {
        v["severity"]
            .as_array()?
            .iter()
            .filter_map(|s| cvss3(s["score"].as_str()?))
            .map(|n| match n {
                n if n >= 9.0 => Severidade::Critical,
                n if n >= 7.0 => Severidade::High,
                n if n >= 4.0 => Severidade::Medium,
                _ => Severidade::Low,
            })
            .max()
    })
}

/// A nota base do CVSS 3.x, pela fórmula da especificação da FIRST.
fn cvss3(vetor: &str) -> Option<f64> {
    if !vetor.starts_with("CVSS:3") {
        return None;
    }
    let m: BTreeMap<&str, &str> = vetor.split('/').filter_map(|p| p.split_once(':')).collect();
    let mudou = *m.get("S")? == "C";
    let cia = |c: &str| match *m.get(c)? {
        "H" => Some(0.56),
        "L" => Some(0.22),
        "N" => Some(0.0),
        _ => None,
    };
    let av = match *m.get("AV")? {
        "N" => 0.85,
        "A" => 0.62,
        "L" => 0.55,
        _ => 0.2,
    };
    let ac = if *m.get("AC")? == "L" { 0.77 } else { 0.44 };
    let pr = match (*m.get("PR")?, mudou) {
        ("N", _) => 0.85,
        ("L", false) => 0.62,
        ("L", true) => 0.68,
        (_, false) => 0.27,
        (_, true) => 0.5,
    };
    let ui = if *m.get("UI")? == "N" { 0.85 } else { 0.62 };
    let iss = 1.0 - (1.0 - cia("C")?) * (1.0 - cia("I")?) * (1.0 - cia("A")?);
    let impacto = if mudou {
        7.52 * (iss - 0.029) - 3.25 * (iss - 0.02f64).powi(15)
    } else {
        6.42 * iss
    };
    if impacto <= 0.0 {
        return Some(0.0);
    }
    let soma = impacto + 8.22 * av * ac * pr * ui;
    let nota = if mudou { 1.08 * soma } else { soma }.min(10.0);
    // Arredonda para cima, em inteiros, como manda a especificação 3.1.
    let inteiro = (nota * 100_000.0).round() as i64;
    Some(if inteiro % 10_000 == 0 {
        inteiro as f64 / 100_000.0
    } else {
        ((inteiro / 10_000) as f64 + 1.0) / 10.0
    })
}

fn versao_corrigida(v: &Value, p: &Pacote) -> Option<String> {
    let atual = partes(&p.versao);
    v["affected"]
        .as_array()?
        .iter()
        .filter(|a| {
            a["package"]["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(&p.nome))
        })
        .flat_map(|a| a["ranges"].as_array().into_iter().flatten())
        .filter(|r| r["type"] != "GIT")
        .flat_map(|r| r["events"].as_array().into_iter().flatten())
        .filter_map(|e| e["fixed"].as_str())
        .filter(|f| partes(f) > atual)
        .min_by_key(|f| partes(f))
        .map(str::to_string)
}

/// Compara versões pelos números. Basta para escolher a correção mais próxima.
fn partes(versao: &str) -> Vec<u64> {
    let nucleo = versao.split(['-', '+']).next().unwrap_or(versao);
    let mut p: Vec<u64> = nucleo.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    while p.last() == Some(&0) {
        p.pop();
    }
    p
}

#[cfg(test)]
mod testes {
    use super::*;

    struct Falsa;
    impl Fonte for Falsa {
        fn pedir(&self, caminho: &str, corpo: Option<Value>) -> Resultado<Value> {
            if let Some(c) = corpo {
                let resultados: Vec<Value> = c["queries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| {
                        if q["package"]["name"] == "lodash" {
                            json!({ "vulns": [{ "id": "GHSA-1" }, { "id": "NPM-1" }] })
                        } else {
                            json!({})
                        }
                    })
                    .collect();
                return Ok(json!({ "results": resultados }));
            }
            let id = caminho.rsplit('/').next().unwrap();
            Ok(json!({
                "id": id, "summary": "Prototype pollution", "aliases": ["CVE-2020-1"],
                "database_specific": { "severity": "HIGH" },
                "affected": [{ "package": { "name": "lodash" }, "ranges": [{ "type": "SEMVER", "events": [
                    { "introduced": "0" }, { "fixed": "3.0.0" }, { "fixed": "4.17.19" }, { "fixed": "5.0.0" }] }] }]
            }))
        }
    }

    #[test]
    fn junta_avisos_do_mesmo_problema_e_sugere_a_correcao_mais_proxima() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(
            t.path().join("package-lock.json"),
            json!({ "packages": {
                "": { "name": "app" },
                "node_modules/lodash": { "version": "4.17.15", "dev": true },
                "node_modules/a/node_modules/@x/b": { "version": "1.0.0" }
            }})
            .to_string(),
        )
        .unwrap();
        let repo = Repo::achar(t.path()).unwrap();
        let c = consultar(&repo, ".", &Falsa).unwrap();
        assert_eq!((c.pacotes, c.vulneraveis.len()), (2, 1));
        let v = &c.vulneraveis[0];
        assert_eq!(
            (v.severidade, v.corrigida.as_deref(), v.dev),
            (Severidade::High, Some("4.17.19"), true)
        );
    }

    #[test]
    fn le_projetos_dotnet_com_versao_central_e_ignora_faixas() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("Api")).unwrap();
        std::fs::write(
            t.path().join("Directory.Packages.props"),
            r#"<Project><ItemGroup><PackageVersion Include="Dapper" Version="2.1.0" /></ItemGroup></Project>"#,
        )
        .unwrap();
        std::fs::write(
            t.path().join("Api/Api.csproj"),
            r#"<Project><ItemGroup>
              <PackageReference Include="dapper" />
              <PackageReference Include="Newtonsoft.Json" Version="12.0.1" />
              <PackageReference Include="Serilog"><Version>3.0.0</Version></PackageReference>
              <PackageReference Include="Faixa" Version="[1.0,2.0)" />
            </ItemGroup></Project>"#,
        )
        .unwrap();
        let (p, _) = pacotes(&Repo::achar(t.path()).unwrap(), ".");
        let nomes: Vec<_> = p.iter().map(|p| format!("{} {}", p.nome, p.versao)).collect();
        assert_eq!(nomes, ["Newtonsoft.Json 12.0.1", "Serilog 3.0.0", "dapper 2.1.0"]);
    }

    #[test]
    fn le_o_proprio_cargo_lock_sem_os_pacotes_locais() {
        let texto = "[[package]]\nname = \"meu\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://x\"\n";
        let p = do_toml(texto, "crates.io", "Cargo.lock").unwrap();
        assert_eq!((p.len(), p[0].nome.as_str()), (1, "serde"));
    }

    #[test]
    fn pacote_sem_manutencao_nao_e_vulnerabilidade_media() {
        let v = |tipo: &str| json!({ "affected": [{ "database_specific": { "informational": tipo } }] });
        assert_eq!(severidade_de(&v("unmaintained")), Some(Severidade::Low));
        assert_eq!(severidade_de(&v("unsound")), None);
    }

    /// Notas publicadas nos exemplos da FIRST.
    #[test]
    fn cvss_confere_com_os_exemplos_oficiais() {
        for (vetor, nota) in [
            ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", 9.8),
            ("CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N", 6.1),
            ("CVSS:3.1/AV:L/AC:L/PR:L/UI:N/S:U/C:H/I:H/A:H", 7.8),
            ("CVSS:3.0/AV:N/AC:H/PR:N/UI:N/S:U/C:H/I:N/A:N", 5.9),
        ] {
            assert_eq!(cvss3(vetor), Some(nota), "{vetor}");
        }
    }
}
