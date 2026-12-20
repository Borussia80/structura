//! structura_core: lógica do Structura exposta ao plugin do Dolphin (C++) via `cxx`.

pub mod config;
pub mod jd;
pub mod plan;
pub mod reserve;

use std::path::PathBuf;

#[cxx::bridge(namespace = "structura")]
mod ffi {
    /// Estado do espaço de trabalho. Configuração inválida e estrutura ainda
    /// não criada são situações diferentes e o menu trata cada uma à parte.
    enum State {
        Ready,
        NotInitialized,
        ConfigError,
    }

    struct Status {
        state: State,
        /// Texto do erro quando `state == ConfigError`.
        message: String,
    }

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
        fn workspace_status() -> Status;
        fn workspace_root() -> Result<String>;
        fn inbox_path() -> Result<String>;
        fn config_file() -> String;
        fn destinations() -> Result<Vec<Destination>>;
        fn init_workspace() -> Result<String>;
        /// A seleção inclui raiz, área ou categoria do Structura?
        fn contains_structural(paths: Vec<String>) -> bool;
        fn plan_file_into(paths: Vec<String>, dest_dir: &str) -> Result<Vec<PlannedMove>>;
        fn plan_assign_id(paths: Vec<String>) -> Result<Vec<PlannedMove>>;
        /// Chamar ao iniciar o job do KIO de cada movimento...
        fn reserve_target(to: &str);
        /// ...e ao terminar (com sucesso ou não).
        fn release_target(to: &str);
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

fn workspace_status() -> ffi::Status {
    match config::load() {
        Ok(cfg) if plan::is_initialized(&cfg) => ffi::Status {
            state: ffi::State::Ready,
            message: String::new(),
        },
        Ok(_) => ffi::Status {
            state: ffi::State::NotInitialized,
            message: String::new(),
        },
        Err(e) => ffi::Status {
            state: ffi::State::ConfigError,
            message: e,
        },
    }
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

fn contains_structural(paths_in: Vec<String>) -> bool {
    match config::load() {
        Ok(cfg) => paths(paths_in).iter().any(|p| cfg.is_structural(p)),
        Err(_) => false,
    }
}

fn plan_file_into(paths_in: Vec<String>, dest_dir: &str) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_file_into(
        &cfg,
        &paths(paths_in),
        dest_dir.as_ref(),
        &reserve::snapshot(),
    )
    .map(moves)
}

fn plan_assign_id(paths_in: Vec<String>) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_assign_id(&cfg, &paths(paths_in), &reserve::snapshot()).map(moves)
}

fn reserve_target(to: &str) {
    reserve::reserve(PathBuf::from(to));
}

fn release_target(to: &str) {
    reserve::release(&PathBuf::from(to));
}

fn overlays_for(path: &str) -> Vec<String> {
    match config::load() {
        Ok(cfg) => plan::overlays(&cfg, path.as_ref()),
        Err(_) => Vec::new(),
    }
}
