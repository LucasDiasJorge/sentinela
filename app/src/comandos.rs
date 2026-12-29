//! O que a tela pode pedir. Nada aqui recebe um caminho para abrir: só o id de um job.

use std::sync::Arc;

use chrono::{DateTime, Local};
use sentinela_nucleo::agenda::{Agenda, Aparencia, Avisar, Config, Provedor};
use sentinela_nucleo::comparacao::{Item, Produto};
use sentinela_nucleo::instalacao::{self, Instalada};
use sentinela_nucleo::modelos::{self, Modelo};
use sentinela_nucleo::repo::ler_json;
use sentinela_nucleo::servico::{Job, Servico};
use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::atualizacao::{self, Atualizador, Situacao};

type R<T> = Result<T, String>;
type S<'a> = State<'a, Arc<Servico>>;

fn texto(e: impl ToString) -> String {
    e.to_string()
}

#[derive(Serialize)]
pub struct EstadoDaTela {
    config: Config,
    idioma: String,
    /// Do mais novo para o mais velho, sem o log.
    jobs: Vec<Job>,
    proximas: Vec<(String, DateTime<Local>)>,
    provedores: Vec<(Provedor, bool)>,
    comandos: Instalada,
    com_o_sistema: bool,
    versao: &'static str,
    atualizacao: Situacao,
}

#[tauri::command(async)]
pub fn estado(app: AppHandle, servico: S) -> R<EstadoDaTela> {
    let config = servico.config();
    let agora = Local::now();
    Ok(EstadoDaTela {
        idioma: servico.idioma(),
        jobs: servico
            .jobs()
            .into_iter()
            .map(|mut j| {
                // A última linha basta para mostrar o andamento.
                j.log = j.log.pop().into_iter().collect();
                j
            })
            .collect(),
        proximas: config
            .agendas
            .iter()
            .filter(|a| a.ativa && !config.pausado)
            .filter_map(|a| Some((a.id.clone(), a.proxima(agora)?)))
            .collect(),
        provedores: Provedor::TODOS.map(|p| (p, p.instalado())).into(),
        comandos: instalacao::pasta_do_usuario().map_or(Instalada::Nao, |p| instalacao::situacao(&p)),
        com_o_sistema: app.autolaunch().is_enabled().unwrap_or(false),
        versao: sentinela_nucleo::VERSAO,
        atualizacao: app.state::<Atualizador>().situacao(),
        config,
    })
}

#[tauri::command]
pub fn log(servico: S, id: String) -> R<Vec<String>> {
    Ok(servico.job(&id).map_err(texto)?.log)
}

#[tauri::command(async)]
pub fn salvar_agenda(servico: S, agenda: Agenda) -> R<()> {
    servico.salvar_agenda(agenda).map(drop).map_err(texto)
}

#[tauri::command]
pub fn remover_agenda(servico: S, id: String) -> R<()> {
    servico.remover_agenda(&id).map(drop).map_err(texto)
}

#[tauri::command]
pub fn rodar_agora(servico: S, id: String) -> R<()> {
    servico.rodar_agora(&id).map(drop).map_err(texto)
}

#[tauri::command]
pub fn parar(servico: S, id: String) {
    servico.parar(&id);
}

#[tauri::command]
pub fn apagar_job(servico: S, id: String) -> R<()> {
    servico.apagar_job(&id).map_err(texto)
}

#[tauri::command]
pub fn abrir_relatorio(app: AppHandle, servico: S, id: String) -> R<()> {
    let r = servico
        .job(&id)
        .map_err(texto)?
        .relatorio
        .filter(|r| r.is_file())
        .ok_or("o relatório foi apagado do repositório")?;
    app.opener()
        .open_path(r.display().to_string(), None::<&str>)
        .map_err(texto)
}

#[tauri::command(async)]
pub fn escolher_pasta(app: AppHandle) -> Option<String> {
    let p = app.dialog().file().blocking_pick_folder()?.into_path().ok()?;
    Some(p.display().to_string())
}

