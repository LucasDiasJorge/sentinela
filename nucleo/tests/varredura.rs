//! A varredura e o agendador do começo ao fim, com um modelo de mentira.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{Duration, Local};
use semantic_kernel_rs::prelude::*;
use sentinela_nucleo::agenda::{Agenda, Tarefa};
use sentinela_nucleo::andamento::{Etapa, Recado};
use sentinela_nucleo::comparacao::aceitar;
use sentinela_nucleo::dependencias::Fonte;
use sentinela_nucleo::execucao::Nivel;
use sentinela_nucleo::julgamento::Situacao;
use sentinela_nucleo::painel::{Estado as EstadoDoItem, Painel, Projeto};
use sentinela_nucleo::repo::{git, Repo};
use sentinela_nucleo::ritmo::{Ritmo, Vagas};
use sentinela_nucleo::servico::{Estado, Servico};
use sentinela_nucleo::varredura::{varrer, Medidor, Saida};
use sentinela_nucleo::Erro as Falha;
use serde_json::{json, Value};

struct SemRede;
impl Fonte for SemRede {
    fn pedir(&self, _: &str, _: Option<Value>) -> Result<Value, Falha> {
        Ok(json!({ "results": [] }))
    }
}

fn projeto() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let g = |a: &[&str]| git(t.path(), a).unwrap();
    g(&["init", "-q"]);
    g(&["config", "user.email", "t@t"]);
    g(&["config", "user.name", "Teste"]);
    g(&["config", "commit.gpgsign", "false"]);
    std::fs::write(
        t.path().join("notas.js"),
        "function nota(id) {\n  return db.find(id);\n}\n",
    )
    .unwrap();
    g(&["add", "."]);
    g(&["commit", "-qm", "a"]);
    t
}

/// As instruções de sistema de cada pedido, para conferir o que cada agente recebeu.
type Recebidas = Arc<Mutex<Vec<(String, String)>>>;

#[test]
fn cada_area_recebe_os_especialistas_do_que_existe_nela() {
    let p = projeto();
    std::fs::write(
        p.path().join("nfe.js"),
        "const senha = 'k8Zq2Lm9Xw4Rt7';\nassinar(infNFe);\nel.innerHTML = nota.obs;\n", // sentinela:allow
    )
    .unwrap();
    let recebidas = Recebidas::default();
    let nucleo = |ids: Value| {
        let recebidas = recebidas.clone();
        move |pasta: &Path, m: Medidor| {
            let (recebidas, ids) = (recebidas.clone(), ids.clone());
            let motor = move |p: &Pedido, _: &Contexto| -> Resultado<Resposta> {
                recebidas.lock().unwrap().push((p.agente.clone(), p.sistema.clone()));
                Ok(Resposta::de_json(match p.agente.as_str() {
                    "mapeador" => {
                        assert!(p.mensagem.contains("- `documentos-fiscais`:"), "{}", p.mensagem);
                        json!({ "resumo": "r", "areas": [{ "nome": "Notas", "caminhos": ["nfe.js"], "especialistas": ids }] })
                    }
                    "cacador" => {
                        json!({ "candidatos": [{ "titulo": "XSS", "arquivo": "nfe.js", "linha": 3, "trecho": "el.innerHTML = nota.obs;", "cwe": "CWE-79", "especialista": "web-cliente", "cenario": "c", "caminho": ["nfe.js:1", "nfe.js:3"], "acesso": "anonimo", "impacto": "total" }] })
                    }
                    _ => {
                        json!({ "votos": [{ "achado": "A1", "angulo": "alcance", "voto": "confirma", "evidencia": "nfe.js:3", "acesso": "anonimo", "impacto": "total" }] })
                    }
                }))
            };
            Ok(Kernel::construtor()
                .motor_chamado("claude", motor)
                .filtro(m)
                .pasta(pasta)
                .construir()?)
        }
    };
    let varrer = |t: &Tarefa, ids: Value| {
        varrer(
            t,
            "pt",
            &nucleo(ids),
            &SemRede,
            &Controle::novo(),
            &Vagas::novas(3).vez(),
            &|_| {},
        )
        .unwrap()
    };
    let dos = |papel: &str| -> Vec<String> {
        let todas = std::mem::take(&mut *recebidas.lock().unwrap());
        todas.into_iter().filter(|(p, _)| p == papel).map(|(_, i)| i).collect()
    };

    // Um id inventado cai, e o caçador recebe os que o mapeador escolheu.
    let mut tarefa = Tarefa::nova(p.path().into());
    let s = varrer(&tarefa, json!(["web-cliente", "inventado", "documentos-fiscais"]));
    let cacadores = dos("cacador");
    assert_eq!(cacadores.len(), 1);
    assert!(cacadores[0].contains("# Navegador e interface web") && cacadores[0].contains("# Documentos fiscais"));
    assert!(!cacadores[0].contains("# Injeção e entrada hostil"));
    let c = &s.produto.cobertura.examinado[0];
    assert_eq!(c.especialistas, ["web-cliente", "documentos-fiscais"]);

    // O relatório leva o código em volta, sem o segredo da linha vizinha.
    let painel = std::fs::read_to_string(s.relatorio.with_extension("json")).unwrap();
    assert!(
        painel.contains("el.innerHTML") && !painel.contains("k8Zq2Lm9"),
        "{painel}"
    );
    let html = std::fs::read_to_string(&s.relatorio).unwrap();
    assert!(html.contains("el.innerHTML") && !html.contains("k8Zq2Lm9"));

    // No profundo, um por especialista. O cético só recebe o que é do assunto do achado.
    tarefa.nivel = Nivel::Deep;
    let s = varrer(&tarefa, json!([]));
    let r = std::mem::take(&mut *recebidas.lock().unwrap());
    let de = |papel: &str| r.iter().filter(|(p, _)| p == papel).map(|(_, i)| i).collect::<Vec<_>>();
    assert_eq!(de("cacador").len(), 3, "fiscal, web e dados");
    assert!(de("cetico")
        .iter()
        .all(|i| i.contains("sanitizador") && !i.contains("tpAmb")));
    // Já não é novo, e o relatório sabe desde quando.
    assert_eq!(s.produto.mudanca.desde.len(), 2);

    // A escolha do usuário vale para todas as áreas.
    tarefa.nivel = Nivel::Normal;
    tarefa.especialistas = vec!["injecao".into()];
    varrer(&tarefa, json!(["web-cliente"]));
    let c = dos("cacador");
    assert!(c[0].contains("# Injeção e entrada hostil") && !c[0].contains("# Navegador e interface web"));
}

