//! Quando rodar, o quê, e com qual provedor, modelo e esforço.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Days, Duration, Local, NaiveDate, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

use crate::erro::{regra, Resultado};
use crate::execucao::{Modo, Nivel};
use crate::repo::{gravar_json, ler_json, no_path, Repo};
use crate::ritmo::Ritmo;

/// Se o computador estava desligado na hora, ainda roda ao ligar, até este limite.
const TOLERANCIA: Duration = Duration::hours(12);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provedor {
    #[default]
    Claude,
    Copilot,
}
crate::execucao::por_nome!(Provedor);

impl Provedor {
    pub const TODOS: [Provedor; 2] = [Self::Claude, Self::Copilot];

    /// O programa que o motor do kernel procura no PATH.
    pub fn programa(self) -> &'static str {
        match self {
            Provedor::Claude => "claude",
            Provedor::Copilot => "copilot",
        }
    }

    /// Onde ele está no PATH.
    pub fn executavel(self) -> Option<PathBuf> {
        no_path(self.programa())
    }

    pub fn instalado(self) -> bool {
        self.executavel().is_some()
    }
}

/// Quem pensa. Modelo e esforço vazios = o padrão do provedor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motor {
    #[serde(default)]
    pub provedor: Provedor,
    #[serde(default)]
    pub modelo: String,
    #[serde(default)]
    pub esforco: String,
}

/// O que uma varredura faz. O mesmo pedido serve ao terminal e ao agendador.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tarefa {
    pub pasta: PathBuf,
    #[serde(default)]
    pub modo: Modo,
    /// Só no modo diff. Vazia = a branch padrão do remoto.
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub nivel: Nivel,
    /// O que priorizar, em texto livre.
    #[serde(default)]
    pub foco: String,
    /// Ids dos especialistas. Vazio = escolhidos pelo que existe no código.
    #[serde(default)]
    pub especialistas: Vec<String>,
    #[serde(default = "sim")]
    pub ia: bool,
    /// Não repete a IA quando o código e a configuração são os mesmos da última vez.
    #[serde(default = "sim")]
    pub reaproveitar: bool,
    /// Aproveita as respostas de uma análise que parou no meio.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continuar: bool,
    #[serde(default = "sim")]
    pub segredos: bool,
    #[serde(default = "sim")]
    pub dependencias: bool,
    #[serde(default)]
    pub motor: Motor,
    #[serde(default = "uma_hora")]
    pub limite_minutos: u32,
    /// Zero = sem limite. Só o Claude Code informa o custo.
    #[serde(default)]
    pub limite_usd: f64,
}

fn sim() -> bool {
    true
}
fn uma_hora() -> u32 {
    60
}

impl Tarefa {
    pub fn nova(pasta: PathBuf) -> Self {
        Self {
            pasta,
            modo: Modo::Scan,
            base: String::new(),
            nivel: Nivel::Normal,
            foco: String::new(),
            especialistas: vec![],
            ia: true,
            reaproveitar: false,
            continuar: false,
            segredos: true,
            dependencias: true,
            motor: Motor::default(),
            limite_minutos: uma_hora(),
            limite_usd: 0.0,
        }
    }

