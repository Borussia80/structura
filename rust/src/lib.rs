//! kedividek_core: lógica do Kedividek exposta ao plugin do Dolphin (C++) via `cxx`.

pub mod config;
pub mod jd;
pub mod ledger;
pub mod plan;

use std::path::PathBuf;

#[cxx::bridge(namespace = "kedividek")]
mod ffi {
    /// Estado do espaço de trabalho. Configuração inválida e estrutura ainda
    /// não criada são situações diferentes e o menu trata cada uma à parte.
    enum State {
        Ready,
        /// Nenhuma pasta de categoria existe ainda.
        NotInitialized,
        /// Parte das pastas existe (config ganhou categorias ou pastas foram apagadas).
        Incomplete,
        ConfigError,
    }

    struct Status {
        state: State,
        /// Erro (ConfigError) ou quantas pastas faltam (Incomplete).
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
        /// A seleção inclui raiz, área ou categoria do Kedividek?
        fn contains_structural(paths: Vec<String>) -> bool;
        fn plan_file_into(paths: Vec<String>, dest_dir: &str) -> Result<Vec<PlannedMove>>;
        fn plan_assign_id(paths: Vec<String>) -> Result<Vec<PlannedMove>>;
        /// Revalida o plano sob trava (entre processos) e registra os IDs.
        /// Chamar imediatamente antes de iniciar os jobs do KIO; se falhar, não executar nada.
        fn commit_plan(plan: &Vec<PlannedMove>) -> Result<String>;
        /// IDs presentes em mais de um item do espaço de trabalho.
        fn duplicate_ids() -> Vec<String>;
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
    let status = |state, message: String| ffi::Status { state, message };
    match config::load() {
        Ok(cfg) => match plan::readiness(&cfg) {
            plan::Readiness::Ready => status(ffi::State::Ready, String::new()),
            plan::Readiness::Missing => status(ffi::State::NotInitialized, String::new()),
            plan::Readiness::Incomplete { missing } => {
                status(ffi::State::Incomplete, missing.to_string())
            }
        },
        Err(e) => status(ffi::State::ConfigError, e),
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
    let (cfg, file) = config::load_with_file()?;
    plan::init_workspace(&cfg, &file.path).map(s)
}

fn contains_structural(paths_in: Vec<String>) -> bool {
    match config::load() {
        Ok(cfg) => paths(paths_in).iter().any(|p| cfg.is_structural(p)),
        Err(_) => false,
    }
}

fn plan_file_into(paths_in: Vec<String>, dest_dir: &str) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_file_into(&cfg, &paths(paths_in), dest_dir.as_ref()).map(moves)
}

fn plan_assign_id(paths_in: Vec<String>) -> Result<Vec<ffi::PlannedMove>, String> {
    let cfg = config::load()?;
    plan::plan_assign_id(&cfg, &paths(paths_in)).map(moves)
}

// cxx exige `&Vec` na assinatura exposta ao C++.
#[allow(clippy::ptr_arg)]
fn commit_plan(plan_in: &Vec<ffi::PlannedMove>) -> Result<String, String> {
    let cfg = config::load()?;
    let moves: Vec<plan::Move> = plan_in
        .iter()
        .map(|m| plan::Move {
            from: PathBuf::from(&m.from),
            to: PathBuf::from(&m.to),
        })
        .collect();
    ledger::commit(&cfg, &moves)
}

fn duplicate_ids() -> Vec<String> {
    config::load()
        .map(|cfg| ledger::duplicates(&cfg))
        .unwrap_or_default()
}

fn overlays_for(path: &str) -> Vec<String> {
    match config::load() {
        Ok(cfg) => plan::overlays(&cfg, path.as_ref()),
        Err(_) => Vec::new(),
    }
}
