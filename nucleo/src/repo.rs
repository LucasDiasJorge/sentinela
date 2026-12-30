//! O repositório analisado: git, caminhos e leitura de arquivos.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::erro::{regra, Resultado, Travar};

/// Arquivos maiores que isto não são código escrito à mão.
const TAMANHO_MAXIMO: u64 = 2 * 1024 * 1024;

/// Um programa externo, sem abrir janela preta no Windows.
pub fn comando(programa: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

/// Procura um programa no PATH.
pub fn no_path(nome: &str) -> Option<PathBuf> {
    let extensoes: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    let caminhos = std::env::var_os("PATH")?;
    std::env::split_paths(&caminhos)
        .flat_map(|d| extensoes.iter().map(move |e| d.join(format!("{nome}{e}"))))
        .find(|c| c.is_file())
}

/// Roda o git e devolve a saída. Nunca pergunta senha.
pub fn git(pasta: &Path, args: &[&str]) -> Resultado<String> {
    let saida = comando("git")
        .args(args)
        .current_dir(pasta)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| regra!("não consegui rodar o git: {e}"))?;
    if !saida.status.success() {
        let motivo = String::from_utf8_lossy(&saida.stderr);
        return Err(regra!("git {} falhou: {}", args.first().unwrap_or(&""), motivo.trim()));
    }
    Ok(String::from_utf8_lossy(&saida.stdout).trim_end().to_string())
}

type Linhas = Arc<Vec<String>>;

pub struct Repo {
    pub raiz: PathBuf,
    linhas: Mutex<HashMap<PathBuf, Option<Linhas>>>,
}

impl Repo {
    /// O repositório que contém a pasta. Fora do git, a própria pasta.
    pub fn achar(pasta: &Path) -> Resultado<Self> {
        let pasta = dunce::canonicalize(pasta).map_err(|_| regra!("a pasta não existe: {}", pasta.display()))?;
        if !pasta.is_dir() {
            return Err(regra!("não é uma pasta: {}", pasta.display()));
        }
        let raiz = match git(&pasta, &["rev-parse", "--show-toplevel"]) {
            Ok(r) if !r.is_empty() => dunce::canonicalize(r)?,
            _ => pasta,
        };
        Ok(Self {
            raiz,
            linhas: Mutex::default(),
        })
    }

    pub fn git(&self, args: &[&str]) -> Resultado<String> {
        git(&self.raiz, args)
    }

    pub fn commit(&self) -> Option<String> {
        self.git(&["rev-parse", "--verify", "HEAD"]).ok()
    }

    /// O caminho de um arquivo que existe dentro da raiz. Recusa o que escapa dela,
    /// inclusive por link simbólico.
    pub fn arquivo(&self, relativo: &str) -> Option<(PathBuf, String)> {
        if relativo.trim().is_empty() {
            return None;
        }
        let real = dunce::canonicalize(self.raiz.join(relativo.replace('\\', "/"))).ok()?;
        let rel = real.strip_prefix(&self.raiz).ok()?;
        real.is_file().then(|| (real.clone(), com_barra(rel)))
    }

    /// As linhas de um arquivo, guardadas para a próxima vez. `None` se não for texto.
    pub fn linhas(&self, caminho: &Path) -> Option<Linhas> {
        if let Some(l) = self.linhas.travar().get(caminho) {
            return l.clone();
        }
        let linhas = ler_texto(caminho).map(|t| Arc::new(t.lines().map(str::to_string).collect::<Vec<_>>()));
        self.linhas.travar().insert(caminho.to_path_buf(), linhas.clone());
        linhas
    }

    /// O texto inteiro, para quem vai passar por todos os arquivos. Não fica guardado: a análise
    /// dura horas, e o código de cada projeto ocuparia a memória o tempo todo.
    pub fn texto(&self, relativo: &str) -> Option<String> {
        ler_texto(&self.arquivo(relativo)?.0)
    }

