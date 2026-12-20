//! Planejamento das operações.
//!
//! O Rust só *calcula* o que mover e para onde (com IDs e nomes sem conflito).
//! Quem executa é o C++ via KIO: assim o Dolphin mostra progresso, trata erros,
//! funciona entre partições e permite desfazer com Ctrl+Z.
//!
//! Concorrência: enquanto um job do KIO não termina, o destino dele ainda não
//! existe no disco. Para dois planos seguidos não escolherem o mesmo ID, o C++
//! reserva cada destino ao iniciar o job e libera ao terminar (`reserve.rs`), e
//! todo plano considera as reservas como se já estivessem no disco.

use crate::config::{area_dir_name, category_dir_name, write_default_if_missing, Config};
use crate::jd::{format_id, next_id, parse_id, strip_id, used_ids};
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

/// Recusa o plano inteiro se a seleção incluir o esqueleto do Structura.
fn reject_structural(cfg: &Config, paths: &[PathBuf]) -> Result<(), String> {
    match paths.iter().find(|p| cfg.is_structural(p)) {
        Some(p) => Err(format!(
            "\"{}\" faz parte da estrutura do Structura e não pode ser movida nem renomeada por aqui. \
             Para mudar áreas e categorias, edite a configuração.",
            p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
        )),
        None => Ok(()),
    }
}

