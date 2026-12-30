//! Um relatório de mentira para os testes da interface: `painel_de_exemplo <pasta> <itens>`.
//! Grava `dados.json` (o que o app recebe) e `relatorio.html`.

use sentinela_nucleo::painel::Painel;
use serde_json::{json, Value};

fn item(n: usize) -> Value {
    let severidade = ["critical", "high", "medium", "low"][n % 4];
    let estado = ["aberto", "aberto", "aberto", "inconclusivo", "rejeitado", "aberto"][n % 6];
    let arquivo = format!("src/{}/Servico{n}.cs", ["Notas", "Clientes", "Pagamentos"][n % 3]);
    let codigo: Vec<_> = (n + 1..n + 8)
        .map(|l| json!([l, format!("var x{l} = Ler(id); // <script>alert(1)</script>")]))
        .collect();
    json!({
        "id": format!("A{}", n + 1), "tipo": "codigo", "estado": estado, "severidade": severidade,
        "titulo": format!("Consulta {} permite ler dados de outro cliente", n + 1),
        "arquivo": arquivo, "linha": n + 4, "classe": "CWE-639", "novo": n % 5 == 0, "especialista": "autorizacao",
        "cenario": "Um usuário comum troca o id e lê o registro.\nNão há conferência do dono.",
        "recomendacao": "Filtre pelo cliente da sessão.", "codigo": codigo,
        "caminho": [{"local": format!("{arquivo}:{}", n + 4), "texto": "Ler(id)"}],
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let pasta = std::path::PathBuf::from(args.next().ok_or("falta a pasta")?);
    let quantos: usize = args.next().ok_or("falta a quantidade")?.parse()?;
    let itens: Vec<Value> = (0..quantos).map(item).collect();
    let conta = |s: &str| {
        let do_grau = |i: &&Value| i["severidade"] == s && i["estado"] == "aberto";
        itens.iter().filter(do_grau).count()
    };
    let resumo = json!({
        "critical": conta("critical"), "high": conta("high"), "medium": conta("medium"), "low": conta("low"),
        "novos": 2, "corrigidos": 0, "aceitos": 0, "inconclusivos": 1,
    });
    let painel: Painel = serde_json::from_value(json!({
        "nome": "notas-api", "idioma": "pt-BR", "inicio": "2026-12-29T10:00:00-03:00",
        "sobre": ["Alvo: ."], "resumo": resumo, "com_ia": true, "itens": itens,
        "cobertura": {"examinado": [{"area": "Notas", "caminhos": ["src/Notas"], "especialistas": ["autorizacao"]}]},
    }))?;
    std::fs::create_dir_all(&pasta)?;
    std::fs::write(pasta.join("dados.json"), painel.para_a_tela("pt-BR").to_string())?;
    std::fs::write(pasta.join("relatorio.html"), painel.html())?;
    Ok(())
}