/// Um motor que conta as perguntas e, enquanto `quebrado`, não responde às de um ângulo.
fn motor_que_falha(
    chamadas: Arc<AtomicUsize>,
    quebrado: Arc<AtomicUsize>,
) -> impl Fn(&Path, Medidor) -> Result<Kernel, Falha> {
    move |pasta: &Path, m: Medidor| {
        let (chamadas, quebrado) = (chamadas.clone(), quebrado.clone());
        let motor = move |p: &Pedido, c: &Contexto| {
            chamadas.fetch_add(1, Ordering::SeqCst);
            if quebrado.load(Ordering::SeqCst) == 1 && p.mensagem.contains("**defesa**") {
                return Err(Erro::motor("teste", "caiu a conexão"));
            }
            modelo(p, c)
        };
        Ok(Kernel::construtor()
            .motor_chamado("claude", motor)
            .filtro(m)
            .pasta(pasta)
            .construir()?)
    }
}

#[test]
fn continuar_so_pergunta_o_que_ficou_sem_resposta() {
    let p = projeto();
    let (chamadas, quebrado) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(1)));
    let d = tempfile::tempdir().unwrap();
    let fabrica = motor_que_falha(chamadas.clone(), quebrado.clone());
    let s = Arc::new(Servico::abrir(d.path().into(), Box::new(fabrica), Box::new(SemRede), Box::new(|| {})).unwrap());
    let id = s.salvar_agenda(agenda(p.path())).unwrap().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();
    s.trabalhar().unwrap();
    let j = &s.jobs()[0];
    assert_eq!((j.estado, j.incompleto, j.completo()), (Estado::Concluido, true, false));
    // Mapa, caça e três votos; o que falhou ganhou uma segunda tentativa.
    assert_eq!(chamadas.swap(0, Ordering::SeqCst), 6);

    // Voltou a conexão: só o ângulo que faltava é perguntado.
    quebrado.store(0, Ordering::SeqCst);
    assert_eq!(s.retomar(&j.id).unwrap(), 1);
    s.trabalhar().unwrap();
    let j = &s.jobs()[0];
    assert_eq!(chamadas.swap(0, Ordering::SeqCst), 1);
    assert!(j.completo());
    let r = j.resumo.unwrap();
    assert_eq!(
        (r.high, r.novos),
        (1, 1),
        "a metade anterior é a mesma análise: o achado ainda é novo"
    );
    assert!(s.retomar(&j.id).is_ok_and(|n| n == 0), "não sobrou nada");
    let parciais = p.path().join(".sentinela/parciais");
    assert!(std::fs::read_dir(&parciais)
        .unwrap()
        .flatten()
        .all(|i| !i.path().is_dir()));

    // O código mudou no meio: as respostas antigas não valem.
    quebrado.store(1, Ordering::SeqCst);
    s.rodar_agora(&id).unwrap();
    s.trabalhar().unwrap();
    std::fs::write(p.path().join("outro.js"), "novo();\n").unwrap();
    quebrado.store(0, Ordering::SeqCst);
    chamadas.store(0, Ordering::SeqCst);
    let ultimo = s.jobs()[0].id.clone();
    s.retomar(&ultimo).unwrap();
    s.trabalhar().unwrap();
    assert_eq!(chamadas.load(Ordering::SeqCst), 5, "tudo de novo");
}

