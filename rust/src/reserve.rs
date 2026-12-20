//! Reservas de destino para jobs do KIO em andamento.
//!
//! Todas as chamadas vêm da thread de interface do Dolphin, mas o Mutex deixa
//! o módulo seguro mesmo assim. As reservas expiram sozinhas, para que um job
//! que nunca termine (Dolphin fechado no meio) não bloqueie um ID para sempre.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(30 * 60);

static RESERVED: Mutex<Option<HashMap<PathBuf, Instant>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<PathBuf, Instant>) -> R) -> R {
    let mut guard = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    map.retain(|_, t| now.duration_since(*t) < TTL);
    f(map)
}

pub fn reserve(p: PathBuf) {
    with(|m| {
        m.insert(p, Instant::now());
    });
}

pub fn release(p: &PathBuf) {
    with(|m| {
        m.remove(p);
    });
}

pub fn snapshot() -> HashSet<PathBuf> {
    with(|m| m.keys().cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_and_release() {
        let p = PathBuf::from("/tmp/structura-test/11.01 X");
        reserve(p.clone());
        assert!(snapshot().contains(&p));
        release(&p);
        assert!(!snapshot().contains(&p));
    }
}
