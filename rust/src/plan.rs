//! Planejamento das operações.
//!
//! O Rust só *calcula* o que mover e para onde (com IDs e nomes sem conflito).
//! Quem executa é o C++ via KIO: assim o Dolphin mostra progresso, trata erros,
//! funciona entre partições e permite desfazer com Ctrl+Z.

use crate::config::{area_dir_name, category_dir_name, write_default_if_missing, Config};
use crate::jd::{category_of_dir, format_id, next_id, parse_id, strip_id, used_ids};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub area: String,
    pub label: String,
    pub path: PathBuf,
}

fn file_name(p: &Path) -> Result<&str, String> {
    p.file_name()
        .ok_or_else(|| format!("Caminho sem nome: {}", p.display()))?
        .to_str()
        .ok_or_else(|| format!("Nome de arquivo com codificação inválida: {}", p.display()))
}

fn in_workspace(cfg: &Config, p: &Path) -> bool {
    p.starts_with(cfg.root_path())
}

/// Categoria Johnny.Decimal de uma pasta, se ela estiver dentro do espaço de trabalho.
fn workspace_category(cfg: &Config, dir: &Path) -> Option<u8> {
    if !in_workspace(cfg, dir) {
        return None;
    }
    dir.file_name()
        .and_then(|n| n.to_str())
        .and_then(category_of_dir)
}

/// `Nota.pdf` → `Nota (2).pdf`; pastas e arquivos sem extensão: `Pasta (2)`.
fn with_suffix(name: &str, k: u32, is_dir: bool) -> String {
    match name.rfind('.') {
        Some(i) if !is_dir && i > 0 => format!("{} ({k}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({k})"),
    }
}

fn free_target(
    dir: &Path,
    name: &str,
    is_dir: bool,
    from: &Path,
    taken: &HashSet<PathBuf>,
) -> PathBuf {
    let mut target = dir.join(name);
    let mut k = 2;
    while (target.exists() && target != from) || taken.contains(&target) {
        target = dir.join(with_suffix(name, k, is_dir));
        k += 1;
    }
    target
}

/// Mover os itens para `dest`. Se `dest` for uma categoria (que não a entrada)
/// e `auto_id` estiver ligado, cada item recebe o próximo ID da categoria.
pub fn plan_file_into(cfg: &Config, paths: &[PathBuf], dest: &Path) -> Result<Vec<Move>, String> {
    if !dest.is_dir() {
        return Err(format!("Destino não encontrado: {}", dest.display()));
    }
    let dest_cat = workspace_category(cfg, dest);
    let numbering = cfg.auto_id && dest_cat.is_some_and(|c| c != cfg.inbox);
    let mut used = match dest_cat {
        Some(c) if numbering => used_ids(dest, c).map_err(|e| e.to_string())?,
        _ => HashSet::new(),
    };

    let mut taken = HashSet::new();
    let mut moves = Vec::new();
    for from in paths {
        let name = file_name(from)?;
        if dest.starts_with(from) {
            return Err(format!(
                "Não dá para mover \"{name}\" para dentro dela mesma"
            ));
        }
        let already_here = from.parent() == Some(dest);

        let new_name = match dest_cat {
            Some(cat) if numbering => {
                if already_here && parse_id(name).is_some_and(|(c, _, _)| c == cat) {
                    continue; // já está numerado nesta categoria
                }
                let n = next_id(&used)
                    .ok_or_else(|| format!("A categoria {cat:02} já usa todos os IDs (01–99)"))?;
                used.insert(n);
                format_id(cat, n, strip_id(name))
            }
            // Entrada ou categoria sem numeração automática: ID antigo deixa de valer.
            Some(_) => strip_id(name).to_string(),
            None => name.to_string(),
        };
        if already_here && new_name == name {
            continue;
        }

        let to = free_target(dest, &new_name, from.is_dir(), from, &taken);
        taken.insert(to.clone());
        moves.push(Move {
            from: from.clone(),
            to,
        });
    }
    Ok(moves)
}

