//! O ícone na área de ícones ocultos e o menu dele.

use std::sync::Arc;

use chrono::Local;
use sentinela_nucleo::servico::{Estado, Job, Servico};
use sentinela_nucleo::Travar;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const ID: &str = "sentinela";
/// Antes do id do agendamento, nos itens de "Rodar agora".
const RODAR: &str = "rodar:";

/// Português, inglês, espanhol.
pub fn texto(chave: &str, idioma: &str) -> &'static str {
    let t: [&'static str; 3] = match chave {
        "abrir" => ["Abrir", "Open", "Abrir"],
        "rodar" => ["Rodar agora", "Run now", "Ejecutar ahora"],
        "pausar" => ["Pausar agendamentos", "Pause schedules", "Pausar programaciones"],
        "sair" => ["Sair", "Quit", "Salir"],
        "rodando" => ["rodando", "running", "ejecutando"],
        "pausada" => ["agendamentos pausados", "schedules paused", "programaciones pausadas"],
        "proxima" => ["próxima", "next", "próxima"],
        "novos" => ["Novos", "New", "Nuevos"],
        "criticos" => ["críticos", "critical", "críticos"],
        "altos" => ["altos", "high", "altos"],
        "projetos" => ["projetos", "projects", "proyectos"],
        "falhou" => ["Falhou", "Failed", "Falló"],
        _ => ["?"; 3],
    };
    match idioma.get(..2).map(str::to_lowercase).as_deref() {
        Some("pt") => t[0],
        Some("es") => t[2],
        _ => t[1],
    }
}

pub fn criar(app: &AppHandle) -> tauri::Result<()> {
    let mut b = TrayIconBuilder::with_id(ID)
        .tooltip("Sentinela")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| clicou(app, e.id().as_ref()))
        .on_tray_icon_event(|icone, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                crate::mostrar(icone.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    b.build(app)?;
    Ok(())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let servico = app.state::<Arc<Servico>>();
    let (config, idioma) = (servico.config(), servico.idioma());
    let t = |c| texto(c, &idioma);
    let rodar = Submenu::with_id(app, "rodar", t("rodar"), !config.agendas.is_empty())?;
    for a in &config.agendas {
        // No menu do Windows, um & sozinho vira sublinhado.
        let nome = a.nome.replace('&', "&&");
        rodar.append(&MenuItem::with_id(
            app,
            format!("{RODAR}{}", a.id),
            nome,
            true,
            None::<&str>,
        )?)?;
    }
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "abrir", t("abrir"), true, None::<&str>)?,
            &rodar,
            &CheckMenuItem::with_id(app, "pausar", t("pausar"), true, config.pausado, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "sair", t("sair"), true, None::<&str>)?,
        ],
    )
}

fn clicou(app: &AppHandle, id: &str) {
    let servico = app.state::<Arc<Servico>>();
    match id {
        "abrir" => crate::mostrar(app),
        "pausar" => {
            let _ = servico.pausar(!servico.config().pausado);
        }
        "sair" => app.exit(0),
        _ => {
            if let Some(agenda) = id.strip_prefix(RODAR) {
                let _ = servico.rodar_agora(agenda);
            }
        }
    }
}

/// O que o ícone diz ao passar o mouse, e o menu com os agendamentos de agora.
pub fn atualizar(app: &AppHandle) {
    let Some(icone) = app.tray_by_id(ID) else { return };
    let servico = app.state::<Arc<Servico>>();
    let (config, idioma) = (servico.config(), servico.idioma());
    let t = |c| texto(c, &idioma);
    let mut rodando = servico.jobs();
    rodando.retain(|j| j.estado == Estado::Rodando);
    let parte = |j: &Job| {
        let juntos = servico.lote(&j.lote);
        let jobs = if juntos.is_empty() {
            std::slice::from_ref(j)
        } else {
            &juntos
        };
        // Para baixo: 100% só quando acabou.
        (Servico::progresso(jobs) * 100.0) as u32
    };
    let agora = Local::now();
    let proxima = config
        .agendas
        .iter()
        .filter(|a| a.ativa)
        .filter_map(|a| a.proxima(agora))
        .min();
    let situacao = match (&rodando[..], config.pausado, proxima) {
        ([j], _, _) if j.lote.is_empty() => format!("{}: {}, {}%", t("rodando"), j.nome, parte(j)),
        ([j], _, _) => format!("{}: {} ({}), {}%", t("rodando"), j.nome, j.projeto(), parte(j)),
        ([j, ..], _, _) => format!(
            "{}: {} ({} {}), {}%",
            t("rodando"),
            j.nome,
            rodando.len(),
            t("projetos"),
            parte(j)
        ),
        (_, true, _) => t("pausada").into(),
        (_, _, Some(p)) => format!("{}: {}", t("proxima"), p.format("%d/%m %H:%M")),
        _ => String::new(),
    };
    let dica = if situacao.is_empty() {
        "Sentinela".to_string()
    } else {
        // O Windows corta a dica em 127 caracteres.
        sentinela_nucleo::repo::encurtar(&format!("Sentinela, {situacao}"), 120)
    };
    let _ = icone.set_tooltip(Some(dica));
    // Trocar o menu fecha o que estiver aberto: só quando os itens mudam.
    let assinatura = format!(
        "{idioma}|{}|{:?}",
        config.pausado,
        config.agendas.iter().map(|a| (&a.id, &a.nome)).collect::<Vec<_>>()
    );
    static ULTIMA: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut ultima = ULTIMA.travar();
    if *ultima != assinatura {
        *ultima = assinatura;
        if let Ok(m) = menu(app) {
            let _ = icone.set_menu(Some(m));
        }
    }
}
