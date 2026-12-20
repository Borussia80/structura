//! Planejamento das operações.
//!
//! O Rust só *calcula* o que mover e para onde (com IDs e nomes sem conflito).
//! Quem executa é o C++ via KIO: assim o Dolphin mostra progresso, trata erros,
//! funciona entre partições e permite desfazer com Ctrl+Z.
//!
//! Um plano é só uma proposta: antes de executar, o C++ chama `ledger::commit`,
//! que o revalida sob trava e registra os IDs (ver o contrato em `ledger.rs`).

use crate::config::{area_dir_name, category_dir_name, resolve, write_default_if_missing, Config};
use crate::jd::{format_id, parse_id, strip_id};
use crate::ledger::{self, Ledger};
use std::cell::RefCell;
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
            "\"{}\" faz parte da estrutura do Structura (ou a contém) e não pode ser movida nem renomeada por aqui. \
             Para mudar áreas e categorias, edite a configuração.",
            p.file_name().map(|n| n.to_string_lossy()).unwrap_or_else(|| p.to_string_lossy())
        )),
        None => Ok(()),
    }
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
    while (std::fs::symlink_metadata(&target).is_ok() && target != from) || taken.contains(&target)
    {
        target = dir.join(with_suffix(name, k, is_dir));
        k += 1;
    }
    target
}

fn full(cat: u8) -> String {
    format!("A categoria {cat:02} já emitiu todos os IDs (01–99)")
}

/// Estado comum de alocação de IDs dentro de um plano.
struct Ids {
    ledger: Ledger,
    on_disk: HashMap<(u8, u8), Vec<PathBuf>>,
    planned: HashSet<(u8, u8)>,
}

impl Ids {
    fn load(cfg: &Config) -> Result<Self, String> {
        Ok(Ids {
            ledger: ledger::load(cfg)?,
            on_disk: ledger::workspace_ids(cfg),
            planned: HashSet::new(),
        })
    }

    fn allocate(&mut self, cat: u8) -> Result<u8, String> {
        let n = ledger::next_free(cat, &self.ledger, &self.on_disk, &self.planned)
            .ok_or_else(|| full(cat))?;
        self.planned.insert((cat, n));
        Ok(n)
    }

    /// Como `check_preserved`, mas só responde se dá; sem erro.
    fn try_preserve(&mut self, cat: u8, n: u8, from: &Path) -> bool {
        let free = !self
            .on_disk
            .get(&(cat, n))
            .is_some_and(|v| v.iter().any(|p| resolve(p) != resolve(from)));
        free && self.planned.insert((cat, n))
    }

    /// Preservar (cat, n) em `from` é possível se nenhum OUTRO item já usa esse ID.
    fn check_preserved(&mut self, cat: u8, n: u8, from: &Path) -> Result<(), String> {
        let other = self
            .on_disk
            .get(&(cat, n))
            .and_then(|v| v.iter().find(|p| resolve(p) != resolve(from)));
        if let Some(p) = other {
            return Err(format!(
                "O ID {cat:02}.{n:02} já está em uso por \"{}\". Renomeie um dos dois antes de continuar.",
                p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
            ));
        }
        if !self.planned.insert((cat, n)) {
            return Err(format!("Dois itens da seleção usam o ID {cat:02}.{n:02}."));
        }
        Ok(())
    }
}