    pub fn conferir(&self) -> Resultado<()> {
        if !(self.ia || self.segredos || self.dependencias) {
            return Err(regra!("escolha ao menos uma checagem"));
        }
        if self.modo == Modo::Triage {
            return Err(regra!("a triagem é feita no chat, com /security triage"));
        }
        if !(1..=720).contains(&self.limite_minutos) || !self.limite_usd.is_finite() || self.limite_usd < 0.0 {
            return Err(regra!(
                "limites inválidos: de 1 a 720 minutos e custo maior ou igual a zero"
            ));
        }
        if let Some(e) = self
            .especialistas
            .iter()
            .find(|e| crate::especialistas::por_id(e).is_none())
        {
            return Err(regra!("não existe o especialista \"{e}\""));
        }
        // Vão para a linha de comando do provedor: nada que pareça outra opção.
        for (campo, valor) in [("modelo", &self.motor.modelo), ("esforço", &self.motor.esforco)] {
            let valido = |c: char| c.is_ascii_alphanumeric() || "._-:/[]".contains(c);
            if valor.starts_with('-') || !valor.chars().all(valido) {
                return Err(regra!("{campo} inválido: {valor}"));
            }
        }
        let repo = Repo::achar(&self.pasta)?;
        if self.modo == Modo::Diff
            && !self.base.is_empty()
            && !crate::execucao::referencia_existe(&repo.raiz, &self.base)
        {
            return Err(regra!("a base \"{}\" não existe nesse repositório", self.base));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Agenda {
    /// Vazio = nova.
    #[serde(default)]
    pub id: String,
    pub nome: String,
    #[serde(default = "sim")]
    pub ativa: bool,
    /// 0 = segunda, 6 = domingo.
    pub dias: Vec<u8>,
    /// `HH:MM`, no horário da máquina.
    pub hora: String,
    /// O que fazer. A pasta dela é o primeiro projeto.
    pub tarefa: Tarefa,
    /// Os outros projetos. Cada um vira um job, com relatório próprio.
    #[serde(default)]
    pub outras: Vec<PathBuf>,
    /// Até onde os horários já foram atendidos.
    #[serde(default = "Local::now")]
    pub atendida: DateTime<Local>,
}

impl Agenda {
    pub fn conferir(&self) -> Resultado<()> {
        if self.nome.trim().is_empty() {
            return Err(regra!("dê um nome ao agendamento"));
        }
        if self.dias.is_empty() || self.dias.iter().any(|d| *d > 6) {
            return Err(regra!("escolha ao menos um dia da semana"));
        }
        if self.horario().is_none() {
            return Err(regra!("horário inválido: {}", self.hora));
        }
        let todas = self.tarefas();
        for t in &todas {
            t.conferir().map_err(|e| match todas.len() {
                1 => e,
                _ => regra!("{}: {e}", t.pasta.display()),
            })?;
        }
        Ok(())
    }

    /// Uma tarefa por projeto.
    pub fn tarefas(&self) -> Vec<Tarefa> {
        std::iter::once(&self.tarefa.pasta)
            .chain(&self.outras)
            .map(|p| Tarefa {
                pasta: p.clone(),
                ..self.tarefa.clone()
            })
            .collect()
    }

    /// Tira os projetos repetidos, inclusive o mesmo escrito de outro jeito.
    pub fn sem_repetidos(&mut self) {
        let mut vistas = vec![];
        let mut novas: Vec<PathBuf> = self
            .tarefas()
            .into_iter()
            .map(|t| t.pasta)
            .filter(|p| {
                let real = dunce::canonicalize(p).unwrap_or_else(|_| p.clone());
                let nova = !vistas.contains(&real);
                vistas.push(real);
                nova
            })
            .collect();
        self.outras = novas.split_off(1);
    }

    fn horario(&self) -> Option<NaiveTime> {
        NaiveTime::parse_from_str(&self.hora, "%H:%M").ok()
    }

    fn em(&self, dia: NaiveDate) -> Option<DateTime<Local>> {
        if !self.dias.contains(&(dia.weekday().num_days_from_monday() as u8)) {
            return None;
        }
        let quando = dia.and_time(self.horario()?);
        Local
            .from_local_datetime(&quando)
            .earliest()
            // O horário não existe no dia em que o relógio adianta: uma hora depois existe.
            .or_else(|| Local.from_local_datetime(&(quando + Duration::hours(1))).earliest())
    }

    pub fn proxima(&self, agora: DateTime<Local>) -> Option<DateTime<Local>> {
        (0..=7)
            .filter_map(|n| self.em(agora.date_naive() + Days::new(n)))
            .find(|q| *q > agora)
    }

    /// O horário que venceu e ainda não foi atendido.
    pub fn vencida(&self, agora: DateTime<Local>) -> Option<DateTime<Local>> {
        if !self.ativa {
            return None;
        }
        (0..=1)
            .filter_map(|n| self.em(agora.date_naive() - Days::new(n)))
            .find(|q| *q <= agora)
            .filter(|q| *q > self.atendida && agora - *q <= TOLERANCIA)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `auto` = o do sistema.
    pub idioma: String,
    /// Suspende todos os agendamentos sem apagá-los.
    pub pausado: bool,
    pub avisar: Avisar,
    pub ritmo: Ritmo,
    pub aparencia: Aparencia,
    /// Instala a versão nova sem perguntar, quando ninguém está usando.
    pub atualizar_sozinho: bool,
    /// Guarda uma cópia de cada relatório em Downloads.
    pub copiar_relatorios: bool,
    /// Já perguntamos/instalamos os comandos do Copilot uma vez.
    pub apresentado: bool,
    pub agendas: Vec<Agenda>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Avisar {
    #[default]
    Novos,
    Sempre,
    Nunca,
}

/// Os temas são os do Crivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aparencia {
    pub tema: Tema,
    pub modo: ModoDaTela,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    #[default]
    MinimoPlus,
    PretoBranco,
    Aurora,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoDaTela {
    #[default]
    Sistema,
    Claro,
    Escuro,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            idioma: "auto".into(),
            pausado: false,
            avisar: Avisar::Novos,
            ritmo: Ritmo::default(),
            aparencia: Aparencia::default(),
            atualizar_sozinho: true,
            copiar_relatorios: true,
            apresentado: false,
            agendas: vec![],
        }
    }
}

/// Onde ficam a configuração e o histórico do usuário.
pub fn pasta_dos_dados() -> Resultado<PathBuf> {
    if let Some(p) = std::env::var_os("SENTINELA_DADOS") {
        return Ok(p.into());
    }
    Ok(dirs::data_local_dir()
        .ok_or_else(|| regra!("não achei a pasta de dados do usuário"))?
        .join("Sentinela"))
}

impl Config {
    pub fn ler(pasta: &Path) -> Resultado<Self> {
        let arquivo = pasta.join("config.json");
        if arquivo.exists() {
            ler_json(&arquivo)
        } else {
            Ok(Self::default())
        }
    }

    pub fn gravar(&self, pasta: &Path) -> Resultado<()> {
        gravar_json(&pasta.join("config.json"), self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn hora(texto: &str) -> DateTime<Local> {
        let q = chrono::NaiveDateTime::parse_from_str(texto, "%Y-%m-%d %H:%M").unwrap();
        Local.from_local_datetime(&q).unwrap()
    }

    fn agenda(dias: &[u8], atendida: &str) -> Agenda {
        Agenda {
            id: "x".into(),
            nome: "n".into(),
            ativa: true,
            dias: dias.into(),
            hora: "09:00".into(),
            tarefa: Tarefa::nova(".".into()),
            outras: vec![],
            atendida: hora(atendida),
        }
    }

    // 2026-12-28 é uma segunda-feira.
    #[test]
    fn vence_uma_vez_por_horario() {
        let mut a = agenda(&[0], "2026-12-27 10:00");
        assert_eq!(a.vencida(hora("2026-12-28 08:59")), None);
        assert_eq!(a.vencida(hora("2026-12-28 09:00")), Some(hora("2026-12-28 09:00")));
        a.atendida = hora("2026-12-28 09:00");
        assert_eq!(a.vencida(hora("2026-12-28 09:01")), None);
        assert_eq!(a.proxima(hora("2026-12-28 09:01")), Some(hora("2027-01-04 09:00")));
    }

    #[test]
    fn recupera_o_horario_perdido_so_por_doze_horas() {
        let mut a = agenda(&[0, 1, 2, 3, 4, 5, 6], "2026-12-27 10:00");
        a.hora = "23:00".into();
        assert_eq!(a.vencida(hora("2026-12-29 07:00")), Some(hora("2026-12-28 23:00")));
        assert_eq!(a.vencida(hora("2026-12-29 11:30")), None);
    }

    #[test]
    fn criar_ou_pausar_nao_dispara_o_que_ja_passou() {
        let mut a = agenda(&[0], "2026-12-28 09:30");
        assert_eq!(a.vencida(hora("2026-12-28 09:31")), None);
        a.atendida = hora("2026-12-27 10:00");
        a.ativa = false;
        assert_eq!(a.vencida(hora("2026-12-28 09:31")), None);
    }

    #[test]
    fn modelo_nao_vira_outra_opcao_na_linha_de_comando() {
        let t = tempfile::tempdir().unwrap();
        let mut tarefa = Tarefa::nova(t.path().into());
        assert!(tarefa.conferir().is_ok());
        for ruim in ["--allow-all", "opus --x", "a\"b"] {
            tarefa.motor.modelo = ruim.into();
            assert!(tarefa.conferir().is_err(), "{ruim}");
        }
    }
}
