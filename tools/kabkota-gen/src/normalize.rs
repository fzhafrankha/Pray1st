/// Words kept fully upper-case (province prefixes).
const KEEP_UPPER: [&str; 2] = ["DKI", "DI"];

pub fn title(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            if w == "KAB." {
                return "Kabupaten".to_string();
            }
            if KEEP_UPPER.contains(&w) {
                return w.to_string();
            }
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn nominatim_query(lokasi: &str, daerah: &str) -> String {
    format!("{}, {}, Indonesia", title(lokasi), title(daerah))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_names() {
        assert_eq!(
            nominatim_query("KAB. BANDUNG BARAT", "JAWA BARAT"),
            "Kabupaten Bandung Barat, Jawa Barat, Indonesia"
        );
        assert_eq!(
            nominatim_query("KOTA JAKARTA", "DKI JAKARTA"),
            "Kota Jakarta, DKI Jakarta, Indonesia"
        );
    }
}