/// Mover os itens para a categoria `dest`. Fora da Entrada, com `auto_id` ligado,
/// cada item sem ID recebe um ID novo (ver `renumber_on_move` para os que já têm).
pub fn plan_file_into(cfg: &Config, paths: &[PathBuf], dest: &Path) -> Result<Vec<Move>, String> {
    reject_structural(cfg, paths)?;
    // O destino é revalidado contra a configuração ATUAL: o menu pode ter sido
    // montado com uma configuração que mudou depois.
    let dest_cat = cfg.category_at(dest).ok_or_else(|| {
        format!(
            "\"{}\" não é uma categoria da configuração atual.",
            dest.display()
        )
    })?;
    if !dest.is_dir() {
        return Err(format!(
            "A pasta da categoria não existe: {}. Use \"Completar estrutura\".",
            dest.display()
        ));
    }
    let numbering = cfg.auto_id && dest_cat != cfg.inbox;
    let dest_real = resolve(dest);
    let mut ids = Ids::load(cfg)?;

    let mut taken = HashSet::new();
    let mut moves = Vec::new();
    for from in paths {
        let name = file_name(from)?;
        if dest_real.starts_with(resolve(from)) {
            return Err(format!(
                "Não dá para mover \"{name}\" para dentro dela mesma"
            ));
        }
        let already_here = from.parent().map(resolve) == Some(dest_real.clone());
        let current = parse_id(name);

        let new_name = match current {
            // Já numerado nesta categoria e já está nela: nada a fazer.
            Some((c, _, _)) if c == dest_cat && already_here => continue,
            // Volta (ou chega) à própria categoria com um ID livre: mantém o ID.
            Some((c, n, _)) if c == dest_cat && ids.try_preserve(c, n, from) => name.to_string(),
            // Preservar a referência (inclusive na Entrada e em categorias sem auto_id).
            Some((c, n, _)) if !cfg.renumber_on_move => {
                ids.check_preserved(c, n, from)?;
                name.to_string()
            }
            _ if numbering => {
                let n = ids.allocate(dest_cat)?;
                format_id(dest_cat, n, strip_id(name))
            }
            // Entrada / sem auto_id, renumerando: o ID antigo deixa de valer.
            _ => strip_id(name).to_string(),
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

/// Numerar, no lugar, itens soltos de uma categoria. Itens com ID de outra
/// categoria só são renumerados se `renumber_on_move` estiver ligado: com a
/// preservação ativa, um ID existente nunca é trocado por engano.
pub fn plan_assign_id(cfg: &Config, paths: &[PathBuf]) -> Result<Vec<Move>, String> {
    reject_structural(cfg, paths)?;
    let mut ids: Option<Ids> = None;
    let mut taken = HashSet::new();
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
        match parse_id(name) {
            Some((c, _, _)) if c == cat => continue,
            Some(_) if !cfg.renumber_on_move => continue,
            _ => {}
        }
        let ids = match &mut ids {
            Some(i) => i,
            None => ids.insert(Ids::load(cfg)?),
        };
        let n = ids.allocate(cat)?;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// Nenhuma pasta de categoria existe.
    Missing,
    /// Algumas existem, outras não (config ganhou categorias, ou pastas foram apagadas).
    Incomplete {
        missing: usize,
    },
    Ready,
}

pub fn readiness(cfg: &Config) -> Readiness {
    let all = destinations(cfg);
    let missing = all.iter().filter(|d| !d.path.is_dir()).count();
    match missing {
        0 => Readiness::Ready,
        m if m == all.len() => Readiness::Missing,
        m => Readiness::Incomplete { missing: m },
    }
}

/// Cria as pastas que faltam e grava o config.toml padrão, se ainda não existir.
/// Serve tanto para criar quanto para completar a estrutura.
pub fn init_workspace(cfg: &Config, config_file: &Path) -> Result<PathBuf, String> {
    for d in destinations(cfg) {
        std::fs::create_dir_all(&d.path)
            .map_err(|e| format!("Não consegui criar {}: {e}", d.path.display()))?;
    }
    write_default_if_missing(config_file, cfg)?;
    Ok(cfg.root_path())
}

thread_local! {
    /// Último diretório consultado pelos emblemas: itens da mesma pasta chegam em
    /// sequência, então um cache de uma entrada evita resolver links a cada item.
    static LAST_PARENT: RefCell<Option<(PathBuf, Option<u8>)>> = const { RefCell::new(None) };
}

fn category_cached(cfg: &Config, parent: &Path) -> Option<u8> {
    if let Some(c) = cfg.category_at_lexical(parent) {
        return Some(c);
    }
    LAST_PARENT.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some((p, c)) = cache.as_ref() {
            if p == parent {
                return *c;
            }
        }
        let c = cfg.category_at(parent);
        *cache = Some((parent.to_path_buf(), c));
        c
    })
}

/// Emblemas que o Dolphin desenha sobre o ícone (só para o que pede intervenção):
/// - item na Entrada → aguardando triagem
/// - item sem ID, ou com ID de outra categoria, numa categoria → falta (re)numerar.
///   Com `renumber_on_move = false`, ID de outra categoria é intencional e não é marcado.
pub fn overlays(cfg: &Config, path: &Path) -> Vec<String> {
    let Some(parent) = path.parent() else {
        return vec![];
    };
    let Some(cat) = category_cached(cfg, parent) else {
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
    use crate::ledger::{commit, duplicates};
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

    /// Simula o C++: confirma o plano e executa as movimentações.
    fn run(cfg: &Config, plan: &[Move]) {
        commit(cfg, plan).unwrap();
        for m in plan {
            fs::rename(&m.from, &m.to).unwrap();
        }
    }

    fn file(p: &Path) -> PathBuf {
        fs::write(p, "").unwrap();
        p.to_path_buf()
    }

    #[test]
    fn init_creates_tree_and_config() {
        let (tmp, cfg) = setup();
        assert_eq!(readiness(&cfg), Readiness::Ready);
        assert!(cfg.root_path().join("30-39 Recursos/32 Modelos").is_dir());
        let written = fs::read_to_string(tmp.path().join("config.toml")).unwrap();
        assert_eq!(crate::config::parse(&written).unwrap(), cfg);
    }

    #[test]
    fn file_into_category_assigns_sequential_ids() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        fs::create_dir(ativos.join("11.03 Antigo")).unwrap();
        let a = file(&tmp.path().join("Proposta.pdf"));
        let b = tmp.path().join("Brava");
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
        let plan = plan_file_into(&cfg, std::slice::from_ref(&item), &cat_dir(&cfg, 41)).unwrap();
        assert_eq!(plan[0].to, cat_dir(&cfg, 41).join("41.01 Relatório"));
        let plan = plan_file_into(&cfg, &[item], &cfg.inbox_path()).unwrap();
        assert_eq!(plan[0].to, cfg.inbox_path().join("Relatório"));
    }

    #[test]
    fn conflicts_get_suffix() {
        let (tmp, cfg) = setup();
        let inbox = cfg.inbox_path();
        file(&inbox.join("Nota.pdf"));
        let a = file(&tmp.path().join("Nota.pdf"));
        let plan = plan_file_into(&cfg, &[a], &inbox).unwrap();
        assert_eq!(plan[0].to, inbox.join("Nota (2).pdf"));
    }

    #[test]
    fn no_op_and_self_nesting() {
        let (_tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let numbered = ativos.join("11.01 Ok");
        fs::create_dir(&numbered).unwrap();
        assert!(
            plan_file_into(&cfg, std::slice::from_ref(&numbered), &ativos)
                .unwrap()
                .is_empty()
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
        let na_entrada = file(&cfg.inbox_path().join("x"));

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
        assert_eq!(
            overlays(&cfg, &ativos.join("21.03 Memorial.pdf")),
            vec!["emblem-warning"]
        );
        assert!(overlays(&cfg, &ativos.join("11.01 Ok")).is_empty());
        assert!(overlays(&cfg, &ativos.join(".directory")).is_empty());
        assert!(overlays(&cfg, &tmp.path().join("qualquer")).is_empty());
    }

    #[test]
    fn nested_numbered_folders_are_not_categories() {
        let (_tmp, cfg) = setup();
        let projeto = cat_dir(&cfg, 11).join("11.01 Brava");
        let desenhos = projeto.join("05 Desenhos");
        fs::create_dir_all(&desenhos).unwrap();
        let dwg = file(&desenhos.join("planta.dwg"));
        assert_eq!(cfg.category_at(&desenhos), None);
        assert!(!cfg.is_structural(&desenhos));
        assert!(overlays(&cfg, &dwg).is_empty());
        assert!(plan_assign_id(&cfg, std::slice::from_ref(&dwg))
            .unwrap()
            .is_empty());
        let renamed = cfg.root_path().join("10-19 Projetos/13 Outra");
        fs::create_dir(&renamed).unwrap();
        assert_eq!(cfg.category_at(&renamed), None);
    }

    // ----- A01: proteção estrutural com links simbólicos ---------------------

    #[test]
    fn a01_structural_folders_are_protected() {
        let (_tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let area = cfg.root_path().join("10-19 Projetos");
        let internal = cfg.root_path().join(".structura");
        for p in [
            cfg.root_path(),
            area,
            ativos.clone(),
            cfg.inbox_path(),
            internal,
        ] {
            assert!(cfg.is_structural(&p), "{}", p.display());
            assert!(plan_file_into(&cfg, std::slice::from_ref(&p), &cat_dir(&cfg, 41)).is_err());
            assert!(plan_assign_id(&cfg, &[p]).is_err());
        }
        let item = ativos.join("Projeto");
        fs::create_dir(&item).unwrap();
        assert!(!cfg.is_structural(&item));
        assert!(plan_file_into(&cfg, &[item], &cat_dir(&cfg, 41)).is_ok());
    }

    #[test]
    fn a01_ancestor_symlink_cannot_bypass_protection() {
        let (tmp, cfg) = setup();
        let alias = tmp.path().join("atalho");
        std::os::unix::fs::symlink(cfg.root_path(), &alias).unwrap();
        let via_alias = alias.join("10-19 Projetos/11 Ativos");
        assert!(via_alias.is_dir());
        assert!(cfg.is_structural(&via_alias));
        assert!(cfg.is_structural(&alias.join("10-19 Projetos")));
        assert!(
            plan_file_into(&cfg, std::slice::from_ref(&via_alias), &cat_dir(&cfg, 41)).is_err()
        );
        assert!(plan_assign_id(&cfg, &[via_alias]).is_err());
        // destino acessado pelo atalho continua sendo a categoria 11
        let a = file(&tmp.path().join("a.pdf"));
        let plan = plan_file_into(&cfg, &[a], &alias.join("10-19 Projetos/11 Ativos")).unwrap();
        assert!(plan[0].to.ends_with("11.01 a.pdf"));
    }

    #[test]
    fn a01_root_configured_through_alias() {
        let tmp = TempDir::new().unwrap();
        let real = tmp.path().join("dados/Structura");
        fs::create_dir_all(&real).unwrap();
        let alias = tmp.path().join("Structura");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let cfg = Config {
            root: alias.to_string_lossy().into(),
            ..Config::default()
        };
        init_workspace(&cfg, &tmp.path().join("c.toml")).unwrap();
        // pelo caminho real (como o Dolphin mostra depois de seguir o link)
        assert!(cfg.is_structural(&real.join("10-19 Projetos/11 Ativos")));
        assert!(cfg.is_structural(&real));
        assert!(cfg.is_structural(&alias));
        assert_eq!(
            cfg.category_at(&real.join("40-49 Arquivo/41 Concluídos")),
            Some(41)
        );
    }

    #[test]
    fn a01_ancestors_of_root_are_protected() {
        let (tmp, cfg) = setup();
        assert!(cfg.is_structural(tmp.path()));
        assert!(plan_file_into(&cfg, &[tmp.path().to_path_buf()], &cat_dir(&cfg, 41)).is_err());
    }

    // ----- A02: IDs preservados não são reutilizados --------------------------

    fn preserving() -> (TempDir, Config) {
        let (tmp, mut cfg) = setup();
        cfg.renumber_on_move = false;
        (tmp, cfg)
    }

    #[test]
    fn a02_preserved_id_is_never_reissued() {
        let (tmp, cfg) = preserving();
        let ativos = cat_dir(&cfg, 11);
        let concl = cat_dir(&cfg, 41);
        let memorial = file(&tmp.path().join("Memorial.pdf"));
        run(&cfg, &plan_file_into(&cfg, &[memorial], &ativos).unwrap());
        assert!(ativos.join("11.01 Memorial.pdf").exists());

        // 11 → 41 preservando o ID; a categoria 11 fica vazia
        let m = ativos.join("11.01 Memorial.pdf");
        run(&cfg, &plan_file_into(&cfg, &[m], &concl).unwrap());
        assert!(concl.join("11.01 Memorial.pdf").exists());
        assert_eq!(fs::read_dir(&ativos).unwrap().count(), 0);

        // novo documento em 11 NÃO pode receber 11.01
        let proposta = file(&tmp.path().join("Proposta.pdf"));
        let plan = plan_file_into(&cfg, &[proposta], &ativos).unwrap();
        assert_eq!(plan[0].to, ativos.join("11.02 Proposta.pdf"));
        run(&cfg, &plan);

        // mesmo apagando o Memorial, 11.01 continua queimado
        fs::remove_file(concl.join("11.01 Memorial.pdf")).unwrap();
        let outro = file(&tmp.path().join("Outro.pdf"));
        assert_eq!(
            plan_file_into(&cfg, &[outro], &ativos).unwrap()[0].to,
            ativos.join("11.03 Outro.pdf")
        );
    }

    #[test]
    fn a02_round_trip_keeps_id() {
        let (_tmp, cfg) = preserving();
        let ativos = cat_dir(&cfg, 11);
        let item = ativos.join("11.04 Memorial.pdf");
        file(&item);
        run(
            &cfg,
            &plan_file_into(&cfg, &[item], &cat_dir(&cfg, 41)).unwrap(),
        );
        let back = cat_dir(&cfg, 41).join("11.04 Memorial.pdf");
        let plan = plan_file_into(&cfg, &[back], &ativos).unwrap();
        assert_eq!(plan[0].to, ativos.join("11.04 Memorial.pdf"));
        run(&cfg, &plan);
    }

    #[test]
    fn a02_imported_and_duplicate_ids_are_detected() {
        let (tmp, cfg) = preserving();
        let ativos = cat_dir(&cfg, 11);
        file(&ativos.join("11.07 Existente.pdf"));
        // importado de fora com um ID já usado: recusado, não duplicado
        let imp = file(&tmp.path().join("11.07 Importado.pdf"));
        assert!(plan_file_into(&cfg, &[imp], &cat_dir(&cfg, 41))
            .unwrap_err()
            .contains("11.07"));
        // importado com ID livre: preservado, e o registro passa a contê-lo
        let imp2 = file(&tmp.path().join("11.20 Importado.pdf"));
        run(
            &cfg,
            &plan_file_into(&cfg, &[imp2], &cat_dir(&cfg, 41)).unwrap(),
        );
        let novo = file(&tmp.path().join("Novo.pdf"));
        assert_eq!(
            plan_file_into(&cfg, &[novo], &ativos).unwrap()[0].to,
            ativos.join("11.21 Novo.pdf")
        );
        // duplicatas já existentes (criadas fora do Structura) são listadas
        file(&cat_dir(&cfg, 41).join("11.07 Copia.pdf"));
        assert_eq!(duplicates(&cfg), vec!["11.07 (2×)".to_string()]);
    }

    #[test]
    fn a02_assign_id_does_not_renumber_preserved_ids() {
        let (_tmp, cfg) = preserving();
        let concl = cat_dir(&cfg, 41);
        let preserved = file(&concl.join("11.02 Memorial.pdf"));
        let solto = file(&concl.join("Solto.pdf"));
        let plan = plan_assign_id(&cfg, &[preserved, solto.clone()]).unwrap();
        assert_eq!(
            plan,
            vec![Move {
                from: solto,
                to: concl.join("41.01 Solto.pdf")
            }]
        );
    }

    // ----- A03: confirmação transacional --------------------------------------

    #[test]
    fn a03_stale_plan_is_rejected_at_commit() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let a = file(&tmp.path().join("A.pdf"));
        let b = file(&tmp.path().join("B.pdf"));
        // dois planos preparados antes de qualquer um executar (pré-visualizações abertas)
        let plan_a = plan_file_into(&cfg, &[a], &ativos).unwrap();
        let plan_b = plan_file_into(&cfg, std::slice::from_ref(&b), &ativos).unwrap();
        assert_eq!(plan_a[0].to, plan_b[0].to.with_file_name("11.01 A.pdf"));
        run(&cfg, &plan_a);
        // o segundo ficou velho: o commit recusa e nada é movido
        let err = commit(&cfg, &plan_b).unwrap_err();
        assert!(err.contains("Nada foi movido"), "{err}");
        assert!(b.exists());
        // refazendo, recebe o próximo ID
        assert_eq!(
            plan_file_into(&cfg, &[b], &ativos).unwrap()[0].to,
            ativos.join("11.02 B.pdf")
        );
    }

    #[test]
    fn a03_failed_job_burns_the_id() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let a = file(&tmp.path().join("A.pdf"));
        let plan = plan_file_into(&cfg, std::slice::from_ref(&a), &ativos).unwrap();
        commit(&cfg, &plan).unwrap(); // job "falhou": nada foi movido
        assert_eq!(
            plan_file_into(&cfg, &[a], &ativos).unwrap()[0].to,
            ativos.join("11.02 A.pdf")
        );
        let log = fs::read_to_string(cfg.root_path().join(".structura/historico.log")).unwrap();
        assert!(log.contains("emitido\t11.01\t11.01 A.pdf"));
    }

    #[test]
    fn a03_concurrent_commits_never_share_an_id() {
        let (tmp, cfg) = setup();
        let ativos = cat_dir(&cfg, 11);
        let plans: Vec<_> = (0..8)
            .map(|i| {
                plan_file_into(&cfg, &[file(&tmp.path().join(format!("{i}.pdf")))], &ativos)
                    .unwrap()
            })
            .collect();
        // todos os 8 planos propõem 11.01; em paralelo, exatamente um pode vencer
        let ok = std::thread::scope(|s| {
            let hs: Vec<_> = plans
                .iter()
                .map(|p| s.spawn(|| commit(&cfg, p).is_ok()))
                .collect();
            hs.into_iter()
                .map(|h| h.join().unwrap())
                .filter(|x| *x)
                .count()
        });
        assert_eq!(ok, 1);
    }

    // ----- A04: configuração e destino ----------------------------------------

    #[test]
    fn a04_destination_must_be_a_current_category() {
        let (tmp, cfg) = setup();
        let out = tmp.path().join("11 Fora");
        fs::create_dir(&out).unwrap();
        let a = file(&tmp.path().join("a.txt"));
        assert!(plan_file_into(&cfg, std::slice::from_ref(&a), &out).is_err());
        // categoria removida da config depois de o menu ser montado
        let mut changed = cfg.clone();
        changed.areas.retain(|ar| ar.range != 4);
        assert!(plan_file_into(&changed, &[a], &cat_dir(&cfg, 41)).is_err());
    }

    #[test]
    fn a04_incomplete_structure_is_detected_and_completed() {
        let (_tmp, mut cfg) = setup();
        cfg.areas[1].categories.push(crate::config::Category {
            id: 13,
            name: "Propostas".into(),
        });
        assert_eq!(readiness(&cfg), Readiness::Incomplete { missing: 1 });
        let a = file(&cfg.inbox_path().join("a.pdf"));
        assert!(plan_file_into(&cfg, &[a], &cat_dir(&cfg, 13))
            .unwrap_err()
            .contains("Completar"));
        init_workspace(&cfg, &cfg.root_path().join("x.toml")).unwrap();
        assert_eq!(readiness(&cfg), Readiness::Ready);
    }
}