/// Numerar, no lugar, itens soltos dentro de uma categoria.
pub fn plan_assign_id(cfg: &Config, paths: &[PathBuf]) -> Result<Vec<Move>, String> {
    let mut used: HashMap<PathBuf, HashSet<u8>> = HashMap::new();
    let mut taken = HashSet::new();
    let mut moves = Vec::new();
    for from in paths {
        let Some(parent) = from.parent() else {
            continue;
        };
        let Some(cat) = workspace_category(cfg, parent) else {
            continue;
        };
        if cat == cfg.inbox {
            continue;
        }
        let name = file_name(from)?;
        if parse_id(name).is_some_and(|(c, _, _)| c == cat) {
            continue;
        }
        let ids = match used.get_mut(parent) {
            Some(ids) => ids,
            None => used
                .entry(parent.to_path_buf())
                .or_insert(used_ids(parent, cat).map_err(|e| e.to_string())?),
        };
        let n = next_id(ids)
            .ok_or_else(|| format!("A categoria {cat:02} já usa todos os IDs (01–99)"))?;
        ids.insert(n);
        let to = free_target(
            parent,
            &format_id(cat, n, strip_id(name)),
            from.is_dir(),
            from,
            &taken,
        );
        taken.insert(to.clone());
        moves.push(Move {
            from: from.clone(),
            to,
        });
    }
    Ok(moves)
}

pub fn destinations(cfg: &Config) -> Vec<Destination> {
    let root = cfg.root_path();
    cfg.areas
        .iter()
        .flat_map(|a| {
            let area = area_dir_name(a);
            let root = root.clone();
            a.categories.iter().map(move |c| Destination {
                area: area.clone(),
                label: category_dir_name(c),
                path: root.join(&area).join(category_dir_name(c)),
            })
        })
        .collect()
}

pub fn is_initialized(cfg: &Config) -> bool {
    cfg.inbox_path().is_dir()
}

/// Cria a árvore de pastas e grava o config.toml padrão, se ainda não existir.
pub fn init_workspace(cfg: &Config, config_file: &Path) -> Result<PathBuf, String> {
    for d in destinations(cfg) {
        std::fs::create_dir_all(&d.path)
            .map_err(|e| format!("Não consegui criar {}: {e}", d.path.display()))?;
    }
    write_default_if_missing(config_file, cfg)?;
    Ok(cfg.root_path())
}

