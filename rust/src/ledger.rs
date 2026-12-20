//! Registro persistente de IDs: o contrato de rastreabilidade do Structura.
//!
//! **Contrato.** Um ID Johnny.Decimal emitido pelo Structura nunca é reutilizado
//! dentro do espaço de trabalho, nem depois que o item muda de categoria, é
//! arquivado, apagado ou a operação falha. Para isso:
//!
//! - `<raiz>/.structura/registro.toml` guarda o maior ID já emitido por categoria;
//! - um novo ID é sempre maior que esse valor e que qualquer ID presente no disco
//!   (lacunas não são preenchidas);
//! - `<raiz>/.structura/historico.log` registra cada ID emitido ou preservado, com
//!   data, operação, nome e origem.
//!
//! **Transação.** O plano (calculado ao abrir o menu ou na pré-visualização) pode
//! ficar velho. Imediatamente antes de o C++ iniciar os jobs do KIO, `commit`
//! revalida o plano inteiro contra o disco e o registro, sob uma trava de arquivo
//! exclusiva — que vale para todos os processos do Structura, não só o Dolphin
//! atual. Se algo mudou, nada é executado e o usuário refaz a operação. Se um job
//! falhar depois do commit, o ID fica queimado (registrado e nunca reutilizado).

use crate::config::{resolve, Config};
use crate::jd::parse_id;
use crate::plan::Move;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Pasta interna do Structura dentro da raiz (protegida como estrutural).
pub const DIR: &str = ".structura";

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    /// Maior ID já emitido por categoria; chave = categoria com 2 dígitos ("11").
    #[serde(default)]
    pub maior_id: BTreeMap<String, u8>,
}

impl Ledger {
    pub fn high_water(&self, cat: u8) -> u8 {
        self.maior_id
            .get(&format!("{cat:02}"))
            .copied()
            .unwrap_or(0)
    }

    fn bump(&mut self, cat: u8, n: u8) {
        let e = self.maior_id.entry(format!("{cat:02}")).or_insert(0);
        *e = (*e).max(n);
    }
}

fn dir(cfg: &Config) -> PathBuf {
    cfg.root_path().join(DIR)
}

pub fn load(cfg: &Config) -> Result<Ledger, String> {
    let path = dir(cfg).join("registro.toml");
    match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text)
            .map_err(|e| format!("Registro de IDs corrompido ({}): {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Ledger::default()),
        Err(e) => Err(format!("Não consegui ler {}: {e}", path.display())),
    }
}

fn save(cfg: &Config, ledger: &Ledger) -> Result<(), String> {
    let d = dir(cfg);
    let tmp = d.join("registro.toml.tmp");
    let body = format!(
        "# Registro de IDs do Structura. Não edite: garante que nenhum ID seja reutilizado.\n\n{}",
        toml::to_string_pretty(ledger).map_err(|e| e.to_string())?
    );
    let mut f =
        File::create(&tmp).map_err(|e| format!("Não consegui gravar {}: {e}", tmp.display()))?;
    f.write_all(body.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    // rename é atômico: leitores sem trava veem o registro antigo ou o novo, nunca meio.
    fs::rename(&tmp, d.join("registro.toml")).map_err(|e| e.to_string())
}

/// Itens numerados presentes no disco, em todas as categorias configuradas
/// (filhos diretos). Chave: (categoria, número). Se alguma categoria existente não
/// puder ser lida por inteiro, falha: sem a lista completa, não se emite ID.
pub fn workspace_ids(cfg: &Config) -> Result<HashMap<(u8, u8), Vec<PathBuf>>, String> {
    let unreadable = |dir: &Path, e: std::io::Error| {
        format!(
            "Não consegui ler a categoria {}: {e}. Nenhum ID foi emitido.",
            dir.display()
        )
    };
    let mut ids: HashMap<(u8, u8), Vec<PathBuf>> = HashMap::new();
    for a in &cfg.areas {
        for c in &a.categories {
            let Some(dir) = cfg.category_path(c.id) else {
                continue;
            };
            let entries = match fs::read_dir(&dir) {
                Ok(entries) => entries,
                // pasta ainda não criada (estrutura incompleta): não tem IDs
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(unreadable(&dir, e)),
            };
            for e in entries {
                let e = e.map_err(|err| unreadable(&dir, err))?;
                // to_string_lossy: um nome não UTF-8 ainda pode começar com "11.05 "
                if let Some((cat, n, _)) = parse_id(&e.file_name().to_string_lossy()) {
                    ids.entry((cat, n)).or_default().push(e.path());
                }
            }
        }
    }
    Ok(ids)
}

/// IDs que aparecem em mais de um item: `"11.01 (2×)"`.
// shortcut: relê todas as categorias a cada menu aberto; ok até milhares de itens.
// Cachear por data de modificação das pastas se o menu ficar lento.
pub fn duplicates(cfg: &Config) -> Vec<String> {
    // só um aviso no menu: se a leitura falhar, quem recusa é o plano/commit
    let mut d: Vec<_> = workspace_ids(cfg)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|((c, n), v)| format!("{c:02}.{n:02} ({}×)", v.len()))
        .collect();
    d.sort();
    d
}

