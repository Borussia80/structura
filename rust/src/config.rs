//! Configuração do Structura: raiz do espaço de trabalho e perfil PARA + Johnny.Decimal.
//!
//! Arquivo: `$XDG_CONFIG_HOME/structura/config.toml` (padrão `~/.config/structura/config.toml`).
//! Se o arquivo não existir, vale o perfil padrão com raiz em `~/Structura`.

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
    "~/Structura".into()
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

impl Config {
    pub fn root_path(&self) -> PathBuf {
        expand_tilde(&self.root)
    }

    /// Valida coerência entre IDs de categoria e faixas de área.
    pub fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for a in &self.areas {
            if a.range > 9 {
                return Err(format!(
                    "Área \"{}\": faixa {} inválida (use 0–9)",
                    a.name, a.range
                ));
            }
            for c in &a.categories {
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

    /// Categoria configurada exatamente neste caminho. Uma pasta qualquer chamada
    /// `05 Desenhos` dentro de um projeto NÃO é categoria só pelo prefixo.
    pub fn category_at(&self, dir: &Path) -> Option<u8> {
        let rel = dir.strip_prefix(self.root_path()).ok()?;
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

    /// Raiz, pastas de área e pastas de categoria: o esqueleto que o plugin não move.
    pub fn is_structural(&self, p: &Path) -> bool {
        let root = self.root_path();
        if p == root {
            return true;
        }
        let Ok(rel) = p.strip_prefix(&root) else {
            return false;
        };
        let parts: Vec<_> = rel.components().collect();
        match parts.as_slice() {
            [area] => self
                .areas
                .iter()
                .any(|a| area.as_os_str() == area_dir_name(a).as_str()),
            [_, _] => self.category_at(p).is_some(),
            _ => false,
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"));
    base.join("structura").join("config.toml")
}

pub fn parse(text: &str) -> Result<Config, String> {
    let cfg: Config = toml::from_str(text).map_err(|e| format!("config.toml inválido: {e}"))?;
    cfg.validate()?;
    Ok(cfg)
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("Não consegui ler {}: {e}", path.display())),
    }
}

pub fn write_default_if_missing(path: &Path, cfg: &Config) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Não consegui criar {}: {e}", dir.display()))?;
    }
    let body = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let text = format!(
        "# Configuração do Structura. Edite à vontade: o plugin relê o arquivo sozinho.\n\n{body}"
    );
    std::fs::write(path, text).map_err(|e| format!("Não consegui gravar {}: {e}", path.display()))
}

/// Cache invalidado pela data de modificação do arquivo: o plugin de overlay
/// é chamado para cada item exibido, então não dá para reler o TOML toda vez.
static CACHE: Mutex<Option<(Option<SystemTime>, Config)>> = Mutex::new(None);

pub fn load() -> Result<Config, String> {
    let path = config_path();
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached_mtime, cfg)) = guard.as_ref() {
        if *cached_mtime == mtime {
            return Ok(cfg.clone());
        }
    }
    let cfg = load_from(&path)?;
    *guard = Some((mtime, cfg.clone()));
    Ok(cfg)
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

    #[test]
    fn partial_config_uses_defaults() {
        let cfg = parse("root = \"/srv/trabalho\"").unwrap();
        assert_eq!(cfg.root_path(), PathBuf::from("/srv/trabalho"));
        assert_eq!(
            cfg.inbox_path(),
            PathBuf::from("/srv/trabalho/00-09 Sistema/01 Entrada")
        );
    }
}
