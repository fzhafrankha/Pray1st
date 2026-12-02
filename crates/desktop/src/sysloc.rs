//! The OS language and 12/24-hour clock setting, for `pray1st_ui::i18n::set_device`.

/// `true` when a time pattern uses a 24-hour field (`H`, `%H`, `%R`, `%T`), `false` for
/// `h` / `a` / `%I` / `%p`.
pub fn h24_from_pattern(p: &str) -> bool {
    if p.contains('%') {
        return p.contains("%H") || p.contains("%R") || p.contains("%T");
    }
    p.contains('H') || p.contains('k')
}

/// `(two-letter language code, 24-hour)` of the current user.
pub fn read() -> (String, bool) {
    let (lang, h24) = imp::read();
    let code = lang
        .split(['-', '_', '.'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    (code, h24)
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_foundation::{NSDateFormatter, NSLocale, NSString};

    pub fn read() -> (String, bool) {
        let lang = NSLocale::preferredLanguages()
            .firstObject()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let template = NSString::from_str("j");
        let locale = NSLocale::currentLocale();
        let pattern =
            NSDateFormatter::dateFormatFromTemplate_options_locale(&template, 0, Some(&locale))
                .map(|s| s.to_string())
                .unwrap_or_default();
        (lang, super::h24_from_pattern(&pattern))
    }
}

// Windows and Linux read the OS settings in plan tasks 12/13.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn read() -> (String, bool) {
        (std::env::var("LANG").unwrap_or_default(), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The macOS location prompt texts are copies of `K::DLocUsage` (Info.plist cannot read
    /// the catalog).
    #[test]
    fn location_prompt_copies_match_catalog() {
        use pray1st_ui::i18n::{K, Loc};
        let en = Loc::EN.t(K::DLocUsage);
        let id = Loc::ID.t(K::DLocUsage);
        assert_eq!(
            id,
            "Pray1st memakai lokasimu untuk memilih jadwal sholat kota/kabupaten."
        );
        assert_eq!(
            en,
            "Pray1st uses your location to pick your city’s prayer schedule."
        );
        let plist = include_str!("../macos/Info.plist");
        assert_eq!(plist.matches(&format!("<string>{en}</string>")).count(), 2);
        for (file, text) in [
            (include_str!("../macos/en.lproj/InfoPlist.strings"), en),
            (include_str!("../macos/id.lproj/InfoPlist.strings"), id),
        ] {
            assert_eq!(file.matches(&format!("= \"{text}\";")).count(), 2);
        }
    }

    #[test]
    fn h24_patterns() {
        assert!(h24_from_pattern("HH:mm"));
        assert!(h24_from_pattern("%H:%M:%S"));
        assert!(!h24_from_pattern("h:mm a"));
        assert!(!h24_from_pattern("%I:%M:%S %p"));
    }
}
