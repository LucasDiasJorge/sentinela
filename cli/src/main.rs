//! `sentinela`: traduz argumentos em chamadas do núcleo.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

use clap::{Args, Parser, Subcommand};
use sentinela_nucleo::agenda::{pasta_dos_dados, Config, Motor, Provedor, Tarefa};
use sentinela_nucleo::andamento::Recado;
use sentinela_nucleo::comparacao::{aceitar, Item, Produto};
use sentinela_nucleo::dependencias::{consultar, Osv};
use sentinela_nucleo::especialistas::Indicios;
use sentinela_nucleo::execucao::{abrir, iniciar, listar, Modo, Nivel};
use sentinela_nucleo::julgamento::Severidade;
use sentinela_nucleo::painel::{Painel, Projeto};
use sentinela_nucleo::repo::{com_barra, gravar, gravar_json, nomes_dos_projetos, projetos_em, Repo};
use sentinela_nucleo::ritmo::{em_paralelo, Ritmo, Vagas};
use sentinela_nucleo::varredura::{catalogo, fechar_na_pasta, kernel_padrao, varrer, Saida};
use sentinela_nucleo::Travar;
use sentinela_nucleo::{achados, idioma, instalacao, patch, sarif, segredos, Controle, Erro, Resultado};

/// Saiu com problemas acima do limite pedido, e não por erro.
const COM_PROBLEMAS: u8 = 3;

