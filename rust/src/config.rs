//! Configuração do Kedividek: raiz do espaço de trabalho e perfil PARA + Johnny.Decimal.
//!
//! Arquivo: `$XDG_CONFIG_HOME/kedividek/config.toml` (padrão `~/.config/kedividek/config.toml`).
//! Enquanto ele não existir, vale o da época do Structura (`structura/config.toml`), se houver.
//! Se nenhum dos dois existir, vale o perfil padrão com raiz em `~/Kedividek`. Um arquivo antigo
//! sem `root` continua com a raiz de antes, `~/Structura`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// Categoria Johnny.Decimal, por exemplo `11 Ativos`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: u8,
    pub name: String,
}

/// Área Johnny.Decimal (faixa de 10), por exemplo `10-19 Projetos` (range = 1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub range: u8,
    pub name: String,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Raiz do espaço de trabalho; aceita `~`.
    #[serde(default = "default_root")]
    pub root: String,
    /// Ao arquivar numa categoria, já atribui o próximo ID (ex.: `11.04 Nome`).
    #[serde(default = "default_true")]
    pub auto_id: bool,
    /// Ao transferir um item que já tem ID para outra categoria:
    /// `true` (padrão Johnny.Decimal) troca o ID; `false` preserva o ID original,
    /// para quando ele é referência permanente (ex.: documento de engenharia).
    #[serde(default = "default_true")]
    pub renumber_on_move: bool,
    /// Categoria que funciona como caixa de entrada (itens sem triagem).
    #[serde(default = "default_inbox")]
    pub inbox: u8,
    #[serde(default = "default_areas")]
    pub areas: Vec<Area>,
}

fn default_root() -> String {
    "~/Kedividek".into()
}
fn default_true() -> bool {
    true
}
fn default_inbox() -> u8 {
    1
}

fn cat(id: u8, name: &str) -> Category {
    Category {
        id,
        name: name.into(),
    }
}

/// Perfil PARA mapeado em Johnny.Decimal.
pub fn default_areas() -> Vec<Area> {
    vec![
        Area {
            range: 0,
            name: "Sistema".into(),
            categories: vec![cat(1, "Entrada")],
        },
        Area {
            range: 1,
            name: "Projetos".into(),
            categories: vec![cat(11, "Ativos"), cat(12, "Em espera")],
        },
        Area {
            range: 2,
            name: "Áreas".into(),
            categories: vec![cat(21, "Trabalho"), cat(22, "Pessoal")],
        },
        Area {
            range: 3,
            name: "Recursos".into(),
            categories: vec![cat(31, "Referências"), cat(32, "Modelos")],
        },
        Area {
            range: 4,
            name: "Arquivo".into(),
            categories: vec![cat(41, "Concluídos")],
        },
    ]
}

impl Default for Config {
    fn default() -> Self {
        Config {
            root: default_root(),
            auto_id: true,
            renumber_on_move: true,
            inbox: default_inbox(),
            areas: default_areas(),
        }
    }
}

pub fn area_dir_name(a: &Area) -> String {
    format!("{0}0-{0}9 {1}", a.range, a.name)
}

pub fn category_dir_name(c: &Category) -> String {
    format!("{:02} {}", c.id, c.name)
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand_tilde(p: &str) -> PathBuf {
    if p == "~" {
        home()
    } else if let Some(rest) = p.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(p)
    }
}

/// Resolve links simbólicos do caminho inteiro; se ele ainda não existe, resolve o
/// ancestral existente mais próximo e acrescenta o resto. Nunca falha.
pub fn resolve(p: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(p) {
        return c;
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) if parent != p => resolve(parent).join(name),
        _ => p.to_path_buf(),
    }
}

/// Resolve só os ancestrais: o próprio item, se for um link, continua sendo o link.
pub fn resolve_parent(p: &Path) -> PathBuf {
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) => resolve(parent).join(name),
        _ => resolve(p),
    }
}

/// Pastas do sistema que nunca podem ser raiz do espaço de trabalho.
const SYSTEM_DIRS: &[&str] = &[
    "/", "/bin", "/boot", "/dev", "/etc", "/home", "/lib", "/lib64", "/mnt", "/media", "/opt",
    "/proc", "/root", "/run", "/sbin", "/srv", "/sys", "/tmp", "/usr", "/var",
];

