//! Segredos no código, por regras fixas: não gasta token e roda antes de cada commit.
//!
//! O valor nunca sai daqui. O que se guarda é o arquivo, a linha e a regra.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;
use std::sync::LazyLock;

use regex::bytes::{RegexSet, RegexSetBuilder};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::achados::MARCA;
use crate::erro::{regra, Resultado};
use crate::julgamento::Severidade;
use crate::repo::{comando, compacto, encurtar, sha256, Repo};
use crate::ritmo::{em_paralelo, nucleos};

/// Escrito na própria linha, libera um falso positivo.
const LIBERADO: &str = "sentinela:allow";
/// Linhas maiores que isto são código minificado ou dados.
const LINHA_MAXIMA: usize = 4000;

struct Regra {
    id: &'static str,
    nome: &'static str,
    severidade: Severidade,
    /// O grupo 1 é o valor.
    padrao: Regex,
    /// Só vale se o valor parecer aleatório.
    aleatorio: bool,
}

static REGRAS: LazyLock<Vec<Regra>> = LazyLock::new(|| {
    use Severidade::*;
    let r = |id, nome, severidade, padrao: &str, aleatorio| Regra {
        id,
        nome,
        severidade,
        padrao: Regex::new(padrao).expect("regex fixa"),
        aleatorio,
    };
    vec![
        r(
            "private-key",
            "Private key",
            Critical,
            r"(-----BEGIN (?:[A-Z]+ )*PRIVATE KEY(?: BLOCK)?-----)",
            false,
        ),
        r(
            "aws-key",
            "AWS access key",
            Critical,
            r"\b((?:AKIA|ASIA)[A-Z0-9]{16})\b",
            false,
        ),
        r(
            "azure-storage",
            "Azure storage key",
            Critical,
            r"AccountKey=([A-Za-z0-9+/]{60,}={0,2})",
            false,
        ),
        r(
            "azure-sas",
            "Azure SAS signature",
            High,
            r"[?&]sig=([A-Za-z0-9%+/]{30,}(?:%3D|=)?)",
            false,
        ),
        r(
            "github-token",
            "GitHub token",
            Critical,
            r"\b(gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,})",
            false,
        ),
        r(
            "gitlab-token",
            "GitLab token",
            Critical,
            r"\b(glpat-[A-Za-z0-9_-]{20,})",
            false,
        ),
        r(
            "slack-token",
            "Slack token",
            High,
            r"\b(xox[abeoprs]-[A-Za-z0-9-]{10,})",
            false,
        ),
        r(
            "slack-webhook",
            "Slack webhook",
            Medium,
            r"(https://hooks\.slack\.com/services/T[A-Za-z0-9_/]{20,})",
            false,
        ),
        r(
            "google-key",
            "Google API key",
            High,
            r"\b(AIza[A-Za-z0-9_-]{35})\b",
            false,
        ),
        r(
            "stripe-key",
            "Stripe live key",
            Critical,
            r"\b((?:sk|rk)_live_[A-Za-z0-9]{20,})",
            false,
        ),
        r(
            "anthropic-key",
            "Anthropic API key",
            Critical,
            r"\b(sk-ant-[A-Za-z0-9_-]{24,})",
            false,
        ),
        r(
            "openai-key",
            "OpenAI API key",
            Critical,
            r"\b(sk-(?:proj-|svcacct-)?[A-Za-z0-9_-]{32,})",
            true,
        ),
        r("npm-token", "npm token", Critical, r"\b(npm_[A-Za-z0-9]{36})\b", false),
        r("nuget-key", "NuGet API key", High, r"\b(oy2[a-z0-9]{43})\b", false),
        r(
            "jwt",
            "JSON Web Token",
            Medium,
            r"\b(eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})",
            false,
        ),
        r(
            "url-password",
            "Password in URL",
            High,
            r"\b[a-z][a-z0-9+.-]*://[^\s:/@'\x22]+:([^\s/@'\x22]{4,})@",
            false,
        ),
        r(
            "connection-string",
            "Password in connection string",
            High,
            r#"(?i)(?:Server|Data Source|Host|User Id|Uid)=[^"'\n]*;\s*(?:Password|Pwd)=([^;"'\s]{4,})"#,
            false,
        ),
        r(
            "generic",
            "Hard-coded secret",
            Medium,
            r#"(?i)(?:password|passwd|senha|secret|segredo|token|api_?key|client_?secret|private_?key)["']?\s*(?::|=|=>|:=)\s*["'`]([^"'`\s]{8,})["'`]"#,
            true,
        ),
    ]
});

