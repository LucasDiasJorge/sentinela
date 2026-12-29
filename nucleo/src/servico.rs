//! O agendador: relógio, fila de um por vez e histórico. O app só mostra.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Local};
use semantic_kernel_rs::Controle;
use serde::{Deserialize, Serialize};

use crate::agenda::{Agenda, Avisar, Config, Tarefa};
use crate::comparacao::Resumo;
use crate::dependencias::Fonte;
use crate::erro::{regra, Resultado};
use crate::idioma;
use crate::repo::{gravar_json, ler_json, sha256};
use crate::varredura::{varrer, Fabrica, Gasto};

/// Quantos jobs ficam no histórico.
const MAXIMO_DE_JOBS: usize = 500;
/// Quantas linhas do log ficam em cada job.
const MAXIMO_DO_LOG: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Estado {
    Fila,
    Rodando,
    Concluido,
    Falhou,
    Parado,
    /// O app fechou no meio.
    Interrompido,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub agenda: String,
    /// Igual nos jobs disparados juntos por um agendamento com vários projetos.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lote: String,
    pub nome: String,
    /// Disparado pelo relógio, e não pelo botão.
    pub agendado: bool,
    pub tarefa: Tarefa,
    pub estado: Estado,
    pub criado: DateTime<Local>,
    pub inicio: Option<DateTime<Local>>,
    pub fim: Option<DateTime<Local>>,
    pub erro: Option<String>,
    pub resumo: Option<Resumo>,
    pub gasto: Gasto,
    pub relatorio: Option<PathBuf>,
    pub log: Vec<String>,
}

/// O que contar ao usuário quando um job acaba.
#[derive(Clone, Debug)]
pub struct Aviso {
    pub job: Job,
    /// Num lote, só o último job avisa, e por todos.
    pub mostrar: bool,
    pub projetos: usize,
    /// A soma dos que terminaram.
    pub resumo: Resumo,
    /// O nome da pasta de cada um que falhou.
    pub falharam: Vec<String>,
}

impl Job {
    fn ativo(&self) -> bool {
        matches!(self.estado, Estado::Fila | Estado::Rodando)
    }

    /// `id` é o do job ou o do lote dele.
    fn e(&self, id: &str) -> bool {
        self.id == id || (!self.lote.is_empty() && self.lote == id)
    }

