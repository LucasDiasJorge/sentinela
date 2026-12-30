//! Quanto trabalho acontece ao mesmo tempo.
//!
//! O limite de agentes é um só, somando todos os projetos: é ele que pesa no provedor e na
//! memória da máquina. Quando falta vaga, o projeto que começou antes passa na frente, e os
//! outros usam o que sobra. Assim cada um termina o quanto antes, em vez de todos juntos no fim.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::erro::{regra, Resultado, Travar};

/// Projetos que o app consegue rodar ao mesmo tempo.
pub const MAXIMO_DE_PROJETOS: usize = 10;
pub const MAXIMO_DE_AGENTES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ritmo {
    pub projetos: usize,
    /// Somando todos os projetos.
    pub agentes: usize,
}

impl Default for Ritmo {
    fn default() -> Self {
        Self {
            projetos: 3,
            agentes: 6,
        }
    }
}

impl Ritmo {
    pub fn conferir(&self) -> Resultado<()> {
        if (1..=MAXIMO_DE_PROJETOS).contains(&self.projetos) && (1..=MAXIMO_DE_AGENTES).contains(&self.agentes) {
            Ok(())
        } else {
            Err(regra!(
                "escolha de 1 a {MAXIMO_DE_PROJETOS} projetos e de 1 a {MAXIMO_DE_AGENTES} agentes ao mesmo tempo"
            ))
        }
    }
}

struct Dentro {
    limite: usize,
    ocupadas: usize,
    /// (vez do projeto, ordem de chegada): o menor é o próximo.
    esperando: BTreeSet<(u64, u64)>,
}

/// As vagas de agente, divididas entre os projetos. O limite muda a qualquer momento.
pub struct Vagas {
    dentro: Mutex<Dentro>,
    mudou: Condvar,
    contador: AtomicU64,
}

impl Vagas {
    pub fn novas(limite: usize) -> Arc<Self> {
        Arc::new(Self {
            dentro: Mutex::new(Dentro {
                limite: limite.max(1),
                ocupadas: 0,
                esperando: BTreeSet::new(),
            }),
            mudou: Condvar::new(),
            contador: AtomicU64::new(0),
        })
    }

    /// Diminuir não interrompe quem já trabalha: vale para as próximas vagas.
    pub fn mudar(&self, limite: usize) {
        self.dentro.travar().limite = limite.max(1);
        self.mudou.notify_all();
    }

    /// O lugar de um projeto na fila das vagas, atrás dos que já pediram o seu.
    pub fn vez(self: &Arc<Self>) -> Vez {
        Vez {
            vagas: self.clone(),
            ordem: self.contador.fetch_add(1, Ordering::Relaxed),
            parada: Arc::default(),
        }
    }
}

/// O que um projeto usa para pedir vagas. Os clones valem pelo mesmo.
#[derive(Clone)]
pub struct Vez {
    vagas: Arc<Vagas>,
    ordem: u64,
    parada: Arc<AtomicBool>,
}

impl Vez {
    /// Solta quem espera por uma vaga ou por uma nova tentativa.
    pub fn parar(&self) {
        self.parada.store(true, Ordering::SeqCst);
        // Com a trava: quem está entre conferir a parada e dormir não perde o aviso.
        drop(self.vagas.dentro.travar());
        self.vagas.mudou.notify_all();
    }

    pub fn parada(&self) -> bool {
        self.parada.load(Ordering::SeqCst)
    }

    /// Espera uma vaga. `None` se mandaram parar.
    pub fn pegar(&self) -> Option<Vaga<'_>> {
        let eu = (self.ordem, self.vagas.contador.fetch_add(1, Ordering::Relaxed));
        let mut d = self.vagas.dentro.travar();
        d.esperando.insert(eu);
        loop {
            if self.parada() {
                d.esperando.remove(&eu);
                self.vagas.mudou.notify_all();
                return None;
            }
            if d.ocupadas < d.limite && d.esperando.first() == Some(&eu) {
                d.esperando.remove(&eu);
                d.ocupadas += 1;
                // Pode haver outra vaga para o seguinte.
                self.vagas.mudou.notify_all();
                return Some(Vaga(&self.vagas));
            }
            d = self.vagas.mudou.wait(d).unwrap();
        }
    }

    /// Dorme sem ocupar vaga. `false` se mandaram parar.
    pub fn esperar(&self, quanto: Duration) -> bool {
        let fim = Instant::now() + quanto;
        let mut d = self.vagas.dentro.travar();
        loop {
            if self.parada() {
                return false;
            }
            let resta = fim.saturating_duration_since(Instant::now());
            if resta.is_zero() {
                return true;
            }
            d = self.vagas.mudou.wait_timeout(d, resta).unwrap().0;
        }
    }
}

/// Uma vaga ocupada. Volta ao sair de escopo, inclusive num erro.
pub struct Vaga<'a>(&'a Vagas);

impl Drop for Vaga<'_> {
    fn drop(&mut self) {
        self.0.dentro.travar().ocupadas -= 1;
        self.0.mudou.notify_all();
    }
}