/// Todas de uma vez: diz quais regras podem casar, sem rodar uma por uma. Quase todo arquivo
/// não casa com nenhuma. Só ASCII: com `\b` Unicode, um acento no texto leva a busca para um
/// caminho dezenas de vezes mais lento.
static TODAS: LazyLock<RegexSet> = LazyLock::new(|| {
    RegexSetBuilder::new(REGRAS.iter().map(|r| r.padrao.as_str()))
        .unicode(false)
        .build()
        .expect("regex fixa")
});

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Segredo {
    pub id: String,
    pub regra: String,
    pub nome: String,
    pub severidade: Severidade,
    pub arquivo: String,
    pub linha: usize,
    /// A linha, com `***` no lugar do valor.
    pub trecho: String,
    pub impressao: String,
    /// Preenchido quando só existe no histórico do git.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// Procura nos arquivos do escopo. Se `parar` disser que sim, volta com o que achou até ali.
pub fn nos_arquivos(repo: &Repo, escopo: &str, parar: &(dyn Fn() -> bool + Sync)) -> Vec<Segredo> {
    let arquivos = repo.arquivos(escopo);
    let por_arquivo = em_paralelo(&arquivos, nucleos(), |rel| {
        let mut busca = Busca::default();
        let texto = if parar() { None } else { repo.texto(rel) };
        if let Some(texto) = texto.filter(|t| TODAS.is_match(t.as_bytes())) {
            for (i, linha) in texto.lines().enumerate() {
                busca.linha(rel, i + 1, linha, None);
            }
        }
        busca.fim()
    });
    let mut todos: Vec<Segredo> = por_arquivo.into_iter().flatten().collect();
    for (i, s) in todos.iter_mut().enumerate() {
        s.id = format!("S{}", i + 1);
    }
    todos
}

/// Só o que está preparado para o commit. É o que a trava de commit usa.
pub fn no_commit_em_preparo(repo: &Repo) -> Resultado<Vec<Segredo>> {
    let mut busca = Busca::default();
    no_diff(repo, &["diff", "--cached"], &mut busca, &|| false)?;
    Ok(busca.fim())
}

/// O histórico inteiro, em todas as branches. Traz só o que não está mais nos arquivos:
/// apagar a linha não invalida a chave.
pub fn no_historico(repo: &Repo, atuais: &[Segredo], parar: &dyn Fn() -> bool) -> Resultado<Vec<Segredo>> {
    let mut busca = Busca::default();
    no_diff(repo, &["log", "--all", "-p", "--format=commit:%H"], &mut busca, parar)?;
    let agora: HashSet<&str> = atuais.iter().map(|s| s.impressao.as_str()).collect();
    let mut antigos = busca.fim();
    antigos.retain(|s| !agora.contains(s.impressao.as_str()));
    for (i, s) in antigos.iter_mut().enumerate() {
        s.id = format!("H{}", i + 1);
    }
    Ok(antigos)
}

/// Lê as linhas acrescentadas de uma saída de diff, sem carregá-la inteira na memória.
fn no_diff(repo: &Repo, args: &[&str], busca: &mut Busca, parar: &dyn Fn() -> bool) -> Resultado<()> {
    let mut filho = comando("git")
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .args(["-U0", "--no-color", "--no-ext-diff", "--no-textconv"])
        .current_dir(&repo.raiz)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| regra!("não consegui rodar o git: {e}"))?;
    let mut leitor = BufReader::new(filho.stdout.take().ok_or_else(|| regra!("o git não abriu a saída"))?);
    let (mut commit, mut arquivo, mut numero, mut cabecalho) = (None, String::new(), 0, true);
    let mut bytes = vec![];
    while leitor.read_until(b'\n', &mut bytes)? > 0 {
        let texto = String::from_utf8_lossy(&bytes);
        let linha = texto.trim_end_matches(['\n', '\r']);
        if let Some(c) = linha.strip_prefix("commit:") {
            if parar() {
                let _ = filho.kill();
                let _ = filho.wait();
                return Ok(());
            }
            commit = Some(c.to_string());
        } else if linha.starts_with("diff --git ") {
            (arquivo, cabecalho) = (String::new(), true);
        } else if let Some(trechos) = linha.strip_prefix("@@ ") {
            cabecalho = false;
            numero = trechos
                .split(' ')
                .find_map(|p| p.strip_prefix('+')?.split(',').next()?.parse().ok())
                .unwrap_or(1);
        } else if cabecalho {
            if let Some(nome) = linha.strip_prefix("+++ b/") {
                arquivo = nome.trim_end_matches('\t').to_string();
            }
        } else if let Some(nova) = linha.strip_prefix('+') {
            busca.linha(&arquivo, numero, nova, commit.as_deref());
            numero += 1;
        }
        bytes.clear();
    }
    if !filho.wait()?.success() {
        return Err(regra!("o git falhou ao ler o diff"));
    }
    Ok(())
}

