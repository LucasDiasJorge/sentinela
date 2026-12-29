//! O que a tela pode pedir. Nada aqui recebe um caminho para abrir: só o id de um job.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Local};
use sentinela_nucleo::agenda::{Agenda, Aparencia, Avisar, Config, Provedor};
use sentinela_nucleo::especialistas;
use sentinela_nucleo::execucao::abrir;
use sentinela_nucleo::instalacao::{self, Instalada};
use sentinela_nucleo::modelos::{self, Modelo};
use sentinela_nucleo::painel::{Painel, Projeto};
use sentinela_nucleo::repo::{com_barra, gravar, nomes_dos_projetos, projetos_em, Repo};
use sentinela_nucleo::ritmo::Ritmo;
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
    com_token: bool,
    especialistas: Vec<Especialidade>,
}

#[derive(Serialize)]
struct Especialidade {
    id: &'static str,
    nome: &'static str,
}

#[tauri::command(async)]
pub fn estado(app: AppHandle, servico: S) -> R<EstadoDaTela> {
    let config = servico.config();
    let agora = Local::now();
    let idioma = servico.idioma();
    Ok(EstadoDaTela {
        especialistas: especialistas::todos()
            .iter()
            .map(|e| Especialidade {
                id: e.id,
                nome: e.nome(&idioma),
            })
            .collect(),
        idioma,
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
        com_token: app.state::<Atualizador>().com_token(),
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

/// Volta para a fila o que um job ou um lote não terminou.
#[tauri::command(async)]
pub fn retomar(servico: S, id: String) -> R<()> {
    servico.retomar(&id).map(drop).map_err(texto)
}

/// Vale na hora, inclusive para o que já está rodando.
#[tauri::command]
pub fn mudar_ritmo(servico: S, ritmo: Ritmo) -> R<()> {
    ritmo.conferir().map_err(texto)?;
    servico
        .mudar_config(|c| {
            c.ritmo = ritmo;
            Ok(())
        })
        .map(drop)
        .map_err(texto)
}

#[tauri::command]
pub fn apagar_job(servico: S, id: String) -> R<()> {
    servico.apagar_job(&id).map_err(texto)
}

#[tauri::command(async)]
pub fn abrir_relatorio(app: AppHandle, servico: S, id: String) -> R<()> {
    let r = if servico.lote(&id).is_empty() {
        let r = servico
            .job(&id)
            .map_err(texto)?
            .relatorio
            .filter(|r| r.is_file())
            .ok_or("o relatório foi apagado do repositório")?;
        // Um job de uma versão passada abre com a tela de agora. Se não der, abre como estava.
        let _ = execucao(&servico, &id).and_then(|(repo, pasta)| Painel::regravar_html(&repo, &pasta).map_err(texto));
        r
    } else {
        // Feito a cada vez: um projeto pode ter sido apagado ou varrido por uma versão nova.
        let arquivo = servico.arquivo_do_lote(&id);
        gravar(&arquivo, &reunir(&servico, &id)?.html()).map_err(texto)?;
        arquivo
    };
    app.opener()
        .open_path(r.display().to_string(), None::<&str>)
        .map_err(texto)
}

/// Uma ou mais pastas. A que só guarda repositórios vira os repositórios que há nela.
#[tauri::command(async)]
pub fn escolher_pastas(app: AppHandle) -> Vec<String> {
    let escolhidas = app.dialog().file().blocking_pick_folders().unwrap_or_default();
    escolhidas
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .flat_map(|p| projetos_em(&p))
        .map(|p| p.display().to_string())
        .collect()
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

/// O repositório e a pasta da execução de um job terminado.
fn execucao(servico: &Servico, id: &str) -> R<(Repo, PathBuf)> {
    let relatorio = servico
        .job(id)
        .map_err(texto)?
        .relatorio
        .ok_or("este job não tem relatório")?;
    let pasta = relatorio.parent().ok_or("este job não tem relatório")?;
    let (repo, pasta, _) = abrir(pasta).map_err(texto)?;
    Ok((repo, pasta))
}

/// Os projetos de um lote num relatório só.
fn reunir(servico: &Servico, id: &str) -> R<Painel> {
    let jobs = servico.lote(id);
    let nome = jobs.first().ok_or("esse job não existe mais")?.nome.clone();
    let pastas: Vec<PathBuf> = jobs.iter().map(|j| j.tarefa.pasta.clone()).collect();
    let partes = jobs
        .into_iter()
        .zip(nomes_dos_projetos(&pastas))
        .map(|(j, nome)| {
            let lido = execucao(servico, &j.id).and_then(|(repo, pasta)| {
                let painel = Painel::da_pasta(&repo, &pasta).map_err(texto)?;
                Ok((repo.raiz.clone(), pasta, painel))
            });
            let mut projeto = Projeto {
                nome,
                job: j.id,
                ..Default::default()
            };
            match lido {
                Ok((raiz, pasta, painel)) => {
                    projeto.raiz = com_barra(&raiz);
                    projeto.relatorio = Some(com_barra(&pasta.join("relatorio.html")));
                    (projeto, Some(painel))
                }
                Err(e) => {
                    projeto.erro = Some(j.erro.unwrap_or(e));
                    (projeto, None)
                }
            }
        })
        .collect();
    Ok(Painel::juntar(&nome, &servico.idioma(), partes))
}

/// O relatório que se pesquisa e filtra, de um job ou de um lote, com os rótulos no idioma do app.
#[tauri::command(async)]
pub fn relatorio(servico: S, id: String) -> R<serde_json::Value> {
    let painel = if servico.lote(&id).is_empty() {
        let (repo, pasta) = execucao(&servico, &id)?;
        Painel::da_pasta(&repo, &pasta).map_err(texto)?
    } else {
        reunir(&servico, &id)?
    };
    Ok(painel.para_a_tela(&servico.idioma()))
}

/// Só as páginas que explicam um CWE ou um aviso de dependência, e a de criar o token.
#[tauri::command]
pub fn abrir_link(app: AppHandle, url: &str) -> R<()> {
    const PERMITIDOS: [&str; 3] = [
        "https://cwe.mitre.org/",
        "https://osv.dev/",
        "https://github.com/settings/personal-access-tokens/new?",
    ];
    if !PERMITIDOS.iter().any(|p| url.starts_with(p)) {
        return Err("endereço fora dos permitidos".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(texto)
}

/// Abre no VS Code um arquivo que existe dentro do repositório do job.
#[tauri::command]
pub fn abrir_codigo(app: AppHandle, servico: S, id: &str, arquivo: &str, linha: usize) -> R<()> {
    let (repo, _) = execucao(&servico, id)?;
    let (caminho, _) = repo.arquivo(arquivo).ok_or("o arquivo não existe mais")?;
    app.opener()
        .open_url(no_vscode(&caminho, linha), None::<&str>)
        .map_err(texto)
}

/// `vscode://file/C:/pasta/a.cs:12`
fn no_vscode(caminho: &Path, linha: usize) -> String {
    let mut url = "vscode://file/".to_string();
    for b in com_barra(caminho).trim_start_matches('/').bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => url.push(b as char),
            _ => url += &format!("%{b:02X}"),
        }
    }
    format!("{url}:{linha}")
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

/// O token entra por aqui e não sai: nenhum comando o devolve.
#[tauri::command(async)]
pub fn guardar_token(app: AppHandle, token: String) -> R<()> {
    app.state::<Atualizador>().guardar_token(&token).map_err(texto)?;
    atualizacao::conferir(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn remover_token(app: AppHandle) -> R<()> {
    app.state::<Atualizador>().remover_token().map_err(texto)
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_endereco_do_vscode_aguenta_espaco_e_acento() {
        assert_eq!(
            no_vscode(Path::new("/home/ana/meu código/a#1.cs"), 7),
            "vscode://file/home/ana/meu%20c%C3%B3digo/a%231.cs:7"
        );
    }
}