/// IDs ocupados numa categoria: os que estão no disco mais os reservados por jobs em andamento.
fn occupied_ids(dir: &Path, cat: u8, reserved: &HashSet<PathBuf>) -> Result<HashSet<u8>, String> {
    let mut ids = used_ids(dir, cat).map_err(|e| e.to_string())?;
    for r in reserved.iter().filter(|r| r.parent() == Some(dir)) {
        if let Some((c, n, _)) = r.file_name().and_then(|n| n.to_str()).and_then(parse_id) {
            if c == cat {
                ids.insert(n);
            }
        }
    }
    Ok(ids)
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

fn full(cat: u8) -> String {
    format!("A categoria {cat:02} já usa todos os IDs (01–99)")
}

/// Mover os itens para `dest`. Se `dest` for uma categoria (que não a entrada)
/// e `auto_id` estiver ligado, cada item recebe o próximo ID da categoria.
pub fn plan_file_into(
    cfg: &Config,
    paths: &[PathBuf],
    dest: &Path,
    reserved: &HashSet<PathBuf>,
) -> Result<Vec<Move>, String> {
    reject_structural(cfg, paths)?;
    if !dest.is_dir() {
        return Err(format!("Destino não encontrado: {}", dest.display()));
    }
    let dest_cat = cfg.category_at(dest);
    let numbering = cfg.auto_id && dest_cat.is_some_and(|c| c != cfg.inbox);
    let mut used = match dest_cat {
        Some(c) if numbering => occupied_ids(dest, c, reserved)?,
        _ => HashSet::new(),
    };

    let mut taken = reserved.clone();
    let mut moves = Vec::new();
    for from in paths {
        let name = file_name(from)?;
        if dest.starts_with(from) {
            return Err(format!(
                "Não dá para mover \"{name}\" para dentro dela mesma"
            ));
        }
        let already_here = from.parent() == Some(dest);
        let current_id = parse_id(name);

        let new_name = match dest_cat {
            Some(cat) if numbering => match current_id {
                // Já numerado nesta categoria: nada a fazer.
                Some((c, _, _)) if c == cat && already_here => continue,
                // Tem ID de outra categoria e o usuário quer preservar a referência.
                Some(_) if !cfg.renumber_on_move => name.to_string(),
                _ => {
                    let n = next_id(&used).ok_or_else(|| full(cat))?;
                    used.insert(n);
                    format_id(cat, n, strip_id(name))
                }
            },
            // Entrada: o ID antigo deixa de valer, exceto se a referência deve ser preservada.
            Some(_) if !cfg.renumber_on_move => name.to_string(),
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
pub fn plan_assign_id(
    cfg: &Config,
    paths: &[PathBuf],
    reserved: &HashSet<PathBuf>,
) -> Result<Vec<Move>, String> {
    reject_structural(cfg, paths)?;
    let mut used: HashMap<PathBuf, HashSet<u8>> = HashMap::new();
    let mut taken = reserved.clone();
    let mut moves = Vec::new();
    for from in paths {
        let Some(parent) = from.parent() else {
            continue;
        };
        let Some(cat) = cfg.category_at(parent) else {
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
                .or_insert(occupied_ids(parent, cat, reserved)?),
        };
        let n = next_id(ids).ok_or_else(|| full(cat))?;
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

/// Emblemas que o Dolphin desenha sobre o ícone (só para o que pede intervenção):
/// - item na Entrada → aguardando triagem
/// - item sem ID, ou com ID de outra categoria, numa categoria → falta (re)numerar.
///   Com `renumber_on_move = false`, ID de outra categoria é intencional e não é marcado.
pub fn overlays(cfg: &Config, path: &Path) -> Vec<String> {
    let Some(parent) = path.parent() else {
        return vec![];
    };
    let Some(cat) = cfg.category_at(parent) else {
        return vec![];
    };
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return vec![];
    };
    if name.starts_with('.') {
        return vec![];
    }
    if cat == cfg.inbox {
        return vec!["emblem-important".into()];
    }
    match parse_id(name) {
        Some((c, _, _)) if c == cat => vec![],
        Some(_) if !cfg.renumber_on_move => vec![],
        _ => vec!["emblem-warning".into()],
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

    fn none() -> HashSet<PathBuf> {
        HashSet::new()
    }

    fn file_into(cfg: &Config, paths: &[PathBuf], dest: &Path) -> Result<Vec<Move>, String> {
        plan_file_into(cfg, paths, dest, &none())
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

        let plan = file_into(&cfg, &[a.clone(), b.clone()], &ativos).unwrap();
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
        let plan = file_into(&cfg, std::slice::from_ref(&item), &cat_dir(&cfg, 41)).unwrap();
        assert_eq!(plan[0].to, cat_dir(&cfg, 41).join("41.01 Relatório"));
        // de volta para a Entrada: sem ID
        let plan = file_into(&cfg, &[item], &cfg.inbox_path()).unwrap();
        assert_eq!(plan[0].to, cfg.inbox_path().join("Relatório"));
    }

    #[test]
    fn keeps_id_when_renumbering_is_off() {
        let (_tmp, mut cfg) = setup();
        cfg.renumber_on_move = false;
        let item = cat_dir(&cfg, 11).join("11.02 Memorial");
        fs::create_dir(&item).unwrap();
        let plan = file_into(&cfg, std::slice::from_ref(&item), &cat_dir(&cfg, 41)).unwrap();
        assert_eq!(plan[0].to, cat_dir(&cfg, 41).join("11.02 Memorial"));
        let plan = file_into(&cfg, &[item], &cfg.inbox_path()).unwrap();
        assert_eq!(plan[0].to, cfg.inbox_path().join("11.02 Memorial"));
        // e não ganha emblema por isso
        assert!(overlays(&cfg, &cat_dir(&cfg, 41).join("11.02 Memorial")).is_empty());
    }

    #[test]
    fn conflicts_get_suffix() {
        let (tmp, cfg) = setup();
        let inbox = cfg.inbox_path();
        fs::write(inbox.join("Nota.pdf"), "x").unwrap();
        let a = tmp.path().join("Nota.pdf");
        fs::write(&a, "y").unwrap();
        let plan = file_into(&cfg, &[a], &inbox).unwrap();
        assert_eq!(plan[0].to, inbox.join("Nota (2).pdf"));
    }

    #[test]
    fn no_op_and_self_nesting() {
        let (_tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let numbered = ativos.join("11.01 Ok");
        fs::create_dir(&numbered).unwrap();
        assert!(file_into(&cfg, std::slice::from_ref(&numbered), &ativos)
            .unwrap()
            .is_empty());
        let inner = numbered.join("sub");
        fs::create_dir(&inner).unwrap();
        assert!(file_into(&cfg, &[numbered], &inner).is_err());
    }

    #[test]
    fn outside_workspace_keeps_names() {
        let (tmp, cfg) = setup();
        let out = tmp.path().join("11 Fora");
        fs::create_dir(&out).unwrap();
        let a = tmp.path().join("a.txt");
        fs::write(&a, "").unwrap();
        assert_eq!(
            file_into(&cfg, &[a], &out).unwrap()[0].to,
            out.join("a.txt")
        );
    }

    // Parecer, item crítico 1: pastas estruturais não podem ser movidas.
    #[test]
    fn structural_folders_are_protected() {
        let (_tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let area = cfg.root_path().join("10-19 Projetos");
        for p in [
            cfg.root_path(),
            area.clone(),
            ativos.clone(),
            cfg.inbox_path(),
        ] {
            assert!(cfg.is_structural(&p), "{}", p.display());
            assert!(file_into(&cfg, &[p.clone()], &cat_dir(&cfg, 41)).is_err());
            assert!(plan_assign_id(&cfg, &[p], &none()).is_err());
        }
        // o que está dentro delas continua móvel
        let item = ativos.join("Projeto");
        fs::create_dir(&item).unwrap();
        assert!(!cfg.is_structural(&item));
        assert!(file_into(&cfg, &[item], &cat_dir(&cfg, 41)).is_ok());
    }

    // Parecer, item crítico 2: jobs em andamento não podem gerar ID duplicado.
    #[test]
    fn reservations_prevent_duplicate_ids() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let a = tmp.path().join("A.pdf");
        let b = tmp.path().join("B.pdf");
        fs::write(&a, "").unwrap();
        fs::write(&b, "").unwrap();

        let first = file_into(&cfg, &[a], &ativos).unwrap();
        assert_eq!(first[0].to, ativos.join("11.01 A.pdf"));
        // o primeiro job ainda não terminou: nada no disco, mas o destino está reservado
        let reserved: HashSet<PathBuf> = first.iter().map(|m| m.to.clone()).collect();
        let second = plan_file_into(&cfg, &[b], &ativos, &reserved).unwrap();
        assert_eq!(second[0].to, ativos.join("11.02 B.pdf"));
    }

    // Parecer, item alto 3: categoria só pelo caminho configurado, não pelo prefixo.
    #[test]
    fn nested_numbered_folders_are_not_categories() {
        let (_tmp, cfg) = setup();
        let projeto = cat_dir(&cfg, 11).join("11.01 Brava");
        let desenhos = projeto.join("05 Desenhos");
        fs::create_dir_all(&desenhos).unwrap();
        let dwg = desenhos.join("planta.dwg");
        fs::write(&dwg, "").unwrap();

        assert_eq!(cfg.category_at(&desenhos), None);
        assert!(!cfg.is_structural(&desenhos));
        assert!(overlays(&cfg, &dwg).is_empty());
        assert!(plan_assign_id(&cfg, std::slice::from_ref(&dwg), &none())
            .unwrap()
            .is_empty());
        let other = projeto.join("doc.pdf");
        fs::write(&other, "").unwrap();
        assert_eq!(
            file_into(&cfg, &[other], &desenhos).unwrap()[0].to,
            desenhos.join("doc.pdf")
        );
        // categoria com nome alterado no disco mas ausente da config também não conta
        let renamed = cfg.root_path().join("10-19 Projetos/13 Outra");
        fs::create_dir(&renamed).unwrap();
        assert_eq!(cfg.category_at(&renamed), None);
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

        let plan = plan_assign_id(&cfg, &[solto.clone(), ja, na_entrada], &none()).unwrap();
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
        assert_eq!(
            overlays(&cfg, &ativos.join("21.03 Memorial.pdf")),
            vec!["emblem-warning"]
        );
        assert!(overlays(&cfg, &ativos.join("11.01 Ok")).is_empty());
        assert!(overlays(&cfg, &ativos.join(".directory")).is_empty());
        assert!(overlays(&cfg, &tmp.path().join("qualquer")).is_empty());
    }
}
