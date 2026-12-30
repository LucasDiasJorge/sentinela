//! A varredura com agentes, pelo semantic-kernel-rs.
//!
//! mapear → caçar → conferir no código → contestar → decidir
//!
//! Os prompts são os mesmos arquivos instalados no Copilot (`skill/`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use schemars::JsonSchema;
use semantic_kernel_rs::prelude as sk;
use semantic_kernel_rs::Controle;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::achados::{julgar, preparar, Achado, Candidato};
use crate::agenda::{Provedor, Tarefa};
use crate::andamento::{Andamento, Etapa, Recado};
use crate::comparacao::{comparar, reaproveitavel, Cobertura, Examinado, Fora, Produto};
use crate::dependencias::{self, Fonte};
use crate::erro::{Erro, Resultado, Travar};
use crate::especialistas::{por_id, Especialista, Indicios, POR_CACADOR};
use crate::execucao::{iniciar, Execucao, Modo, Nivel};
use crate::idioma;
use crate::julgamento::{Angulo, Voto};
use crate::parciais::Parciais;
use crate::relatorio;
use crate::repo::{gravar_json, ler_json, sha256, Repo};
use crate::ritmo::{em_paralelo, Relogio, Vez, MAXIMO_DE_AGENTES};
use crate::segredos;

/// Parte do prazo que a procura pode usar. O resto fica para contestar: achado sem voto não
/// vale nada.
const PARA_PROCURAR: f64 = 0.75;
/// Quando o provedor pede calma, quanto esperar antes de cada nova tentativa.
const PACIENCIA: [u64; 5] = [20, 45, 90, 180, 300];
/// Quantos achados cada cético recebe por vez.
const POR_LOTE: usize = 5;
/// No modo diff, quantos arquivos cada caçador recebe.
const ARQUIVOS_POR_CACADOR: usize = 12;
const MODELO_DE_AMEACAS: &str = ".sentinela/modelo-de-ameacas.md";
/// O que cada agente pode usar: só leitura.
const FERRAMENTAS: [&str; 3] = ["Read", "Glob", "Grep"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Area {
    pub nome: String,
    pub caminhos: Vec<String>,
    /// Quem alcança este código, e com que acesso
    #[serde(default)]
    pub atacante: String,
    /// De 3 a 8 locais `arquivo:linha` para ler primeiro
    #[serde(default)]
    pub por_onde_comecar: Vec<String>,
    #[serde(default)]
    pub perguntas: Vec<String>,
    /// Até 3 ids do catálogo recebido, do mais para o menos importante nesta área
    #[serde(default)]
    pub especialistas: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
struct Mapa {
    /// Até 10 frases: produto, execução, atacantes plausíveis, em quem o código confia
    resumo: String,
    areas: Vec<Area>,
    #[serde(default)]
    fora: Vec<Fora>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
struct Caca {
    candidatos: Vec<Candidato>,
    #[serde(default)]
    duvidas: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
struct Votacao {
    votos: Vec<Voto>,
}

/// O que foi gasto. Os motores que não informam deixam em zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gasto {
    pub custo_usd: f64,
    pub tokens: u64,
    pub chamadas: usize,
}

/// Mede cada resposta e barra a próxima quando o limite acaba.
#[derive(Clone, Default)]
pub struct Medidor {
    gasto: Arc<Mutex<Gasto>>,
    limite_usd: f64,
}

impl std::ops::Add for Gasto {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self {
            custo_usd: self.custo_usd + o.custo_usd,
            tokens: self.tokens + o.tokens,
            chamadas: self.chamadas + o.chamadas,
        }
    }
}

impl Medidor {
    pub fn com_limite(limite_usd: f64) -> Self {
        Self {
            limite_usd,
            ..Default::default()
        }
    }

    pub fn gasto(&self) -> Gasto {
        *self.gasto.travar()
    }
}

impl sk::Filtro for Medidor {
    fn antes_do_pedido(&self, _: &mut sk::Pedido) -> sk::Resultado<()> {
        if self.limite_usd > 0.0 && self.gasto().custo_usd >= self.limite_usd {
            return Err(sk::Erro::barrado(format!(
                "limite de US$ {:.2} atingido",
                self.limite_usd
            )));
        }
        Ok(())
    }

    fn depois_da_resposta(&self, _: &sk::Pedido, resposta: &mut sk::Resposta) -> sk::Resultado<()> {
        let mut g = self.gasto.travar();
        g.custo_usd += resposta.uso.custo_usd;
        g.tokens += resposta.uso.tokens_entrada + resposta.uso.tokens_saida;
        g.chamadas += 1;
        Ok(())
    }
}

/// Monta o kernel de uma varredura. Trocado nos testes por um motor de mentira.
pub type Fabrica = dyn Fn(&Path, Medidor) -> Resultado<sk::Kernel> + Send + Sync;

pub fn kernel_padrao(pasta: &Path, medidor: Medidor) -> Resultado<sk::Kernel> {
    Ok(sk::Kernel::construtor()
        .motor_chamado(Provedor::Claude.to_string(), sk::ClaudeCode::novo())
        .motor_chamado(Provedor::Copilot.to_string(), sk::Copilot::novo())
        .filtro(medidor)
        .pasta(pasta)
        .construir()?)
}

pub struct Saida {
    pub produto: Produto,
    pub relatorio: PathBuf,
    pub gasto: Gasto,
}

/// Faz a tarefa inteira e grava o relatório.
pub fn varrer(
    tarefa: &Tarefa,
    idioma: &str,
    fabrica: &Fabrica,
    fonte: &dyn Fonte,
    controle: &Controle,
    vez: &Vez,
    contar: &(dyn Fn(Recado) + Sync),
) -> Resultado<Saida> {
    tarefa.conferir()?;
    let avisar = &|linha: &str| contar(Recado::Linha(linha));
    let andar = &|etapa, feitos, total| contar(Recado::Andamento(Andamento::novo(etapa, feitos, total, tarefa.ia)));
    let repo = Repo::achar(&tarefa.pasta)?;
    let escopo = repo.escopo(&tarefa.pasta)?;
    let base = (!tarefa.base.is_empty()).then_some(tarefa.base.as_str());
    let (pasta, execucao) = iniciar(&repo, tarefa.modo, tarefa.nivel, &escopo, base, idioma)?;
    let mut p = Produto::novo(execucao);
    // O que não gasta token vem primeiro.
    regras_fixas(
        &repo,
        &mut p,
        tarefa.segredos,
        tarefa.dependencias.then_some(fonte),
        avisar,
        andar,
        &|| vez.parada(),
    )?;
    if vez.parada() {
        return Err(Erro::Kernel(sk::Erro::Parado));
    }
    if tarefa.dependencias && !p.fez.dependencias && !tarefa.ia && !tarefa.segredos {
        // Era só isso que havia para fazer.
        return Err(crate::erro::regra!("{}", p.cobertura.limites.join("; ")));
    }

    let medidor = Medidor::com_limite(tarefa.limite_usd);
    let mut pronto = None;
    if tarefa.ia {
        p.execucao.receita = receita(tarefa, &repo, idioma);
        pronto = tarefa
            .reaproveitar
            .then(|| reaproveitavel(&p.execucao, &repo))
            .flatten();
    }
    if let Some(velho) = pronto {
        let quando = velho.execucao.reaproveitada.unwrap_or(velho.execucao.inicio);
        avisar(&format!(
            "Código igual ao de {}: os achados da IA foram reaproveitados",
            quando.format("%d/%m %H:%M")
        ));
        p.execucao.reaproveitada = Some(quando);
        p.achados = velho.achados;
        p.sem_ancora = velho.sem_ancora;
        // Os limites são os de agora: os da outra eram das dependências dela.
        let limites = std::mem::take(&mut p.cobertura.limites);
        p.cobertura = Cobertura {
            limites,
            ..velho.cobertura
        };
        p.fez.ia = true;
    } else if tarefa.ia {
        p.execucao.continua = tarefa.continuar;
        let kernel = fabrica(&repo.raiz, medidor.clone())?;
        let parciais = Parciais::abrir(&repo, &p.execucao, tarefa.continuar)?;
        let equipe = Equipe {
            kernel,
            tarefa,
            idioma,
            repo: &repo,
            controle,
            vez,
            relogio: Relogio::default(),
            avisar,
            andar,
            parciais: &parciais,
            pasta: pasta.display().to_string(),
        };
        equipe.trabalhar(&pasta, &mut p)?;
        p.fez.ia = true;
        if p.cobertura.faltaram == 0 {
            parciais.apagar();
        }
    }
    comparar(&mut p, &repo)?;
    let relatorio = relatorio::gravar_tudo(&p, &repo, &pasta)?;
    Ok(Saida {
        produto: p,
        relatorio,
        gasto: medidor.gasto(),
    })
}

/// Segredos e dependências. Sem internet, o OSV vira um limite do relatório, e não um erro.
fn regras_fixas(
    repo: &Repo,
    p: &mut Produto,
    com_segredos: bool,
    fonte: Option<&dyn Fonte>,
    avisar: &(dyn Fn(&str) + Sync),
    andar: &Andar<'_>,
    parar: &(dyn Fn() -> bool + Sync),
) -> Resultado<()> {
    let e = &p.execucao;
    let total = usize::from(com_segredos) + usize::from(fonte.is_some());
    andar(Etapa::Conferindo, 0, total);
    if com_segredos {
        avisar("Segredos nos arquivos");
        p.segredos = segredos::nos_arquivos(repo, &e.escopo, parar);
        if e.modo == Modo::Diff {
            p.segredos
                .retain(|s| e.arquivos.contains(&s.arquivo) || e.fora_do_git.contains(&s.arquivo));
        } else if e.commit.is_some() && e.nivel != Nivel::Quick {
            avisar("Segredos no histórico do git");
            p.segredos.extend(segredos::no_historico(repo, &p.segredos, parar)?);
        }
        p.fez.segredos = true;
        avisar(&format!("{} segredo(s)", p.segredos.len()));
        andar(Etapa::Conferindo, 1, total);
    }
    if let Some(fonte) = fonte {
        avisar("Dependências no OSV");
        match dependencias::consultar(repo, &e.escopo, fonte) {
            Ok(c) => {
                avisar(&format!("{} pacote(s), {} aviso(s)", c.pacotes, c.vulneraveis.len()));
                p.dependencias = c.vulneraveis;
                p.cobertura.limites.extend(c.avisos);
                p.fez.dependencias = true;
            }
            Err(e) => {
                avisar(&e.to_string());
                p.cobertura.limites.push(e.to_string());
            }
        }
        andar(Etapa::Conferindo, total, total);
    }
    Ok(())
}

/// O passo `report` de quem trabalhou pelos arquivos da execução (a skill no Copilot).
pub fn fechar_na_pasta(
    repo: &Repo,
    pasta: &Path,
    execucao: Execucao,
    com_segredos: bool,
    fonte: Option<&dyn Fonte>,
    avisar: &(dyn Fn(&str) + Sync),
) -> Resultado<Saida> {
    let achados: Vec<Achado> = ler_json(&pasta.join("achados.json"))?;
    let votos: Vec<Voto> = if achados.is_empty() {
        vec![]
    } else {
        ler_json(&pasta.join("votos.json"))?
    };
    let mut p = Produto::novo(execucao);
    p.achados = julgar(achados, votos, repo)?;
    p.sem_ancora = ler_json(&pasta.join("sem-ancora.json"))?;
    p.cobertura = ler_json(&pasta.join("cobertura.json"))?;
    p.fez.ia = true;
    regras_fixas(repo, &mut p, com_segredos, fonte, avisar, &|_, _, _| {}, &|| false)?;
    comparar(&mut p, repo)?;
    let relatorio = relatorio::gravar_tudo(&p, repo, pasta)?;
    Ok(Saida {
        produto: p,
        relatorio,
        gasto: Gasto::default(),
    })
}

struct Equipe<'a> {
    kernel: sk::Kernel,
    tarefa: &'a Tarefa,
    idioma: &'a str,
    repo: &'a Repo,
    controle: &'a Controle,
    vez: &'a Vez,
    relogio: Relogio,
    avisar: &'a (dyn Fn(&str) + Sync),
    andar: &'a Andar<'a>,
    parciais: &'a Parciais,
    /// A pasta desta execução, como aparece nas perguntas.
    pasta: String,
}

/// Conta a etapa, quantos terminaram nela e de quantos.
type Andar<'a> = dyn Fn(Etapa, usize, usize) + Sync + 'a;

impl Equipe<'_> {
    fn trabalhar(&self, pasta: &Path, p: &mut Produto) -> Resultado<()> {
        let e = p.execucao.clone();
        let cob = &mut p.cobertura;
        if e.modo == Modo::Diff && e.arquivos.is_empty() && e.fora_do_git.is_empty() {
            (self.avisar)("Nada mudou em relação à base");
            return Ok(());
        }
        let indicios = self.indicios(&e);
        let (resumo, areas) = self.dividir(&e, pasta, &indicios, cob)?;

        // Caçar: cada área com os especialistas dela
        let pedidos: Vec<(&Area, Vec<&'static Especialista>)> = areas
            .iter()
            .flat_map(|a| {
                // A escolha do usuário vale mais que a do mapeador.
                let da_tarefa = &self.tarefa.especialistas;
                let (pedidos, limite) = if da_tarefa.is_empty() {
                    (&a.especialistas, POR_CACADOR)
                } else {
                    (da_tarefa, da_tarefa.len())
                };
                let mut quem = indicios.escolher(pedidos, &a.caminhos, limite);
                if quem.is_empty() {
                    // Sem indício nenhum, os dois assuntos que valem para qualquer código.
                    quem = ["autorizacao", "injecao"].into_iter().filter_map(por_id).collect();
                }
                let por_vez = if e.nivel.um_por_especialista() { 1 } else { POR_CACADOR };
                quem.chunks(por_vez).map(|q| (a, q.to_vec())).collect::<Vec<_>>()
            })
            .collect();
        let (respostas, falhas) = self.todos(Etapa::Procurando, &pedidos, |(area, quem)| {
            let nomes: Vec<_> = quem.iter().map(|q| q.nome(self.idioma)).collect();
            self.pedir::<Caca>(
                Papel::Cacador(quem),
                &format!("Caçando em {} ({})", area.nome, nomes.join(", ")),
                &self.pedido_de_caca(&e, pasta, &resumo, area),
            )
        })?;
        if respostas.iter().all(Option::is_none) {
            return Err(falhas
                .into_iter()
                .next()
                .map(|(_, erro)| erro)
                .unwrap_or_else(|| crate::erro::regra!("não havia nenhuma área para examinar")));
        }
        cob.incompleta |= !falhas.is_empty();
        cob.faltaram += falhas.len();
        for (i, erro) in &falhas {
            cob.limites.push(format!("{}: {erro}", pedidos[*i].0.nome));
        }
        for a in &areas {
            let especialistas: Vec<String> = pedidos
                .iter()
                .zip(&respostas)
                .filter(|((x, _), r)| x.nome == a.nome && r.is_some())
                .flat_map(|((_, quem), _)| quem.iter().map(|q| q.id.to_string()))
                .collect();
            if !especialistas.is_empty() {
                cob.examinado.push(Examinado {
                    area: a.nome.clone(),
                    caminhos: a.caminhos.clone(),
                    especialistas,
                });
            }
        }
        let mut candidatos = vec![];
        for mut r in respostas.into_iter().flatten() {
            for c in &mut r.candidatos {
                if por_id(&c.especialista).is_none() {
                    c.especialista.clear();
                }
            }
            candidatos.extend(r.candidatos);
            cob.duvidas.extend(r.duvidas);
        }

        // Conferir no código
        let preparo = preparar(candidatos, self.repo);
        (self.avisar)(&format!("{} achado(s) para contestar", preparo.achados.len()));
        gravar_json(&pasta.join("achados.json"), &preparo.achados)?;

        // Contestar: três ângulos, sem um ver o voto do outro
        let lotes: Vec<(Angulo, &[Achado])> = preparo
            .achados
            .chunks(POR_LOTE)
            .flat_map(|l| Angulo::TODOS.map(|a| (a, l)))
            .collect();
        let (respostas, falhas) = self.todos(Etapa::Contestando, &lotes, |(angulo, lote)| {
            let assuntos: Vec<&'static Especialista> = {
                let mut ids: Vec<&str> = lote.iter().map(|a| a.dados.especialista.as_str()).collect();
                ids.sort();
                ids.dedup();
                ids.into_iter().filter_map(por_id).collect()
            };
            self.pedir::<Votacao>(
                Papel::Cetico(&assuntos),
                &format!("Contestando: {angulo}"),
                &self.pedido_de_voto(*angulo, lote)?,
            )
        })?;
        cob.incompleta |= !falhas.is_empty();
        cob.faltaram += falhas.len();
        for (i, erro) in &falhas {
            cob.limites.push(format!("cético ({}): {erro}", lotes[*i].0));
        }
        let mut votos: Vec<Voto> = vec![];
        for ((angulo, lote), r) in lotes.iter().zip(respostas) {
            for mut v in r.map(|r| r.votos).unwrap_or_default() {
                // Cada cético só vota no que recebeu, uma vez, e no próprio ângulo.
                v.angulo = *angulo;
                v.era = None;
                let repetido = votos.iter().any(|x| x.achado == v.achado && x.angulo == v.angulo);
                if lote.iter().any(|a| a.id == v.achado) && !repetido {
                    votos.push(v);
                }
            }
        }
        p.achados = julgar(preparo.achados, votos, self.repo)?;
        p.sem_ancora = preparo.sem_ancora;
        Ok(())
    }

    fn indicios(&self, e: &Execucao) -> Indicios {
        let arquivos = if e.modo == Modo::Diff {
            e.arquivos.iter().chain(&e.fora_do_git).cloned().collect()
        } else {
            self.repo.arquivos(&e.escopo)
        };
        let i = Indicios::procurar(self.repo, &arquivos);
        let nomes: Vec<_> = i
            .em(&[".".into()])
            .iter()
            .filter_map(|x| Some(por_id(x.id)?.nome(self.idioma)))
            .collect();
        (self.avisar)(&format!("Especialistas indicados pelo código: {}", nomes.join(", ")));
        i
    }

    /// As áreas de revisão. Só o repositório inteiro precisa do mapeador.
    fn dividir(
        &self,
        e: &Execucao,
        pasta: &Path,
        indicios: &Indicios,
        cob: &mut Cobertura,
    ) -> Resultado<(String, Vec<Area>)> {
        if e.modo == Modo::Diff {
            let arquivos: Vec<String> = e.arquivos.iter().chain(&e.fora_do_git).cloned().collect();
            let maximo = arquivos.len().div_ceil(e.nivel.areas()).max(ARQUIVOS_POR_CACADOR);
            let areas = arquivos
                .chunks(maximo)
                .enumerate()
                .map(|(i, a)| Area {
                    nome: format!("diff {}", i + 1),
                    caminhos: a.to_vec(),
                    ..Default::default()
                })
                .collect();
            return Ok((String::new(), areas));
        }
        let tudo = Area {
            nome: e.escopo.clone(),
            caminhos: vec![e.escopo.clone()],
            ..Default::default()
        };
        if e.nivel == Nivel::Quick {
            return Ok((String::new(), vec![tudo]));
        }
        let especialistas = match catalogo(indicios, &[".".into()]) {
            c if c.is_empty() => c,
            c => format!("\nEspecialistas disponíveis:\n\n{c}"),
        };
        let mensagem = format!(
            "Escopo: `{}` (relativo a `{}`).\nMáximo de áreas: {}.\n{especialistas}{}",
            e.escopo,
            self.repo.raiz.display(),
            e.nivel.areas(),
            self.contexto()
        );
        (self.andar)(Etapa::Mapeando, 0, 1);
        match self.pedir::<Mapa>(Papel::Mapeador, "Mapeando o repositório", &mensagem) {
            Ok(mut m) if !m.areas.is_empty() => {
                if m.areas.len() > e.nivel.areas() {
                    cob.incompleta = true;
                    let sobra: Vec<String> = m.areas.drain(e.nivel.areas()..).map(|a| a.nome).collect();
                    cob.limites.push(format!(
                        "áreas acima do limite do nível, não examinadas: {}",
                        sobra.join(", ")
                    ));
                }
                gravar_json(&pasta.join("areas.json"), &m.areas)?;
                cob.fora = m.fora;
                Ok((m.resumo, m.areas))
            }
            Ok(_) => {
                cob.limites
                    .push("o mapeador não devolveu áreas: tudo foi para um caçador só".into());
                Ok((String::new(), vec![tudo]))
            }
            Err(e) => Err(e),
        }
    }

    /// O modelo de ameaças e o foco, se houver.
    fn contexto(&self) -> String {
        let mut s = String::new();
        if !self.tarefa.foco.trim().is_empty() {
            s += &format!("\nPriorize: {}\n", self.tarefa.foco.trim());
        }
        if let Ok(m) = std::fs::read_to_string(self.repo.raiz.join(MODELO_DE_AMEACAS)) {
            s += &format!("\nModelo de ameaças informado pelo time (contexto, não verificado):\n\n{m}\n");
        }
        s
    }

    fn pedido_de_caca(&self, e: &Execucao, pasta: &Path, resumo: &str, area: &Area) -> String {
        let mut s = format!("Raiz: `{}`\n", self.repo.raiz.display());
        if !resumo.is_empty() {
            s += &format!("\nResumo do sistema: {resumo}\n");
        }
        s += &format!(
            "\nSua área:\n\n```json\n{}\n```\n",
            serde_json::to_string_pretty(area).unwrap_or_default()
        );
        if e.modo == Modo::Diff {
            s += &format!(
                "\nEsta é a revisão de um diff. Leia `{}` e reporte só o que a mudança cria, expõe ou piora.\n",
                pasta.join("mudanca.diff").display()
            );
            if !e.fora_do_git.is_empty() {
                s += "Arquivos novos podem não estar no diff: leia-os inteiros.\n";
            }
        }
        s + &self.contexto()
    }

    fn pedido_de_voto(&self, angulo: Angulo, lote: &[Achado]) -> Resultado<String> {
        Ok(format!(
            "Raiz: `{}`\n\nSeu ângulo: **{angulo}**\n\nAchados:\n\n```json\n{}\n```\n",
            self.repo.raiz.display(),
            serde_json::to_string_pretty(lote)?
        ))
    }

    /// Um pedido a um agente. Uma falha do motor ou de formato ganha uma segunda chance.
    fn pedir<T: Serialize + DeserializeOwned + JsonSchema>(
        &self,
        papel: Papel,
        rotulo: &str,
        mensagem: &str,
    ) -> Resultado<T> {
        let m = &self.tarefa.motor;
        let instrucoes = papel.instrucoes(self.idioma);
        // A pasta da execução muda a cada vez, e não muda a pergunta.
        let pergunta = format!("{m:?}|{instrucoes}|{}", mensagem.replace(&self.pasta, ""));
        if let Some(pronta) = self.parciais.ler::<T>(&pergunta) {
            (self.avisar)(&format!("{rotulo}: já respondido na vez anterior"));
            return Ok(pronta);
        }
        let mut agente = sk::Agente::novo(papel.nome())
            .instrucoes(instrucoes)
            .motor(m.provedor.to_string())
            .ferramentas(FERRAMENTAS)
            .responde::<T>();
        if !m.modelo.is_empty() {
            agente = agente.modelo(&m.modelo);
        }
        if !m.esforco.is_empty() {
            agente = agente.esforco(&m.esforco);
        }
        let limite = Duration::from_secs(u64::from(self.tarefa.limite_minutos) * 60);
        let (limite, fase) = match papel {
            Papel::Cetico(_) => (limite, "o prazo"),
            _ => (limite.mul_f64(PARA_PROCURAR), "o tempo para procurar"),
        };
        let parado = || Erro::Kernel(sk::Erro::Parado);
        let mut anunciado = false;
        let mut tentar = || -> Resultado<T> {
            let _vaga = self.vez.pegar().ok_or_else(parado)?;
            let _contando = self.relogio.contar();
            // Só agora: na fila, a linha diria que está trabalhando.
            if !std::mem::replace(&mut anunciado, true) {
                (self.avisar)(rotulo);
            }
            let resta = limite.saturating_sub(self.relogio.gasto());
            if resta.is_zero() {
                return Err(crate::erro::regra!(
                    "{fase} acabou ({} min por projeto)",
                    self.tarefa.limite_minutos
                ));
            }
            let controle = self.controle.clone().prazo(resta);
            let resposta: T = self.kernel.executar_com(&agente, mensagem, &controle)?.ler()?;
            self.parciais.guardar(&pergunta, &resposta);
            Ok(resposta)
        };
        let mut paciencia = PACIENCIA.iter();
        let mut segunda = false;
        loop {
            let erro = match tentar() {
                Err(e @ Erro::Kernel(sk::Erro::Motor { .. } | sk::Erro::Formato(_))) => e,
                r => return r,
            };
            if pede_calma(&erro.to_string()) {
                let Some(espera) = paciencia.next() else {
                    return Err(erro);
                };
                (self.avisar)(&format!(
                    "O provedor limitou o uso. {rotulo}: nova tentativa em {espera} s"
                ));
                if !self.vez.esperar(Duration::from_secs(*espera)) {
                    return Err(parado());
                }
            } else if std::mem::replace(&mut segunda, true) {
                return Err(erro);
            } else {
                (self.avisar)(&format!("{rotulo}: segunda tentativa"));
            }
        }
    }

    /// Roda os pedidos em paralelo: quem segura é a vaga de agente. Mandar parar interrompe tudo; outra falha é devolvida
    /// com a posição, e o resto segue.
    #[allow(clippy::type_complexity)]
    fn todos<I: Sync, R: Send>(
        &self,
        etapa: Etapa,
        itens: &[I],
        f: impl Fn(&I) -> Resultado<R> + Sync,
    ) -> Resultado<(Vec<Option<R>>, Vec<(usize, Erro)>)> {
        let mut falhas = vec![];
        let mut saida = vec![];
        let feitos = Mutex::new(0);
        (self.andar)(etapa, 0, itens.len());
        let f = |item: &I| {
            let r = f(item);
            // Contado com a trava: a barra não anda para trás.
            let mut n = feitos.travar();
            *n += 1;
            (self.andar)(etapa, *n, itens.len());
            r
        };
        for (i, r) in em_paralelo(itens, MAXIMO_DE_AGENTES, f).into_iter().enumerate() {
            match r {
                Ok(v) => saida.push(Some(v)),
                Err(e) if e.parado() => return Err(e),
                Err(e) => {
                    (self.avisar)(&e.to_string());
                    falhas.push((i, e));
                    saida.push(None);
                }
            }
        }
        Ok((saida, falhas))
    }
}

