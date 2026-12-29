//! Os arquivos do relatório: Markdown (escrito aqui), HTML (ver `painel.rs`), SARIF e JSON.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::comparacao::{Item, Produto};
use crate::erro::Resultado;
use crate::especialistas::por_id;
use crate::execucao::{Execucao, Modo};
use crate::idioma;
use crate::julgamento::{Angulo, Escolha, Severidade, Situacao};
use crate::painel::Painel;
use crate::repo::{compacto, gravar, gravar_json, Repo};
use crate::{achados::Julgado, sarif};

/// Grava tudo na pasta da execução e devolve o caminho do HTML.
pub fn gravar_tudo(produto: &Produto, repo: &Repo, pasta: &Path) -> Resultado<PathBuf> {
    gravar(&pasta.join("relatorio.md"), &markdown(produto))?;
    let painel = Painel::montar(produto, repo);
    gravar_json(&pasta.join("relatorio.json"), &painel)?;
    let html_em = pasta.join("relatorio.html");
    gravar(&html_em, &painel.html())?;
    gravar_json(&pasta.join("relatorio.sarif"), &sarif::exportar(produto))?;
    // Por último: é a existência dele que diz que a execução terminou.
    gravar_json(&pasta.join("resultado.json"), produto)?;
    Ok(html_em)
}

/// O texto veio do modelo ou do código: nada nele pode virar marcação.
fn md(texto: &str) -> String {
    let mut saida = String::new();
    for c in compacto(texto).chars() {
        if r"\`*_[]<>|&#~".contains(c) {
            saida.push('\\');
        }
        saida.push(c);
    }
    saida
}

fn codigo(texto: &str) -> String {
    // Dentro de uma tabela, a barra vertical separaria colunas mesmo entre crases.
    let t = compacto(texto).replace('|', "¦");
    let maior = t.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let cerca = "`".repeat(maior + 1);
    let espaco = if maior > 0 { " " } else { "" };
    format!("{cerca}{espaco}{t}{espaco}{cerca}")
}

