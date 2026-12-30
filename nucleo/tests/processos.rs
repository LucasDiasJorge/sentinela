//! Os agentes são processos. Sozinho no arquivo: mexe no PATH, que é do processo inteiro.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sentinela_nucleo::agenda::{Agenda, Tarefa};
use sentinela_nucleo::dependencias::Fonte;
use sentinela_nucleo::servico::{Estado, Servico};
use sentinela_nucleo::varredura::kernel_padrao;
use sentinela_nucleo::Erro;
use serde_json::{json, Value};

struct SemRede;
impl Fonte for SemRede {
    fn pedir(&self, _: &str, _: Option<Value>) -> Result<Value, Erro> {
        Ok(json!({ "results": [] }))
    }
}

/// Um `claude` que nunca responde. Quem bate o ponto é um processo filho dele, como o node por
/// trás do `.cmd` do npm: parar só o de cima não basta.
fn claude_de_mentira(pasta: &Path) {
    if cfg!(windows) {
        let laco = "@echo off\r\n:a\r\necho x>>\"%~dp0ponto.txt\"\r\nping -n 2 127.0.0.1 >nul\r\ngoto a\r\n";
        std::fs::write(pasta.join("laco.cmd"), laco).unwrap();
        std::fs::write(pasta.join("claude.cmd"), "@echo off\r\ncmd /c \"%~dp0laco.cmd\"\r\n").unwrap();
    } else {
        let laco =
            "#!/bin/sh\nd=$(dirname \"$0\")\n(while :; do echo x >> \"$d/ponto.txt\"; sleep 0.3; done) &\nwait\n";
        let alvo = pasta.join("claude");
        std::fs::write(&alvo, laco).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&alvo, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
}

#[test]
fn fechar_o_app_encerra_o_agente_e_os_filhos_dele() {
    let (bin, projeto, dados) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    claude_de_mentira(bin.path());
    let caminhos = std::env::var_os("PATH").unwrap_or_default();
    let novo = std::iter::once(bin.path().to_path_buf()).chain(std::env::split_paths(&caminhos));
    std::env::set_var("PATH", std::env::join_paths(novo).unwrap());
    std::fs::write(projeto.path().join("a.js"), "f(id);\n").unwrap();

    let s = Servico::abrir(
        dados.path().into(),
        Box::new(kernel_padrao),
        Box::new(SemRede),
        Box::new(|| {}),
    );
    let s = Arc::new(s.unwrap());
    let agenda = Agenda {
        id: String::new(),
        nome: "Teste".into(),
        ativa: true,
        dias: vec![0],
        hora: "12:00".into(),
        outras: vec![],
        tarefa: Tarefa::nova(projeto.path().into()),
        atendida: chrono::Local::now(),
    };
    let id = s.salvar_agenda(agenda).unwrap().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();

    let ponto = bin.path().join("ponto.txt");
    let batidas = || std::fs::metadata(&ponto).map_or(0, |m| m.len());
    std::thread::scope(|t| {
        t.spawn(|| s.trabalhar());
        let limite = Instant::now() + Duration::from_secs(30);
        while batidas() == 0 && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(batidas() > 0, "o agente nem começou: {:?}", s.jobs()[0]);
        let antes = Instant::now();
        s.encerrar(Duration::from_secs(8));
        assert!(antes.elapsed() < Duration::from_secs(8), "não saiu a tempo");
    });
    assert_eq!(s.jobs()[0].estado, Estado::Parado);
    std::thread::sleep(Duration::from_millis(300));
    let paradas = batidas();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(batidas(), paradas, "sobrou um processo trabalhando");
}