    pub fn projeto(&self) -> String {
        let nome = self.tarefa.pasta.file_name();
        nome.map_or_else(
            || self.tarefa.pasta.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }
}

struct Dentro {
    config: Config,
    jobs: Vec<Job>,
    fila: VecDeque<String>,
    atual: Option<(String, Controle)>,
}

pub struct Servico {
    dados: PathBuf,
    dentro: Mutex<Dentro>,
    fabrica: Box<Fabrica>,
    fonte: Box<dyn Fonte + Send>,
    /// Chamado quando algo muda: a tela se atualiza.
    ao_mudar: Box<dyn Fn() + Send + Sync>,
}

impl Servico {
    pub fn abrir(
        dados: PathBuf,
        fabrica: Box<Fabrica>,
        fonte: Box<dyn Fonte + Send>,
        ao_mudar: Box<dyn Fn() + Send + Sync>,
    ) -> Resultado<Self> {
        let config = Config::ler(&dados)?;
        let mut jobs: Vec<Job> = std::fs::read_dir(dados.join("jobs"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|i| i.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            // Um arquivo estragado não impede o app de abrir.
            .filter_map(|p| ler_json(&p).ok())
            .collect();
        jobs.sort_by_key(|j| std::cmp::Reverse(j.criado));
        let s = Self {
            dados,
            fabrica,
            fonte,
            ao_mudar,
            dentro: Mutex::new(Dentro {
                config,
                jobs: vec![],
                fila: VecDeque::new(),
                atual: None,
            }),
        };
        for j in &mut jobs {
            if j.ativo() {
                j.estado = Estado::Interrompido;
                j.fim = j.fim.or(Some(Local::now()));
                s.gravar_job(j)?;
            }
        }
        s.dentro.lock().unwrap().jobs = jobs;
        Ok(s)
    }

    pub fn config(&self) -> Config {
        self.dentro.lock().unwrap().config.clone()
    }

    pub fn idioma(&self) -> String {
        idioma::resolver(Some(&self.config().idioma))
    }

    /// Do mais novo para o mais velho.
    pub fn jobs(&self) -> Vec<Job> {
        self.dentro.lock().unwrap().jobs.clone()
    }

    pub fn job(&self, id: &str) -> Resultado<Job> {
        let d = self.dentro.lock().unwrap();
        d.jobs
            .iter()
            .find(|j| j.id == id)
            .cloned()
            .ok_or_else(|| regra!("esse job não existe mais"))
    }

    /// Os jobs de um lote, na ordem em que rodam. Vazio se não for um lote.
    pub fn lote(&self, id: &str) -> Vec<Job> {
        let d = self.dentro.lock().unwrap();
        let do_lote = |j: &&Job| !j.lote.is_empty() && j.lote == id;
        d.jobs.iter().rev().filter(do_lote).cloned().collect()
    }

    pub fn mudar_config(&self, f: impl FnOnce(&mut Config) -> Resultado<()>) -> Resultado<Config> {
        let nova = {
            let mut d = self.dentro.lock().unwrap();
            let mut nova = d.config.clone();
            f(&mut nova)?;
            nova.gravar(&self.dados)?;
            d.config = nova.clone();
            nova
        };
        (self.ao_mudar)();
        Ok(nova)
    }

    pub fn salvar_agenda(&self, mut a: Agenda) -> Resultado<Config> {
        a.sem_repetidos();
        a.conferir()?;
        a.nome = a.nome.trim().to_string();
        // Mudar o horário não dispara o que já passou.
        a.atendida = Local::now();
        self.mudar_config(|c| {
            if a.id.is_empty() {
                a.id = novo_id(&a.nome);
                c.agendas.push(a);
            } else {
                let velha = c
                    .agendas
                    .iter_mut()
                    .find(|x| x.id == a.id)
                    .ok_or_else(|| regra!("esse agendamento não existe mais"))?;
                *velha = a;
            }
            Ok(())
        })
    }

    pub fn remover_agenda(&self, id: &str) -> Resultado<Config> {
        self.mudar_config(|c| {
            c.agendas.retain(|a| a.id != id);
            Ok(())
        })
    }

    pub fn pausar(&self, pausado: bool) -> Resultado<Config> {
        self.mudar_config(|c| {
            c.pausado = pausado;
            // Ao voltar, não dispara de uma vez o que venceu durante a pausa.
            c.agendas.iter_mut().for_each(|a| a.atendida = Local::now());
            Ok(())
        })
    }

    /// Põe na fila agora. O mesmo agendamento não entra duas vezes.
    pub fn rodar_agora(&self, agenda: &str) -> Resultado<String> {
        let a = self
            .config()
            .agendas
            .into_iter()
            .find(|a| a.id == agenda)
            .ok_or_else(|| regra!("esse agendamento não existe mais"))?;
        self.enfileirar(&a, false)?
            .ok_or_else(|| regra!("\"{}\" já está na fila ou rodando", a.nome))
    }

    /// Um job por projeto. Devolve o id do primeiro.
    fn enfileirar(&self, a: &Agenda, agendado: bool) -> Resultado<Option<String>> {
        let tarefas = a.tarefas();
        let lote = if tarefas.len() > 1 {
            novo_id(&format!("lote {}", a.id))
        } else {
            String::new()
        };
        let jobs: Vec<Job> = tarefas
            .into_iter()
            .map(|tarefa| Job {
                id: novo_id(&format!("{} {}", a.id, tarefa.pasta.display())),
                agenda: a.id.clone(),
                lote: lote.clone(),
                nome: a.nome.clone(),
                agendado,
                tarefa,
                estado: Estado::Fila,
                criado: Local::now(),
                inicio: None,
                fim: None,
                erro: None,
                resumo: None,
                gasto: Gasto::default(),
                relatorio: None,
                log: vec![],
            })
            .collect();
        {
            let mut d = self.dentro.lock().unwrap();
            if d.jobs.iter().any(|j| j.agenda == a.id && j.ativo()) {
                return Ok(None);
            }
            for job in &jobs {
                self.gravar_job(job)?;
                d.fila.push_back(job.id.clone());
                d.jobs.insert(0, job.clone());
            }
            while d.jobs.len() > MAXIMO_DE_JOBS {
                if let Some(velho) = d.jobs.pop() {
                    let _ = std::fs::remove_file(self.arquivo_do_job(&velho.id));
                }
            }
        }
        (self.ao_mudar)();
        Ok(jobs.into_iter().next().map(|j| j.id))
    }

    /// Confere o relógio: põe na fila o que venceu.
    pub fn conferir_relogio(&self, agora: DateTime<Local>) -> Resultado<usize> {
        let c = self.config();
        if c.pausado {
            return Ok(0);
        }
        let vencidas: Vec<_> = c
            .agendas
            .iter()
            .filter_map(|a| Some((a.clone(), a.vencida(agora)?)))
            .collect();
        for (a, quando) in &vencidas {
            // Marca antes de enfileirar: uma falha não vira um laço.
            self.mudar_config(|c| {
                if let Some(x) = c.agendas.iter_mut().find(|x| x.id == a.id) {
                    x.atendida = *quando;
                }
                Ok(())
            })?;
            self.enfileirar(a, true)?;
        }
        Ok(vencidas.len())
    }

    /// Dá para reiniciar o app agora? Nada na fila e nenhum horário nos próximos minutos.
    pub fn livre(&self, agora: DateTime<Local>) -> bool {
        let d = self.dentro.lock().unwrap();
        let ocupado = d.jobs.iter().any(Job::ativo);
        let logo = agora + chrono::Duration::minutes(3);
        let vem_ai = d
            .config
            .agendas
            .iter()
            .any(|a| a.ativa && (a.vencida(agora).is_some() || a.proxima(agora).is_some_and(|p| p <= logo)));
        !ocupado && (d.config.pausado || !vem_ai)
    }

    /// Para um job ou o lote inteiro: o que roda é interrompido, e o que espera sai da fila.
    pub fn parar(&self, id: &str) {
        {
            let mut guarda = self.dentro.lock().unwrap();
            let d = &mut *guarda;
            for j in d.jobs.iter_mut().filter(|j| j.e(id) && j.ativo()) {
                match &d.atual {
                    Some((atual, c)) if *atual == j.id => c.parar(),
                    _ => {
                        d.fila.retain(|f| *f != j.id);
                        j.estado = Estado::Parado;
                        j.fim = Some(Local::now());
                        let _ = self.gravar_job(j);
                    }
                }
            }
        }
        (self.ao_mudar)();
    }

    /// Para o que roda e esvazia a fila: o app vai fechar.
    pub fn encerrar(&self) {
        let ids: Vec<String> = {
            let d = self.dentro.lock().unwrap();
            d.fila
                .iter()
                .cloned()
                .chain(d.atual.iter().map(|(i, _)| i.clone()))
                .collect()
        };
        ids.iter().for_each(|i| self.parar(i));
    }

    /// Apaga do histórico um job ou o lote inteiro. Os relatórios ficam nos repositórios.
    pub fn apagar_job(&self, id: &str) -> Resultado<()> {
        {
            let mut d = self.dentro.lock().unwrap();
            if d.jobs.iter().any(|j| j.e(id) && j.ativo()) {
                return Err(regra!("pare o job antes de apagar"));
            }
            for j in d.jobs.iter().filter(|j| j.e(id)) {
                std::fs::remove_file(self.arquivo_do_job(&j.id))?;
            }
            let era_lote = d.jobs.iter().any(|j| j.id != id && j.e(id));
            d.jobs.retain(|j| !j.e(id));
            if era_lote {
                let _ = std::fs::remove_file(self.arquivo_do_lote(id));
            }
        }
        (self.ao_mudar)();
        Ok(())
    }

    /// Onde fica o HTML que reúne os projetos de um lote.
    pub fn arquivo_do_lote(&self, id: &str) -> PathBuf {
        self.dados.join("reunidos").join(format!("{id}.html"))
    }

    /// Roda o próximo da fila até o fim. `None` se ela está vazia.
    pub fn trabalhar(self: &Arc<Self>) -> Option<Aviso> {
        let (job, controle) = {
            let mut d = self.dentro.lock().unwrap();
            let id = d.fila.pop_front()?;
            let controle = Controle::novo().ao_progresso({
                let (s, id) = (Arc::downgrade(self), id.clone());
                move |linha| {
                    if let Some(s) = s.upgrade() {
                        s.registrar(&id, linha);
                    }
                }
            });
            d.atual = Some((id.clone(), controle.clone()));
            let j = d.jobs.iter_mut().find(|j| j.id == id)?;
            j.estado = Estado::Rodando;
            j.inicio = Some(Local::now());
            let _ = self.gravar_job(j);
            (j.clone(), controle)
        };
        (self.ao_mudar)();

        // Um pânico numa varredura não pode derrubar o agendador.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let avisar = |l: &str| self.registrar(&job.id, l);
            varrer(
                &job.tarefa,
                &self.idioma(),
                &self.fabrica,
                self.fonte.as_ref(),
                &controle,
                &avisar,
            )
        }))
        .unwrap_or_else(|_| Err(regra!("erro interno na varredura")));