#[test]
fn fechar_o_app_espera_os_agentes_sairem() {
    let p = projeto();
    let d = tempfile::tempdir().unwrap();
    let (entrou, saiu) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let fabrica = {
        let (entrou, saiu) = (entrou.clone(), saiu.clone());
        move |pasta: &Path, m: Medidor| {
            let (entrou, saiu) = (entrou.clone(), saiu.clone());
            let motor = move |_: &Pedido, c: &Contexto| -> semantic_kernel_rs::Resultado<Resposta> {
                entrou.store(1, Ordering::SeqCst);
                while c.conferir().is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                saiu.store(1, Ordering::SeqCst);
                Err(Erro::Parado)
            };
            Ok(Kernel::construtor()
                .motor_chamado("claude", motor)
                .filtro(m)
                .pasta(pasta)
                .construir()?)
        }
    };
    let s = Arc::new(Servico::abrir(d.path().into(), Box::new(fabrica), Box::new(SemRede), Box::new(|| {})).unwrap());
    let id = s.salvar_agenda(agenda(p.path())).unwrap().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();
    std::thread::scope(|t| {
        t.spawn(|| s.trabalhar());
        while entrou.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        s.encerrar(std::time::Duration::from_secs(5));
        assert_eq!(saiu.load(Ordering::SeqCst), 1, "não pode sobrar agente sozinho");
        assert_eq!(s.jobs()[0].estado, Estado::Parado);
    });
}

#[test]
fn cada_relatorio_ganha_uma_copia_arrumada_por_agendamento_e_data() {
    let projetos: Vec<_> = (0..2).map(|_| projeto()).collect();
    let (d, baixados) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let raiz = baixados.path().join("Sentinela");
    let abrir = || {
        let s = Servico::abrir(d.path().into(), Box::new(kernel), Box::new(SemRede), Box::new(|| {})).unwrap();
        Arc::new(s.com_copias(raiz.clone()))
    };
    let s = abrir();
    s.mudar_config(|c| {
        c.idioma = "pt-BR".into();
        Ok(())
    })
    .unwrap();
    let mut a = agenda(projetos[0].path());
    a.nome = "NF-e: diária".into();
    a.outras = vec![projetos[1].path().into()];
    let id = s.salvar_agenda(a).unwrap().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();
    s.trabalhar().unwrap();
    s.trabalhar().unwrap();

    let jobs = s.lote(&s.jobs()[0].lote);
    let pasta = jobs[0].copia.clone().unwrap();
    assert_eq!(jobs[1].copia.as_ref(), Some(&pasta), "o lote divide uma pasta");
    let data = jobs[0].criado.format("%Y-%m-%d %Hh%M").to_string();
    assert_eq!(pasta, raiz.join("NF-e- diária").join(data));
    let geral = std::fs::read_to_string(pasta.join("Relatório geral.html")).unwrap();
    for j in &jobs {
        let nome = format!("{}.html", j.projeto().trim_start_matches('.'));
        assert!(pasta.join("Projetos").join(&nome).is_file());
        // O link leva à cópia ao lado, e nada diz onde o repositório fica.
        assert!(geral.contains(&format!("\"relatorio\":\"Projetos/{nome}\"")));
        assert!(!geral.contains(&j.tarefa.pasta.display().to_string()));
    }

    // Outra execução no mesmo minuto não escreve por cima da primeira.
    s.rodar_agora(&id).unwrap();
    s.trabalhar().unwrap();
    assert_ne!(s.jobs()[1].copia.as_ref(), Some(&pasta));
    s.trabalhar().unwrap();

    // O que o usuário apagou não volta sozinho, mas o botão refaz.
    std::fs::remove_dir_all(&pasta).unwrap();
    let s = abrir();
    assert_eq!(s.copiar_pendentes(), 0);
    assert!(!pasta.exists());
    assert_eq!(s.pasta_das_copias(&jobs[0].lote).unwrap(), pasta);
    assert!(pasta.join("Relatório geral.html").is_file() && pasta.join("Projetos").is_dir());

    // Desligado não copia. Ao religar, o que ficou para trás é copiado.
    let ligar = |v| {
        s.mudar_config(|c| {
            c.copiar_relatorios = v;
            Ok(())
        })
        .unwrap()
    };
    ligar(false);
    s.rodar_agora(&id).unwrap();
    s.trabalhar().unwrap();
    s.trabalhar().unwrap();
    assert!(s.jobs()[0].copia.is_none() && s.copiar_pendentes() == 0);
    ligar(true);
    assert_eq!(s.copiar_pendentes(), 1, "um lote");
    assert!(s.jobs()[0]
        .copia
        .as_ref()
        .unwrap()
        .join("Relatório geral.html")
        .is_file());
}

