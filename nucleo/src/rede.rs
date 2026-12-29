//! O cliente HTTPS de tudo o que o programa consulta.
//!
//! Quem diz se um certificado vale é o sistema operacional, e não uma lista embutida: em
//! rede de empresa ou com antivírus, o tráfego chega reassinado por uma autoridade que só
//! está instalada na máquina. A verificação continua ligada.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use rustls::{crypto::ring, ClientConfig};
use rustls_platform_verifier::BuilderVerifierExt;

use crate::erro::Erro;

// O `ring` já vem com o ureq. O aviso é sobre troca de chaves pós-quântica, que a
// alternativa só traz com um compilador C e o NASM na máquina de quem compila.
#[allow(deprecated)]
static TLS: LazyLock<Option<Arc<ClientConfig>>> = LazyLock::new(|| {
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .ok()?
        .with_platform_verifier()
        .ok()?
        .with_no_client_auth();
    Some(Arc::new(config))
});

/// `limite` é o tempo da resposta inteira.
pub fn agente(limite: Duration) -> ureq::Agent {
    direto(limite).try_proxy_from_env(true).build()
}

/// Sem olhar o proxy do ambiente.
pub(crate) fn direto(limite: Duration) -> ureq::AgentBuilder {
    let mut b = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(limite)
        .user_agent(concat!("sentinela/", env!("CARGO_PKG_VERSION")));
    // Sem acesso aos certificados do sistema, vale a lista embutida do ureq.
    if let Some(tls) = TLS.as_ref() {
        b = b.tls_config(tls.clone());
    }
    b
}

/// O erro em uma frase, com o que fazer quando o problema é o certificado.
pub fn explicar(com_quem: &str, e: &ureq::Error) -> Erro {
    let texto = e.to_string();
    let dica = if texto.contains("certificate") {
        ". A sua rede troca o certificado do site por um próprio, e o sistema não confia nele: peça ao suporte para instalar o certificado da empresa nesta máquina"
    } else {
        ""
    };
    Erro::Regra(format!("não consegui falar com {com_quem}: {texto}{dica}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_certificados_do_sistema_carregam() {
        assert!(TLS.is_some());
    }

    /// O CI sobe um servidor com uma autoridade própria e roda isto antes e depois de
    /// instalá-la no sistema: `SENTINELA_TESTE_TLS=recusa` e `=aceita`.
    #[test]
    #[ignore = "precisa do servidor do CI"]
    fn confia_na_autoridade_instalada_no_sistema() {
        let r = agente(Duration::from_secs(20)).get("https://localhost:8443/").call();
        match std::env::var("SENTINELA_TESTE_TLS").as_deref() {
            Ok("recusa") => {
                let e = explicar("o teste", &r.expect_err("a autoridade ainda não foi instalada"));
                assert!(e.to_string().contains("troca o certificado"), "{e}");
            }
            Ok("aceita") => assert_eq!(r.unwrap().status(), 200),
            outro => panic!("SENTINELA_TESTE_TLS = {outro:?}"),
        }
    }
}