    /// Muda quando algum arquivo do escopo muda: nome, tamanho e data de cada um.
    pub fn assinatura(&self, escopo: &str) -> String {
        let mut h = Sha256::new();
        for a in self.arquivos(escopo) {
            let Ok(m) = std::fs::metadata(self.raiz.join(&a)) else {
                continue;
            };
            let quando = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            h.update(format!("{a}|{}|{quando}\n", m.len()));
        }
        format!("{:x}", h.finalize())
    }

    /// O texto da linha (a primeira é 1), se o arquivo e a linha existirem.
    pub fn linha(&self, relativo: &str, numero: usize) -> Option<String> {
        let (caminho, _) = self.arquivo(relativo)?;
        self.linhas(&caminho)?.get(numero.checked_sub(1)?).cloned()
    }

    /// Todos os arquivos do escopo, fora os ignorados pelo git e os da própria Sentinela.
    pub fn arquivos(&self, escopo: &str) -> Vec<String> {
        let mut saida: Vec<String> = ignore::WalkBuilder::new(self.raiz.join(escopo))
            .hidden(false)
            .require_git(false)
            .filter_entry(|e| e.file_name() != ".git" && e.file_name() != ".sentinela")
            .build()
            .flatten()
            .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
            .filter_map(|e| Some(com_barra(e.path().strip_prefix(&self.raiz).ok()?)))
            .collect();
        saida.sort();
        saida
    }

    /// Transforma o caminho do usuário num escopo relativo à raiz (`.` = tudo).
    pub fn escopo(&self, caminho: &Path) -> Resultado<String> {
        let real = dunce::canonicalize(caminho).map_err(|_| regra!("o caminho não existe: {}", caminho.display()))?;
        let rel = real
            .strip_prefix(&self.raiz)
            .map_err(|_| regra!("{} fica fora do repositório", caminho.display()))?;
        let rel = com_barra(rel);
        Ok(if rel.is_empty() { ".".into() } else { rel })
    }
}

/// Os projetos que uma pasta escolhida representa: ela mesma, ou, se ela só guarda
/// repositórios (como `C:\\projetos`), cada um deles.
pub fn projetos_em(pasta: &Path) -> Vec<PathBuf> {
    const FUNDO: usize = 3;
    const MAXIMO: usize = 100;
    let pula = |nome: &str| nome.starts_with('.') || ["node_modules", "target", "bin", "obj", "vendor"].contains(&nome);
    let da_pasta = || vec![pasta.to_path_buf()];
    if git(pasta, &["rev-parse", "--show-toplevel"]).is_ok() {
        return da_pasta();
    }
    let mut achados = vec![];
    let mut nivel = vec![pasta.to_path_buf()];
    for _ in 0..FUNDO {
        let mut proximo = vec![];
        for p in nivel {
            let Ok(itens) = std::fs::read_dir(&p) else { continue };
            for i in itens.flatten() {
                // Um link pode apontar para cima e dar voltas.
                let e_pasta = i.file_type().is_ok_and(|t| t.is_dir());
                if !e_pasta || pula(&i.file_name().to_string_lossy()) {
                    continue;
                }
                // Em um worktree ou submódulo, `.git` é um arquivo.
                if i.path().join(".git").exists() {
                    achados.push(i.path());
                } else {
                    proximo.push(i.path());
                }
            }
        }
        nivel = proximo;
    }
    achados.sort();
    achados.truncate(MAXIMO);
    if achados.is_empty() {
        da_pasta()
    } else {
        achados
    }
}

/// Um nome curto para cada pasta. Duas com o mesmo nome ganham o da pasta de cima.
pub fn nomes_dos_projetos(pastas: &[PathBuf]) -> Vec<String> {
    let parte = |p: &Path, n: usize| {
        p.ancestors()
            .nth(n)
            .and_then(Path::file_name)
            .map_or(String::new(), |x| x.to_string_lossy().into_owned())
    };
    let curtos: Vec<String> = pastas.iter().map(|p| parte(p, 0)).collect();
    pastas
        .iter()
        .zip(&curtos)
        .map(|(p, nome)| {
            let repetido = curtos.iter().filter(|c| *c == nome).count() > 1;
            match parte(p, 1) {
                cima if repetido && !cima.is_empty() => format!("{nome} ({cima})"),
                _ => nome.clone(),
            }
        })
        .collect()
}

