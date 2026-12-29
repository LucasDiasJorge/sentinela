//! Os modelos de cada provedor, para a lista da tela.
//!
//! O Copilot CLI diz os que conhece (`copilot help config`): a lista acompanha a versão
//! instalada. O Claude Code não tem essa consulta, e a lista dele fica aqui.

use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::agenda::Provedor;
use crate::repo::comando;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Modelo {
    /// O que vai na linha de comando.
    pub id: String,
    pub nome: String,
    /// Para agrupar na lista. Vazio = `Sempre o mais recente`.
    pub familia: String,
}

const CLAUDE: &[(&str, &str)] = &[
    ("haiku", "Haiku"),
    ("sonnet", "Sonnet"),
    ("opus", "Opus"),
    ("fable", "Fable"),
    ("claude-haiku-5-5", "Claude Haiku 5.5"),
    ("claude-sonnet-5-6", "Claude Sonnet 5.6"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
    ("claude-opus-5-6", "Claude Opus 5.6"),
    ("claude-opus-5-5", "Claude Opus 5.5"),
    ("claude-fable-5-2", "Claude Fable 5.2"),
];

/// Para quando o Copilot CLI não está instalado ou não respondeu. Conferidos na 1.0.129.
const COPILOT: &[&str] = &[
    "claude-sonnet-5.5",
    "claude-opus-5.5",
    "claude-haiku-5.5",
    "claude-fable-5.2",
    "gpt-6.2-sol",
    "gpt-6.2-astra",
    "gemini-4-neon",
];

pub fn modelos(provedor: Provedor) -> Vec<Modelo> {
    match provedor {
        Provedor::Claude => CLAUDE
            .iter()
            .map(|(id, nome)| Modelo {
                id: (*id).into(),
                nome: (*nome).into(),
                familia: if id.contains('-') {
                    "Claude".into()
                } else {
                    String::new()
                },
            })
            .collect(),
        Provedor::Copilot => {
            let mut ids = ajuda_do_copilot().map(|t| da_ajuda(&t)).unwrap_or_default();
            if ids.is_empty() {
                ids = COPILOT.iter().map(|i| i.to_string()).collect();
            }
            ids.iter().map(|id| do_id(id)).collect()
        }
    }
}

fn ajuda_do_copilot() -> Option<String> {
    let exe = Provedor::Copilot.executavel()?;
    let mut filho = comando(exe)
        .args(["help", "config"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut saida = filho.stdout.take()?;
    let leitor = std::thread::spawn(move || {
        let mut texto = String::new();
        let _ = std::io::Read::read_to_string(&mut saida, &mut texto);
        texto
    });
    // Um CLI travado não pode prender a tela.
    let fim = Instant::now() + Duration::from_secs(15);
    while filho.try_wait().ok()?.is_none() {
        if Instant::now() > fim {
            let _ = filho.kill();
            let _ = filho.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    leitor.join().ok()
}

/// Os itens `- "id"` logo abaixo da opção `model`.
fn da_ajuda(texto: &str) -> Vec<String> {
    texto
        .lines()
        .skip_while(|l| !l.trim_start().starts_with("`model`"))
        .skip(1)
        .map_while(|l| {
            let id = l.trim().strip_prefix("- \"")?.strip_suffix('"')?;
            let valido = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
            valido.then(|| id.to_string())
        })
        .collect()
}

/// `claude-opus-5.5` → Claude Opus 5.5; `gpt-6.2-sol` → GPT-6.2 Sol.
fn do_id(id: &str) -> Modelo {
    let maiuscula = |p: &str| {
        let mut c = p.chars();
        c.next()
            .map_or(String::new(), |i| i.to_uppercase().collect::<String>() + c.as_str())
    };
    let partes: Vec<&str> = id.split('-').collect();
    let (familia, nome) = match partes[0] {
        "gpt" => {
            let resto: Vec<String> = partes.iter().skip(2).map(|p| maiuscula(p)).collect();
            let numero = partes.get(1).unwrap_or(&"");
            ("GPT", format!("GPT-{numero} {}", resto.join(" ")).trim().to_string())
        }
        outra => (
            match outra {
                "claude" => "Claude",
                "gemini" => "Gemini",
                _ => "Outros",
            },
            partes.iter().map(|p| maiuscula(p)).collect::<Vec<_>>().join(" "),
        ),
    };
    Modelo {
        id: id.into(),
        nome,
        familia: familia.into(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_so_a_lista_da_opcao_model() {
        let ajuda = "  `mergeStrategy`: x\n    - \"rebase\"\n\n  `model`: AI model to use\n    - \"claude-opus-5.5\"\n    - \"gpt-6.2-sol\"\n\n  `contextTier`: y\n    - \"default\"\n";
        let ids = da_ajuda(ajuda);
        assert_eq!(ids, ["claude-opus-5.5", "gpt-6.2-sol"]);
        let nomes: Vec<_> = ids.iter().map(|i| do_id(i).nome).collect();
        assert_eq!(nomes, ["Claude Opus 5.5", "GPT-6.2 Sol"]);
        assert!(da_ajuda("outra versão, outro texto").is_empty());
    }

    /// Todo id da lista tem de passar na conferência do agendamento.
    #[test]
    fn todo_modelo_oferecido_e_aceito() {
        let t = tempfile::tempdir().unwrap();
        for m in modelos(Provedor::Claude)
            .into_iter()
            .chain(COPILOT.iter().map(|i| do_id(i)))
        {
            let mut tarefa = crate::agenda::Tarefa::nova(t.path().into());
            tarefa.motor.modelo = m.id.clone();
            assert!(tarefa.conferir().is_ok(), "{}", m.id);
        }
    }
}