/// Próximo ID livre de uma categoria: maior que o registro, que o disco e que o
/// que este mesmo plano já alocou. Nunca preenche lacunas.
pub fn next_free(
    cat: u8,
    ledger: &Ledger,
    on_disk: &HashMap<(u8, u8), Vec<PathBuf>>,
    planned: &HashSet<(u8, u8)>,
) -> Option<u8> {
    let disk_max = on_disk
        .keys()
        .filter(|(c, _)| *c == cat)
        .map(|(_, n)| *n)
        .max()
        .unwrap_or(0);
    let plan_max = planned
        .iter()
        .filter(|(c, _)| *c == cat)
        .map(|(_, n)| *n)
        .max()
        .unwrap_or(0);
    let max = ledger.high_water(cat).max(disk_max).max(plan_max);
    (max < 99).then_some(max + 1)
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

static OP_COUNTER: AtomicU32 = AtomicU32::new(0);

fn op_id() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!(
        "{secs:x}-{}-{}",
        std::process::id(),
        OP_COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Data/hora UTC em ISO 8601, sem dependências.
fn utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant, "civil_from_days"
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn stale(detail: String) -> String {
    format!("{detail}\nA pasta mudou desde que a operação foi preparada. Nada foi movido; refaça a operação.")
}

// shortcut: flock é local; em pasta de rede (NFS/SMB) pode não excluir outra máquina.
// Trocar por trava no servidor se a raiz passar a ficar em rede compartilhada.
// shortcut: trava ocupada é recusada na hora, sem nova tentativa automática; reintentar com
// QTimer no C++ se a mensagem aparecer com frequência na prática.
/// Uma única tentativa, sem espera: `commit` roda na thread da interface do Dolphin.
fn acquire(lock: &File) -> Result<(), String> {
    match lock.try_lock() {
        Ok(()) => Ok(()),
        Err(TryLockError::WouldBlock) => Err(
            "Outra operação do Structura está em andamento. Nada foi movido; tente de novo em instantes.".into(),
        ),
        Err(TryLockError::Error(e)) => Err(format!("Não consegui obter a trava do registro: {e}")),
    }
}

/// Revalida e confirma um plano sob trava exclusiva. Só depois disso o C++ executa.
/// Devolve o identificador da operação (registrado no histórico). Com a trava ocupada,
/// recusa antes de ler ou gravar o registro: nenhum ID é consumido.
pub fn commit(cfg: &Config, moves: &[Move]) -> Result<String, String> {
    let d = dir(cfg);
    fs::create_dir_all(&d).map_err(|e| format!("Não consegui criar {}: {e}", d.display()))?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(d.join("trava"))
        .map_err(|e| format!("Não consegui abrir a trava do registro: {e}"))?;
    acquire(&lock)?;

    let mut ledger = load(cfg)?;
    let on_disk = workspace_ids(cfg)?;
    let mut assigned: HashSet<(u8, u8)> = HashSet::new();
    let mut targets: HashSet<PathBuf> = HashSet::new();
    let op = op_id();
    let mut log = String::new();
    let now = utc_now();

    for m in moves {
        let from_name = m
            .from
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let to_name =
            m.to.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
        if cfg.is_structural(&m.from) {
            return Err(format!(
                "\"{from_name}\" faz parte da estrutura e não pode ser movida."
            ));
        }
        if !exists(&m.from) {
            return Err(stale(format!("\"{from_name}\" não existe mais.")));
        }
        if exists(&m.to) || !targets.insert(resolve(&m.to)) {
            return Err(stale(format!("Já existe \"{to_name}\" no destino.")));
        }
        let parent = m.to.parent().unwrap_or(Path::new("/"));
        if cfg.category_at(parent).is_none() {
            return Err(stale(format!(
                "O destino de \"{from_name}\" não é uma categoria da configuração atual, ou aponta para fora do espaço de trabalho."
            )));
        }

        let Some((c, n, _)) = parse_id(to_name) else {
            continue;
        };
        // Preservar = o item JÁ está numa categoria do espaço de trabalho com este ID.
        // Um arquivo de fora com ID (importação) é emissão: precisa ser maior que o registro.
        let preserved = parse_id(from_name).is_some_and(|(sc, sn, _)| (sc, sn) == (c, n))
            && m.from.parent().and_then(|p| cfg.category_at(p)).is_some();
        let holders: Vec<&PathBuf> = on_disk
            .get(&(c, n))
            .map(|v| {
                v.iter()
                    .filter(|p| resolve(p) != resolve(&m.from))
                    .collect()
            })
            .unwrap_or_default();
        if !holders.is_empty() || !assigned.insert((c, n)) {
            let who = holders
                .first()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned());
            return Err(stale(format!(
                "O ID {c:02}.{n:02} já está em uso{}.",
                who.map(|w| format!(" por \"{w}\"")).unwrap_or_default()
            )));
        }
        if !preserved && n <= ledger.high_water(c) {
            return Err(stale(format!(
                "O ID {c:02}.{n:02} já foi emitido antes e não pode ser reutilizado."
            )));
        }
        ledger.bump(c, n);
        log.push_str(&format!(
            "{now}\top={op}\t{}\t{c:02}.{n:02}\t{to_name}\t<- {}\n",
            if preserved {
                "preservado"
            } else if parse_id(from_name).is_some() {
                "importado"
            } else {
                "emitido"
            },
            m.from.display()
        ));
    }

    // Ordem: registro primeiro, histórico depois. Se o histórico falhar, os IDs já estão
    // queimados (o contrato de nunca reutilizar vale), a operação é recusada e a mensagem
    // diz quais IDs ficaram sem histórico. A ordem inversa poderia deixar um ID no
    // histórico sem estar no registro, e ele seria emitido de novo.
    save(cfg, &ledger)?;
    if !log.is_empty() {
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(d.join("historico.log"))
            .and_then(|mut f| f.write_all(log.as_bytes()));
        if let Err(e) = written {
            let ids: Vec<&str> = log.lines().filter_map(|l| l.split('\t').nth(3)).collect();
            return Err(format!(
                "Não consegui gravar o histórico ({e}). Os IDs {} ficaram reservados e não serão \
                 reutilizados, mas sem registro no histórico. Nada foi movido.",
                ids.join(", ")
            ));
        }
    }
    // A trava é liberada quando `lock` sai de escopo (o descritor é fechado).
    Ok(op)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn utc_format() {
        let s = utc_now();
        assert_eq!(s.len(), 20);
        assert!(s.starts_with("20") && s.ends_with('Z'));
    }

    #[test]
    fn a03_busy_lock_is_refused_at_once_without_consuming_ids() {
        let tmp = tempfile::TempDir::new().unwrap();
        let cfg = Config {
            root: tmp.path().join("ws").to_string_lossy().into(),
            ..Config::default()
        };
        crate::plan::init_workspace(&cfg, &tmp.path().join("c.toml")).unwrap();
        let from = tmp.path().join("a.pdf");
        fs::write(&from, "").unwrap();
        let to = cfg.category_path(11).unwrap().join("11.01 a.pdf");
        let plan = [Move { from, to }];
        // outro "processo" segura a trava
        fs::create_dir_all(dir(&cfg)).unwrap();
        let holder = File::create(dir(&cfg).join("trava")).unwrap();
        holder.lock().unwrap();
        let t = Instant::now();
        let err = commit(&cfg, &plan).unwrap_err();
        assert!(err.contains("em andamento"), "{err}");
        assert!(
            t.elapsed() < Duration::from_millis(100),
            "{:?}",
            t.elapsed()
        );
        assert_eq!(load(&cfg).unwrap(), Ledger::default());
        assert!(!dir(&cfg).join("historico.log").exists());
        // liberada a trava, o mesmo plano (11.01) é aceito: nada foi consumido
        drop(holder);
        assert!(commit(&cfg, &plan).is_ok());
    }

    #[test]
    fn next_free_never_fills_gaps() {
        let mut l = Ledger::default();
        let mut disk = HashMap::new();
        disk.insert((11, 2), vec![PathBuf::from("x")]);
        assert_eq!(next_free(11, &l, &disk, &HashSet::new()), Some(3));
        l.bump(11, 7);
        assert_eq!(next_free(11, &l, &disk, &HashSet::new()), Some(8));
        assert_eq!(
            next_free(11, &l, &disk, &[(11, 9)].into_iter().collect()),
            Some(10)
        );
        l.bump(11, 99);
        assert_eq!(next_free(11, &l, &disk, &HashSet::new()), None);
        assert_eq!(next_free(12, &l, &disk, &HashSet::new()), Some(1));
    }
}