#[tauri::command]
pub fn pausar(servico: S, pausado: bool) -> R<()> {
    servico.pausar(pausado).map(drop).map_err(texto)
}

#[tauri::command]
pub fn ajustar(servico: S, idioma: String, avisar: Avisar) -> R<()> {
    let valido = idioma.len() <= 20 && idioma.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !valido || idioma.is_empty() {
        return Err("idioma inválido".into());
    }
    servico
        .mudar_config(|c| {
            c.idioma = idioma;
            c.avisar = avisar;
            Ok(())
        })
        .map(drop)
        .map_err(texto)
}

#[tauri::command]
pub fn mudar_aparencia(servico: S, aparencia: Aparencia) -> R<()> {
    servico
        .mudar_config(|c| {
            c.aparencia = aparencia;
            Ok(())
        })
        .map(drop)
        .map_err(texto)
}

/// Consulta o CLI do provedor: pode levar um instante.
#[tauri::command(async)]
pub fn modelos(provedor: Provedor) -> Vec<Modelo> {
    modelos::modelos(provedor)
}

#[derive(Serialize)]
pub struct Problema {
    #[serde(flatten)]
    item: Item,
    novo: bool,
}

/// Os problemas em aberto de um job, do mais grave para o menos.
#[tauri::command(async)]
pub fn problemas(servico: S, id: String) -> R<Vec<Problema>> {
    let Some(relatorio) = servico.job(&id).map_err(texto)?.relatorio else {
        return Ok(vec![]);
    };
    let p: Produto = ler_json(&relatorio.with_file_name("resultado.json")).map_err(texto)?;
    let mut itens = p.abertos();
    itens.sort_by_key(|i| std::cmp::Reverse(i.severidade));
    Ok(itens
        .into_iter()
        .map(|item| Problema {
            novo: !p.mudanca.primeira && p.mudanca.novos.contains(&item.impressao),
            item,
        })
        .collect())
}

/// A janela não tem a moldura do sistema: os botões são da tela, como no Crivo.
#[tauri::command]
pub fn janela(janela: WebviewWindow, acao: &str) -> R<bool> {
    let maximizada = janela.is_maximized().map_err(texto)?;
    match acao {
        "minimizar" => janela.minimize(),
        "alternar" if maximizada => janela.unmaximize(),
        "alternar" => janela.maximize(),
        "fechar" => janela.close(),
        _ => Ok(()),
    }
    .map_err(texto)?;
    // Depois de fechar não há mais a quem perguntar.
    Ok(janela.is_maximized().unwrap_or(false))
}

#[tauri::command]
pub fn atualizar_sozinho(servico: S, ligado: bool) -> R<()> {
    servico
        .mudar_config(|c| {
            c.atualizar_sozinho = ligado;
            Ok(())
        })
        .map(drop)
        .map_err(texto)
}

#[tauri::command(async)]
pub fn conferir_atualizacao(app: AppHandle) {
    atualizacao::conferir(&app);
}

#[tauri::command(async)]
pub fn instalar_atualizacao(app: AppHandle) -> R<()> {
    atualizacao::instalar(&app, false).map_err(texto)
}

#[tauri::command]
pub fn iniciar_com_o_sistema(app: AppHandle, ligado: bool) -> R<()> {
    let a = app.autolaunch();
    if ligado { a.enable() } else { a.disable() }.map_err(texto)
}

#[tauri::command]
pub fn comandos_no_copilot(instalar: bool) -> R<()> {
    let destino = instalacao::pasta_do_usuario().map_err(texto)?;
    if !instalar {
        return instalacao::remover(&destino).map_err(texto);
    }
    let programa = crate::programa().ok_or("não achei o programa sentinela ao lado do app")?;
    instalacao::instalar(&destino, &instalacao::chamada(&programa))
        .map(drop)
        .map_err(texto)
}