fn validate_name(kind: &str, name: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("{kind} \"{name}\": {why}"));
    if name.trim().is_empty() {
        return bad("nome vazio");
    }
    if name.trim() != name {
        return bad("não pode começar nem terminar com espaço");
    }
    if name == "." || name == ".." || name.starts_with('.') {
        return bad("não pode começar com ponto");
    }
    if name.contains('/') || name.chars().any(|c| c.is_control()) {
        return bad("não pode conter \"/\" nem caracteres de controle");
    }
    if name.chars().count() > 80 {
        return bad("nome longo demais (máx. 80 caracteres)");
    }
    Ok(())
}

impl Config {
    /// Raiz como escrita na configuração (com `~` expandido).
    pub fn root_path(&self) -> PathBuf {
        expand_tilde(&self.root)
    }

    /// Raiz física, com links simbólicos resolvidos.
    pub fn real_root(&self) -> PathBuf {
        resolve(&self.root_path())
    }

    /// Valida a configuração: faixas, categorias, nomes e raiz.
    pub fn validate(&self) -> Result<(), String> {
        use std::path::Component;
        let root = self.root_path();
        if !root.is_absolute() {
            return Err(format!(
                "root = \"{}\": use um caminho absoluto ou começando com ~/",
                self.root
            ));
        }
        if root
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
        {
            return Err(format!(
                "root = \"{}\": não use \".\" nem \"..\"",
                self.root
            ));
        }
        let home = home();
        for candidate in [root.clone(), resolve(&root)] {
            if candidate == home || candidate == resolve(&home) {
                return Err(
                    "root não pode ser a própria pasta pessoal; use uma subpasta, como ~/Kedividek"
                        .into(),
                );
            }
            if SYSTEM_DIRS.iter().any(|d| candidate == Path::new(d)) {
                return Err(format!(
                    "root = \"{}\": pasta do sistema não pode ser usada",
                    self.root
                ));
            }
        }

        let mut seen = std::collections::HashSet::new();
        let mut ranges = std::collections::HashSet::new();
        for a in &self.areas {
            if a.range > 9 {
                return Err(format!(
                    "Área \"{}\": faixa {} inválida (use 0–9)",
                    a.name, a.range
                ));
            }
            if !ranges.insert(a.range) {
                return Err(format!(
                    "Faixa {0}0-{0}9 usada por mais de uma área",
                    a.range
                ));
            }
            validate_name("Área", &a.name)?;
            for c in &a.categories {
                validate_name("Categoria", &c.name)?;
                if c.id > 99 || c.id / 10 != a.range {
                    return Err(format!(
                        "Categoria {:02} \"{}\" não pertence à área {}",
                        c.id,
                        c.name,
                        area_dir_name(a)
                    ));
                }
                if !seen.insert(c.id) {
                    return Err(format!("Categoria {:02} repetida", c.id));
                }
            }
        }
        if self.category_path(self.inbox).is_none() {
            return Err(format!(
                "A entrada aponta para a categoria {:02}, que não existe",
                self.inbox
            ));
        }
        Ok(())
    }

    pub fn category_path(&self, id: u8) -> Option<PathBuf> {
        self.areas.iter().find_map(|a| {
            a.categories.iter().find(|c| c.id == id).map(|c| {
                self.root_path()
                    .join(area_dir_name(a))
                    .join(category_dir_name(c))
            })
        })
    }

    pub fn inbox_path(&self) -> PathBuf {
        self.category_path(self.inbox)
            .unwrap_or_else(|| self.root_path())
    }

    /// Categoria pela posição relativa à raiz (`área/categoria`).
    fn category_from_rel(&self, rel: &Path) -> Option<u8> {
        let mut parts = rel.components();
        let (Some(area), Some(cat), None) = (parts.next(), parts.next(), parts.next()) else {
            return None;
        };
        self.areas.iter().find_map(|a| {
            if area.as_os_str() != area_dir_name(a).as_str() {
                return None;
            }
            a.categories
                .iter()
                .find(|c| cat.as_os_str() == category_dir_name(c).as_str())
                .map(|c| c.id)
        })
    }

