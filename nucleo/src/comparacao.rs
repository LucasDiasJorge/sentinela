//! O que mudou desde as execuções anteriores, e os riscos que você aceitou.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::achados::{combina, primeira_linha, Julgado, SemAncora};
use crate::dependencias::Vulneravel;
use crate::erro::{regra, Resultado};
use crate::execucao::{listar, Execucao};
use crate::julgamento::{Severidade, Situacao};
use crate::painel::Tipo;
use crate::repo::{gravar_json, ler_json, Repo};
use crate::segredos::Segredo;

/// Quantas execuções anteriores contam para dizer se um item é novo.
const MEMORIA: usize = 30;

/// Tudo o que uma execução produziu. É o `resultado.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Produto {
    pub execucao: Execucao,
    /// O que rodou. Só dá para dizer que algo sumiu se a mesma checagem rodou de novo.
    pub fez: Fez,
    #[serde(default)]
    pub achados: Vec<Julgado>,
    #[serde(default)]
    pub segredos: Vec<Segredo>,
    #[serde(default)]
    pub dependencias: Vec<Vulneravel>,
    #[serde(default)]
    pub sem_ancora: Vec<SemAncora>,
    #[serde(default)]
    pub cobertura: Cobertura,
    #[serde(default)]
    pub mudanca: Mudanca,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fez {
    pub ia: bool,
    pub segredos: bool,
    pub dependencias: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cobertura {
    #[serde(default)]
    pub examinado: Vec<Examinado>,
    #[serde(default)]
    pub fora: Vec<Fora>,
    #[serde(default)]
    pub limites: Vec<String>,
    #[serde(default)]
    pub duvidas: Vec<String>,
    /// Algum agente falhou ou alguma área ficou de fora: não serve para reaproveitar.
    #[serde(default)]
    pub incompleta: bool,
    /// Quantos agentes não responderam. Continuar a análise só repete esses.
    #[serde(default)]
    pub faltaram: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Examinado {
    pub area: String,
    #[serde(default)]
    pub caminhos: Vec<String>,
    /// Os ids dos especialistas que trabalharam nela.
    #[serde(default)]
    pub especialistas: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Fora {
    pub caminho: String,
    pub motivo: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mudanca {
    /// Não havia execução anterior para comparar.
    pub primeira: bool,
    /// Impressões que nunca tinham aparecido.
    pub novos: HashSet<String>,
    /// Impressão → o início da execução mais antiga em que ela apareceu.
    #[serde(default)]
    pub desde: HashMap<String, DateTime<Local>>,
    /// `Item::chave` de cada risco aceito que continua valendo.
    pub aceitos: HashSet<String>,
    pub sumiram: Vec<Sumido>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sumido {
    pub titulo: String,
    pub local: String,
    pub severidade: Severidade,
    /// A linha mudou ou saiu. Se continua igual, a varredura só não a apontou desta vez.
    pub corrigido: bool,
    #[serde(default)]
    pub tipo: Tipo,
    #[serde(default)]
    pub classe: String,
}

/// O que há em comum entre achado, segredo e dependência.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: String,
    pub impressao: String,
    /// CWE, regra ou aviso: separa duas coisas na mesma linha.
    pub classe: String,
    pub titulo: String,
    pub local: String,
    pub severidade: Severidade,
    pub tipo: Tipo,
    #[serde(skip)]
    trecho: Option<(String, String)>,
}

impl Item {
    /// A impressão com a classe: aceitar uma falha não esconde outra na mesma linha.
    pub fn chave(&self) -> String {
        format!("{}:{}", self.impressao, self.classe)
    }
}

impl Produto {
    pub fn novo(execucao: Execucao) -> Self {
        Self {
            execucao,
            fez: Fez::default(),
            achados: vec![],
            segredos: vec![],
            dependencias: vec![],
            sem_ancora: vec![],
            cobertura: Cobertura::default(),
            mudanca: Mudanca::default(),
        }
    }

    /// O que conta como problema: achado confirmado, segredo e dependência vulnerável.
    pub fn itens(&self) -> Vec<Item> {
        let achados = self
            .achados
            .iter()
            .filter(|j| j.situacao == Situacao::Confirmado)
            .map(|j| {
                let d = &j.achado.dados;
                Item {
                    id: j.achado.id.clone(),
                    impressao: j.achado.impressao.clone(),
                    classe: d.cwe.clone(),
                    titulo: d.titulo.clone(),
                    local: format!("{}:{}", d.arquivo, d.linha),
                    severidade: j.severidade.unwrap_or(Severidade::Medium),
                    tipo: Tipo::Codigo,
                    trecho: Some((d.arquivo.clone(), d.trecho.clone())),
                }
            });
        let segredos = self.segredos.iter().map(|s| Item {
            id: s.id.clone(),
            impressao: s.impressao.clone(),
            classe: s.regra.clone(),
            titulo: s.nome.clone(),
            local: format!("{}:{}", s.arquivo, s.linha),
            severidade: s.severidade,
            tipo: Tipo::Segredo,
            trecho: None,
        });
        let dependencias = self.dependencias.iter().map(|v| Item {
            id: v.id.clone(),
            impressao: v.impressao.clone(),
            classe: v.aviso.clone(),
            titulo: format!("{} {}: {}", v.pacote, v.versao, v.resumo),
            local: v.arquivo.clone(),
            severidade: v.severidade,
            tipo: Tipo::Dependencia,
            trecho: None,
        });
        achados.chain(segredos).chain(dependencias).collect()
    }

    /// Itens que ainda pedem atenção: fora os aceitos.
    pub fn abertos(&self) -> Vec<Item> {
        let mut i = self.itens();
        i.retain(|i| !self.mudanca.aceitos.contains(&i.chave()));
        i
    }

    pub fn resumo(&self) -> Resumo {
        let abertos = self.abertos();
        let conta = |s| abertos.iter().filter(|i| i.severidade == s).count();
        Resumo {
            critical: conta(Severidade::Critical),
            high: conta(Severidade::High),
            medium: conta(Severidade::Medium),
            low: conta(Severidade::Low),
            novos: abertos
                .iter()
                .filter(|i| self.mudanca.novos.contains(&i.impressao))
                .count(),
            corrigidos: self.mudanca.sumiram.iter().filter(|s| s.corrigido).count(),
            aceitos: self.mudanca.aceitos.len(),
            inconclusivos: self
                .achados
                .iter()
                .filter(|j| j.situacao == Situacao::Inconclusivo)
                .count(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Resumo {
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub novos: usize,
    pub corrigidos: usize,
    pub aceitos: usize,
    pub inconclusivos: usize,
}

impl std::iter::Sum for Resumo {
    fn sum<I: Iterator<Item = Self>>(itens: I) -> Self {
        itens.fold(Self::default(), |a, b| Self {
            critical: a.critical + b.critical,
            high: a.high + b.high,
            medium: a.medium + b.medium,
            low: a.low + b.low,
            novos: a.novos + b.novos,
            corrigidos: a.corrigidos + b.corrigidos,
            aceitos: a.aceitos + b.aceitos,
            inconclusivos: a.inconclusivos + b.inconclusivos,
        })
    }
}

impl Resumo {
    pub fn total(&self) -> usize {
        self.critical + self.high + self.medium + self.low
    }
}

/// Uma execução na evolução do alvo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ponto {
    /// O nome da pasta da execução.
    pub pasta: String,
    pub inicio: DateTime<Local>,
    #[serde(flatten)]
    pub resumo: Resumo,
}

/// Quantas execuções a evolução mostra.
const NA_EVOLUCAO: usize = 14;

/// Esta execução e as anteriores comparáveis, da mais velha para a mais nova. Só entram as
/// que fizeram as mesmas checagens: sem dependências, o total cairia sem nada melhorar.
pub fn evolucao(produto: &Produto, repo: &Repo) -> Vec<Ponto> {
    let ponto = |p: &Produto, pasta: String| Ponto {
        pasta,
        inicio: p.execucao.inicio,
        resumo: p.resumo(),
    };
    let mut saida: Vec<Ponto> = anteriores(&produto.execucao, repo)
        .filter(|(_, p)| p.fez == produto.fez)
        .take(NA_EVOLUCAO - 1)
        .map(|(pasta, p)| ponto(&p, pasta))
        .collect();
    saida.reverse();
    saida.push(ponto(produto, String::new()));
    saida
}

/// A execução mais recente que examinou exatamente este código com esta receita, inteira e
/// há pouco tempo. O modelo não acha sempre as mesmas coisas: de tempos em tempos vale refazer.
pub fn reaproveitavel(e: &Execucao, repo: &Repo) -> Option<Produto> {
    const VALIDADE: chrono::Duration = chrono::Duration::days(30);
    if e.commit.is_none() || e.alteracoes_locais || e.receita.is_empty() {
        return None;
    }
    let achada = anteriores(e, repo).map(|(_, p)| p).find(|p| {
        let a = &p.execucao;
        p.fez.ia
            && !p.cobertura.incompleta
            && !a.alteracoes_locais
            && (&a.commit, &a.receita) == (&e.commit, &e.receita)
    });
    achada.filter(|p| e.inicio - p.execucao.reaproveitada.unwrap_or(p.execucao.inicio) < VALIDADE)
}

/// As execuções terminadas do mesmo alvo antes desta, da mais nova para a mais velha.
fn anteriores<'a>(e: &'a Execucao, repo: &Repo) -> impl Iterator<Item = (String, Produto)> + 'a {
    listar(repo).into_iter().filter_map(move |pasta| {
        let p: Produto = ler_json(&pasta.join("resultado.json")).ok()?;
        let a = &p.execucao;
        let mesmo = a.inicio < e.inicio && (a.modo, &a.escopo, &a.base) == (e.modo, &e.escopo, &e.base);
        // A que esta continua é a mesma análise: comparar com ela esconderia o que é novo.
        let continuada = e.continua && p.cobertura.faltaram > 0 && a.commit == e.commit;
        (mesmo && !continuada).then(|| (pasta.file_name().unwrap_or_default().to_string_lossy().into_owned(), p))
    })
}

/// Compara com as execuções do mesmo alvo e aplica os riscos aceitos.
pub fn comparar(produto: &mut Produto, repo: &Repo) -> Resultado<()> {
    let anteriores: Vec<Produto> = anteriores(&produto.execucao, repo)
        .take(MEMORIA)
        .map(|(_, p)| p)
        .collect();
    let itens = produto.itens();
    // Da mais nova para a mais velha: fica a data da mais velha.
    let vistos: HashMap<String, DateTime<Local>> = anteriores
        .iter()
        .flat_map(|p| p.itens().into_iter().map(|i| (i.impressao, p.execucao.inicio)))
        .collect();
    let agora: HashSet<&str> = itens.iter().map(|i| i.impressao.as_str()).collect();
    let aceites = aceites_validos(repo)?;

    let mut m = Mudanca {
        primeira: anteriores.is_empty(),
        ..Default::default()
    };
    for i in &itens {
        match vistos.get(&i.impressao) {
            Some(quando) => drop(m.desde.insert(i.impressao.clone(), *quando)),
            None => drop(m.novos.insert(i.impressao.clone())),
        }
        if aceites
            .iter()
            .any(|a| a.impressao == i.impressao && a.classe == i.classe)
        {
            m.aceitos.insert(i.chave());
        }
    }
    if let Some(ultima) = anteriores.first() {
        let mut antes = ultima.clone();
        // Uma checagem que não rodou agora não prova que nada sumiu.
        if !produto.fez.ia {
            antes.achados.clear();
        }
        if !produto.fez.segredos {
            antes.segredos.clear();
        }
        if !produto.fez.dependencias {
            antes.dependencias.clear();
        }
        for i in antes.itens() {
            if agora.contains(i.impressao.as_str()) {
                continue;
            }
            let continua = i.trecho.as_ref().is_some_and(|(arquivo, trecho)| {
                repo.arquivo(arquivo)
                    .and_then(|(c, _)| repo.linhas(&c))
                    .is_some_and(|l| l.iter().any(|l| combina(primeira_linha(trecho), l)))
            });
            m.sumiram.push(Sumido {
                titulo: i.titulo,
                local: i.local,
                severidade: i.severidade,
                corrigido: !continua,
                tipo: i.tipo,
                classe: i.classe,
            });
        }
    }
    produto.mudanca = m;
    Ok(())
}

/// Um risco aceito, com motivo e validade. Fica em `.sentinela/riscos-aceitos.json`, que
/// vai para o git: a decisão é do time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Aceite {
    pub impressao: String,
    pub classe: String,
    pub titulo: String,
    pub local: String,
    pub motivo: String,
    pub por: String,
    pub em: NaiveDate,
    pub ate: NaiveDate,
}

fn arquivo_dos_aceites(repo: &Repo) -> PathBuf {
    repo.raiz.join(".sentinela").join("riscos-aceitos.json")
}

pub fn aceites(repo: &Repo) -> Resultado<Vec<Aceite>> {
    let arquivo = arquivo_dos_aceites(repo);
    if arquivo.exists() {
        ler_json(&arquivo)
    } else {
        Ok(vec![])
    }
}

fn aceites_validos(repo: &Repo) -> Resultado<Vec<Aceite>> {
    let hoje = Local::now().date_naive();
    let mut a = aceites(repo)?;
    a.retain(|a| a.ate >= hoje);
    Ok(a)
}

pub fn aceitar(repo: &Repo, pasta: &Path, id: &str, motivo: &str, dias: u32) -> Resultado<Aceite> {
    if motivo.trim().len() < 10 {
        return Err(regra!("explique o motivo: quem ler daqui a meses precisa entender"));
    }
    if !(1..=365).contains(&dias) {
        return Err(regra!("a validade vai de 1 a 365 dias"));
    }
    let produto: Produto = ler_json(&pasta.join("resultado.json"))?;
    let item = produto
        .itens()
        .into_iter()
        .find(|i| i.id.eq_ignore_ascii_case(id))
        .ok_or_else(|| regra!("{id} não está entre os problemas desse relatório"))?;
    let hoje = Local::now().date_naive();
    let novo = Aceite {
        impressao: item.impressao,
        classe: item.classe,
        titulo: item.titulo,
        local: item.local,
        motivo: motivo.trim().into(),
        por: repo.git(&["config", "user.name"]).unwrap_or_default(),
        em: hoje,
        ate: hoje + chrono::Days::new(dias.into()),
    };
    let mut todos = aceites(repo)?;
    todos.retain(|a| (&a.impressao, &a.classe) != (&novo.impressao, &novo.classe));
    todos.push(novo.clone());
    gravar_json(&arquivo_dos_aceites(repo), &todos)?;
    Ok(novo)
}