/// Responde como cada papel responderia.
fn modelo(p: &Pedido, _: &Contexto) -> Resultado<Resposta> {
    assert_eq!(p.ferramentas, ["Read", "Glob", "Grep"]);
    let r = match p.agente.as_str() {
        "mapeador" => json!({ "resumo": "r", "areas": [{ "nome": "Notas", "caminhos": ["notas.js"] }] }),
        "cacador" => json!({ "candidatos": [
            { "titulo": "Lê nota de outro", "arquivo": "notas.js", "linha": 9, "trecho": "return db.find(id);", "cwe": "CWE-639", "cenario": "troca o id", "acesso": "autenticado", "impacto": "alto" },
            { "titulo": "Inventado", "arquivo": "notas.js", "linha": 1, "trecho": "eval(x)", "cwe": "CWE-95", "cenario": "c" }
        ]}),
        "cetico" => json!({ "votos": [
            { "achado": "A1", "angulo": "alcance", "voto": "confirma", "evidencia": "notas.js:2", "acesso": "autenticado", "impacto": "alto" },
            { "achado": "A9", "angulo": "alcance", "voto": "confirma", "evidencia": "notas.js:2" }
        ]}),
        outro => panic!("{outro}"),
    };
    Ok(Resposta::de_json(r).com_uso(Uso {
        custo_usd: 0.10,
        tokens_entrada: 100,
        tokens_saida: 10,
    }))
}

fn kernel(pasta: &Path, m: Medidor) -> Result<Kernel, Falha> {
    Ok(Kernel::construtor()
        .motor_chamado("claude", modelo)
        .filtro(m)
        .pasta(pasta)
        .construir()?)
}

fn rodar(t: &Tarefa) -> Result<Saida, Falha> {
    varrer(
        t,
        "pt-BR",
        &kernel,
        &SemRede,
        &Controle::novo(),
        &Vagas::novas(3).vez(),
        &|_| {},
    )
}

#[test]
fn varre_compara_com_a_anterior_e_respeita_o_risco_aceito() {
    let p = projeto();
    let tarefa = Tarefa::nova(p.path().into());

    let s = rodar(&tarefa).unwrap();
    // O ângulo é o de quem foi perguntado: três votos iguais viram três ângulos.
    assert_eq!(s.produto.achados.len(), 1);
    assert_eq!(s.produto.achados[0].situacao, Situacao::Confirmado);
    assert_eq!(s.produto.achados[0].achado.dados.linha, 2);
    assert_eq!(s.produto.sem_ancora.len(), 1);
    let r = s.produto.resumo();
    assert_eq!((r.high, r.novos, s.gasto.chamadas), (1, 1, 5));
    let texto = std::fs::read_to_string(s.relatorio.with_extension("md")).unwrap();
    assert!(
        texto.contains("Relatório de segurança") && texto.contains("**Alta**"),
        "{texto}"
    );

    // De novo: o mesmo achado não é mais novo.
    let s2 = rodar(&tarefa).unwrap();
    assert_eq!((s2.produto.resumo().high, s2.produto.resumo().novos), (1, 0));

    // Aceito com validade: some da conta.
    let repo = Repo::achar(p.path()).unwrap();
    let pasta = s2.relatorio.parent().unwrap();
    assert!(aceitar(&repo, pasta, "A1", "curto", 30).is_err());
    aceitar(&repo, pasta, "A1", "só a rede interna chega aqui", 30).unwrap();
    let r = rodar(&tarefa).unwrap().produto.resumo();
    assert_eq!((r.total(), r.aceitos), (0, 1));

    // Corrigido no código: o relatório diz.
    std::fs::write(
        p.path().join("notas.js"),
        "function nota(id, dono) {\n  return db.find({ id, dono });\n}\n",
    )
    .unwrap();
    let s = rodar(&tarefa).unwrap();
    assert!(s.produto.mudanca.sumiram[0].corrigido);
    // Uma execução de antes da 0.4.0 não tem o relatorio.json: a tela sai do resultado.
    let pasta = s.relatorio.parent().unwrap();
    let gravado = Painel::da_pasta(&repo, pasta).unwrap();
    std::fs::remove_file(pasta.join("relatorio.json")).unwrap();
    let refeito = Painel::da_pasta(&repo, pasta).unwrap();
    assert_eq!(gravado.para_a_tela("en"), refeito.para_a_tela("en"));
    // A evolução traz as três de antes e esta, que é a única sem pasta para abrir.
    let totais: Vec<_> = refeito
        .evolucao
        .iter()
        .map(|p| (p.resumo.high, p.pasta.is_empty()))
        .collect();
    assert_eq!(totais, [(1, false), (1, false), (0, false), (0, true)]);
    // Um HTML de uma versão passada é trocado pelo de agora.
    std::fs::write(&s.relatorio, "velho").unwrap();
    Painel::regravar_html(&repo, pasta).unwrap();
    assert!(std::fs::read_to_string(&s.relatorio)
        .unwrap()
        .contains("montarPanorama"));
    assert_eq!(refeito.itens[0].estado, EstadoDoItem::Corrigido);
    // Os relatórios não sujam o repositório; o risco aceito vai para o git.
    let status = git(p.path(), &["status", "--porcelain", "-uall"]).unwrap();
    assert!(
        status.contains(".sentinela/riscos-aceitos.json") && !status.contains("execucoes/2"),
        "{status}"
    );
}

