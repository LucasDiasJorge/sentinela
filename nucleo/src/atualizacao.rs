//! Versão nova: achar, baixar e conferir. Quem instala é o app.
//!
//! O repositório pode ser privado. Primeiro a consulta é anônima; se o GitHub disser que
//! não existe, vai pelo `gh` da máquina, com o login que já está lá. Nenhum token é lido
//! nem guardado aqui.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;

use crate::erro::{regra, Resultado};
use crate::repo::{comando, encurtar, no_path, sha256};

const REPOSITORIO: &str = "LucasDiasJorge/sentinela";
const HASHES: &str = "SHA256SUMS.txt";
/// O instalador tem uns 5 MB. Muito acima disto, algo está errado.
const TAMANHO_MAXIMO: u64 = 100 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Versao(u64, u64, u64);

impl Versao {
    /// `0.3.1` ou `v0.3.1`, e nada além disso: ela entra no nome de um arquivo que será executado.
    pub fn ler(texto: &str) -> Option<Self> {
        let partes: Vec<&str> = texto.strip_prefix('v').unwrap_or(texto).split('.').collect();
        let [a, b, c] = partes[..] else { return None };
        let n = |p: &str| p.chars().all(|c| c.is_ascii_digit()).then(|| p.parse().ok()).flatten();
        Some(Self(n(a)?, n(b)?, n(c)?))
    }

    pub fn atual() -> Self {
        Self::ler(crate::VERSAO).unwrap_or(Self(0, 0, 0))
    }

    pub fn instalador(self) -> String {
        format!("Sentinela_{self}_x64-setup.exe")
    }
}

impl std::fmt::Display for Versao {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// De onde vêm as versões. Trocada nos testes.
pub trait Origem {
    /// A resposta de `releases/latest` da API do GitHub.
    fn ultima(&self) -> Resultado<Value>;
    /// O conteúdo de um arquivo da release.
    fn arquivo(&self, versao: Versao, nome: &str) -> Resultado<Vec<u8>>;
}

pub struct GitHub {
    agente: ureq::Agent,
}

impl GitHub {
    pub fn novo() -> Self {
        let agente = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .user_agent(concat!("sentinela/", env!("CARGO_PKG_VERSION")))
            .try_proxy_from_env(true)
            .build();
        Self { agente }
    }

    /// `None` = não existe para quem não fez login, que é o que se vê de um repositório privado.
    fn anonimo(&self, url: &str) -> Resultado<Option<Vec<u8>>> {
        match self.agente.get(url).call() {
            Ok(r) => {
                let mut dado = vec![];
                r.into_reader().take(TAMANHO_MAXIMO + 1).read_to_end(&mut dado)?;
                Ok(Some(dado))
            }
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(e) => Err(regra!("não consegui falar com o GitHub: {e}")),
        }
    }
}

impl Default for GitHub {
    fn default() -> Self {
        Self::novo()
    }
}

fn pelo_gh(args: &[&str]) -> Resultado<Vec<u8>> {
    let exe = no_path("gh").ok_or_else(|| {
        regra!("o repositório é privado: instale o GitHub CLI (winget install GitHub.cli) e rode gh auth login")
    })?;
    let saida = comando(exe)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .output()?;
    if !saida.status.success() {
        let motivo = String::from_utf8_lossy(&saida.stderr);
        return Err(regra!(
            "o gh não conseguiu ler as versões: {}",
            encurtar(motivo.trim(), 200)
        ));
    }
    Ok(saida.stdout)
}

impl Origem for GitHub {
    fn ultima(&self) -> Resultado<Value> {
        let caminho = format!("repos/{REPOSITORIO}/releases/latest");
        let dado = match self.anonimo(&format!("https://api.github.com/{caminho}"))? {
            Some(d) => d,
            None => pelo_gh(&["api", &caminho])?,
        };
        Ok(serde_json::from_slice(&dado)?)
    }

    fn arquivo(&self, versao: Versao, nome: &str) -> Resultado<Vec<u8>> {
        let url = format!("https://github.com/{REPOSITORIO}/releases/download/v{versao}/{nome}");
        match self.anonimo(&url)? {
            Some(d) => Ok(d),
            None => pelo_gh(&[
                "release",
                "download",
                &format!("v{versao}"),
                "--repo",
                REPOSITORIO,
                "--pattern",
                nome,
                "--output",
                "-",
            ]),
        }
    }
}

/// Uma versão mais nova que a instalada, já com o instalador publicado.
pub fn procurar(origem: &dyn Origem, atual: Versao) -> Resultado<Option<Versao>> {
    let r = origem.ultima()?;
    let etiqueta = r["tag_name"].as_str().unwrap_or_default();
    let nova = Versao::ler(etiqueta).ok_or_else(|| regra!("versão fora do formato: \"{etiqueta}\""))?;
    let tem = |nome: &str| {
        r["assets"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x["name"] == nome))
    };
    // Sem os arquivos, a release ainda está sendo publicada.
    Ok((nova > atual && tem(&nova.instalador()) && tem(HASHES)).then_some(nova))
}