        let pronto = {
            let mut d = self.dentro.lock().unwrap();
            d.atual = None;
            let j = d.jobs.iter_mut().find(|j| j.id == job.id)?;
            j.fim = Some(Local::now());
            match r {
                Ok(s) => {
                    j.estado = Estado::Concluido;
                    j.resumo = Some(s.produto.resumo());
                    j.gasto = s.gasto;
                    j.relatorio = Some(s.relatorio);
                }
                Err(e) if e.parado() => j.estado = Estado::Parado,
                Err(e) => {
                    j.estado = Estado::Falhou;
                    j.erro = Some(e.to_string());
                }
            }
            let _ = self.gravar_job(j);
            j.clone()
        };
        (self.ao_mudar)();
        Some(self.aviso(pronto))
    }

    fn aviso(&self, job: Job) -> Aviso {
        let mut jobs = self.lote(&job.lote);
        if jobs.is_empty() {
            jobs.push(job.clone());
        }
        let com = |e: Estado| jobs.iter().filter(move |j| j.estado == e);
        let resumo: Resumo = com(Estado::Concluido).filter_map(|j| j.resumo).sum();
        let falharam: Vec<String> = com(Estado::Falhou).map(Job::projeto).collect();
        let acabou = !jobs.iter().any(Job::ativo) && jobs.iter().any(|j| j.estado != Estado::Parado);
        let mostrar = acabou
            && match self.config().avisar {
                Avisar::Nunca => false,
                Avisar::Sempre => true,
                Avisar::Novos => resumo.novos > 0 || !falharam.is_empty(),
            };
        Aviso {
            job,
            mostrar,
            projetos: jobs.len(),
            resumo,
            falharam,
        }
    }

    fn registrar(&self, id: &str, linha: &str) {
        {
            let mut d = self.dentro.lock().unwrap();
            let Some(j) = d.jobs.iter_mut().find(|j| j.id == id) else {
                return;
            };
            j.log.push(format!("{} {linha}", Local::now().format("%H:%M:%S")));
            if j.log.len() > MAXIMO_DO_LOG {
                j.log.remove(0);
            }
        }
        (self.ao_mudar)();
    }

    fn arquivo_do_job(&self, id: &str) -> PathBuf {
        self.dados.join("jobs").join(format!("{id}.json"))
    }

    fn gravar_job(&self, j: &Job) -> Resultado<()> {
        gravar_json(&self.arquivo_do_job(&j.id), j)
    }
}

fn novo_id(semente: &str) -> String {
    let agora = Local::now();
    let hash = sha256(format!("{semente}{}", agora.timestamp_nanos_opt().unwrap_or_default()));
    format!("{}-{}", agora.format("%Y%m%d%H%M%S"), &hash[..6])
}
