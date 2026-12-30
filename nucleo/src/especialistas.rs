//! Os especialistas: um roteiro por assunto, escolhido pelo que existe no código.
//!
//! Cada caçador recebe só os roteiros da área dele, e cada cético, a lista do que parece
//! falha e não é. São os mesmos arquivos que a skill instala no Copilot.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::repo::Repo;
use crate::ritmo::{em_paralelo, nucleos};

/// Quantos roteiros um caçador recebe. Mais que isto dilui a atenção dele.
pub const POR_CACADOR: usize = 3;

pub struct Especialista {
    pub id: &'static str,
    /// Português, inglês, espanhol.
    nomes: [&'static str; 3],
    pub cobre: &'static str,
    /// O roteiro inteiro, sem o cabeçalho.
    pub roteiro: &'static str,
    /// Quanto um indício dele pesa: os específicos valem mais que os genéricos.
    peso: usize,
    arquivos: Option<Regex>,
    codigo: Option<regex::bytes::Regex>,
}

macro_rules! fontes {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../../skill/security/especialistas/", $id, ".md")))),*]
    };
}
/// Id e texto. A instalação copia estes mesmos arquivos.
pub const FONTES: &[(&str, &str)] = fontes![
    "autorizacao",
    "injecao",
    "web-cliente",
    "dados-e-cripto",
    "integracoes",
    "regra-de-negocio",
    "documentos-fiscais",
    "infra-e-entrega",
    "memoria-e-nativo",
    "ia-e-agentes",
];

static TODOS: LazyLock<Vec<Especialista>> = LazyLock::new(|| {
    FONTES
        .iter()
        .map(|(id, texto)| ler(id, texto).unwrap_or_else(|| panic!("especialista com cabeçalho inválido: {id}")))
        .collect()
});

pub fn todos() -> &'static [Especialista] {
    &TODOS
}

pub fn por_id(id: &str) -> Option<&'static Especialista> {
    TODOS.iter().find(|e| e.id == id.trim())
}

fn ler(id: &'static str, texto: &'static str) -> Option<Especialista> {
    let (cabecalho, roteiro) = texto.strip_prefix("---\n")?.split_once("\n---\n")?;
    let campo = |nome: &str| cabecalho.lines().find_map(|l| l.strip_prefix(nome)?.strip_prefix(": "));
    let regex = |nome: &str| campo(nome).map(|r| Regex::new(r).expect("regex do especialista"));
    let nomes: Vec<&str> = campo("nome")?.split(" | ").collect();
    Some(Especialista {
        id,
        nomes: nomes.try_into().ok()?,
        cobre: campo("cobre")?,
        roteiro: roteiro.trim(),
        peso: campo("peso")?.parse().ok()?,
        arquivos: regex("arquivos"),
        // Procura no texto inteiro, só com ASCII: com `\b` Unicode, um acento no arquivo deixaria a
        // busca dezenas de vezes mais lenta.
        codigo: campo("codigo").map(|r| {
            let r = regex::bytes::RegexBuilder::new(r)
                .unicode(false)
                .multi_line(true)
                .build();
            r.expect("regex do especialista")
        }),
    })
}

impl Especialista {
    pub fn nome(&self, idioma: &str) -> &'static str {
        self.nomes[crate::idioma::coluna(idioma)]
    }

    /// A seção que o cético usa para não confirmar o que é seguro.
    pub fn parece_e_nao_e(&self) -> &'static str {
        let inicio = self
            .roteiro
            .find("## Parece falha e não é")
            .unwrap_or(self.roteiro.len());
        let secao = &self.roteiro[inicio..];
        let fim = secao[2.min(secao.len())..].find("\n## ").map_or(secao.len(), |i| i + 2);
        secao[..fim].trim()
    }
}

/// Onde cada especialista tem trabalho.
#[derive(Default)]
pub struct Indicios {
    /// arquivo → os especialistas com indício nele
    por_arquivo: BTreeMap<String, Vec<&'static str>>,
    /// especialista → o primeiro lugar em que apareceu
    exemplo: BTreeMap<&'static str, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Indicado {
    pub id: &'static str,
    pub arquivos: usize,
    pub exemplo: String,
}

impl Indicios {
    pub fn procurar(repo: &Repo, arquivos: &[String]) -> Self {
        // Documentação fala de tudo e não prova nada.
        let olhar = |a: &&String| !(a.ends_with(".md") || a.ends_with(".lock") || a.ends_with("-lock.json"));
        let arquivos: Vec<&String> = arquivos.iter().filter(olhar).collect();
        let achados = em_paralelo(&arquivos, nucleos(), |a| {
            let texto = repo.texto(a);
            let na_linha = |e: &Especialista| {
                let (r, t) = (e.codigo.as_ref()?, texto.as_ref()?);
                // Quase todo arquivo não tem nada: um teste no texto inteiro poupa as linhas.
                r.is_match(t.as_bytes())
                    .then(|| t.lines().position(|l| l.len() < 2000 && r.is_match(l.as_bytes())))
                    .flatten()
                    .map(|i| i + 1)
            };
            let pelo_nome = |e: &Especialista| e.arquivos.as_ref().is_some_and(|r| r.is_match(a)).then_some(1);
            todos()
                .iter()
                .filter_map(|e| Some((e.id, na_linha(e).or_else(|| pelo_nome(e))?)))
                .collect::<Vec<_>>()
        });
        let mut s = Self::default();
        for (a, ids) in arquivos.into_iter().zip(achados) {
            for (id, linha) in ids {
                s.por_arquivo.entry(a.clone()).or_default().push(id);
                s.exemplo.entry(id).or_insert_with(|| format!("{a}:{linha}"));
            }
        }
        s
    }