/// O instalador baixado, com o hash que ele precisa ter.
#[derive(Clone, Debug)]
pub struct Pacote {
    pub versao: Versao,
    pub arquivo: PathBuf,
    hash: String,
}

impl Pacote {
    /// Conferido de novo na hora de executar: o arquivo ficou no disco enquanto isso.
    pub fn conferir(&self) -> Resultado<()> {
        if sha256(std::fs::read(&self.arquivo)?) == self.hash {
            Ok(())
        } else {
            Err(regra!("o instalador baixado não confere com o hash publicado"))
        }
    }
}

pub fn baixar(origem: &dyn Origem, versao: Versao, pasta: &Path) -> Resultado<Pacote> {
    let nome = versao.instalador();
    let hashes = String::from_utf8_lossy(&origem.arquivo(versao, HASHES)?).into_owned();
    let hash = hash_de(&hashes, &nome).ok_or_else(|| regra!("{HASHES} não tem o hash de {nome}"))?;
    let dado = origem.arquivo(versao, &nome)?;
    if dado.len() as u64 > TAMANHO_MAXIMO {
        return Err(regra!("o instalador é grande demais"));
    }
    // Só o da vez: os de versões passadas não servem para mais nada.
    let _ = std::fs::remove_dir_all(pasta);
    std::fs::create_dir_all(pasta)?;
    let pacote = Pacote {
        versao,
        arquivo: pasta.join(&nome),
        hash,
    };
    std::fs::write(&pacote.arquivo, dado)?;
    if let Err(e) = pacote.conferir() {
        let _ = std::fs::remove_file(&pacote.arquivo);
        return Err(e);
    }
    Ok(pacote)
}

/// Cada linha do `sha256sum`: o hash, dois espaços (ou espaço e `*`) e o nome.
fn hash_de(texto: &str, nome: &str) -> Option<String> {
    texto.lines().find_map(|l| {
        let (hash, arquivo) = l.trim().split_once(' ')?;
        let valido = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
        (valido && arquivo.trim_start_matches([' ', '*']) == nome).then(|| hash.to_lowercase())
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    struct Falsa {
        etiqueta: &'static str,
        entregue: &'static [u8],
    }
    impl Origem for Falsa {
        fn ultima(&self) -> Resultado<Value> {
            let nome = Versao::ler(self.etiqueta).map_or(String::new(), Versao::instalador);
            Ok(json!({ "tag_name": self.etiqueta, "assets": [{ "name": nome }, { "name": HASHES }] }))
        }
        fn arquivo(&self, versao: Versao, nome: &str) -> Resultado<Vec<u8>> {
            Ok(if nome == HASHES {
                format!("{}  {}\n", sha256("bom"), versao.instalador()).into_bytes()
            } else {
                self.entregue.to_vec()
            })
        }
    }
    fn falsa(etiqueta: &'static str) -> Falsa {
        Falsa {
            etiqueta,
            entregue: b"bom",
        }
    }

    #[test]
    fn so_a_versao_maior_conta_e_por_numero() {
        let atual = Versao(0, 9, 0);
        assert_eq!(procurar(&falsa("v0.10.0"), atual).unwrap(), Some(Versao(0, 10, 0)));
        assert_eq!(procurar(&falsa("v0.9.0"), atual).unwrap(), None);
        assert_eq!(procurar(&falsa("v0.8.9"), atual).unwrap(), None);
        for ruim in ["v1.0", "v1.0.0-beta", "../x", "v1.0.+1", ""] {
            assert!(procurar(&falsa(ruim), atual).is_err(), "{ruim}");
        }
    }

    #[test]
    fn instalador_adulterado_e_recusado_e_apagado() {
        let t = tempfile::tempdir().unwrap();
        let v = Versao(1, 0, 0);
        let pasta = t.path().join("atualizacao");
        let ruim = Falsa {
            etiqueta: "v1.0.0",
            entregue: b"outro",
        };
        assert!(baixar(&ruim, v, &pasta).is_err());
        assert!(!pasta.join(v.instalador()).exists());

        let p = baixar(&falsa("v1.0.0"), v, &pasta).unwrap();
        p.conferir().unwrap();
        // Trocado depois de baixado.
        std::fs::write(&p.arquivo, "outro").unwrap();
        assert!(p.conferir().is_err());
    }
}