#[derive(Default)]
struct Busca {
    achados: Vec<Segredo>,
    vistos: HashSet<String>,
}

impl Busca {
    fn linha(&mut self, arquivo: &str, numero: usize, linha: &str, commit: Option<&str>) {
        if linha.len() > LINHA_MAXIMA || linha.contains(LIBERADO) {
            return;
        }
        let trava = [".lock", "-lock.json", "lock.yaml", ".lock.json"]
            .iter()
            .any(|f| arquivo.ends_with(f));
        for i in TODAS.matches(linha.as_bytes()) {
            let r = &REGRAS[i];
            if trava && r.aleatorio {
                continue; // hashes de pacotes parecem segredos
            }
            let Some(valor) = r.padrao.captures(linha).and_then(|c| c.get(1)) else {
                continue;
            };
            let v = valor.as_str();
            if de_mentira(v) || (r.aleatorio && !parece_aleatorio(v)) {
                continue;
            }
            let trecho = encurtar(&compacto(&linha.replace(v, MARCA)), 160);
            let impressao = sha256(format!("{arquivo}|{}|{trecho}", r.id))[..24].to_string();
            if self.vistos.insert(impressao.clone()) {
                self.achados.push(Segredo {
                    id: format!("S{}", self.achados.len() + 1),
                    regra: r.id.into(),
                    nome: r.nome.into(),
                    severidade: r.severidade,
                    arquivo: arquivo.into(),
                    linha: numero,
                    trecho,
                    impressao,
                    commit: commit.map(str::to_string),
                });
            }
            return; // a regra mais específica vem antes: uma por linha basta
        }
    }

    fn fim(self) -> Vec<Segredo> {
        self.achados
    }
}

/// As linhas `de..=ate` (a primeira é 1) com os segredos trocados por `***`, para mostrar
/// código no relatório. Aqui sobra máscara: não importa se o valor parece de verdade.
pub fn mascarar(linhas: &[String], de: usize, ate: usize) -> Vec<(usize, String)> {
    let mut na_chave = false;
    let mut saida = vec![];
    for (i, linha) in linhas.iter().enumerate().take(ate) {
        let n = i + 1;
        let fecha = linha.contains("-----END ");
        if n >= de.max(1) {
            let mut texto = linha.clone();
            if na_chave && !fecha {
                texto = MARCA.into();
            } else if linha.len() <= LINHA_MAXIMA {
                for r in REGRAS.iter() {
                    let valores: Vec<String> = r
                        .padrao
                        .captures_iter(&texto)
                        .filter_map(|c| Some(c.get(1)?.as_str().to_string()))
                        .collect();
                    for v in valores {
                        texto = texto.replace(&v, MARCA);
                    }
                }
            } else {
                texto = MARCA.into();
            }
            saida.push((n, texto));
        }
        // O corpo de uma chave privada ocupa as linhas seguintes.
        na_chave = !fecha && (na_chave || (linha.contains("-----BEGIN ") && linha.contains("PRIVATE KEY")));
    }
    saida
}

