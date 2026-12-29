//! Os dados do relatório que se pesquisa e filtra.
//!
//! A tela é uma só (`app/ui/js/relatorio.js`): o app a mostra na página do job, e o
//! `relatorio.html` a leva dentro dele, com estes dados.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use base64::Engine;
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::achados::{combina, primeira_linha, Candidato};
use crate::comparacao::{aceites, evolucao, Aceite, Cobertura, Item, Ponto, Produto, Resumo};
use crate::erro::Resultado;
use crate::especialistas::por_id;
use crate::idioma;
use crate::julgamento::{Acesso, Escolha, Impacto, Severidade, Situacao, Voto};
use crate::nomes;
use crate::repo::{encurtar, gravar, ler_json, Repo};
use crate::segredos;

/// Linhas de código antes e depois da linha apontada.
const EM_VOLTA: usize = 5;
/// Uma linha minificada não ajuda a entender e pesa no arquivo.
const LARGURA: usize = 240;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Painel {
    /// O nome da pasta do repositório.
    pub nome: String,
    pub idioma: String,
    pub inicio: DateTime<Local>,
    /// Alvo, modo, nível e commit, já em texto.
    pub sobre: Vec<String>,
    pub resumo: Resumo,
    /// A IA rodou? Sem ela, "nada encontrado" quer dizer outra coisa.
    pub com_ia: bool,
    pub itens: Vec<Linha>,
    pub cobertura: Cobertura,
    /// Esta execução e as anteriores do mesmo alvo.
    #[serde(default)]
    pub evolucao: Vec<Ponto>,
    /// Só no relatório que reúne vários. `Linha::projeto` é a posição aqui.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projetos: Vec<Projeto>,
}

/// Um projeto no relatório reunido.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Projeto {
    pub nome: String,
    /// Com `/`. O relatório reunido fica fora dos repositórios: precisa saber onde eles estão.
    pub raiz: String,
    /// O relatório só dele, se a varredura terminou.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relatorio: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erro: Option<String>,
    /// Quem mostra pode dizer de que job ele veio.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub job: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Estado {
    Aberto,
    Aceito,
    Inconclusivo,
    Rejeitado,
    Corrigido,
    /// Não reapareceu, mas o código continua igual.
    Sumiu,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    #[default]
    Codigo,
    Segredo,
    Dependencia,
}