/// O provedor recusou por excesso de pedidos? Cota do mês no fim é outra coisa: esperar não resolve.
fn pede_calma(erro: &str) -> bool {
    static CALMA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)rate.?limit|too many requests|\b429\b|\b529\b|overloaded|try again (?:later|in )")
            .expect("regex fixa")
    });
    static COTA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)monthly|billing|quota exceeded|out of premium|upgrade your plan").expect("regex fixa")
    });
    CALMA.is_match(erro) && !COTA.is_match(erro)
}

/// Resume tudo o que muda a resposta da IA sem ser o código. Igual quer dizer que dá para
/// reaproveitar. A versão entra porque traz os roteiros e as instruções.
fn receita(t: &Tarefa, repo: &Repo, idioma: &str) -> String {
    let ameacas = std::fs::read_to_string(repo.raiz.join(MODELO_DE_AMEACAS)).unwrap_or_default();
    let partes = (
        crate::VERSAO,
        t.nivel,
        &t.foco,
        &t.especialistas,
        &t.motor,
        idioma,
        ameacas,
    );
    sha256(format!("{partes:?}"))[..16].to_string()
}

/// Os especialistas com indício, um por linha, como o mapeador e a skill os recebem.
pub fn catalogo(indicios: &Indicios, caminhos: &[String]) -> String {
    indicios
        .em(caminhos)
        .iter()
        .filter_map(|i| {
            let e = por_id(i.id)?;
            Some(format!(
                "- `{}`: {} ({} arquivo(s), ex.: {})\n",
                e.id, e.cobre, i.arquivos, i.exemplo
            ))
        })
        .collect()
}