/// Exemplo, variável ou marcador, e não um valor de verdade.
fn de_mentira(valor: &str) -> bool {
    let v = valor.to_lowercase();
    let marcas = [
        "example",
        "exemplo",
        "changeme",
        "change-me",
        "change_me",
        "your",
        "seu_",
        "sua_",
        "placeholder",
        "dummy",
        "xxxx",
        "****",
        "...",
        "todo",
        "redacted",
        "insert",
        "<",
        "{",
        "$",
        "%(",
    ];
    marcas.iter().any(|m| v.contains(m)) || v.chars().collect::<HashSet<_>>().len() <= 3
}

/// Mistura letras com números ou símbolos e tem entropia alta.
fn parece_aleatorio(valor: &str) -> bool {
    let n = valor.chars().count() as f64;
    let mut conta = std::collections::HashMap::new();
    for c in valor.chars() {
        *conta.entry(c).or_insert(0.0) += 1.0;
    }
    let entropia: f64 = conta.values().map(|q: &f64| -(q / n) * (q / n).log2()).sum();
    valor.chars().any(|c| c.is_ascii_digit()) && valor.chars().any(char::is_alphabetic) && entropia >= 3.0
}

const MARCA_DA_TRAVA: &str = "# trava da Sentinela";

/// Instala a trava: o git recusa um commit que acrescente um segredo.
pub fn instalar_trava(repo: &Repo, executavel: &Path) -> Resultado<String> {
    let alvo = caminho_da_trava(repo)?;
    if std::fs::read_to_string(&alvo).is_ok_and(|t| !t.contains(MARCA_DA_TRAVA)) {
        return Err(regra!(
            "já existe um pre-commit em {}. Acrescente a ele: \"{}\" secrets --staged",
            alvo.display(),
            crate::repo::com_barra(executavel)
        ));
    }
    let exe = executavel.display().to_string().replace('\\', "/");
    crate::repo::gravar(
        &alvo,
        &format!("#!/bin/sh\n{MARCA_DA_TRAVA}\nexec \"{exe}\" secrets --staged\n"),
    )?;
    #[cfg(unix)]
    std::fs::set_permissions(&alvo, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(alvo.display().to_string())
}

pub fn remover_trava(repo: &Repo) -> Resultado<bool> {
    let alvo = caminho_da_trava(repo)?;
    let nossa = std::fs::read_to_string(&alvo).is_ok_and(|t| t.contains(MARCA_DA_TRAVA));
    if nossa {
        std::fs::remove_file(alvo)?;
    }
    Ok(nossa)
}

fn caminho_da_trava(repo: &Repo) -> Resultado<std::path::PathBuf> {
    Ok(repo
        .raiz
        .join(repo.git(&["rev-parse", "--git-path", "hooks"])?)
        .join("pre-commit"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mascara_o_codigo_que_vai_para_o_relatorio() {
        let linhas: Vec<String> = [
            "a();",
            "-----BEGIN RSA PRIVATE KEY-----", // sentinela:allow
            "MIIEpAIBAAKCAQEA",
            "-----END RSA PRIVATE KEY-----",
            // Repetido não parece de verdade, e ainda assim não aparece.
            r#"senha = "aaaaaaaaaaaa"; token: 'bbbbbbbbbbbb'"#,
        ]
        .map(String::from)
        .into();
        let so = |de, ate| -> Vec<String> { mascarar(&linhas, de, ate).into_iter().map(|(_, l)| l).collect() };
        assert_eq!(so(0, 3), ["a();", "***", "***"]);
        assert_eq!(so(3, 3), ["***"], "o começo da chave está fora do pedaço mostrado");
        assert_eq!(so(4, 9)[1], r#"senha = "***"; token: '***'"#);
        assert_eq!(mascarar(&linhas, 5, 9)[0].0, 5);
    }

    fn em(linha: &str) -> Vec<Segredo> {
        let mut b = Busca::default();
        b.linha("a.cs", 1, linha, None);
        b.fim()
    }

    // Montados em pedaços: inteiros, o próprio repositório seria barrado.
    #[test]
    fn acha_os_formatos_conhecidos_sem_guardar_o_valor() {
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        let casos = [
            (format!("var t = \"{token}\";"), "github-token"),
            (format!("id: {}{}", "AKIA", "IOSFODNN7ABCDEFG"), "aws-key"),
            (
                "Server=db;User Id=sa;Password=Pr0d#2026;".to_string(), // sentinela:allow
                "connection-string",
            ),
            ("postgres://app:s3nh4F0rte@db:5432/x".to_string(), "url-password"), // sentinela:allow
            ("\"ClientSecret\": \"k8Zq2Lm9Xw4Rt7\"".to_string(), "generic"),
            (format!("-----BEGIN RSA {} KEY-----", "PRIVATE"), "private-key"),
        ];
        for (linha, regra) in casos {
            let s = em(&linha);
            assert_eq!(s.len(), 1, "{linha}");
            assert_eq!(s[0].regra, regra, "{linha}");
            assert!(s[0].trecho.contains(MARCA));
        }
        assert!(!format!("{:?}", em(&format!("x = \"{token}\""))).contains("a1B2"));
    }

    #[test]
    fn exemplo_variavel_e_texto_comum_nao_sao_segredos() {
        for linha in [
            "password = \"${DB_PASSWORD}\"",
            "Server=db;Password={senha};",
            "token: \"your-token-here-123\"",
            "secret = \"requiredField\"",
            "var senha = \"aaaaaaaa1\"; // sentinela:allow",
            "string password = Console.ReadLine();",
        ] {
            assert!(em(linha).is_empty(), "{linha}");
        }
    }

    #[test]
    fn historico_traz_o_que_foi_apagado_e_a_trava_ve_o_que_vai_entrar() {
        let t = tempfile::tempdir().unwrap();
        let g = |a: &[&str]| crate::repo::git(t.path(), a).unwrap();
        g(&["init", "-q"]);
        g(&["config", "user.email", "t@t"]);
        g(&["config", "user.name", "t"]);
        g(&["config", "commit.gpgsign", "false"]);
        let arquivo = t.path().join("app.json");
        std::fs::write(&arquivo, "{}\n\"ApiKey\": \"k8Zq2Lm9Xw4Rt7\"\n").unwrap();
        g(&["add", "."]);
        let repo = Repo::achar(t.path()).unwrap();
        let s = no_commit_em_preparo(&repo).unwrap();
        assert_eq!((s.len(), s[0].linha, s[0].arquivo.as_str()), (1, 2, "app.json"));

        g(&["commit", "-qm", "a"]);
        std::fs::write(&arquivo, "{}\n").unwrap();
        g(&["commit", "-qam", "b"]);
        let repo = Repo::achar(t.path()).unwrap();
        let atuais = nos_arquivos(&repo, ".", &|| false);
        assert!(atuais.is_empty());
        let antigos = no_historico(&repo, &atuais, &|| false).unwrap();
        assert_eq!(antigos.len(), 1);
        assert!(antigos[0].commit.is_some());
    }

    #[test]
    fn a_trava_nao_apaga_um_pre_commit_de_outra_ferramenta() {
        let t = tempfile::tempdir().unwrap();
        crate::repo::git(t.path(), &["init", "-q"]).unwrap();
        let repo = Repo::achar(t.path()).unwrap();
        let exe = Path::new("/opt/sentinela");
        instalar_trava(&repo, exe).unwrap();
        instalar_trava(&repo, exe).unwrap();
        assert!(remover_trava(&repo).unwrap());
        std::fs::write(caminho_da_trava(&repo).unwrap(), "#!/bin/sh\nlint\n").unwrap();
        assert!(instalar_trava(&repo, exe).is_err());
        assert!(!remover_trava(&repo).unwrap());
    }
}
