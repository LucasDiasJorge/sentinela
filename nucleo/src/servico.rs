//! O agendador: relógio, fila e histórico. O app só mostra.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use semantic_kernel_rs::Controle;
use serde::{Deserialize, Serialize};

use crate::agenda::{Agenda, Avisar, Config, Tarefa};
use crate::andamento::{Andamento, Recado};
use crate::comparacao::Resumo;
use crate::copias::Copias;
use crate::dependencias::Fonte;
use crate::diario;
use crate::erro::{regra, Resultado, Travar};
use crate::idioma;
use crate::repo::{gravar_json, ler_json, sha256};
use crate::ritmo::{Vagas, Vez};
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
    /// Só enquanto roda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub andamento: Option<Andamento>,
    /// Algum agente não respondeu, por prazo ou falha. O relatório vale para o que foi visto.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incompleto: bool,
    pub relatorio: Option<PathBuf>,
    /// A pasta de Downloads com a cópia do relatório.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copia: Option<PathBuf>,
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
    pub(crate) fn ativo(&self) -> bool {
        matches!(self.estado, Estado::Fila | Estado::Rodando)
    }

    /// `id` é o do job ou o do lote dele.
    fn e(&self, id: &str) -> bool {
        self.id == id || (!self.lote.is_empty() && self.lote == id)
    }

    /// Uma cópia só com a última linha do log, que basta para mostrar o andamento. O histórico
    /// inteiro com os logs pesa megabytes, e a tela e a bandeja o pedem várias vezes por segundo.
    fn leve(&self) -> Self {
        Self {
            id: self.id.clone(),
            agenda: self.agenda.clone(),
            lote: self.lote.clone(),
            nome: self.nome.clone(),
            tarefa: self.tarefa.clone(),
            erro: self.erro.clone(),
            relatorio: self.relatorio.clone(),
            copia: self.copia.clone(),
            log: self.log.last().cloned().into_iter().collect(),
            ..*self
        }
    }

    /// Terminou com tudo respondido?
    pub fn completo(&self) -> bool {
        self.estado == Estado::Concluido && !self.incompleto
    }

    /// De 0 a 1. O que acabou, bem ou mal, não tem mais o que andar.
    fn parte(&self) -> f64 {
        match (self.ativo(), self.andamento) {
            (false, _) => 1.0,
            (true, a) => a.map_or(0.0, |a| a.parte),
        }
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
    /// O que roda agora, com o que é preciso para parar cada um.
    atuais: Vec<(String, Controle, Vez)>,
}