    /// Comparação só textual, sem acessar o disco (caminho quente dos emblemas).
    pub fn category_at_lexical(&self, dir: &Path) -> Option<u8> {
        self.category_from_rel(dir.strip_prefix(self.root_path()).ok()?)
    }

    /// Categoria configurada neste caminho, pela localização FÍSICA (links resolvidos):
    /// uma categoria ou área que seja link para fora da raiz não é destino. Uma pasta
    /// qualquer chamada `05 Desenhos` dentro de um projeto NÃO é categoria pelo prefixo.
    pub fn category_at(&self, dir: &Path) -> Option<u8> {
        self.category_from_rel(resolve(dir).strip_prefix(self.real_root()).ok()?)
    }

    /// Raiz, áreas, categorias, a pasta interna `.structura` e qualquer pasta que
    /// CONTENHA a raiz: nada disso pode ser movido pelo plugin. Testa o caminho como
    /// veio, com os ancestrais resolvidos e totalmente resolvido, para que um link
    /// simbólico não sirva de atalho para contornar a proteção.
    pub fn is_structural(&self, p: &Path) -> bool {
        let roots = [self.root_path(), self.real_root()];
        let candidates = [p.to_path_buf(), resolve_parent(p), resolve(p)];
        candidates.iter().any(|c| {
            roots.iter().any(|root| {
                if root.starts_with(c) {
                    return true; // a própria raiz ou um ancestral dela
                }
                let Ok(rel) = c.strip_prefix(root) else {
                    return false;
                };
                let parts: Vec<_> = rel.components().collect();
                match parts.as_slice() {
                    // a pasta interna e tudo dentro dela (registro, histórico, trava)
                    [first, ..] if first.as_os_str() == crate::ledger::DIR => true,
                    [area] => self
                        .areas
                        .iter()
                        .any(|a| area.as_os_str() == area_dir_name(a).as_str()),
                    [_, _] => self.category_from_rel(rel).is_some(),
                    _ => false,
                }
            })
        })
    }
}

/// Arquivo de configuração em uso. `legacy` marca o da época do Structura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigFile {
    pub path: PathBuf,
    pub legacy: bool,
}

/// Raiz implícita das configurações da época do Structura que não declaram `root`.
const LEGACY_ROOT: &str = "~/Structura";

fn config_base() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
}

pub fn config_file() -> Result<ConfigFile, String> {
    config_in(&config_base())
}

/// Caminho a mostrar ao usuário mesmo quando o acesso falha (a falha aparece no menu).
pub fn config_path() -> PathBuf {
    config_file()
        .map(|f| f.path)
        .unwrap_or_else(|_| config_base().join("kedividek").join("config.toml"))
}

fn exists(path: &Path) -> Result<bool, String> {
    path.try_exists()
        .map_err(|e| format!("Não consegui verificar {}: {e}", path.display()))
}

/// O projeto se chamava Structura: quem já tem a configuração antiga continua com ela
/// até existir a nova, em vez de cair no perfil padrão (e numa raiz diferente).
/// Só cai na antiga quando a ausência da nova está confirmada; erro de acesso é erro.
// shortcut: lê a pasta antiga sem migrar; remover quando ninguém mais usar a v0.1.x.
fn config_in(base: &Path) -> Result<ConfigFile, String> {
    let current = base.join("kedividek").join("config.toml");
    let legacy = base.join("structura").join("config.toml");
    if !exists(&current)? && exists(&legacy)? {
        Ok(ConfigFile {
            path: legacy,
            legacy: true,
        })
    } else {
        Ok(ConfigFile {
            path: current,
            legacy: false,
        })
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    parse_with_root(text, None)
}

/// `legacy_root`: raiz a usar quando o arquivo não declara `root` (configuração antiga).
fn parse_with_root(text: &str, legacy_root: Option<&str>) -> Result<Config, String> {
    let invalid = |e: toml::de::Error| format!("config.toml inválido: {e}");
    let cfg: Config = match legacy_root {
        None => toml::from_str(text).map_err(invalid)?,
        Some(root) => {
            let mut table: toml::Table = toml::from_str(text).map_err(invalid)?;
            table
                .entry("root")
                .or_insert_with(|| toml::Value::String(root.into()));
            table
                .try_into()
                .map_err(|e: toml::de::Error| format!("config.toml inválido: {e}"))?
        }
    };
    cfg.validate()?;
    Ok(cfg)
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    load_file(&ConfigFile {
        path: path.to_path_buf(),
        legacy: false,
    })
}

fn load_file(file: &ConfigFile) -> Result<Config, String> {
    let legacy_root = file.legacy.then_some(LEGACY_ROOT);
    match std::fs::read_to_string(&file.path) {
        Ok(text) => parse_with_root(&text, legacy_root),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("Não consegui ler {}: {e}", file.path.display())),
    }
}

