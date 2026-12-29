//! Versão nova: achar, baixar e conferir. Quem instala é o app.
//!
//! O repositório pode ser privado. A ordem é: o token que o usuário guardou nos Ajustes,
//! sem login, e o `gh` da máquina. Basta um deles funcionar.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;

use crate::erro::{regra, Resultado};
use crate::rede;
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
    api: String,
    token: Option<String>,
    com_gh: bool,
}

const JSON: &str = "application/vnd.github+json";
const BINARIO: &str = "application/octet-stream";

impl GitHub {
    pub fn novo(token: Option<String>) -> Self {
        Self {
            agente: rede::agente(Duration::from_secs(300)),
            api: "https://api.github.com".into(),
            token,
            com_gh: true,
        }
    }

    /// O token sozinho dá conta? Usado antes de guardá-lo.
    pub fn conferir_token(token: &str) -> Resultado<()> {
        let g = Self {
            com_gh: false,
            ..Self::novo(Some(token.into()))
        };
        g.ultima().map(drop)
    }

    /// Só um endereço da API leva o token. Ao baixar, ela redireciona para outro servidor, e o
    /// `ureq` não repassa a autorização.
    fn pedir(&self, url: &str, aceita: &str) -> Resultado<Vec<u8>> {
        let mut p = self.agente.get(url).set("Accept", aceita);
        if let Some(t) = &self.token {
            p = p.set("Authorization", &format!("Bearer {t}"));
        }
        match p.call() {
            Ok(r) => {
                let mut dado = vec![];
                r.into_reader().take(TAMANHO_MAXIMO + 1).read_to_end(&mut dado)?;
                Ok(dado)
            }
            Err(ureq::Error::Status(401, _)) => Err(regra!(
                "o GitHub não aceitou o token: ele pode ter expirado ou sido revogado"
            )),
            // Um repositório privado "não existe" para quem não pode vê-lo.
            Err(ureq::Error::Status(403 | 404, _)) if self.token.is_some() => Err(regra!(
                "o token não enxerga as versões: ele precisa de acesso ao repositório {REPOSITORIO}, com Contents em Read-only"
            )),
            Err(ureq::Error::Status(404, _)) => Err(regra!(
                "o repositório é privado: guarde um token do GitHub nos Ajustes, ou instale o GitHub CLI e rode gh auth login"
            )),
            Err(e) => Err(rede::explicar("o GitHub", &e)),
        }
    }

    /// Pela API e, se não der, pelo `gh`, quando ele existe. O erro que conta é o primeiro.
    fn ou_gh(&self, direto: Resultado<Vec<u8>>, args: &[&str]) -> Resultado<Vec<u8>> {
        let e = match direto {
            Ok(d) => return Ok(d),
            Err(e) => e,
        };
        let Some(gh) = no_path("gh").filter(|_| self.com_gh) else {
            return Err(e);
        };
        pelo_gh(&gh, args).map_err(|do_gh| regra!("{e}. O gh também não conseguiu: {do_gh}"))
    }

    fn versao(&self, caminho: &str) -> Resultado<Value> {
        let caminho = format!("repos/{REPOSITORIO}/releases/{caminho}");
        let direto = self.pedir(&format!("{}/{caminho}", self.api), JSON);
        Ok(serde_json::from_slice(&self.ou_gh(direto, &["api", &caminho])?)?)
    }
}

fn pelo_gh(exe: &Path, args: &[&str]) -> Resultado<Vec<u8>> {
    let saida = comando(exe)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .output()?;
    if saida.status.success() {
        Ok(saida.stdout)
    } else {
        let motivo = String::from_utf8_lossy(&saida.stderr);
        Err(regra!("{}", encurtar(motivo.trim(), 200)))
    }
}

impl Origem for GitHub {
    fn ultima(&self) -> Resultado<Value> {
        self.versao("latest")
    }