pub struct Servico {
    dados: PathBuf,
    dentro: Mutex<Dentro>,
    vagas: Arc<Vagas>,
    fabrica: Box<Fabrica>,
    fonte: Box<dyn Fonte + Send>,
    /// Onde ficam as cópias dos relatórios. Sem isto, não há cópia.
    pub(crate) copias: Option<Copias>,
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
            vagas: Vagas::novas(config.ritmo.agentes),
            dados,
            fabrica,
            fonte,
            copias: None,
            ao_mudar,
            dentro: Mutex::new(Dentro {
                config,
                jobs: vec![],
                fila: VecDeque::new(),
                atuais: vec![],
            }),
        };
        for j in &mut jobs {
            if j.ativo() {
                j.estado = Estado::Interrompido;
                j.fim = j.fim.or(Some(Local::now()));
                s.gravar_job(j)?;
            }
        }
        s.dentro.travar().jobs = jobs;
        Ok(s)
    }

    /// Passa a guardar uma cópia de cada relatório em `raiz`.
    pub fn com_copias(mut self, raiz: PathBuf) -> Self {
        self.copias = Some(Copias::em(raiz));
        self
    }

    pub(crate) fn guardar_copia(&self, id: &str, pasta: &Path) -> Resultado<()> {
        let mut d = self.dentro.travar();
        let Some(j) = d.jobs.iter_mut().find(|j| j.id == id) else {
            return Ok(());
        };
        j.copia = Some(pasta.into());
        self.gravar_job(j)
    }

    pub fn config(&self) -> Config {
        self.dentro.travar().config.clone()
    }

    pub fn idioma(&self) -> String {
        idioma::resolver(Some(&self.config().idioma))
    }

    /// Do mais novo para o mais velho.
    pub fn jobs(&self) -> Vec<Job> {
        self.dentro.travar().jobs.iter().map(Job::leve).collect()
    }

    pub fn job(&self, id: &str) -> Resultado<Job> {
        let d = self.dentro.travar();
        d.jobs
            .iter()
            .find(|j| j.id == id)
            .cloned()
            .ok_or_else(|| regra!("esse job não existe mais"))
    }

    /// Os jobs de um lote, na ordem em que rodam. Vazio se não for um lote.
    pub fn lote(&self, id: &str) -> Vec<Job> {
        let d = self.dentro.travar();
        let do_lote = |j: &&Job| !j.lote.is_empty() && j.lote == id;
        d.jobs.iter().rev().filter(do_lote).map(Job::leve).collect()
    }

    pub fn mudar_config(&self, f: impl FnOnce(&mut Config) -> Resultado<()>) -> Resultado<Config> {
        let nova = {
            let mut d = self.dentro.travar();
            let mut nova = d.config.clone();
            f(&mut nova)?;
            nova.gravar(&self.dados)?;
            d.config = nova.clone();
            nova
        };
        self.vagas.mudar(nova.ritmo.agentes);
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
        let mut tarefas = a.tarefas();
        // Quem clica em Rodar agora quer uma análise nova.
        tarefas.iter_mut().for_each(|t| t.reaproveitar &= agendado);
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
                andamento: None,
                incompleto: false,
                relatorio: None,
                copia: None,
                log: vec![],
            })
            .collect();
        {
            let mut d = self.dentro.travar();
            if d.jobs.iter().any(|j| j.agenda == a.id && j.ativo()) {
                return Ok(None);
            }
            for job in &jobs {
                self.gravar_job(job)?;
                d.fila.push_back(job.id.clone());
                d.jobs.insert(0, job.clone());
            }
            while d.jobs.len() > MAXIMO_DE_JOBS && d.jobs.last().is_some_and(|j| !j.ativo()) {
                let Some(velho) = d.jobs.pop() else { break };
                let _ = std::fs::remove_file(self.arquivo_do_job(&velho.id));
                if !velho.lote.is_empty() && !d.jobs.iter().any(|j| j.lote == velho.lote) {
                    let _ = std::fs::remove_file(self.arquivo_do_lote(&velho.lote));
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
        let d = self.dentro.travar();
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
            let mut guarda = self.dentro.travar();
            let d = &mut *guarda;
            for j in d.jobs.iter_mut().filter(|j| j.e(id) && j.ativo()) {
                match d.atuais.iter().find(|(id, ..)| *id == j.id) {
                    Some((_, controle, vez)) => {
                        controle.parar();
                        vez.parar();
                    }
                    None => {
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

    /// Para o que roda, esvazia a fila e espera os agentes saírem: o app vai fechar. Sem esperar,
    /// eles seguiriam sozinhos, gastando o plano sem ninguém para ler a resposta.
    pub fn encerrar(&self, espera: Duration) {
        let ids: Vec<String> = {
            let d = self.dentro.travar();
            d.fila
                .iter()
                .cloned()
                .chain(d.atuais.iter().map(|(i, ..)| i.clone()))
                .collect()
        };
        ids.iter().for_each(|i| self.parar(i));
        let fim = Instant::now() + espera;
        while !self.dentro.travar().atuais.is_empty() && Instant::now() < fim {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Apaga do histórico um job ou o lote inteiro. Os relatórios ficam nos repositórios.
    pub fn apagar_job(&self, id: &str) -> Resultado<()> {
        {
            let mut d = self.dentro.travar();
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

    /// Volta para a fila o que não terminou, de um job ou do lote inteiro, com a configuração
    /// que o agendamento tem agora: quem muda o nível para ir mais rápido quer que ele valha.
    pub fn retomar(&self, id: &str) -> Resultado<usize> {
        let quantos = {
            let mut guarda = self.dentro.travar();
            let d = &mut *guarda;
            let agenda = d.jobs.iter().find(|j| j.e(id)).map(|j| j.agenda.clone());
            if d.jobs.iter().any(|j| Some(&j.agenda) == agenda.as_ref() && j.ativo()) {
                return Err(regra!("esse agendamento já está na fila ou rodando"));
            }
            let agora = d
                .config
                .agendas
                .iter()
                .find(|a| Some(&a.id) == agenda.as_ref())
                .map(|a| a.tarefa.clone());
            let mut quantos = 0;
            // Do mais velho para o mais novo: a ordem em que rodariam.
            for j in d.jobs.iter_mut().rev() {
                if !j.e(id) || j.completo() {
                    continue;
                }
                if let Some(t) = &agora {
                    j.tarefa = Tarefa {
                        pasta: j.tarefa.pasta.clone(),
                        reaproveitar: false,
                        continuar: true,
                        ..t.clone()
                    };
                }
                j.tarefa.continuar = true;
                j.estado = Estado::Fila;
                (j.inicio, j.fim, j.erro) = (None, None, None);
                j.log.clear();
                self.gravar_job(j)?;
                d.fila.push_back(j.id.clone());
                quantos += 1;
            }
            quantos
        };
        (self.ao_mudar)();
        Ok(quantos)
    }

    /// Roda o próximo da fila até o fim. `None` se não há o que rodar, ou se já há projetos
    /// demais rodando. Pode ser chamado de várias threads.
    pub fn trabalhar(self: &Arc<Self>) -> Option<Aviso> {
        let (job, controle, vez) = {
            let mut d = self.dentro.travar();
            if d.atuais.len() >= d.config.ritmo.projetos {
                return None;
            }
            let id = d.fila.pop_front()?;
            let controle = Controle::novo().ao_progresso({
                let (s, id) = (Arc::downgrade(self), id.clone());
                move |linha| {
                    if let Some(s) = s.upgrade() {
                        s.registrar(&id, linha);
                    }
                }
            });
            let vez = self.vagas.vez();
            let j = d.jobs.iter_mut().find(|j| j.id == id)?;
            j.estado = Estado::Rodando;
            j.inicio = Some(Local::now());
            j.andamento = None;
            let _ = self.gravar_job(j);
            let job = j.clone();
            d.atuais.push((id, controle.clone(), vez.clone()));
            (job, controle, vez)
        };
        diario::anotar(&format!("job {}: começou ({})", job.id, job.projeto()));
        (self.ao_mudar)();

        // Um pânico numa varredura não pode derrubar o agendador.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let contar = |r: Recado| match r {
                Recado::Linha(l) => self.registrar(&job.id, l),
                Recado::Andamento(a) => self.andou(&job.id, a),
            };
            varrer(
                &job.tarefa,
                &self.idioma(),
                &self.fabrica,
                self.fonte.as_ref(),
                &controle,
                &vez,
                &contar,
            )
        }))
        .unwrap_or_else(|_| {
            Err(regra!(
                "erro interno na varredura: os detalhes estão no registro do app"
            ))
        });

        let (pronto, ultimo) = {
            let mut d = self.dentro.travar();
            d.atuais.retain(|(id, ..)| *id != job.id);
            let j = d.jobs.iter_mut().find(|j| j.id == job.id)?;
            j.fim = Some(Local::now());
            j.andamento = None;
            match r {
                Ok(s) => {
                    j.estado = Estado::Concluido;
                    j.resumo = Some(s.produto.resumo());
                    j.incompleto = s.produto.cobertura.faltaram > 0;
                    // Continuando, o que já tinha sido gasto continua gasto.
                    j.gasto = j.gasto + s.gasto;
                    j.relatorio = Some(s.relatorio);
                }
                Err(e) if e.parado() => j.estado = Estado::Parado,
                Err(e) => {
                    j.estado = Estado::Falhou;
                    j.erro = Some(e.to_string());
                }
            }
            diario::anotar(&format!(
                "job {}: {:?}{}",
                j.id,
                j.estado,
                j.erro.as_ref().map_or(String::new(), |e| format!(", {e}"))
            ));
            if let Err(e) = self.gravar_job(j) {
                diario::anotar(&format!("job {}: não gravei o histórico: {e}", j.id));
            }
            let j = j.clone();
            // Na mesma trava: de dois que terminam juntos, só um é o último do lote.
            let ultimo = j.lote.is_empty() || !d.jobs.iter().any(|x| x.lote == j.lote && x.ativo());
            (j, ultimo)
        };
        // Antes de avisar a tela: quem clica na notificação já encontra a cópia.
        if self.copias.is_some() && self.config().copiar_relatorios {
            let deu = match pronto.estado {
                Estado::Concluido => self.copiar(&pronto.id).map(drop),
                // Quem fecha o lote pode não ter terminado bem: o geral ainda é dele.
                _ if ultimo && !pronto.lote.is_empty() => self.copiar(&pronto.id).map(drop),
                _ => Ok(()),
            };
            if let Err(e) = deu {
                self.registrar(&pronto.id, &format!("Não consegui copiar o relatório: {e}"));
            }
        }
        (self.ao_mudar)();
        Some(self.aviso(pronto, ultimo))
    }

    fn aviso(&self, job: Job, ultimo: bool) -> Aviso {
        let mut jobs = self.lote(&job.lote);
        if jobs.is_empty() {
            jobs.push(job.clone());
        }
        let com = |e: Estado| jobs.iter().filter(move |j| j.estado == e);
        let resumo: Resumo = com(Estado::Concluido).filter_map(|j| j.resumo).sum();
        let falharam: Vec<String> = com(Estado::Falhou).map(Job::projeto).collect();
        let acabou = ultimo && jobs.iter().any(|j| j.estado != Estado::Parado);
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

    /// Quanto dos jobs dados já foi feito, de 0 a 1: cada projeto vale o mesmo.
    pub fn progresso(jobs: &[Job]) -> f64 {
        jobs.iter().map(Job::parte).sum::<f64>() / jobs.len().max(1) as f64
    }

    fn andou(&self, id: &str, a: Andamento) {
        if let Some(j) = self.dentro.travar().jobs.iter_mut().find(|j| j.id == id) {
            j.andamento = Some(a);
        }
        (self.ao_mudar)();
    }

    fn registrar(&self, id: &str, linha: &str) {
        {
            let mut d = self.dentro.travar();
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