/// Emblemas que o Dolphin desenha sobre o ícone:
/// - item na Entrada → aguardando triagem
/// - item solto (sem ID) numa categoria → falta numerar
pub fn overlays(cfg: &Config, path: &Path) -> Vec<String> {
    let Some(parent) = path.parent() else {
        return vec![];
    };
    let Some(cat) = workspace_category(cfg, parent) else {
        return vec![];
    };
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return vec![];
    };
    if name.starts_with('.') {
        return vec![];
    }
    if cat == cfg.inbox {
        vec!["emblem-important".into()]
    } else if !parse_id(name).is_some_and(|(c, _, _)| c == cat) {
        vec!["emblem-warning".into()]
    } else {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Config) {
        let tmp = TempDir::new().unwrap();
        let cfg = Config {
            root: tmp.path().join("ws").to_string_lossy().into(),
            ..Config::default()
        };
        init_workspace(&cfg, &tmp.path().join("config.toml")).unwrap();
        (tmp, cfg)
    }

    fn cat_dir(cfg: &Config, id: u8) -> PathBuf {
        cfg.category_path(id).unwrap()
    }

    #[test]
    fn init_creates_tree_and_config() {
        let (tmp, cfg) = setup();
        assert!(is_initialized(&cfg));
        assert!(cfg.root_path().join("30-39 Recursos/32 Modelos").is_dir());
        let written = fs::read_to_string(tmp.path().join("config.toml")).unwrap();
        assert_eq!(crate::config::parse(&written).unwrap(), cfg);
    }

    #[test]
    fn file_into_category_assigns_sequential_ids() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        fs::create_dir(ativos.join("11.03 Antigo")).unwrap();
        let a = tmp.path().join("Proposta.pdf");
        let b = tmp.path().join("Brava");
        fs::write(&a, "x").unwrap();
        fs::create_dir(&b).unwrap();

        let plan = plan_file_into(&cfg, &[a.clone(), b.clone()], &ativos).unwrap();
        assert_eq!(
            plan[0],
            Move {
                from: a,
                to: ativos.join("11.04 Proposta.pdf")
            }
        );
        assert_eq!(
            plan[1],
            Move {
                from: b,
                to: ativos.join("11.05 Brava")
            }
        );
    }

    #[test]
    fn refiling_replaces_old_id() {
        let (_tmp, cfg) = setup();
        let item = cat_dir(&cfg, 11).join("11.02 Relatório");
        fs::create_dir(&item).unwrap();
        let plan = plan_file_into(&cfg, &[item.clone()], &cat_dir(&cfg, 41)).unwrap();
        assert_eq!(plan[0].to, cat_dir(&cfg, 41).join("41.01 Relatório"));
        // de volta para a Entrada: sem ID
        let plan = plan_file_into(&cfg, &[item], &cfg.inbox_path()).unwrap();
        assert_eq!(plan[0].to, cfg.inbox_path().join("Relatório"));
    }

    #[test]
    fn conflicts_get_suffix() {
        let (tmp, cfg) = setup();
        let inbox = cfg.inbox_path();
        fs::write(inbox.join("Nota.pdf"), "x").unwrap();
        let a = tmp.path().join("Nota.pdf");
        fs::write(&a, "y").unwrap();
        let plan = plan_file_into(&cfg, &[a], &inbox).unwrap();
        assert_eq!(plan[0].to, inbox.join("Nota (2).pdf"));
    }

    #[test]
    fn no_op_and_self_nesting() {
        let (_tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let numbered = ativos.join("11.01 Ok");
        fs::create_dir(&numbered).unwrap();
        assert!(plan_file_into(&cfg, &[numbered.clone()], &ativos)
            .unwrap()
            .is_empty());
        let inner = numbered.join("sub");
        fs::create_dir(&inner).unwrap();
        assert!(plan_file_into(&cfg, &[numbered], &inner).is_err());
    }

    #[test]
    fn outside_workspace_keeps_names() {
        let (tmp, cfg) = setup();
        let out = tmp.path().join("11 Fora");
        fs::create_dir(&out).unwrap();
        let a = tmp.path().join("a.txt");
        fs::write(&a, "").unwrap();
        assert_eq!(
            plan_file_into(&cfg, &[a], &out).unwrap()[0].to,
            out.join("a.txt")
        );
    }

    #[test]
    fn assign_id_in_place() {
        let (_tmp, cfg) = setup();
        let trab = cat_dir(&cfg, 21);
        fs::create_dir(trab.join("21.01 Intertechne")).unwrap();
        let solto = trab.join("Brava");
        fs::create_dir(&solto).unwrap();
        let ja = trab.join("21.01 Intertechne");
        let na_entrada = cfg.inbox_path().join("x");
        fs::write(&na_entrada, "").unwrap();

        let plan = plan_assign_id(&cfg, &[solto.clone(), ja, na_entrada]).unwrap();
        assert_eq!(
            plan,
            vec![Move {
                from: solto,
                to: trab.join("21.02 Brava")
            }]
        );
    }

    #[test]
    fn overlay_rules() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        assert_eq!(
            overlays(&cfg, &cfg.inbox_path().join("x")),
            vec!["emblem-important"]
        );
        assert_eq!(
            overlays(&cfg, &ativos.join("Solto")),
            vec!["emblem-warning"]
        );
        assert!(overlays(&cfg, &ativos.join("11.01 Ok")).is_empty());
        assert!(overlays(&cfg, &ativos.join(".directory")).is_empty());
        assert!(overlays(&cfg, &tmp.path().join("qualquer")).is_empty());
    }
}