/// Um item da lista. Campo vazio não vai para o JSON.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Linha {
    pub id: String,
    pub tipo: Tipo,
    pub estado: Estado,
    pub severidade: Option<Severidade>,
    pub titulo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projeto: Option<usize>,
    pub arquivo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linha: Option<usize>,
    /// CWE, aviso do OSV ou regra de segredo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub classe: String,
    #[serde(default)]
    pub novo: bool,
    /// A execução mais antiga em que apareceu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde: Option<DateTime<Local>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub especialista: String,
    /// O par que deu a severidade, pelo voto de um cético que confirmou.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acesso: Option<Acesso>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impacto: Option<Impacto>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub simbolo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cenario: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recomendacao: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub origem: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub codigo: Vec<(usize, String)>,
    /// O que o achado diz ser a linha, quando ela já não está no arquivo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trecho: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caminho: Vec<Passo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub votos: Vec<Voto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pacote: Option<Pacote>,
    /// Um segredo que só existe no histórico do git.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aceite: Option<Aceito>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Passo {
    /// `arquivo:linha`, como o agente escreveu.
    pub local: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texto: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pacote {
    pub nome: String,
    pub versao: String,
    pub corrigida: Option<String>,
    pub outros: Vec<String>,
    pub dev: bool,
    pub com_nota: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Aceito {
    pub motivo: String,
    pub por: String,
    pub ate: NaiveDate,
}

impl Linha {
    fn nova(id: &str, tipo: Tipo, estado: Estado, titulo: &str, arquivo: &str) -> Self {
        Self {
            id: id.into(),
            tipo,
            estado,
            severidade: None,
            titulo: titulo.into(),
            projeto: None,
            arquivo: arquivo.into(),
            linha: None,
            classe: String::new(),
            novo: false,
            desde: None,
            especialista: String::new(),
            acesso: None,
            impacto: None,
            simbolo: String::new(),
            cenario: String::new(),
            recomendacao: String::new(),
            origem: String::new(),
            codigo: vec![],
            trecho: String::new(),
            caminho: vec![],
            votos: vec![],
            pacote: None,
            commit: None,
            aceite: None,
        }
    }
}

impl Painel {
    /// O de uma execução. As anteriores à 0.4.0 não o gravavam: ele sai do resultado.
    pub fn da_pasta(repo: &Repo, pasta: &Path) -> Resultado<Self> {
        let resultado: Produto = ler_json(&pasta.join("resultado.json"))?;
        let novo = Self::montar(&resultado, repo);
        let gravado = pasta.join("relatorio.json");
        if !gravado.is_file() {
            return Ok(novo);
        }
        // O código pode ter mudado desde a varredura: vale o trecho guardado nela.
        let velho: Self = ler_json(&gravado)?;
        let mut trechos: HashMap<String, Linha> = velho.itens.into_iter().map(|l| (l.id.clone(), l)).collect();
        let itens = novo.itens.into_iter().map(|l| match trechos.remove(&l.id) {
            Some(v) if !l.id.is_empty() => Linha {
                codigo: v.codigo,
                caminho: v.caminho,
                trecho: v.trecho,
                ..l
            },
            _ => l,
        });
        Ok(Self {
            itens: itens.collect(),
            ..novo
        })
    }

    /// Regrava o HTML de uma execução com a tela desta versão.
    pub fn regravar_html(repo: &Repo, pasta: &Path) -> Resultado<()> {
        gravar(&pasta.join("relatorio.html"), &Self::da_pasta(repo, pasta)?.html())
    }

    pub fn montar(p: &Produto, repo: &Repo) -> Self {
        let leitor = Leitor::novo(p, repo);
        let itens: HashMap<String, Item> = p.itens().into_iter().map(|i| (i.id.clone(), i)).collect();
        let aceites = aceites(repo).unwrap_or_default();
        // Novo, desde quando e aceito: o que vale para qualquer tipo de item.
        let completar = |mut l: Linha| {
            let Some(i) = itens.get(&l.id) else { return l };
            l.severidade = Some(i.severidade);
            l.classe = i.classe.clone();
            l.novo = !p.mudanca.primeira && p.mudanca.novos.contains(&i.impressao);
            l.desde = p.mudanca.desde.get(&i.impressao).copied();
            if p.mudanca.aceitos.contains(&i.chave()) {
                l.estado = Estado::Aceito;
                let deste = |a: &&Aceite| a.impressao == i.impressao && a.classe == i.classe;
                l.aceite = aceites.iter().find(deste).map(|a| Aceito {
                    motivo: a.motivo.clone(),
                    por: a.por.clone(),
                    ate: a.ate,
                });
            }
            l
        };

        let mut linhas: Vec<Linha> = vec![];
        for j in &p.achados {
            let d = &j.achado.dados;
            let estado = match j.situacao {
                Situacao::Confirmado => Estado::Aberto,
                Situacao::Inconclusivo => Estado::Inconclusivo,
                Situacao::Rejeitado => Estado::Rejeitado,
            };
            let codigo = leitor.em_volta(d);
            let nota = j
                .votos
                .iter()
                .filter(|v| v.voto == Escolha::Confirma)
                .filter_map(|v| Some((v.acesso?, v.impacto?)))
                .find(|(a, i)| Some(Severidade::de(*a, *i)) == j.severidade);
            linhas.push(completar(Linha {
                linha: Some(d.linha),
                severidade: j.severidade,
                classe: d.cwe.clone(),
                especialista: d.especialista.clone(),
                acesso: nota.map(|n| n.0),
                impacto: nota.map(|n| n.1),
                simbolo: d.simbolo.clone(),
                cenario: d.cenario.clone(),
                recomendacao: d.recomendacao.clone(),
                origem: d.origem.clone(),
                trecho: if codigo.is_empty() {
                    encurtar(&d.trecho, LARGURA)
                } else {
                    String::new()
                },
                codigo,
                caminho: d.caminho.iter().map(|c| leitor.passo(c)).collect(),
                votos: j.votos.clone(),
                ..Linha::nova(&j.achado.id, Tipo::Codigo, estado, &d.titulo, &d.arquivo)
            }));
        }
        for s in &p.segredos {
            linhas.push(completar(Linha {
                linha: Some(s.linha),
                codigo: vec![(s.linha, s.trecho.clone())],
                commit: s.commit.clone(),
                ..Linha::nova(&s.id, Tipo::Segredo, Estado::Aberto, &s.nome, &s.arquivo)
            }));
        }
        for v in &p.dependencias {
            linhas.push(completar(Linha {
                pacote: Some(Pacote {
                    nome: v.pacote.clone(),
                    versao: v.versao.clone(),
                    corrigida: v.corrigida.clone(),
                    outros: v.outros.clone(),
                    dev: v.dev,
                    com_nota: v.com_nota,
                }),
                ..Linha::nova(&v.id, Tipo::Dependencia, Estado::Aberto, &v.resumo, &v.arquivo)
            }));
        }
        for s in &p.mudanca.sumiram {
            let (arquivo, linha) = separar(&s.local);
            let estado = if s.corrigido { Estado::Corrigido } else { Estado::Sumiu };
            linhas.push(Linha {
                linha,
                severidade: Some(s.severidade),
                classe: s.classe.clone(),
                ..Linha::nova("", s.tipo, estado, &s.titulo, arquivo)
            });
        }

        let e = &p.execucao;
        let mut cobertura = p.cobertura.clone();
        cobertura.limites = crate::relatorio::limites(p);
        Self {
            nome: repo
                .raiz
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            idioma: e.idioma.clone(),
            inicio: e.inicio,
            sobre: crate::relatorio::sobre(e),
            resumo: p.resumo(),
            com_ia: p.fez.ia,
            itens: linhas,
            cobertura,
            evolucao: evolucao(p, repo),
            projetos: vec![],
        }
    }

    /// Vários projetos num relatório só. Quem não terminou entra nos limites da cobertura:
    /// a ausência dele não pode parecer que está tudo bem.
    pub fn juntar(nome: &str, idioma: &str, partes: Vec<(Projeto, Option<Self>)>) -> Self {
        let mut junto = Self {
            nome: nome.into(),
            idioma: idioma.into(),
            inicio: Local::now(),
            sobre: vec![idioma::t("n_projetos", idioma).replace("{n}", &partes.len().to_string())],
            resumo: partes.iter().filter_map(|(_, p)| Some(p.as_ref()?.resumo)).sum(),
            com_ia: partes.iter().any(|(_, p)| p.as_ref().is_some_and(|p| p.com_ia)),
            itens: vec![],
            cobertura: Cobertura::default(),
            evolucao: vec![],
            projetos: vec![],
        };
        if let Some(inicio) = partes.iter().filter_map(|(_, p)| Some(p.as_ref()?.inicio)).min() {
            junto.inicio = inicio;
        }
        for (n, (projeto, painel)) in partes.into_iter().enumerate() {
            let do_projeto = |texto: String| format!("{}: {texto}", projeto.nome);
            let c = &mut junto.cobertura;
            match painel {
                Some(p) => {
                    junto
                        .itens
                        .extend(p.itens.into_iter().map(|l| Linha { projeto: Some(n), ..l }));
                    c.examinado.extend(p.cobertura.examinado.into_iter().map(|mut x| {
                        x.area = do_projeto(x.area);
                        x
                    }));
                    c.fora.extend(p.cobertura.fora.into_iter().map(|mut x| {
                        x.caminho = do_projeto(x.caminho);
                        x
                    }));
                    c.limites.extend(p.cobertura.limites.into_iter().map(do_projeto));
                    c.duvidas.extend(p.cobertura.duvidas.into_iter().map(do_projeto));
                }
                None => {
                    let motivo = projeto.erro.clone();
                    c.limites.push(do_projeto(
                        motivo.unwrap_or_else(|| idioma::t("sem_resultado", idioma).into()),
                    ));
                }
            }
            junto.projetos.push(projeto);
        }
        junto
    }

    /// O que a tela recebe: os dados, os rótulos e os nomes dos especialistas no idioma pedido.
    pub fn para_a_tela(&self, idioma: &str) -> serde_json::Value {
        #[derive(Serialize)]
        struct Tela<'a> {
            #[serde(flatten)]
            painel: &'a Painel,
            textos: BTreeMap<&'static str, &'static str>,
            especialistas: BTreeMap<&'a str, &'static str>,
            classes: BTreeMap<&'a str, &'static str>,
        }
        let ids = self.itens.iter().map(|i| &i.especialista);
        let das_areas = self.cobertura.examinado.iter().flat_map(|x| &x.especialistas);
        let tela = Tela {
            painel: self,
            textos: idioma::todos(idioma),
            especialistas: ids
                .chain(das_areas)
                .filter_map(|id| Some((id.as_str(), por_id(id)?.nome(idioma))))
                .collect(),
            classes: self
                .itens
                .iter()
                .filter_map(|i| Some((i.classe.as_str(), nomes::da_classe(&i.classe, idioma)?)))
                .collect(),
        };
        serde_json::to_value(tela).unwrap_or_default()
    }

    /// O relatório num arquivo só: abre com dois cliques e não busca nada fora dele.
    pub fn html(&self) -> String {
        const ESTILO: &str = concat!(
            include_str!("../../app/ui/styles/tokens.css"),
            include_str!("../../app/ui/styles/temas.css"),
            include_str!("../../app/ui/styles/base.css"),
            include_str!("../../app/ui/styles/crivo.css"),
            include_str!("../../app/ui/styles/relatorio.css"),
        );
        const TEMA: &str = include_str!("../../app/ui/js/tema-inicial.js");
        const TELA: &str = concat!(
            include_str!("../../app/ui/js/elementos.js"),
            include_str!("../../app/ui/js/relatorio.js"),
            include_str!("../../app/ui/js/panorama.js"),
            include_str!("../../app/ui/js/relatorio-avulso.js"),
        );
        // Só roda o que está aqui: o resto da página é dado, e a CSP barra o que não tiver o hash.
        let hash = |t: &str| base64::engine::general_purpose::STANDARD.encode(Sha256::digest(t));
        let csp = format!(
            "default-src 'none'; style-src 'sha256-{}'; script-src 'sha256-{}' 'sha256-{}'; base-uri 'none'; form-action 'none'",
            hash(ESTILO),
            hash(TEMA),
            hash(TELA)
        );
        // `<` fora do JSON: nenhum texto do modelo ou do código fecha a etiqueta.
        let dados = self.para_a_tela(&self.idioma).to_string().replace('<', "\\u003c");
        let lingua: String = self
            .idioma
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let titulo = idioma::t("titulo", &self.idioma);
        let sem_js = idioma::t("precisa_js", &self.idioma);
        format!(
            "<!doctype html>\n<html lang=\"{lingua}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n<title>{titulo}</title>\n<script>{TEMA}</script>\n<style>{ESTILO}</style>\n</head>\n<body>\n<main id=\"relatorio\" class=\"avulso\"><noscript>{sem_js}</noscript></main>\n<script type=\"application/json\" id=\"dados\">{dados}</script>\n<script>{TELA}</script>\n</body>\n</html>\n"
        )
    }
}