pub fn markdown(p: &Produto) -> String {
    let e = &p.execucao;
    let t = |chave: &str| idioma::t(chave, &e.idioma);
    let sev = |s: Severidade| idioma::t(&s.to_string(), &e.idioma);
    let itens: HashMap<String, Item> = p.itens().into_iter().map(|i| (i.id.clone(), i)).collect();
    let selo = |id: &str| -> String {
        let Some(i) = itens.get(id) else {
            return String::new();
        };
        let novo = !p.mudanca.primeira && p.mudanca.novos.contains(&i.impressao);
        if novo {
            format!(" · **{}**", t("novo"))
        } else {
            String::new()
        }
    };
    let aberto = |id: &str| itens.get(id).is_some_and(|i| !p.mudanca.aceitos.contains(&i.chave()));

    let mut s: Vec<String> = vec![];
    let mut linha = |texto: String| s.push(texto);
    linha(format!("# {}\n", t("titulo")));
    for x in sobre(e) {
        linha(format!("- {}", md(&x)));
    }
    linha(format!("- {}: {}\n", t("inicio"), e.inicio.format("%Y-%m-%d %H:%M")));

    let r = p.resumo();
    linha(format!(
        "| {} | {} | {} | {} | {} | {} |\n| --- | --- | --- | --- | --- | --- |\n| {} | {} | {} | {} | {} | {} |\n",
        t("critical"),
        t("high"),
        t("medium"),
        t("low"),
        t("novos"),
        t("inconclusivos"),
        r.critical,
        r.high,
        r.medium,
        r.low,
        r.novos,
        r.inconclusivos
    ));

    if !p.mudanca.sumiram.is_empty() {
        linha(format!("## {}\n", t("mudou")));
        for x in &p.mudanca.sumiram {
            let como = if x.corrigido {
                t("corrigido")
            } else {
                t("nao_reapareceu")
            };
            linha(format!("- {} ({}): {como}", md(&x.titulo), codigo(&x.local)));
        }
        linha(String::new());
    }

    let achados = |s: Situacao| p.achados.iter().filter(move |j| j.situacao == s);
    if p.fez.ia {
        linha(format!("## {}\n", t("confirmados")));
        let mut algum = false;
        for j in achados(Situacao::Confirmado).filter(|j| aberto(&j.achado.id)) {
            algum = true;
            let d = &j.achado.dados;
            let divergiu = j.votos.iter().any(|v| v.voto == Escolha::Refuta);
            linha(format!("### {}. {}\n", j.achado.id, md(&d.titulo)));
            linha(format!(
                "**{}** · {} · {}{}{}{}{}\n",
                j.severidade.map_or("?", sev),
                d.cwe,
                codigo(&format!("{}:{}", d.arquivo, d.linha)),
                if d.simbolo.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", codigo(&d.simbolo))
                },
                match nomes([&d.especialista], &e.idioma) {
                    n if n.is_empty() => n,
                    n => format!(" · {n}"),
                },
                selo(&j.achado.id),
                if divergiu {
                    format!(" · **{}**", t("divergencia"))
                } else {
                    String::new()
                }
            ));
            linha(format!(
                "{}\n",
                if d.de_segredo() {
                    t("omitido").to_string()
                } else {
                    codigo(&d.trecho)
                }
            ));
            linha(format!("**{}.** {}\n", t("cenario"), md(&d.cenario)));
            if !d.caminho.is_empty() {
                let passos: Vec<_> = d.caminho.iter().map(|c| codigo(c)).collect();
                linha(format!("**{}.** {}\n", t("caminho"), passos.join(" → ")));
            }
            if !d.recomendacao.is_empty() {
                linha(format!("**{}.** {}\n", t("recomendacao"), md(&d.recomendacao)));
            }
            if !d.origem.is_empty() {
                linha(format!("**{}.** {}\n", t("origem"), md(&d.origem)));
            }
            linha(votos(j, &e.idioma));
        }
        if !algum {
            linha(format!("{}\n", t("nenhum")));
        }
    }

    let segredos: Vec<_> = p.segredos.iter().filter(|x| aberto(&x.id)).collect();
    if !segredos.is_empty() {
        linha(format!("## {}\n\n{}\n", t("segredos"), t("nota_segredos")));
        linha(format!(
            "| | {} | {} | {} |\n| --- | --- | --- | --- |",
            t("severidade"),
            t("tipo"),
            t("local")
        ));
        for x in segredos {
            let onde = match &x.commit {
                Some(c) => format!(" ({}, {})", t("no_historico"), codigo(&c[..c.len().min(12)])),
                None => String::new(),
            };
            linha(format!(
                "| {} | {}{} | {} | {}{onde} |",
                x.id,
                sev(x.severidade),
                selo(&x.id),
                md(&x.nome),
                codigo(&format!("{}:{}", x.arquivo, x.linha))
            ));
        }
        linha(String::new());
    }

    let dependencias: Vec<_> = p.dependencias.iter().filter(|x| aberto(&x.id)).collect();
    if !dependencias.is_empty() {
        linha(format!("## {}\n\n{}\n", t("dependencias"), t("nota_dependencias")));
        linha(format!(
            "| | {} | {} | {} | {} | {} |\n| --- | --- | --- | --- | --- | --- |",
            t("severidade"),
            t("pacote"),
            t("corrigida"),
            t("resumo"),
            t("local")
        ));
        for x in dependencias {
            let nota = if x.com_nota {
                String::new()
            } else {
                format!(" ({})", t("sem_nota"))
            };
            linha(format!(
                "| {} | {}{nota}{} | {}{} | {} | {}: {} | {} |",
                x.id,
                sev(x.severidade),
                selo(&x.id),
                md(&format!("{} {}", x.pacote, x.versao)),
                if x.dev { " (dev)" } else { "" },
                x.corrigida.as_deref().map_or("?".into(), md),
                md(&x.aviso),
                md(&x.resumo),
                codigo(&x.arquivo)
            ));
        }
        linha(String::new());
    }

    let mut aceitos: Vec<_> = itens
        .values()
        .filter(|i| p.mudanca.aceitos.contains(&i.chave()))
        .collect();
    aceitos.sort_by(|a, b| a.id.cmp(&b.id));
    if !aceitos.is_empty() {
        linha(format!("## {}\n", t("aceitos")));
        for i in aceitos {
            linha(format!("- {} · {} ({})", i.id, md(&i.titulo), codigo(&i.local)));
        }
        linha(String::new());
    }

    for (situacao, titulo, nota) in [
        (Situacao::Inconclusivo, t("inconclusivos"), t("nota_inconclusivos")),
        (Situacao::Rejeitado, t("rejeitados"), t("nota_rejeitados")),
    ] {
        if achados(situacao).next().is_none() {
            continue;
        }
        linha(format!("## {titulo}\n\n{nota}\n"));
        for j in achados(situacao) {
            let d = &j.achado.dados;
            linha(format!(
                "### {}. {}\n\n{} · {}\n",
                j.achado.id,
                md(&d.titulo),
                d.cwe,
                codigo(&format!("{}:{}", d.arquivo, d.linha))
            ));
            linha(votos(j, &e.idioma));
        }
    }

    let c = &p.cobertura;
    linha(format!("## {}\n", t("cobertura")));
    if !c.examinado.is_empty() {
        linha(format!("**{}**\n", t("examinado")));
        for x in &c.examinado {
            let caminhos: Vec<_> = x.caminhos.iter().map(|c| codigo(c)).collect();
            let quem = match nomes(&x.especialistas, &e.idioma) {
                n if n.is_empty() => n,
                n => format!(" ({n})"),
            };
            linha(format!("- {}{quem}: {}", md(&x.area), caminhos.join(", ")));
        }
        linha(String::new());
    }
    if !c.fora.is_empty() {
        linha(format!("**{}**\n", t("fora")));
        for x in &c.fora {
            linha(format!("- {}: {}", codigo(&x.caminho), md(&x.motivo)));
        }
        linha(String::new());
    }
    let limites = limites(p);
    for (titulo, lista) in [(t("limites"), &limites), (t("duvidas"), &c.duvidas)] {
        if !lista.is_empty() {
            linha(format!("**{titulo}**\n"));
            for x in lista {
                linha(format!("- {}", md(x)));
            }
            linha(String::new());
        }
    }
    s.join("\n")
}