/// O tempo em que um projeto teve ao menos um agente trabalhando. Esperar por vaga, ou o
/// provedor se acalmar, não gasta o prazo dele.
#[derive(Default)]
pub struct Relogio(Mutex<(usize, Option<Instant>, Duration)>);

impl Relogio {
    pub fn gasto(&self) -> Duration {
        let (_, desde, soma) = *self.0.travar();
        soma + desde.map_or(Duration::ZERO, |d| d.elapsed())
    }

    /// Conta enquanto o que ele devolve existir.
    pub fn contar(&self) -> impl Drop + '_ {
        struct Contando<'a>(&'a Relogio);
        impl Drop for Contando<'_> {
            fn drop(&mut self) {
                let mut r = self.0 .0.travar();
                r.0 -= 1;
                if r.0 == 0 {
                    if let Some(d) = r.1.take() {
                        r.2 += d.elapsed();
                    }
                }
            }
        }
        let mut r = self.0.travar();
        if r.0 == 0 {
            r.1 = Some(Instant::now());
        }
        r.0 += 1;
        Contando(self)
    }
}

/// Aplica `f` a cada item com até `n` threads, na ordem de entrada.
pub fn em_paralelo<I: Sync, R: Send>(itens: &[I], n: usize, f: impl Fn(&I) -> R + Sync) -> Vec<R> {
    let proximo = AtomicUsize::new(0);
    let prontos: Mutex<Vec<(usize, R)>> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..n.min(itens.len()) {
            s.spawn(|| loop {
                let i = proximo.fetch_add(1, Ordering::Relaxed);
                let Some(item) = itens.get(i) else { break };
                let r = f(item);
                prontos.travar().push((i, r));
            });
        }
    });
    let mut prontos = prontos.into_inner().unwrap();
    prontos.sort_by_key(|(i, _)| *i);
    prontos.into_iter().map(|(_, r)| r).collect()
}

/// Quantas threads usar para ler arquivos, sem tomar a máquina de quem está trabalhando nela.
pub fn nucleos() -> usize {
    std::thread::available_parallelism()
        .map_or(2, usize::from)
        .div_ceil(2)
        .clamp(2, 8)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn respeita_o_limite_e_ele_muda_no_meio() {
        let vagas = Vagas::novas(2);
        let (agora, pico) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let rodada = |n: usize| {
            pico.store(0, Ordering::SeqCst);
            std::thread::scope(|s| {
                for _ in 0..n {
                    let vez = vagas.vez();
                    let (agora, pico) = (&agora, &pico);
                    s.spawn(move || {
                        let _vaga = vez.pegar().unwrap();
                        pico.fetch_max(agora.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(30));
                        agora.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            });
            pico.load(Ordering::SeqCst)
        };
        assert_eq!(rodada(8), 2);
        vagas.mudar(5);
        assert_eq!(rodada(12), 5);
        assert_eq!(vagas.dentro.travar().ocupadas, 0);
    }

    #[test]
    fn o_projeto_que_comecou_antes_passa_na_frente() {
        let vagas = Vagas::novas(1);
        let (primeiro, segundo) = (vagas.vez(), vagas.vez());
        let ocupada = segundo.pegar().unwrap();
        let ordem = Mutex::new(vec![]);
        std::thread::scope(|s| {
            for (nome, vez) in [("2a", &segundo), ("2b", &segundo), ("1a", &primeiro), ("1b", &primeiro)] {
                let ordem = &ordem;
                s.spawn(move || {
                    let _vaga = vez.pegar().unwrap();
                    ordem.travar().push(nome);
                });
            }
            while vagas.dentro.travar().esperando.len() < 4 {
                std::thread::sleep(Duration::from_millis(2));
            }
            drop(ocupada);
        });
        let ordem = ordem.into_inner().unwrap();
        assert!(ordem[..2].iter().all(|n| n.starts_with('1')), "{ordem:?}");
    }

    #[test]
    fn parar_solta_quem_espera_e_so_o_projeto_dele() {
        let vagas = Vagas::novas(1);
        let (a, b) = (vagas.vez(), vagas.vez());
        let ocupada = a.pegar().unwrap();
        std::thread::scope(|s| {
            let da_b = s.spawn(|| b.pegar().is_none());
            let dormindo = s.spawn(|| b.esperar(Duration::from_secs(60)));
            std::thread::sleep(Duration::from_millis(20));
            b.parar();
            assert!(da_b.join().unwrap() && !dormindo.join().unwrap());
        });
        drop(ocupada);
        assert!(a.pegar().is_some());
    }

    #[test]
    fn o_relogio_so_anda_com_alguem_trabalhando() {
        let r = Relogio::default();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(r.gasto(), Duration::ZERO);
        {
            let (_a, _b) = (r.contar(), r.contar());
            std::thread::sleep(Duration::from_millis(30));
        }
        let g = r.gasto();
        assert!(g >= Duration::from_millis(30) && g < Duration::from_millis(60), "{g:?}");
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(r.gasto(), g);
    }
}