/// `arquivo:linha` em duas partes. O arquivo pode não ter linha.
fn separar(local: &str) -> (&str, Option<usize>) {
    match local.rsplit_once(':') {
        Some((a, n)) if n.parse::<usize>().is_ok() => (a, n.parse().ok()),
        _ => (local, None),
    }
}

/// Lê código para o relatório sem deixar passar um segredo.
struct Leitor<'a> {
    repo: &'a Repo,
    /// Linhas com segredo que algum agente ou regra achou, já mascaradas.
    mascaradas: HashMap<(&'a str, usize), &'a str>,
}

impl<'a> Leitor<'a> {
    fn novo(p: &'a Produto, repo: &'a Repo) -> Self {
        let dos_agentes = p.achados.iter().map(|j| &j.achado.dados).filter(|d| d.de_segredo());
        let mascaradas = dos_agentes
            .map(|d| ((d.arquivo.as_str(), d.linha), d.trecho.as_str()))
            .chain(
                p.segredos
                    .iter()
                    .filter(|s| s.commit.is_none())
                    .map(|s| ((s.arquivo.as_str(), s.linha), s.trecho.as_str())),
            )
            .collect();
        Self { repo, mascaradas }
    }

    fn linhas(&self, arquivo: &str, de: usize, ate: usize) -> Vec<(usize, String)> {
        let Some(todas) = self.repo.arquivo(arquivo).and_then(|(c, _)| self.repo.linhas(&c)) else {
            return vec![];
        };
        segredos::mascarar(&todas, de, ate)
            .into_iter()
            .map(|(n, texto)| {
                let texto = match self.mascaradas.get(&(arquivo, n)) {
                    Some(m) => m.to_string(),
                    None => texto,
                };
                (n, encurtar(&texto, LARGURA))
            })
            .collect()
    }

