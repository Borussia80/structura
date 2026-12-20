//! Regras de nomes Johnny.Decimal.
//!
//! - Categoria: `11 Ativos` (reconhecida pelo caminho na config, ver `Config::category_at`)
//! - Item:      `11.04 Proposta Brava`

fn two_digits(b: &[u8]) -> Option<u8> {
    match b {
        [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => Some((a - b'0') * 10 + (b - b'0')),
        _ => None,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