#[test]
fn o_limite_de_custo_para_de_perguntar_e_o_relatorio_diz() {
    let p = projeto();
    let mut tarefa = Tarefa::nova(p.path().into());
    tarefa.limite_usd = 0.15; // mapeador e caçador
    let s = rodar(&tarefa).unwrap();
    assert_eq!(s.gasto.chamadas, 2);
    assert_eq!(s.produto.achados[0].situacao, Situacao::Inconclusivo);
    assert!(s.produto.cobertura.limites.iter().any(|l| l.contains("0.15")));
}

#[test]
fn provedor_que_nao_responde_e_falha_e_nao_relatorio_vazio() {
    let p = projeto();
    let mut tarefa = Tarefa::nova(p.path().into());
    tarefa.nivel = Nivel::Quick;
    let quebrado = |pasta: &Path, m: Medidor| {
        let motor = |_: &Pedido, _: &Contexto| -> Resultado<Resposta> { Err(Erro::motor("Claude Code", "sem login")) };
        Ok(Kernel::construtor()
            .motor_chamado("claude", motor)
            .filtro(m)
            .pasta(pasta)
            .construir()?)
    };
    let r = varrer(
        &tarefa,
        "pt",
        &quebrado,
        &SemRede,
        &Controle::novo(),
        &Vagas::novas(3).vez(),
        &|_| {},
    );
    assert!(r.err().unwrap().to_string().contains("sem login"));
}

#[test]
fn a_barra_so_anda_para_a_frente_e_conta_o_que_terminou() {
    let p = projeto();
    let vistos = Mutex::new(vec![]);
    varrer(
        &Tarefa::nova(p.path().into()),
        "pt",
        &kernel,
        &SemRede,
        &Controle::novo(),
        &Vagas::novas(3).vez(),
        &|r| {
            if let Recado::Andamento(a) = r {
                vistos.lock().unwrap().push(a);
            }
        },
    )
    .unwrap();
    let vistos = vistos.into_inner().unwrap();
    assert!(vistos.windows(2).all(|v| v[0].parte <= v[1].parte), "{vistos:?}");
    let fim = |e: Etapa| {
        let a = vistos.iter().rfind(|a| a.etapa == e).unwrap();
        (a.feitos, a.total)
    };
    assert_eq!(fim(Etapa::Procurando), (1, 1));
    assert_eq!(fim(Etapa::Contestando), (3, 3), "um achado, três ângulos");
    assert!(vistos.last().unwrap().parte < 1.0);
}

fn servico(dados: &Path) -> Arc<Servico> {
    Arc::new(Servico::abrir(dados.into(), Box::new(kernel), Box::new(SemRede), Box::new(|| {})).unwrap())
}

fn agenda(pasta: &Path) -> Agenda {
    Agenda {
        id: String::new(),
        nome: "Diária".into(),
        ativa: true,
        dias: (0..7).collect(),
        hora: Local::now().format("%H:%M").to_string(),
        tarefa: Tarefa::nova(pasta.into()),
        outras: vec![],
        atendida: Local::now(),
    }
}

