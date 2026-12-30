//! A atualização: procura a cada poucas horas, baixa e, com a janela fechada e nada
//! rodando, instala e volta para a bandeja sozinha.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use sentinela_nucleo::agenda::pasta_dos_dados;
use sentinela_nucleo::atualizacao::{baixar, ler_token, procurar, GitHub, Pacote, Versao};
use sentinela_nucleo::repo::comando;
use sentinela_nucleo::servico::Servico;
use sentinela_nucleo::Travar;
use sentinela_nucleo::{Erro, Resultado};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::cofre;

const A_CADA: Duration = Duration::from_secs(4 * 60 * 60);
/// Deixa o app abrir em paz antes da primeira consulta.
const PRIMEIRA: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Default, Serialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Situacao {
    #[default]
    Nunca,
    Conferindo,
    Baixando {
        versao: String,
    },
    Emdia {
        em: DateTime<Local>,
    },
    Pronta {
        versao: String,
    },
    Falhou {
        motivo: String,
    },
}

#[derive(Default)]
pub struct Atualizador {
    situacao: Mutex<Situacao>,
    pacote: Mutex<Option<Pacote>>,
    /// Há um token guardado? A tela só sabe isto, e perguntar ao cofre a cada desenho seria caro.
    com_token: Mutex<Option<bool>>,
    /// Uma consulta por vez: o botão e o relógio podem coincidir.
    ocupado: Mutex<()>,
}

impl Atualizador {
    pub fn situacao(&self) -> Situacao {
        self.situacao.travar().clone()
    }

    pub fn com_token(&self) -> bool {
        *self.com_token.travar().get_or_insert_with(|| cofre::ler().is_some())
    }

    /// Confere no GitHub antes de guardar: um token errado só seria notado na próxima versão.
    pub fn guardar_token(&self, texto: &str) -> Resultado<()> {
        let token = ler_token(texto)?;
        GitHub::conferir_token(&token)?;
        cofre::guardar(&token)?;
        *self.com_token.travar() = Some(true);
        Ok(())
    }

    pub fn remover_token(&self) -> Resultado<()> {
        cofre::remover()?;
        *self.com_token.travar() = Some(false);
        Ok(())
    }
}

fn mudar(app: &AppHandle, nova: Situacao) {
    *app.state::<Atualizador>().situacao.travar() = nova;
    let _ = app.emit("mudou", ());
}

pub fn acompanhar(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PRIMEIRA);
        let mut ultima: Option<Instant> = None;
        loop {
            if ultima.is_none_or(|u| u.elapsed() >= A_CADA) {
                conferir(&app);
                ultima = Some(Instant::now());
            }
            if pode_sozinho(&app) {
                if let Err(e) = instalar(&app, true) {
                    // Sem o pacote, só tenta de novo na próxima consulta.
                    *app.state::<Atualizador>().pacote.travar() = None;
                    sentinela_nucleo::diario::anotar(&format!("atualização: {e}"));
                    mudar(&app, Situacao::Falhou { motivo: e.to_string() });
                }
            }
            std::thread::sleep(Duration::from_secs(15));
        }
    });
}

/// Procura e baixa. O resultado fica na situação, que a tela mostra.
pub fn conferir(app: &AppHandle) {
    let a = app.state::<Atualizador>();
    let Ok(_vez) = a.ocupado.try_lock() else { return };
    let ja_baixada = a.pacote.travar().as_ref().map(|p| p.versao);
    mudar(app, Situacao::Conferindo);
    let origem = GitHub::novo(cofre::ler());
    let r = procurar(&origem, Versao::atual()).and_then(|nova| {
        let Some(versao) = nova else {
            return Ok(Situacao::Emdia { em: Local::now() });
        };
        let texto = versao.to_string();
        if ja_baixada != Some(versao) {
            mudar(app, Situacao::Baixando { versao: texto.clone() });
            let pacote = baixar(&origem, versao, &pasta_dos_dados()?.join("atualizacao"))?;
            *a.pacote.travar() = Some(pacote);
        }
        Ok(Situacao::Pronta { versao: texto })
    });
    // Sem internet agora, a que já foi baixada continua valendo.
    mudar(
        app,
        match (r, ja_baixada) {
            (Ok(s), _) => s,
            (Err(_), Some(v)) => Situacao::Pronta { versao: v.to_string() },
            (Err(e), None) => {
                sentinela_nucleo::diario::anotar(&format!("atualização: {e}"));
                Situacao::Falhou { motivo: e.to_string() }
            }
        },
    );
}

fn pode_sozinho(app: &AppHandle) -> bool {
    let servico = app.state::<Arc<Servico>>();
    let versao = app
        .state::<Atualizador>()
        .pacote
        .travar()
        .as_ref()
        .map(|p| p.versao.to_string());
    cfg!(windows)
        && versao.is_some()
        // Se a instalação não pegou, insistir reiniciaria o app sem parar. O botão continua.
        && versao != ja_tentada()
        && servico.config().atualizar_sozinho
        // Fechar a janela de quem está usando seria pior que esperar.
        && app.get_webview_window("principal").is_none()
        && servico.livre(Local::now())
        && terminal_livre()
}

fn registro_da_tentativa() -> Option<std::path::PathBuf> {
    Some(pasta_dos_dados().ok()?.join("atualizacao-tentada.txt"))
}

fn ja_tentada() -> Option<String> {
    std::fs::read_to_string(registro_da_tentativa()?).ok()
}

/// O `sentinela` do terminal está em uso (pelo Copilot, por exemplo)? O Windows não deixa
/// trocar um executável aberto, e o instalador pararia no meio.
fn terminal_livre() -> bool {
    crate::programa().is_none_or(|p| std::fs::OpenOptions::new().append(true).open(p).is_ok())
}

/// Abre o instalador em silêncio e sai. Ele troca os arquivos e abre o app de novo.
pub fn instalar(app: &AppHandle, escondido: bool) -> Resultado<()> {
    let regra = |t: &str| Erro::Regra(t.into());
    let pacote = app
        .state::<Atualizador>()
        .pacote
        .travar()
        .clone()
        .ok_or_else(|| regra("não há versão nova baixada"))?;
    if !cfg!(windows) {
        return Err(regra("a instalação automática só existe no Windows"));
    }
    if !terminal_livre() {
        return Err(regra(
            "o programa sentinela está em uso; espere ele terminar e tente de novo",
        ));
    }
    pacote.conferir()?;
    let mut c = comando(&pacote.arquivo);
    // As mesmas opções do atualizador do Tauri: em silêncio, reabrir e não refazer atalhos.
    c.args(["/S", "/R", "/UPDATE"]);
    if escondido {
        c.args(["/ARGS", crate::ESCONDIDO]);
    }
    if let Some(r) = registro_da_tentativa() {
        std::fs::write(r, pacote.versao.to_string())?;
    }
    c.spawn()?;
    sentinela_nucleo::diario::anotar(&format!("instalando a {}", pacote.versao));
    app.exit(0);
    Ok(())
}