/// O conteúdo de um arquivo de texto. `None` para binário, grande demais ou ilegível.
pub fn ler_texto(caminho: &Path) -> Option<String> {
    if std::fs::metadata(caminho).ok()?.len() > TAMANHO_MAXIMO {
        return None;
    }
    let bytes = std::fs::read(caminho).ok()?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Caminho com `/` em qualquer sistema.
pub fn com_barra(caminho: &Path) -> String {
    let texto = caminho.to_string_lossy();
    if cfg!(windows) {
        texto.replace('\\', "/")
    } else {
        texto.into_owned()
    }
}

pub fn sha256(dado: impl AsRef<[u8]>) -> String {
    Sha256::digest(dado).iter().map(|b| format!("{b:02x}")).collect()
}

/// Tudo numa linha, com um espaço só.
pub fn compacto(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Corta em `max` caracteres.
pub fn encurtar(texto: &str, max: usize) -> String {
    if texto.chars().count() <= max {
        return texto.to_string();
    }
    texto.chars().take(max).collect::<String>() + "…"
}

pub fn ler_json<T: DeserializeOwned>(caminho: &Path) -> Resultado<T> {
    let texto = std::fs::read_to_string(caminho).map_err(|e| regra!("não consegui ler {}: {e}", caminho.display()))?;
    // O PowerShell grava com BOM.
    serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|e| regra!("JSON inválido em {}: {e}", caminho.display()))
}

/// Grava num arquivo ao lado e troca: uma queda no meio não deixa um JSON pela metade.
pub fn gravar(caminho: &Path, texto: &str) -> Resultado<()> {
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta)?;
    }
    let mut nome = caminho.file_name().unwrap_or_default().to_os_string();
    nome.push(".tmp");
    let provisorio = caminho.with_file_name(nome);
    let mut arquivo = std::fs::File::create(&provisorio)?;
    arquivo.write_all(texto.as_bytes())?;
    // Sem isto, uma queda de energia pode deixar o nome novo com o conteúdo vazio.
    arquivo.sync_all()?;
    drop(arquivo);
    std::fs::rename(&provisorio, caminho)?;
    Ok(())
}

pub fn gravar_json(caminho: &Path, dado: &impl Serialize) -> Resultado<()> {
    gravar(caminho, &(serde_json::to_string_pretty(dado)? + "\n"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pasta_que_so_guarda_repositorios_vira_os_repositorios() {
        let t = tempfile::tempdir().unwrap();
        let raiz = dunce::canonicalize(t.path()).unwrap();
        for r in [
            "b",
            "a",
            "cliente/api",
            "a/dentro",
            "node_modules/x",
            "um/dois/tres/fundo",
        ] {
            std::fs::create_dir_all(raiz.join(r)).unwrap();
            git(&raiz.join(r), &["init", "-q"]).unwrap();
        }
        let achados = projetos_em(&raiz);
        let nomes: Vec<_> = achados
            .iter()
            .map(|p| com_barra(p.strip_prefix(&raiz).unwrap()))
            .collect();
        assert_eq!(
            nomes,
            ["a", "b", "cliente/api"],
            "sem descer num repositório nem em dependências"
        );
        assert_eq!(projetos_em(&raiz.join("a")), [raiz.join("a")]);
        let vazia = raiz.join("vazia");
        std::fs::create_dir(&vazia).unwrap();
        assert_eq!(projetos_em(&vazia), std::slice::from_ref(&vazia));
    }

    #[test]
    fn projetos_de_mesmo_nome_levam_a_pasta_de_cima() {
        let p = ["/x/loja/api", "/x/portal", "/x/banco/api"].map(PathBuf::from);
        assert_eq!(nomes_dos_projetos(&p), ["api (loja)", "portal", "api (banco)"]);
    }
}