#[test]
fn o_relogio_enfileira_uma_vez_e_so_avisa_do_que_e_novo() {
    let (p, d) = (projeto(), tempfile::tempdir().unwrap());
    let s = servico(d.path());
    s.salvar_agenda(agenda(p.path())).unwrap();
    assert_eq!(s.conferir_relogio(Local::now()).unwrap(), 0, "criar não dispara");
    assert!(s.livre(Local::now() + Duration::hours(2)));

    let amanha = Local::now() + Duration::days(1) + Duration::minutes(1);
    assert!(!s.livre(amanha - Duration::minutes(2)), "um horário está chegando");
    assert_eq!(s.conferir_relogio(amanha).unwrap(), 1);
    assert!(!s.livre(Local::now() + Duration::hours(2)), "há um job na fila");
    assert_eq!(
        s.conferir_relogio(amanha).unwrap(),
        0,
        "o mesmo horário não dispara duas vezes"
    );
    let aviso = s.trabalhar().unwrap();
    assert_eq!(aviso.job.estado, Estado::Concluido, "{:?}", aviso.job.erro);
    assert!(aviso.mostrar && aviso.job.agendado && aviso.job.relatorio.unwrap().is_file());
    assert!(s.trabalhar().is_none());

    let id = s.config().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();
    assert!(s.rodar_agora(&id).is_err(), "já está na fila");
    assert!(!s.trabalhar().unwrap().mostrar, "nada novo");

    // Reabrir traz o histórico, e um job que ficou no meio aparece como interrompido.
    s.rodar_agora(&id).unwrap();
    drop(s);
    let s = servico(d.path());
    let estados: Vec<_> = s.jobs().iter().map(|j| j.estado).collect();
    assert_eq!(estados, [Estado::Interrompido, Estado::Concluido, Estado::Concluido]);
}

#[test]
fn varios_projetos_viram_um_lote_que_avisa_uma_vez_e_reune_o_relatorio() {
    let (p1, p2, d) = (projeto(), projeto(), tempfile::tempdir().unwrap());
    let s = servico(d.path());
    let mut a = agenda(p1.path());
    // Repetido não entra duas vezes, nem escrito de outro jeito.
    a.outras = vec![p2.path().into(), p1.path().join("."), p2.path().into()];
    let id = s.salvar_agenda(a).unwrap().agendas[0].id.clone();
    assert_eq!(s.config().agendas[0].outras, [p2.path()]);

    s.rodar_agora(&id).unwrap();
    let jobs = s.jobs();
    let lote = jobs[0].lote.clone();
    assert!(!lote.is_empty() && jobs.len() == 2 && jobs[1].lote == lote);
    assert!(s.rodar_agora(&id).is_err(), "um projeto ainda espera");
    // O segundo some antes da vez dele: falha sozinho, sem levar o outro junto.
    std::fs::remove_dir_all(p2.path()).unwrap();
    let primeiro = s.trabalhar().unwrap();
    assert!(!primeiro.mostrar, "ainda falta um");
    let ultimo = s.trabalhar().unwrap();
    assert!(ultimo.mostrar && ultimo.projetos == 2);
    assert_eq!((ultimo.resumo.high, ultimo.falharam.len()), (1, 1));

    let feitos = s.lote(&lote);
    let estados: Vec<_> = feitos.iter().map(|j| j.estado).collect();
    assert_eq!(estados, [Estado::Concluido, Estado::Falhou], "na ordem da lista");
    let repo = Repo::achar(p1.path()).unwrap();
    let pasta = feitos[0].relatorio.as_ref().unwrap().parent().unwrap();
    let projeto = |nome: &str| Projeto {
        nome: nome.into(),
        ..Default::default()
    };
    let um = Painel::da_pasta(&repo, pasta).unwrap();
    let junto = Painel::juntar(
        "Todos",
        "pt",
        vec![
            (projeto("a"), Some(um.clone())),
            (projeto("b"), None),
            (projeto("c"), Some(um)),
        ],
    );
    assert_eq!((junto.resumo.high, junto.itens.len()), (2, 2));
    assert_eq!(
        junto.itens.iter().map(|i| i.projeto).collect::<Vec<_>>(),
        [Some(0), Some(2)]
    );
    // Quem não terminou não pode parecer limpo.
    assert!(
        junto.cobertura.limites.iter().any(|l| l.starts_with("b: ")),
        "{:?}",
        junto.cobertura.limites
    );

    // Parar e apagar valem para o lote.
    s.rodar_agora(&id).unwrap();
    let outro = s.jobs()[0].lote.clone();
    s.parar(&outro);
    assert!(s.trabalhar().is_none());
    assert!(s.lote(&outro).iter().all(|j| j.estado == Estado::Parado));
    s.apagar_job(&outro).unwrap();
    assert_eq!(s.jobs().len(), 2);
}