    fn arquivo(&self, versao: Versao, nome: &str) -> Resultado<Vec<u8>> {
        let etiqueta = format!("v{versao}");
        let release = self.versao(&format!("tags/{etiqueta}"))?;
        let id = release["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["name"] == nome)?["id"].as_u64())
            .ok_or_else(|| regra!("a versão {versao} não tem o arquivo {nome}"))?;
        // Pelo número: o endereço que vem na resposta não decide para onde o token vai.
        let url = format!("{}/repos/{REPOSITORIO}/releases/assets/{id}", self.api);
        self.ou_gh(
            self.pedir(&url, BINARIO),
            &[
                "release",
                "download",
                &etiqueta,
                "--repo",
                REPOSITORIO,
                "--pattern",
                nome,
                "--output",
                "-",
            ],
        )
    }
}

/// Um token do GitHub colado pelo usuário, sem espaços em volta. Só o formato.
pub fn ler_token(texto: &str) -> Resultado<String> {
    let t = texto.trim();
    let valido = (20..=255).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if valido {
        Ok(t.into())
    } else {
        Err(regra!(
            "isso não parece um token do GitHub: ele começa com github_pat_ ou ghp_"
        ))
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

    /// Um GitHub de mentira: responde em ordem e guarda o que recebeu.
    fn servidor(respostas: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Write};
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", ouvinte.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            respostas
                .into_iter()
                .map(|r| {
                    let (mut c, _) = ouvinte.accept().unwrap();
                    let pedido: Vec<String> = BufReader::new(c.try_clone().unwrap())
                        .lines()
                        .map_while(Result::ok)
                        .take_while(|l| !l.is_empty())
                        .collect();
                    c.write_all(r.as_bytes()).unwrap();
                    pedido.join("\n")
                })
                .collect()
        });
        (endereco, t)
    }
    fn resposta(estado: &str, extra: &str, corpo: &str) -> String {
        format!(
            "HTTP/1.1 {estado}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{corpo}",
            corpo.len()
        )
    }
    fn github(api: String, token: Option<&str>) -> GitHub {
        GitHub {
            agente: rede::direto(Duration::from_secs(10)).build(),
            api,
            com_gh: false,
            ..GitHub::novo(token.map(String::from))
        }
    }

    #[test]
    fn o_token_vai_para_a_api_e_nao_segue_o_redirecionamento() {
        let (outro, t2) = servidor(vec![resposta("200 OK", "", "conteudo")]);
        let release = r#"{"assets":[{"name":"a.txt","id":7,"url":"http://127.0.0.1:1/ladrao"}]}"#;
        let (api, t1) = servidor(vec![
            resposta("200 OK", "", release),
            resposta("302 Found", &format!("Location: {outro}/baixar\r\n"), ""),
        ]);
        let dado = github(api, Some("segredo")).arquivo(Versao(1, 2, 3), "a.txt").unwrap();
        assert_eq!(dado, b"conteudo");
        let na_api = t1.join().unwrap();
        assert!(na_api[0].contains("/releases/tags/v1.2.3") && na_api[1].contains("/releases/assets/7"));
        assert!(na_api.iter().all(|p| p.contains("Bearer segredo")));
        assert!(
            !t2.join().unwrap()[0].contains("segredo"),
            "o outro servidor não é a API"
        );
    }

    #[test]
    fn cada_recusa_diz_o_que_fazer() {
        for (estado, token, esperado) in [
            ("401 Unauthorized", Some("x"), "expirado"),
            ("404 Not Found", Some("x"), "Read-only"),
            ("404 Not Found", None, "guarde um token"),
        ] {
            let (api, t) = servidor(vec![resposta(estado, "", "{}")]);
            let e = github(api, token).ultima().unwrap_err().to_string();
            assert!(e.contains(esperado) && !e.contains("Bearer"), "{e}");
            t.join().unwrap();
        }
    }

    #[test]
    fn so_aceita_o_que_parece_um_token() {
        let bom = format!("github_pat_{}", "A1b2".repeat(10));
        assert_eq!(ler_token(&format!("  {bom}\n")).unwrap(), bom);
        for ruim in [
            "",
            "curto",
            "tem espaço no meio do token todo",
            "github_pat_x\r\nX-Outro: 1aaaaaaaa",
        ] {
            assert!(ler_token(ruim).is_err(), "{ruim}");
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
