//! Turkish case mapping. Rust's `str::to_lowercase`/`to_uppercase` follow the root locale, so
//! `İ`→`i̇` (two scalars) and `I`→`i` (should be `ı`); a Turkish field has to map the four
//! dotted/dotless letters itself.

pub fn lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' => out.push('ı'),
            'İ' => out.push('i'),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

pub fn upper(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            _ => out.extend(c.to_uppercase()),
        }
    }
    out
}

/// Case-insensitive equality the way a Turkish user expects (`ISPARTA` == `ısparta`).
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    lower(a) == lower(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_casing_is_wrong_for_turkish() {
        // The trap this module exists for.
        assert_eq!("İstanbul".to_lowercase(), "i\u{307}stanbul");
        assert_eq!("ISPARTA".to_lowercase(), "isparta");
    }

    #[test]
    fn turkish_lower_and_upper() {
        assert_eq!(lower("İstanbul ISPARTA Işık"), "istanbul ısparta ışık");
        assert_eq!(upper("istanbul ısparta ışık"), "İSTANBUL ISPARTA IŞIK");
        assert_eq!(upper("çağrı merkezi"), "ÇAĞRI MERKEZİ");
        assert_eq!(lower("ÇAĞRI MERKEZİ"), "çağrı merkezi");
    }

    #[test]
    fn round_trip_for_every_turkish_letter() {
        let lowers = "abcçdefgğhıijklmnoöprsştuüvyz";
        let uppers = "ABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ";
        assert_eq!(upper(lowers), uppers);
        assert_eq!(lower(uppers), lowers);
    }

    #[test]
    fn case_insensitive_compare() {
        assert!(eq_ignore_case("ISPARTA", "ısparta"));
        assert!(eq_ignore_case("İZMİR", "izmir"));
        assert!(!eq_ignore_case("ısparta", "isparta"));
    }
}