#[test]
fn roda_varios_ao_mesmo_tempo_ate_o_limite_e_retoma_so_o_que_faltou() {
    let projetos: Vec<_> = (0..4).map(|_| projeto()).collect();
    let d = tempfile::tempdir().unwrap();
    // (projetos agora, pico); cada agente demora um pouco para se sobreporem.
    let em_uso: Arc<Mutex<(Vec<std::path::PathBuf>, usize, usize)>> = Arc::default();
    let nucleo = {
        let em_uso = em_uso.clone();
        move |pasta: &Path, m: Medidor| {
            let em_uso = em_uso.clone();
            let motor = move |p: &Pedido, c: &Contexto| {
                {
                    let mut u = em_uso.lock().unwrap();
                    u.0.push(p.pasta.clone());
                    let mut distintos = u.0.clone();
                    distintos.sort();
                    distintos.dedup();
                    u.1 = u.1.max(distintos.len());
                    u.2 = u.2.max(u.0.len());
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
                let mut u = em_uso.lock().unwrap();
                let i = u.0.iter().position(|x| *x == p.pasta).unwrap();
                u.0.remove(i);
                modelo(p, c)
            };
            Ok(Kernel::construtor()
                .motor_chamado("claude", motor)
                .filtro(m)
                .pasta(pasta)
                .construir()?)
        }
    };
    let s = Arc::new(Servico::abrir(d.path().into(), Box::new(nucleo), Box::new(SemRede), Box::new(|| {})).unwrap());
    s.mudar_config(|c| {
        c.ritmo = Ritmo {
            projetos: 3,
            agentes: 4,
        };
        Ok(())
    })
    .unwrap();
    let mut a = agenda(projetos[0].path());
    a.outras = projetos[1..].iter().map(|p| p.path().into()).collect();
    let id = s.salvar_agenda(a).unwrap().agendas[0].id.clone();
    s.rodar_agora(&id).unwrap();
    let lote = s.jobs()[0].lote.clone();

    let avisos: usize = std::thread::scope(|t| {
        let trabalhadores: Vec<_> = (0..5)
            .map(|_| {
                t.spawn(|| {
                    let mut avisos = 0;
                    while s
                        .jobs()
                        .iter()
                        .any(|j| matches!(j.estado, Estado::Fila | Estado::Rodando))
                    {
                        match s.trabalhar() {
                            Some(a) => avisos += usize::from(a.mostrar),
                            None => std::thread::sleep(std::time::Duration::from_millis(5)),
                        }
                    }
                    avisos
                })
            })
            .collect();
        trabalhadores.into_iter().map(|t| t.join().unwrap()).sum()
    });
    assert_eq!(avisos, 1, "um aviso pelo lote");
    assert!(s.jobs().iter().all(|j| j.andamento.is_none()));
    assert_eq!(Servico::progresso(&s.lote(&lote)), 1.0);
    assert!(s.lote(&lote).iter().all(|j| j.estado == Estado::Concluido));
    let (distintos, agentes) = {
        let u = em_uso.lock().unwrap();
        (u.1, u.2)
    };
    assert!(
        (2..=3).contains(&distintos) && (3..=4).contains(&agentes),
        "{distintos} {agentes}"
    );

    // Parado no meio: volta só o que faltou, com a configuração de agora.
    s.rodar_agora(&id).unwrap();
    let lote = s.jobs()[0].lote.clone();
    s.trabalhar().unwrap();
    s.parar(&lote);
    let mut a = s.config().agendas[0].clone();
    a.tarefa.nivel = Nivel::Quick;
    s.salvar_agenda(a).unwrap();
    assert_eq!(s.retomar(&lote).unwrap(), 3);
    assert!(s.retomar(&lote).is_err(), "já voltou para a fila");
    let jobs = s.lote(&lote);
    assert_eq!(jobs[0].estado, Estado::Concluido);
    assert_eq!(Servico::progresso(&jobs), 0.25, "o que já terminou conta");
    assert!(jobs[1..]
        .iter()
        .all(|j| j.estado == Estado::Fila && j.tarefa.nivel == Nivel::Quick));
    let pastas: Vec<_> = jobs.iter().map(|j| j.tarefa.pasta.clone()).collect();
    assert_eq!(
        pastas,
        projetos.iter().map(|p| p.path().to_path_buf()).collect::<Vec<_>>()
    );
    s.parar(&lote);
}

#[test]
fn codigo_igual_reaproveita_a_ia_e_qualquer_mudanca_refaz() {
    let p = projeto();
    let mut tarefa = Tarefa::nova(p.path().into());
    let chamadas = |t: &Tarefa| rodar(t).unwrap().gasto.chamadas;
    assert_eq!(chamadas(&tarefa), 5);
    tarefa.reaproveitar = true;
    let s = rodar(&tarefa).unwrap();
    assert_eq!(
        (s.gasto.chamadas, s.produto.resumo().high, s.produto.resumo().novos),
        (0, 1, 0)
    );
    assert!(s.produto.execucao.reaproveitada.is_some() && !s.produto.cobertura.examinado.is_empty());
    let texto = std::fs::read_to_string(s.relatorio.with_extension("md")).unwrap();
    assert!(texto.contains("o código é o mesmo"), "{texto}");

    // Outro modelo, outra análise. E o risco aceito não conta como mudança no código.
    tarefa.motor.modelo = "outro".into();
    assert_eq!(chamadas(&tarefa), 5);
    aceitar(
        &Repo::achar(p.path()).unwrap(),
        s.relatorio.parent().unwrap(),
        "A1",
        "só a rede interna chega aqui",
        30,
    )
    .unwrap();
    assert_eq!(chamadas(&tarefa), 0);
    std::fs::write(p.path().join("novo.js"), "x();\n").unwrap();
    assert_eq!(chamadas(&tarefa), 5, "há alteração fora do git");
}

#[test]
fn parar_vale_para_o_que_roda_e_para_o_que_espera() {
    let (p, d) = (projeto(), tempfile::tempdir().unwrap());
    let chamadas = Arc::new(AtomicUsize::new(0));
    let lento = {
        let chamadas = chamadas.clone();
        move |pasta: &Path, m: Medidor| {
            let chamadas = chamadas.clone();
            let motor = move |_: &Pedido, ctx: &Contexto| -> Resultado<Resposta> {
                chamadas.fetch_add(1, Ordering::SeqCst);
                loop {
                    ctx.conferir()?;
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            Ok(Kernel::construtor()
                .motor_chamado("claude", motor)
                .filtro(m)
                .pasta(pasta)
                .construir()?)
        }
    };
    let s = Arc::new(Servico::abrir(d.path().into(), Box::new(lento), Box::new(SemRede), Box::new(|| {})).unwrap());
    s.salvar_agenda(agenda(p.path())).unwrap();
    let mut outra = agenda(p.path());
    outra.nome = "Outra".into();
    let c = s.salvar_agenda(outra).unwrap();
    let roda = s.rodar_agora(&c.agendas[0].id).unwrap();
    let espera = s.rodar_agora(&c.agendas[1].id).unwrap();
    let t = std::thread::spawn({
        let s = s.clone();
        move || s.trabalhar()
    });
    while chamadas.load(Ordering::SeqCst) == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.parar(&espera);
    s.parar(&roda);
    let aviso = t.join().unwrap().unwrap();
    assert!(!aviso.mostrar);
    assert_eq!(s.job(&roda).unwrap().estado, Estado::Parado);
    assert_eq!(s.job(&espera).unwrap().estado, Estado::Parado);
    assert!(s.trabalhar().is_none());
}

/// O caminho até o processo do Claude Code: modelo, esforço e ferramentas chegam lá.
#[cfg(unix)]
#[test]
fn modelo_e_esforco_chegam_ao_claude_code() {
    use std::os::unix::fs::PermissionsExt;
    let (p, d) = (projeto(), tempfile::tempdir().unwrap());
    let exe = d.path().join("claude");
    let args = d.path().join("args");
    std::fs::write(&exe, format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\ncat > /dev/null\necho '{}'\n",
        args.display(),
        json!({ "type": "result", "is_error": false, "result": "", "structured_output": { "candidatos": [] }, "total_cost_usd": 0.02 })
    )).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let real = move |pasta: &Path, m: Medidor| {
        Ok(Kernel::construtor()
            .motor_chamado("claude", ClaudeCode::em(&exe))
            .filtro(m)
            .pasta(pasta)
            .construir()?)
    };
    let mut tarefa = Tarefa::nova(p.path().into());
    tarefa.nivel = Nivel::Quick;
    tarefa.motor.modelo = "opus".into();
    tarefa.motor.esforco = "high".into();
    let s = varrer(
        &tarefa,
        "pt",
        &real,
        &SemRede,
        &Controle::novo(),
        &Vagas::novas(3).vez(),
        &|_| {},
    )
    .unwrap();
    assert!((s.gasto.custo_usd - 0.02).abs() < 1e-9);
    let a = std::fs::read_to_string(args).unwrap();
    for esperado in [
        "--model\nopus\n",
        "--effort\nhigh\n",
        "--tools\nRead,Glob,Grep\n",
        "--permission-mode\ndefault\n",
    ] {
        assert!(a.contains(esperado), "{a}");
    }
}