    /// Os que têm indício nesses caminhos (`.` = todos), do mais para o menos indicado.
    pub fn em(&self, caminhos: &[String]) -> Vec<Indicado> {
        let dentro = |arquivo: &str| {
            caminhos.iter().any(|c| {
                let c = c.trim_start_matches("./").trim_end_matches(['/', '*']);
                c.is_empty() || c == "." || arquivo == c || arquivo.strip_prefix(c).is_some_and(|r| r.starts_with('/'))
            })
        };
        let mut conta: BTreeMap<&'static str, usize> = BTreeMap::new();
        for ids in self.por_arquivo.iter().filter(|(a, _)| dentro(a)).map(|(_, ids)| ids) {
            for id in ids {
                *conta.entry(id).or_default() += 1;
            }
        }
        let mut saida: Vec<Indicado> = conta
            .into_iter()
            .map(|(id, arquivos)| Indicado {
                id,
                arquivos,
                exemplo: self.exemplo.get(id).cloned().unwrap_or_default(),
            })
            .collect();
        // Cem arquivos não valem cem vezes um: o logaritmo segura os genéricos.
        let pontos = |i: &Indicado| {
            let peso = por_id(i.id).map_or(1, |e| e.peso);
            peso * (usize::BITS - i.arquivos.leading_zeros()) as usize
        };
        saida.sort_by_key(|i| (std::cmp::Reverse(pontos(i)), i.id));
        saida
    }

    /// Os roteiros de uma área: os pedidos que existem e, se faltarem, os mais indicados.
    pub fn escolher(&self, pedidos: &[String], caminhos: &[String], limite: usize) -> Vec<&'static Especialista> {
        let mut saida: Vec<&'static Especialista> = vec![];
        let indicados = self.em(caminhos);
        let sugeridos = indicados.iter().map(|i| i.id);
        let automatico = pedidos.iter().all(|p| por_id(p).is_none());
        let ids: Vec<&str> = if automatico {
            sugeridos.collect()
        } else {
            pedidos.iter().map(|p| p.trim()).collect()
        };
        for e in ids.into_iter().filter_map(por_id) {
            if saida.len() < limite && !saida.iter().any(|x| x.id == e.id) {
                saida.push(e);
            }
        }
        saida
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_roteiro_tem_as_secoes_que_os_agentes_usam() {
        assert_eq!(todos().len(), FONTES.len());
        for e in todos() {
            for secao in [
                "## Perguntas que decidem",
                "## Onde costuma falhar",
                "## Parece falha e não é",
                "## Prova mínima",
            ] {
                assert!(e.roteiro.contains(secao), "{}: falta {secao}", e.id);
            }
            let s = e.parece_e_nao_e();
            assert!(s.starts_with("## Parece") && !s.contains("## Prova"), "{}: {s}", e.id);
            assert!(e.arquivos.is_some() || e.codigo.is_some());
            // Três por caçador precisam caber com folga no pedido.
            assert!(e.roteiro.len() < 6000, "{}: {}", e.id, e.roteiro.len());
        }
    }

    #[test]
    fn fiscal_nao_se_engana_com_palavras_parecidas() {
        let e = por_id("documentos-fiscais").unwrap();
        let (nome, codigo) = (e.arquivos.as_ref().unwrap(), e.codigo.as_ref().unwrap());
        for sim in [
            "src/NfeService.cs",
            "nfe/emitir.ts",
            "src/EventoNFe.cs",
            "api/sefaz.py",
            "FiscalApi/a.cs",
        ] {
            assert!(nome.is_match(sim), "{sim}");
        }
        for nao in ["src/conferir.rs", "conference.ts", "src/projectes.cs", "confetti.js"] {
            assert!(!nome.is_match(nao), "{nao}");
        }
        assert!(codigo.is_match(b"if (ret.cStat == 100)") && !codigo.is_match(b"var syncStatus = 1;"));
    }

    #[test]
    fn escolhe_pelo_codigo_e_so_na_area() {
        let t = tempfile::tempdir().unwrap();
        for (nome, texto) in [
            (
                "api/NotasController.cs",
                "[HttpGet]\nvar n = db.Find(chNFe);\nvar c = new X509Certificate2(p);\n",
            ),
            (
                "web/tela.tsx",
                "export const T = () => <p dangerouslySetInnerHTML={x} />;\n",
            ),
            ("README.md", "unsafe openai SqlCommand\n"),
        ] {
            let c = t.path().join(nome);
            std::fs::create_dir_all(c.parent().unwrap()).unwrap();
            std::fs::write(c, texto).unwrap();
        }
        let repo = Repo::achar(t.path()).unwrap();
        let i = Indicios::procurar(&repo, &repo.arquivos("."));
        let ids = |caminhos: &[&str]| -> Vec<&str> {
            let c: Vec<String> = caminhos.iter().map(|c| c.to_string()).collect();
            i.em(&c).into_iter().map(|x| x.id).collect()
        };
        assert_eq!(ids(&["api"]), ["documentos-fiscais", "autorizacao"]);
        assert_eq!(ids(&["web/"]), ["web-cliente"]);
        assert_eq!(ids(&["."]).len(), 3, "a documentação não conta");
        assert_eq!(i.em(&["api".into()])[0].exemplo, "api/NotasController.cs:2");

        let nomes = |pedidos: &[&str], limite| -> Vec<&str> {
            let p: Vec<String> = pedidos.iter().map(|p| p.to_string()).collect();
            i.escolher(&p, &["api".into()], limite)
                .into_iter()
                .map(|e| e.id)
                .collect()
        };
        assert_eq!(nomes(&["injecao", "injecao", "inventado"], 3), ["injecao"]);
        assert_eq!(nomes(&["inventado"], 1), ["documentos-fiscais"]);
    }
}