pub fn write_default_if_missing(path: &Path, cfg: &Config) -> Result<(), String> {
    if exists(path)? {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Não consegui criar {}: {e}", dir.display()))?;
    }
    let body = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let text = format!(
        "# Configuração do Kedividek. Edite à vontade: o plugin relê o arquivo sozinho.\n\n{body}"
    );
    std::fs::write(path, text).map_err(|e| format!("Não consegui gravar {}: {e}", path.display()))
}

type Cache = Mutex<Option<(PathBuf, Option<SystemTime>, Config)>>;

/// Cache invalidado pelo caminho e pela data de modificação do arquivo: o plugin de
/// overlay é chamado para cada item exibido, então não dá para reler o TOML toda vez.
/// O caminho entra na chave porque a configuração em uso pode trocar de arquivo.
static CACHE: Cache = Mutex::new(None);

fn load_cached(cache: &Cache, file: &ConfigFile) -> Result<Config, String> {
    let mtime = std::fs::metadata(&file.path)
        .and_then(|m| m.modified())
        .ok();
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached_path, cached_mtime, cfg)) = guard.as_ref() {
        if *cached_path == file.path && *cached_mtime == mtime {
            return Ok(cfg.clone());
        }
    }
    let cfg = load_file(file)?;
    *guard = Some((file.path.clone(), mtime, cfg.clone()));
    Ok(cfg)
}

/// Configuração e o arquivo de onde ela veio, resolvido uma única vez.
pub fn load_with_file() -> Result<(Config, ConfigFile), String> {
    let file = config_file()?;
    let cfg = load_cached(&CACHE, &file)?;
    Ok((cfg, file))
}