    /// O código em volta do achado, se a linha ainda for a mesma.
    fn em_volta(&self, d: &Candidato) -> Vec<(usize, String)> {
        // Do segredo, só a linha dele, como o achado a mostra.
        if d.de_segredo() {
            return vec![(d.linha, encurtar(primeira_linha(&d.trecho).trim(), LARGURA))];
        }
        let igual = self
            .repo
            .linha(&d.arquivo, d.linha)
            .is_some_and(|l| combina(primeira_linha(&d.trecho), &l));
        if !igual {
            return vec![];
        }
        self.linhas(&d.arquivo, d.linha.saturating_sub(EM_VOLTA), d.linha + EM_VOLTA)
    }

    fn passo(&self, local: &str) -> Passo {
        let (arquivo, linha) = separar(local.trim());
        let texto = linha
            .and_then(|n| self.linhas(arquivo, n, n).pop())
            .map_or(String::new(), |(_, t)| t.trim().to_string());
        Passo {
            local: encurtar(local, LARGURA),
            texto,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn local_com_e_sem_linha() {
        assert_eq!(separar("src/a.cs:12"), ("src/a.cs", Some(12)));
        assert_eq!(separar("src/Api.csproj"), ("src/Api.csproj", None));
        assert_eq!(separar("C:/x"), ("C:/x", None));
    }

    #[test]
    fn a_pagina_so_roda_o_que_e_dela() {
        let p = Painel {
            nome: "</script><script>alert(1)</script>".into(),
            idioma: "pt\"><script>".into(),
            inicio: Local::now(),
            sobre: vec!["<img src=x onerror=alert(1)>".into()],
            resumo: Resumo::default(),
            com_ia: true,
            itens: vec![],
            cobertura: Cobertura::default(),
            evolucao: vec![],
            projetos: vec![],
        };
        let h = p.html();
        assert!(!h.contains("<img") && !h.contains("alert(1)</script>"));
        // O tema, os dados e a tela.
        assert_eq!(h.matches("<script").count(), 3);
        assert_eq!(h.matches("</script>").count(), 3);
        assert_eq!(h.matches("</style>").count(), 1);
    }
}