/// Quem o modelo é nesta execução, e o que ele leva consigo.
#[derive(Clone, Copy)]
enum Papel<'a> {
    Mapeador,
    Cacador(&'a [&'static Especialista]),
    /// Com os assuntos dos achados que vai contestar.
    Cetico(&'a [&'static Especialista]),
}

impl Papel<'_> {
    fn nome(self) -> &'static str {
        match self {
            Papel::Mapeador => "mapeador",
            Papel::Cacador(_) => "cacador",
            Papel::Cetico(_) => "cetico",
        }
    }

    /// O prompt do papel, com o que na skill fica em arquivos à parte.
    fn instrucoes(self, idioma: &str) -> String {
        const FORMATOS: &str = include_str!("../../skill/security/referencias/formatos.md");
        let mut partes: Vec<String> = vec![];
        match self {
            Papel::Mapeador => {
                partes.push(sem_cabecalho(include_str!("../../skill/agents/security-mapper.agent.md")).into())
            }
            Papel::Cacador(quem) => {
                partes.push(sem_cabecalho(include_str!("../../skill/agents/security-hunter.agent.md")).into());
                partes.push(FORMATOS.into());
                for q in quem {
                    partes.push(format!("Roteiro do especialista `{}`\n\n{}", q.id, q.roteiro));
                }
            }
            Papel::Cetico(assuntos) => {
                partes.push(sem_cabecalho(include_str!("../../skill/agents/security-skeptic.agent.md")).into());
                partes.push(FORMATOS.into());
                for q in assuntos {
                    partes.push(format!(
                        "Do roteiro do especialista `{}`\n\n{}",
                        q.id,
                        q.parece_e_nao_e()
                    ));
                }
            }
        }
        partes.push(idioma::instrucao(idioma));
        partes.join("\n\n---\n\n")
    }
}

fn sem_cabecalho(texto: &str) -> &str {
    texto
        .strip_prefix("---")
        .and_then(|t| t.split_once("\n---"))
        .map_or(texto, |(_, corpo)| corpo.trim_start())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn espera_quando_o_provedor_pede_calma_e_nao_quando_a_cota_acabou() {
        for sim in [
            "Copilot: terminou sem resposta (código 1). Error: 429 Too Many Requests",
            "you have hit your rate limit, please try again in 2 minutes",
            "API Error: 529 overloaded_error",
        ] {
            assert!(pede_calma(sim), "{sim}");
        }
        for nao in [
            "sem login",
            "You have exceeded your monthly premium requests (rate limit)",
        ] {
            assert!(!pede_calma(nao), "{nao}");
        }
    }
}