pub fn load() -> Result<Config, String> {
    load_with_file().map(|(cfg, _)| cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_roundtrips() {
        let cfg = Config::default();
        cfg.validate().unwrap();
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(parse(&text).unwrap(), cfg);
    }

    #[test]
    fn names() {
        let cfg = Config::default();
        assert_eq!(area_dir_name(&cfg.areas[0]), "00-09 Sistema");
        assert_eq!(area_dir_name(&cfg.areas[1]), "10-19 Projetos");
        assert_eq!(category_dir_name(&cfg.areas[0].categories[0]), "01 Entrada");
    }

    #[test]
    fn rejects_category_outside_area() {
        let text = r#"
            root = "/tmp/x"
            inbox = 11
            [[areas]]
            range = 1
            name = "Projetos"
            categories = [{ id = 11, name = "Ativos" }, { id = 25, name = "Errada" }]
        "#;
        assert!(parse(text).unwrap_err().contains("25"));
    }

    #[test]
    fn example_config_is_valid() {
        let cfg = parse(include_str!("../../config.example.toml")).unwrap();
        assert_eq!(
            cfg.category_path(23).unwrap().file_name().unwrap(),
            "23 Milet Consultoria"
        );
    }

    #[test]
    fn typos_are_errors_not_silently_ignored() {
        assert!(parse("auto_ids = false").is_err());
        let text = "[[areas]]\nrange = 0\nname = \"S\"\ncategories = [{ id = 1, nome = \"x\" }]";
        assert!(parse(text).is_err());
    }

    // A04: validação semântica de caminhos e nomes.
    #[test]
    fn a04_rejects_dangerous_roots_and_names() {
        for root in [
            "Kedividek",
            "./x",
            "/",
            "/usr",
            "/etc",
            "~",
            "~/../outro",
            "/srv/a/../b",
        ] {
            assert!(parse(&format!("root = \"{root}\"")).is_err(), "root {root}");
        }
        let area = |name: &str| {
            format!(
            "[[areas]]\nrange = 0\nname = \"{name}\"\ncategories = [{{ id = 1, name = \"Entrada\" }}]"
        )
        };
        for name in ["", " x", "a/b", "..", ".oculta", "x\\u0007"] {
            assert!(parse(&area(name)).is_err(), "área {name:?}");
        }
        let cat =
            "[[areas]]\nrange = 0\nname = \"S\"\ncategories = [{ id = 1, name = \"../fora\" }]";
        assert!(parse(cat).is_err());
        let dup = "[[areas]]\nrange = 0\nname = \"A\"\ncategories = [{ id = 1, name = \"E\" }]\n\
                   [[areas]]\nrange = 0\nname = \"B\"\ncategories = [{ id = 2, name = \"F\" }]";
        assert!(parse(dup).unwrap_err().contains("Faixa"));
        assert!(parse("root = \"~/Kedividek\"").is_ok());
        assert!(parse("root = \"/srv/trabalho\"").is_ok());
    }

    #[test]
    fn partial_config_uses_defaults() {
        let cfg = parse("root = \"/srv/trabalho\"").unwrap();
        assert_eq!(cfg.root_path(), PathBuf::from("/srv/trabalho"));
        assert_eq!(
            cfg.inbox_path(),
            PathBuf::from("/srv/trabalho/00-09 Sistema/01 Entrada")
        );
    }

    #[test]
    fn legacy_structura_config_is_used_until_the_new_one_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let current = tmp.path().join("kedividek/config.toml");
        let legacy = tmp.path().join("structura/config.toml");
        let pick = |p: &Path, l: bool| ConfigFile {
            path: p.to_path_buf(),
            legacy: l,
        };
        assert_eq!(config_in(tmp.path()).unwrap(), pick(&current, false));

        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(&legacy, "").unwrap();
        assert_eq!(config_in(tmp.path()).unwrap(), pick(&legacy, true));

        std::fs::create_dir_all(current.parent().unwrap()).unwrap();
        std::fs::write(&current, "").unwrap();
        assert_eq!(config_in(tmp.path()).unwrap(), pick(&current, false));
    }

    #[test]
    fn legacy_config_without_root_keeps_the_old_root() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "auto_id = false\nrenumber_on_move = false\n").unwrap();
        let legacy = load_file(&ConfigFile {
            path: path.clone(),
            legacy: true,
        })
        .unwrap();
        assert_eq!(legacy.root, "~/Structura");
        assert!(!legacy.auto_id);
        // O mesmo arquivo como configuração nova usa o padrão novo.
        assert_eq!(load_from(&path).unwrap().root, "~/Kedividek");
    }

    #[test]
    fn legacy_config_with_root_keeps_its_root_and_rejects_typos() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        let file = ConfigFile {
            path: path.clone(),
            legacy: true,
        };
        std::fs::write(&path, "root = \"~/Trabalho/Base\"\n").unwrap();
        assert_eq!(load_file(&file).unwrap().root, "~/Trabalho/Base");
        std::fs::write(&path, "roto = \"~/x\"\n").unwrap();
        assert!(load_file(&file).is_err());
    }

    #[test]
    fn cache_follows_the_config_path_even_with_the_same_mtime() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("structura.toml");
        let new = tmp.path().join("kedividek.toml");
        std::fs::write(&old, "root = \"~/Antiga\"\n").unwrap();
        std::fs::write(&new, "root = \"~/Nova\"\n").unwrap();
        let when = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for p in [&old, &new] {
            std::fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(when)
                .unwrap();
        }
        let cache: Cache = Mutex::new(None);
        let file = |p: &Path| ConfigFile {
            path: p.to_path_buf(),
            legacy: false,
        };
        assert_eq!(load_cached(&cache, &file(&old)).unwrap().root, "~/Antiga");
        assert_eq!(load_cached(&cache, &file(&new)).unwrap().root, "~/Nova");
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_config_dir_is_an_error_not_a_missing_file() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("kedividek");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(tmp.path().join("structura.toml"), "").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        // root ignora permissões: só dá para provar o erro como usuário comum.
        let blocked = std::fs::metadata(dir.join("config.toml")).is_err()
            && dir.join("config.toml").try_exists().is_err();
        if blocked {
            assert!(config_in(tmp.path()).is_err());
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}
