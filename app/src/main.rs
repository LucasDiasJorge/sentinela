// Sem janela de console no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! O app da bandeja. A janela só existe enquanto está aberta: fechada, o app ocupa pouco
//! e o agendador continua.

mod atualizacao;
mod bandeja;
mod cofre;
mod comandos;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use chrono::Local;
use sentinela_nucleo::agenda::pasta_dos_dados;
use sentinela_nucleo::dependencias::Osv;
use sentinela_nucleo::diario::{self, anotar};
use sentinela_nucleo::instalacao::{self, Instalada};
use sentinela_nucleo::ritmo::MAXIMO_DE_PROJETOS;
use sentinela_nucleo::servico::{Aviso, Estado, Servico};
use sentinela_nucleo::varredura::kernel_padrao;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

/// Passado na inicialização com o Windows: começa só na bandeja.
pub const ESCONDIDO: &str = "--hidden";

fn main() {
    let mudou = Arc::new(AtomicBool::new(false));
    let servico = pasta_dos_dados().and_then(|dados| {
        // Sem registro o app ainda serve: não é motivo para não abrir.
        let _ = diario::abrir(&dados);
        anotar(&format!(
            "Sentinela {} abriu ({})",
            sentinela_nucleo::VERSAO,
            std::env::consts::OS
        ));
        let mudou = mudou.clone();
        Servico::abrir(
            dados,
            Box::new(kernel_padrao),
            Box::new(Osv::novo()),
            Box::new(move || mudou.store(true, Ordering::Relaxed)),
        )
    });
    let servico = servico.map(|s| match pasta_dos_relatorios() {
        Some(p) => s.com_copias(p),
        None => s,
    });
    let servico = match servico {
        Ok(s) => Arc::new(s),
        Err(e) => {
            // Um config.json estragado não é sobrescrito: melhor avisar que perder os agendamentos.
            anotar(&format!("erro: {e}"));
            falha_ao_abrir(&e.to_string());
            std::process::exit(1);
        }
    };

    let app = tauri::Builder::default()
        // Tem de ser o primeiro plugin.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| mostrar(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![ESCONDIDO]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(servico.clone())
        .manage(atualizacao::Atualizador::default())
        .invoke_handler(tauri::generate_handler![
            comandos::estado,
            comandos::log,
            comandos::salvar_agenda,
            comandos::remover_agenda,
            comandos::rodar_agora,
            comandos::parar,
            comandos::retomar,
            comandos::mudar_ritmo,
            comandos::apagar_job,
            comandos::abrir_relatorio,
            comandos::abrir_pasta,
            comandos::copiar_relatorios,
            comandos::abrir_registro,
            comandos::anotar_erro,
            comandos::escolher_pastas,
            comandos::pausar,
            comandos::ajustar,
            comandos::atualizar_sozinho,
            comandos::conferir_atualizacao,
            comandos::instalar_atualizacao,
            comandos::guardar_token,
            comandos::remover_token,
            comandos::mudar_aparencia,
            comandos::modelos,
            comandos::relatorio,
            comandos::abrir_link,
            comandos::abrir_codigo,
            comandos::janela,
            comandos::iniciar_com_o_sistema,
            comandos::comandos_no_copilot,
        ])
        .setup(move |app| {
            bandeja::criar(app.handle())?;
            preparar(app.handle(), &servico);
            trabalhar(app.handle(), servico, mudou);
            atualizacao::acompanhar(app.handle());
            if !std::env::args().any(|a| a == ESCONDIDO) {
                mostrar(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("o Tauri não iniciou");

    app.run(|app, evento| match evento {
        // Fechar a janela não fecha o app. Sair pelo menu passa um código e segue.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => app.state::<Arc<Servico>>().encerrar(Duration::from_secs(8)),
        _ => {}
    });
}

/// Abre a janela, ou traz para a frente a que já existe.
pub fn mostrar(app: &AppHandle) {
    if let Some(j) = app.get_webview_window("principal") {
        let _ = j.unminimize();
        let _ = j.show();
        let _ = j.set_focus();
        return;
    }
    let app = app.clone();
    // Injetada antes de qualquer script: a tela já nasce no tema escolhido.
    let aparencia = serde_json::to_string(&app.state::<Arc<Servico>>().config().aparencia).unwrap_or_default();
    // Fora da thread do evento: no Windows, criar a janela dentro dele trava.
    std::thread::spawn(move || {
        let r = WebviewWindowBuilder::new(&app, "principal", WebviewUrl::default())
            .title("Sentinela")
            .inner_size(1120.0, 740.0)
            .min_inner_size(960.0, 620.0)
            .decorations(false)
            .shadow(true)
            .initialization_script(format!("window.__APARENCIA__ = {aparencia};"))
            .center()
            .build();
        if let Err(e) = r {
            anotar(&format!("não consegui abrir a janela: {e}"));
        }
    });
}

/// `Downloads\Sentinela`, onde quer que o usuário tenha posto a pasta Downloads.
pub fn pasta_dos_relatorios() -> Option<PathBuf> {
    let downloads = dirs::download_dir().or_else(|| Some(dirs::home_dir()?.join("Downloads")))?;
    Some(downloads.join("Sentinela"))
}

/// O `sentinela` que veio no mesmo pacote.
pub fn programa() -> Option<PathBuf> {
    let nome = if cfg!(windows) { "sentinela.exe" } else { "sentinela" };
    let caminho = std::env::current_exe().ok()?.with_file_name(nome);
    caminho.is_file().then_some(caminho)
}

/// Na primeira abertura, instala os comandos no Copilot e liga o início automático.
/// Depois de uma atualização, só atualiza o que já estava instalado.
fn preparar(app: &AppHandle, servico: &Servico) {
    let primeira = !servico.config().apresentado;
    let (Ok(destino), Some(programa)) = (instalacao::pasta_do_usuario(), programa()) else {
        return;
    };
    let situacao = instalacao::situacao(&destino);
    if primeira || situacao == Instalada::OutraVersao {
        if let Err(e) = instalacao::instalar(&destino, &instalacao::chamada(&programa)) {
            anotar(&format!("comandos do Copilot: {e}"));
        }
    }
    if primeira {
        if !cfg!(debug_assertions) {
            let _ = app.autolaunch().enable();
        }
        let _ = servico.mudar_config(|c| {
            c.apresentado = true;
            Ok(())
        });
    }
}

/// As threads: o relógio, quem roda os jobs e quem avisa a tela.
fn trabalhar(app: &AppHandle, servico: Arc<Servico>, mudou: Arc<AtomicBool>) {
    std::thread::spawn({
        let servico = servico.clone();
        move || servico.copiar_pendentes()
    });
    std::thread::spawn({
        let servico = servico.clone();
        move || loop {
            if let Err(e) = servico.conferir_relogio(Local::now()) {
                anotar(&format!("agendador: {e}"));
            }
            std::thread::sleep(Duration::from_secs(20));
        }
    });
    // Uma por projeto possível. Quem decide quantas trabalham é o ritmo dos Ajustes.
    for _ in 0..MAXIMO_DE_PROJETOS {
        let (app, servico) = (app.clone(), servico.clone());
        std::thread::spawn(move || loop {
            match servico.trabalhar() {
                Some(aviso) if aviso.mostrar => notificar(&app, &servico, &aviso),
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(500)),
            }
        });
    }
    // Um job registra muitas linhas por segundo: junta os avisos.
    let app = app.clone();
    std::thread::spawn(move || loop {
        if mudou.swap(false, Ordering::Relaxed) {
            let _ = app.emit("mudou", ());
            bandeja::atualizar(&app);
        }
        std::thread::sleep(Duration::from_millis(300));
    });
}

fn notificar(app: &AppHandle, servico: &Servico, aviso: &Aviso) {
    let t = |c| bandeja::texto(c, &servico.idioma());
    let (j, r) = (&aviso.job, &aviso.resumo);
    let contagem = format!(
        "{}: {}. {}: {}, {}: {}",
        t("novos"),
        r.novos,
        t("criticos"),
        r.critical,
        t("altos"),
        r.high
    );
    let corpo = if aviso.projetos > 1 {
        let falhas = match aviso.falharam.join(", ") {
            f if f.is_empty() => f,
            f => format!(". {}: {f}", t("falhou")),
        };
        format!("{} {}. {contagem}{falhas}", aviso.projetos, t("projetos"))
    } else if j.estado == Estado::Concluido {
        contagem
    } else {
        format!("{}: {}", t("falhou"), j.erro.as_deref().unwrap_or("?"))
    };
    let _ = app.notification().builder().title(&j.nome).body(corpo).show();
}

fn falha_ao_abrir(mensagem: &str) {
    // Antes do Tauri existir, o jeito mais simples de avisar é um arquivo ao lado dos dados.
    if let Ok(p) = pasta_dos_dados() {
        let _ = std::fs::write(p.join("erro-ao-abrir.txt"), mensagem);
    }
}