/// O que foi varrido, uma informação por linha, sem marcação.
pub(crate) fn sobre(e: &Execucao) -> Vec<String> {
    let t = |chave: &str| idioma::t(chave, &e.idioma);
    let alvo = match (e.modo, e.escopo.as_str()) {
        (Modo::Diff, _) => format!("{} {}", t("mudancas_desde"), e.base.as_deref().unwrap_or("?")),
        (_, ".") => t("tudo").into(),
        (_, escopo) => escopo.into(),
    };
    let commit = e.commit.as_ref().map_or(t("sem_git").to_string(), |c| {
        format!("{} {}", t("commit"), &c[..c.len().min(12)])
    });
    let mut saida = vec![
        format!("{alvo} ({}, {})", e.modo, e.nivel),
        if e.alteracoes_locais {
            format!("{commit}, {}", t("locais"))
        } else {
            commit
        },
    ];
    if let Some(q) = e.reaproveitada {
        saida.push(t("reaproveitada").replace("{d}", &q.format("%d/%m/%Y").to_string()));
    }
    saida
}

/// O que limitou a varredura, com os candidatos que não existiam no código.
pub(crate) fn limites(p: &Produto) -> Vec<String> {
    let descartado = idioma::t("descartado", &p.execucao.idioma);
    let descartados = p
        .sem_ancora
        .iter()
        .map(|x| format!("{descartado}, {}:{}: {}", x.arquivo, x.linha, x.motivo));
    p.cobertura.limites.iter().cloned().chain(descartados).collect()
}

/// Os nomes dos especialistas, separados por vírgula.
fn nomes<'a>(ids: impl IntoIterator<Item = &'a String>, idioma: &str) -> String {
    let nomes: Vec<_> = ids.into_iter().filter_map(|i| Some(por_id(i)?.nome(idioma))).collect();
    nomes.join(", ")
}

fn votos(j: &Julgado, idioma: &str) -> String {
    let t = |chave: &str| idioma::t(chave, idioma);
    let nome = |e: Escolha| match e {
        Escolha::Confirma => t("confirma"),
        Escolha::Refuta => t("refuta"),
        Escolha::Incerto => t("incerto"),
    };
    let mut s = format!(
        "| {} | {} | {} |\n| --- | --- | --- |\n",
        t("angulo"),
        t("voto"),
        t("evidencia")
    );
    for a in Angulo::TODOS {
        let angulo = idioma::t(&a.to_string(), idioma);
        match j.votos.iter().find(|v| v.angulo == a) {
            Some(v) => {
                let era = v
                    .era
                    .map_or(String::new(), |e| format!(" ({}: {})", nome(e), t("sem_linha")));
                s += &format!("| {angulo} | {}{era} | {} |\n", nome(v.voto), md(&v.evidencia));
            }
            None => s += &format!("| {angulo} | {} | |\n", t("sem_voto")),
        }
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn texto_do_modelo_nao_vira_marcacao() {
        let ataque = "<img src=x> [clique](javascript:alert(1)) | `a`";
        assert_eq!(md(ataque), r"\<img src=x\> \[clique\](javascript:alert(1)) \| \`a\`");
        assert_eq!(codigo("a `b` | c"), "`` a `b` ¦ c ``");
    }
}