#[derive(Parser)]
#[command(
    name = "sentinela",
    version,
    about = "Security review with AI agents, secrets and dependency checks"
)]
struct Linha {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Install the /security commands in GitHub Copilot
    Setup {
        /// Install in this repository's .github folder instead of your user folder
        #[arg(long)]
        repo: bool,
        /// Remove the commands
        #[arg(long)]
        remove: bool,
    },
    /// Check git, providers and the installed commands
    Doctor,
    /// Print the configured language, or the system's
    Language,
    /// Scan one or more projects from start to finish, without Copilot Chat
    Scan(Varredura),
    /// Find hard-coded secrets
    Secrets {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Only what is staged for commit
        #[arg(long)]
        staged: bool,
        /// Also search the whole git history
        #[arg(long, conflicts_with = "staged")]
        history: bool,
    },
    /// Find dependencies with known vulnerabilities (osv.dev)
    Deps {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// List the specialists that have work in this code, and where
    Specialists {
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
    },
    /// Accept a risk until a date
    Accept {
        run: PathBuf,
        id: String,
        #[arg(long)]
        reason: String,
        #[arg(long, default_value_t = 90)]
        days: u32,
    },
    /// Block commits that add a secret
    #[command(subcommand)]
    Hook(Trava),
    /// Create a run folder (used by /security)
    Start {
        #[arg(long, default_value = "scan")]
        mode: Modo,
        #[arg(long, default_value = "normal")]
        level: Nivel,
        #[arg(long)]
        scope: Option<PathBuf>,
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        lang: Option<String>,
    },
    /// Import a SARIF file into a run (used by /security)
    Import { run: PathBuf, sarif: PathBuf },
    /// Check candidates against the code (used by /security)
    Prepare { run: PathBuf },
    /// Count votes and write the report (used by /security)
    Report {
        run: PathBuf,
        #[arg(long)]
        no_secrets: bool,
        #[arg(long)]
        no_deps: bool,
    },
    /// Rewrite the HTML reports of past runs with this version's page
    Html {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Fix workspace of a finding (used by /security)
    #[command(subcommand)]
    Patch(Oficina),
    /// Remove the fix workspaces of a run
    Clean { run: PathBuf },
}

#[derive(Subcommand)]
enum Trava {
    Install,
    Remove,
}

#[derive(Subcommand)]
enum Oficina {
    Open { run: PathBuf, id: String },
    Show { run: PathBuf, id: String },
    Close { run: PathBuf, id: String },
}

#[derive(Args)]
struct Varredura {
    /// One or more projects. A folder that only holds repositories stands for all of them
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// Projects at the same time (default: the app's setting)
    #[arg(long, value_name = "N")]
    jobs: Option<usize>,
    /// Agents at the same time, across all projects (default: the app's setting)
    #[arg(long, value_name = "N")]
    agents: Option<usize>,
    /// Keep the AI findings of the last run when neither the code nor the options changed
    #[arg(long)]
    reuse: bool,
    /// Continue a run that stopped halfway: only the questions without an answer are asked again
    #[arg(long)]
    resume: bool,
    /// Also write one HTML report with every project
    #[arg(long, value_name = "FILE")]
    combined: Option<PathBuf>,
    /// Review only the changes since this ref
    #[arg(long, value_name = "REF")]
    diff: Option<String>,
    #[arg(long, default_value = "normal", help = "quick, normal or deep")]
    level: Nivel,
    #[arg(long, default_value = "claude", help = "claude or copilot")]
    provider: Provedor,
    /// Model name, as the provider calls it
    #[arg(long, default_value = "")]
    model: String,
    /// low, medium, high...
    #[arg(long, default_value = "")]
    effort: String,
    /// What to prioritize, in plain words
    #[arg(long, default_value = "")]
    focus: String,
    /// Specialist to use in every area, instead of the ones the code suggests (repeatable)
    #[arg(long = "specialist", value_name = "ID")]
    specialists: Vec<String>,
    /// Skip the AI agents: only secrets and dependencies
    #[arg(long)]
    no_ai: bool,
    #[arg(long)]
    no_secrets: bool,
    #[arg(long)]
    no_deps: bool,
    /// Stop asking the model above this cost (Claude Code only)
    #[arg(long, default_value_t = 0.0, value_name = "USD")]
    max_cost: f64,
    #[arg(long, default_value_t = 60)]
    max_minutes: u32,
    #[arg(long)]
    lang: Option<String>,
    /// Exit with code 3 if there is an open problem at this severity or above
    #[arg(long, value_name = "SEVERITY")]
    fail_on: Option<Severidade>,
}

fn main() -> ExitCode {
    match rodar(Linha::parse().comando) {
        Ok(codigo) => codigo,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn rodar(comando: Comando) -> Resultado<ExitCode> {
    let aqui = Path::new(".");
    match comando {
        Comando::Setup { repo, remove } => setup(repo, remove)?,
        Comando::Doctor => doctor()?,
        Comando::Language => println!("{}", lingua(None)),
        Comando::Scan(v) => return scan(v),
        Comando::Secrets { path, staged, history } => {
            let repo = Repo::achar(&path)?;
            let mut achados = if staged {
                segredos::no_commit_em_preparo(&repo)?
            } else {
                segredos::nos_arquivos(&repo, &repo.escopo(&path)?, &|| false)
            };
            if history {
                achados.extend(segredos::no_historico(&repo, &achados, &|| false)?);
            }
            for s in &achados {
                let onde = s
                    .commit
                    .as_ref()
                    .map_or(String::new(), |c| format!(" (commit {})", &c[..12]));
                println!(
                    "{:<4} {:<8} {}:{}{onde}  {}",
                    s.id, s.severidade, s.arquivo, s.linha, s.nome
                );
                println!("              {}", s.trecho);
            }
            if achados.is_empty() {
                if !staged {
                    println!("nenhum segredo encontrado");
                }
            } else {
                eprintln!(
                    "{} segredo(s). Falso positivo? Comente a linha com sentinela:allow",
                    achados.len()
                );
                return Ok(ExitCode::from(COM_PROBLEMAS));
            }
        }
        Comando::Deps { path } => {
            let repo = Repo::achar(&path)?;
            let c = consultar(&repo, &repo.escopo(&path)?, &Osv::novo())?;
            for v in &c.vulneraveis {
                println!(
                    "{:<4} {:<8} {} {} -> {}  {}{}  {}",
                    v.id,
                    v.severidade,
                    v.pacote,
                    v.versao,
                    v.corrigida.as_deref().unwrap_or("sem correção"),
                    v.aviso,
                    if v.dev { " (dev)" } else { "" },
                    v.arquivo
                );
                println!("              {}", v.resumo);
            }
            c.avisos.iter().for_each(|a| eprintln!("aviso: {a}"));
            println!("{} pacote(s), {} aviso(s)", c.pacotes, c.vulneraveis.len());
        }
        Comando::Specialists { paths } => {
            // Um diff cita também arquivos que ele apagou.
            let existem: Vec<_> = paths.iter().filter(|p| p.exists()).collect();
            let repo = Repo::achar(existem.first().map_or(aqui, |p| p.as_path()))?;
            let mut arquivos = vec![];
            for p in existem {
                arquivos.extend(repo.arquivos(&repo.escopo(p)?));
            }
            let indicios = Indicios::procurar(&repo, &arquivos);
            let lista = catalogo(&indicios, &[".".into()]);
            print!(
                "{}",
                if lista.is_empty() {
                    "nenhum indício: use autorizacao e injecao\n"
                } else {
                    &lista
                }
            );
        }
        Comando::Accept { run, id, reason, days } => {
            let (repo, pasta, _) = abrir(&run)?;
            let a = aceitar(&repo, &pasta, &id, &reason, days)?;
            println!("aceito até {}: {} ({})", a.ate, a.titulo, a.local);
        }
        Comando::Hook(Trava::Install) => {
            println!(
                "trava em {}",
                segredos::instalar_trava(&Repo::achar(aqui)?, &std::env::current_exe()?)?
            );
        }
        Comando::Hook(Trava::Remove) => {
            let saiu = segredos::remover_trava(&Repo::achar(aqui)?)?;
            println!(
                "{}",
                if saiu {
                    "trava removida"
                } else {
                    "não havia trava da Sentinela"
                }
            );
        }
        Comando::Start {
            mode,
            level,
            scope,
            base,
            lang,
        } => {
            let repo = Repo::achar(aqui)?;
            let escopo = scope.map_or(Ok(".".into()), |s| repo.escopo(&s))?;
            let (pasta, e) = iniciar(&repo, mode, level, &escopo, base.as_deref(), &lingua(lang))?;
            println!("execução: {}", com_barra(&pasta));
            println!("raiz: {}", com_barra(&repo.raiz));
            println!(
                "commit: {}{}",
                e.commit.as_deref().unwrap_or("(sem git)"),
                if e.alteracoes_locais {
                    " + alterações locais"
                } else {
                    ""
                }
            );
            if let Some(b) = &e.base {
                println!("base: {b}, {} arquivo(s) no diff", e.arquivos.len());
                e.arquivos.iter().for_each(|a| println!("  {a}"));
                if !e.fora_do_git.is_empty() {
                    println!("novos, fora do git e do diff:");
                    e.fora_do_git.iter().for_each(|a| println!("  {a}"));
                }
            }
        }
        Comando::Import { run, sarif: arquivo } => {
            let (repo, pasta, _) = abrir(&run)?;
            let c = sarif::importar(&arquivo, &repo)?;
            gravar_json(&pasta.join("candidatos.json"), &c)?;
            println!("{} resultado(s) importado(s)", c.len());
        }
        Comando::Prepare { run } => {
            let (repo, pasta, _) = abrir(&run)?;
            let p = achados::preparar_na_pasta(&repo, &pasta)?;
            println!(
                "{} achado(s) para contestar, {} repetido(s), {} sem âncora",
                p.achados.len(),
                p.repetidos,
                p.sem_ancora.len()
            );
            for a in &p.achados {
                println!(
                    "  {} {} {}:{} {}",
                    a.id, a.dados.cwe, a.dados.arquivo, a.dados.linha, a.dados.titulo
                );
            }
            for s in &p.sem_ancora {
                println!("  sem âncora: {}:{} ({})", s.arquivo, s.linha, s.motivo);
            }
        }
        Comando::Report {
            run,
            no_secrets,
            no_deps,
        } => {
            let (repo, pasta, e) = abrir(&run)?;
            let osv = Osv::novo();
            let fonte = (!no_deps).then_some(&osv as _);
            let s = fechar_na_pasta(&repo, &pasta, e, !no_secrets, fonte, &|l| eprintln!("· {l}"))?;
            mostrar(&s);
        }
        Comando::Html { path } => {
            let repo = Repo::achar(&path)?;
            for pasta in listar(&repo) {
                // Uma execução que parou no meio não tem resultado, nem relatório.
                if pasta.join("resultado.json").is_file() {
                    Painel::regravar_html(&repo, &pasta)?;
                    println!("{}", com_barra(&pasta.join("relatorio.html")));
                }
            }
        }
        Comando::Patch(o) => return oficina(o),
        Comando::Clean { run } => {
            let (repo, pasta, _) = abrir(&run)?;
            println!("{} oficina(s) removida(s)", patch::limpar(&repo, &pasta)?);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// O pedido, o configurado no app ou o do sistema, nessa ordem.
fn lingua(pedida: Option<String>) -> String {
    let configurada = || Some(Config::ler(&pasta_dos_dados().ok()?).ok()?.idioma);
    idioma::resolver(pedida.or_else(configurada).as_deref())
}

fn setup(no_repo: bool, remover: bool) -> Resultado<()> {
    let destino = if no_repo {
        instalacao::pasta_do_repositorio(Path::new("."))?
    } else {
        instalacao::pasta_do_usuario()?
    };
    if remover {
        instalacao::remover(&destino)?;
        println!("comandos removidos de {}", destino.display());
        return Ok(());
    }
    // No repositório, o caminho desta máquina não serve para os colegas.
    let chamada = if no_repo {
        "sentinela".into()
    } else {
        instalacao::chamada(&std::env::current_exe()?)
    };
    let n = instalacao::instalar(&destino, &chamada)?;
    println!("{n} arquivos em {}", destino.display());
    println!("Reabra o VS Code e digite /security no chat do Copilot, no modo Agent.");
    if no_repo {
        println!("Cada pessoa do time precisa do sentinela no PATH.");
    }
    if instalacao::kit_antigo(&destino) {
        println!("O kit antigo (/seguranca) ainda está instalado. Para tirá-lo, apague:");
        println!("  {}", destino.join("skills/seguranca").display());
        println!("  {}", destino.join("agents/seguranca-*.agent.md").display());
    }
    Ok(())
}

fn doctor() -> Resultado<()> {
    let marca = |ok: bool| if ok { "ok   " } else { "falta" };
    let git = sentinela_nucleo::repo::git(Path::new("."), &["--version"]);
    println!("{} git", marca(git.is_ok()));
    for p in Provedor::TODOS {
        println!(
            "{} {} (para varrer pelo terminal e pelo agendador)",
            marca(p.instalado()),
            p.programa()
        );
    }
    let situacao = instalacao::situacao(&instalacao::pasta_do_usuario()?);
    let texto = match situacao {
        instalacao::Instalada::Sim => "ok    comandos /security no Copilot",
        instalacao::Instalada::OutraVersao => "velho comandos /security de outra versão: rode sentinela setup",
        instalacao::Instalada::Nao => "falta comandos /security no Copilot: rode sentinela setup",
    };
    println!("{texto}");
    println!("      idioma: {}", lingua(None));
    Ok(())
}

fn scan(v: Varredura) -> Resultado<ExitCode> {
    let mut pastas: Vec<PathBuf> = v.paths.iter().flat_map(|p| projetos_em(p)).collect();
    pastas.dedup();
    let modelo = Tarefa {
        pasta: PathBuf::new(),
        modo: if v.diff.is_some() { Modo::Diff } else { Modo::Scan },
        base: v.diff.unwrap_or_default(),
        nivel: v.level,
        foco: v.focus,
        especialistas: v.specialists,
        ia: !v.no_ai,
        reaproveitar: v.reuse,
        continuar: v.resume,
        segredos: !v.no_secrets,
        dependencias: !v.no_deps,
        motor: Motor {
            provedor: v.provider,
            modelo: v.model,
            esforco: v.effort,
        },
        limite_minutos: v.max_minutes,
        limite_usd: v.max_cost,
    };
    let idioma = lingua(v.lang);
    let varios = pastas.len() > 1;
    // Com "." o nome está no caminho inteiro.
    let reais: Vec<PathBuf> = pastas
        .iter()
        .map(|p| std::path::absolute(p).unwrap_or(p.clone()))
        .collect();
    let nomes = nomes_dos_projetos(&reais);
    let do_app = pasta_dos_dados()
        .and_then(|p| Config::ler(&p))
        .unwrap_or_default()
        .ritmo;
    let ritmo = Ritmo {
        projetos: v.jobs.unwrap_or(do_app.projetos),
        agentes: v.agents.unwrap_or(do_app.agentes),
    };
    ritmo.conferir()?;
    let vagas = Vagas::novas(ritmo.agentes);
    let alvos: Vec<_> = pastas
        .into_iter()
        .zip(nomes)
        .map(|(pasta, nome)| (pasta, nome, vagas.vez()))
        .collect();
    // O resultado de cada um sai inteiro: com vários ao mesmo tempo, as linhas se misturariam.
    let tela = Mutex::new(());
    let feitos = em_paralelo(&alvos, ritmo.projetos, |(pasta, nome, vez)| {
        let prefixo = if varios { format!("[{nome}] ") } else { String::new() };
        let controle = Controle::novo().ao_progresso({
            let prefixo = prefixo.clone();
            move |l| eprintln!("  {prefixo}{l}")
        });
        let tarefa = Tarefa {
            pasta: pasta.clone(),
            ..modelo.clone()
        };
        let feito = varrer(&tarefa, &idioma, &kernel_padrao, &Osv::novo(), &controle, vez, &|r| {
            if let Recado::Linha(l) = r {
                eprintln!("· {prefixo}{l}")
            }
        });
        let _tela = tela.travar();
        if varios {
            println!("\n== {nome}");
        }
        match &feito {
            Ok(s) => mostrar(s),
            Err(e) if varios => eprintln!("erro em {nome}: {e}"),
            Err(_) => {}
        }
        feito
    });
    let (mut grave, mut falhou, mut partes) = (false, false, vec![]);
    for ((_, nome, _), feito) in alvos.into_iter().zip(feitos) {
        let mut projeto = Projeto {
            nome,
            ..Default::default()
        };
        let saida = match feito {
            Ok(s) => s,
            // Um projeto que falha não impede os outros.
            Err(e) if varios => {
                falhou = true;
                projeto.erro = Some(e.to_string());
                partes.push((projeto, None));
                continue;
            }
            Err(e) => return Err(e),
        };
        grave |= v
            .fail_on
            .is_some_and(|limite| saida.produto.abertos().iter().any(|i| i.severidade >= limite));
        if v.combined.is_some() {
            let (repo, pasta, _) = abrir(saida.relatorio.parent().unwrap_or(Path::new(".")))?;
            projeto.raiz = com_barra(&repo.raiz);
            projeto.relatorio = Some(com_barra(&saida.relatorio));
            partes.push((projeto, Some(Painel::da_pasta(&repo, &pasta)?)));
        }
    }
    if let Some(arquivo) = v.combined {
        let nome = idioma::t("titulo", &idioma);
        gravar(&arquivo, &Painel::juntar(nome, &idioma, partes).html())?;
        println!("\nreunido: {}", com_barra(&arquivo));
    }
    Ok(match (falhou, grave) {
        (true, _) => ExitCode::FAILURE,
        (_, true) => ExitCode::from(COM_PROBLEMAS),
        _ => ExitCode::SUCCESS,
    })
}

fn mostrar(s: &Saida) {
    let p: &Produto = &s.produto;
    let r = p.resumo();
    println!(
        "critical {}, high {}, medium {}, low {}; novos: {}; corrigidos: {}; inconclusivos: {}",
        r.critical, r.high, r.medium, r.low, r.novos, r.corrigidos, r.inconclusivos
    );
    let mut itens: Vec<Item> = p.abertos();
    itens.sort_by_key(|i| std::cmp::Reverse(i.severidade));
    for i in itens.iter().take(20) {
        let novo = if p.mudanca.novos.contains(&i.impressao) {
            "novo"
        } else {
            ""
        };
        println!("  {:<4} {:<8} {novo:<4} {}  {}", i.id, i.severidade, i.local, i.titulo);
    }
    if itens.len() > 20 {
        println!("  … mais {} no relatório", itens.len() - 20);
    }
    println!("relatório: {}", com_barra(&s.relatorio));
    if s.gasto.custo_usd > 0.0 {
        println!("custo: US$ {:.2} em {} chamada(s)", s.gasto.custo_usd, s.gasto.chamadas);
    }
}

fn oficina(o: Oficina) -> Resultado<ExitCode> {
    match o {
        Oficina::Open { run, id } => {
            let (repo, pasta, _) = abrir(&run)?;
            let (oficina, mudou) = patch::abrir(&repo, &pasta, &id)?;
            println!("oficina: {}", com_barra(&oficina));
            if mudou {
                println!("AVISO: o arquivo mudou desde a varredura; o patch pode não aplicar");
            }
        }
        Oficina::Show { run, id } => {
            let (_, pasta, _) = abrir(&run)?;
            let p = patch::mostrar(&pasta, &id)?;
            println!(
                "diff: {}\nsha: {}\narquivos:\n{}",
                com_barra(&p.diff),
                p.sha,
                p.arquivos
            );
        }
        Oficina::Close { run, id } => {
            let (repo, pasta, _) = abrir(&run)?;
            match patch::fechar(&repo, &pasta, &id)? {
                patch::Fecho::Recusado(motivos) => {
                    println!("{id} recusado:\n  - {}", motivos.join("\n  - "));
                    return Ok(ExitCode::from(COM_PROBLEMAS));
                }
                patch::Fecho::Aprovado { patch, aplica, testado } => {
                    println!("patch: {}", com_barra(&patch));
                    if !aplica {
                        println!("AVISO: não aplica no checkout atual");
                    }
                    if !testado {
                        println!("AVISO: nenhum teste do projeto cobriu a mudança");
                    }
                }
            }
        }
    }
    Ok::<_, Erro>(ExitCode::SUCCESS)
}
