//! structura_core: lógica do Structura exposta ao plugin do Dolphin (C++) via `cxx`.

pub mod config;
pub mod jd;
pub mod plan;

use std::path::PathBuf;

#[cxx::bridge(namespace = "structura")]
mod ffi {
    /// Categoria onde se pode arquivar, agrupada por área para montar submenus.
    struct Destination {
        area: String,
        label: String,
        path: String,
    }

    /// Uma movimentação/renomeação que o C++ executa com KIO.
    struct PlannedMove {
        from: String,
        to: String,
    }

    extern "Rust" {
        /// A árvore do espaço de trabalho já foi criada?
        fn is_initialized() -> bool;
        fn workspace_root() -> Result<String>;
        fn inbox_path() -> Result<String>;
        fn config_file() -> String;
        fn destinations() -> Result<Vec<Destination>>;
        fn init_workspace() -> Result<String>;
        fn plan_file_into(paths: Vec<String>, dest_dir: &str) -> Result<Vec<PlannedMove>>;
        fn plan_assign_id(paths: Vec<String>) -> Result<Vec<PlannedMove>>;
        /// Chamado pelo plugin de overlay para cada item visível: nunca falha.
        fn overlays_for(path: &str) -> Vec<String>;
    }
}

fn s(p: PathBuf) -> String {
    p.to_string_lossy().into_owned()
}

fn paths(v: Vec<String>) -> Vec<PathBuf> {
    v.into_iter().map(PathBuf::from).collect()
}

fn moves(v: Vec<plan::Move>) -> Vec<ffi::PlannedMove> {
    v.into_iter()
        .map(|m| ffi::PlannedMove {
            from: s(m.from),
            to: s(m.to),
        })
        .collect()
}

fn is_initialized() -> bool {
    config::load()
        .map(|c| plan::is_initialized(&c))
        .unwrap_or(false)
}

fn workspace_root() -> Result<String, String> {
    Ok(s(config::load()?.root_path()))
}

fn inbox_path() -> Result<String, String> {
    Ok(s(config::load()?.inbox_path()))
}

fn config_file() -> String {
    s(config::config_path())
}

fn destinations() -> Result<Vec<ffi::Destination>, String> {
    Ok(plan::destinations(&config::load()?)
        .into_iter()
        .map(|d| ffi::Destination {
            area: d.area,
            label: d.label,
            path: s(d.path),
        })
        .collect())
}

fn init_workspace() -> Result<String, String> {
    let cfg = config::load()?;
    plan::init_workspace(&cfg, &config::config_path()).map(s)
}

fn plan_file_into(paths_in: Vec<String>, dest_dir: &str) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_file_into(&cfg, &paths(paths_in), dest_dir.as_ref()).map(moves)
}

fn plan_assign_id(paths_in: Vec<String>) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_assign_id(&cfg, &paths(paths_in)).map(moves)
}

fn overlays_for(path: &str) -> Vec<String> {
    match config::load() {
        Ok(cfg) => plan::overlays(&cfg, path.as_ref()),
        Err(_) => Vec::new(),
    }
}
