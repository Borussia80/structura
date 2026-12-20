//! Regras de nomes Johnny.Decimal.
//!
//! - Categoria: `11 Ativos`
//! - Item:      `11.04 Proposta Brava`

use std::collections::HashSet;
use std::io;
use std::path::Path;

fn two_digits(b: &[u8]) -> Option<u8> {
    match b {
        [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => Some((a - b'0') * 10 + (b - b'0')),
        _ => None,
    }
}

/// `"11 Ativos"` → `Some(11)`. Pastas de área (`10-19 Projetos`) não casam.
pub fn category_of_dir(name: &str) -> Option<u8> {
    let b = name.as_bytes();
    if b.len() >= 4 && b[2] == b' ' {
        two_digits(&b[..2])
    } else {
        None
    }
}

/// `"11.04 Nome"` → `Some((11, 4, "Nome"))`.
pub fn parse_id(name: &str) -> Option<(u8, u8, &str)> {
    let b = name.as_bytes();
    if b.len() >= 7 && b[2] == b'.' && b[5] == b' ' {
        let cat = two_digits(&b[0..2])?;
        let n = two_digits(&b[3..5])?;
        Some((cat, n, &name[6..]))
    } else {
        None
    }
}

/// Remove um ID existente, se houver.
pub fn strip_id(name: &str) -> &str {
    parse_id(name).map(|(_, _, rest)| rest).unwrap_or(name)
}

pub fn format_id(cat: u8, n: u8, name: &str) -> String {
    format!("{cat:02}.{n:02} {name}")
}

/// IDs já usados dentro da pasta de uma categoria.
pub fn used_ids(dir: &Path, cat: u8) -> io::Result<HashSet<u8>> {
    let mut used = HashSet::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            if let Some((c, n, _)) = parse_id(name) {
                if c == cat {
                    used.insert(n);
                }
            }
        }
    }
    Ok(used)
}

/// Próximo ID: segue a sequência depois do maior usado (convenção JD; `.00` fica
/// reservado para metadados). Se chegou a 99, reaproveita a primeira lacuna.
pub fn next_id(used: &HashSet<u8>) -> Option<u8> {
    let max = used.iter().copied().max().unwrap_or(0);
    if max < 99 {
        Some(max + 1)
    } else {
        (1..=99).find(|n| !used.contains(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories() {
        assert_eq!(category_of_dir("11 Ativos"), Some(11));
        assert_eq!(category_of_dir("01 Entrada"), Some(1));
        assert_eq!(category_of_dir("10-19 Projetos"), None);
        assert_eq!(category_of_dir("11.01 Coisa"), None);
        assert_eq!(category_of_dir("Fotos"), None);
    }

    #[test]
    fn ids() {
        assert_eq!(
            parse_id("11.04 Proposta Brava"),
            Some((11, 4, "Proposta Brava"))
        );
        assert_eq!(parse_id("11.04"), None);
        assert_eq!(parse_id("1.04 x"), None);
        assert_eq!(strip_id("21.07 Relatório.pdf"), "Relatório.pdf");
        assert_eq!(strip_id("Relatório.pdf"), "Relatório.pdf");
        assert_eq!(format_id(3, 2, "x"), "03.02 x");
    }

    #[test]
    fn next() {
        assert_eq!(next_id(&HashSet::new()), Some(1));
        assert_eq!(next_id(&[1, 2, 5].into_iter().collect()), Some(6));
        let mut full: HashSet<u8> = (1..=99).collect();
        assert_eq!(next_id(&full), None);
        full.remove(&40);
        assert_eq!(next_id(&full), Some(40));
    }
}
