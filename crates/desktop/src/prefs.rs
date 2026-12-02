//! `prefs.toml`: shell-only choices that are not Engine settings.
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub welcomed: bool,
    pub setup_done: bool,
    pub manual_kabkota: Option<String>,
    pub autostart: bool,
}

impl Prefs {
    /// A missing or unreadable file gives the defaults.
    pub fn load(path: &Path) -> Prefs {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Written to `<path>.tmp` then renamed, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_ui::testsupport::temp_dir;

    #[test]
    fn prefs_survive_garbage_and_round_trip() {
        let d = temp_dir("prefs");
        std::fs::write(d.join("prefs.toml"), "nonsense = [").unwrap();
        assert_eq!(Prefs::load(&d.join("prefs.toml")), Prefs::default());
        let p = Prefs {
            welcomed: true,
            manual_kabkota: Some("1301".into()),
            ..Prefs::default()
        };
        p.save(&d.join("prefs.toml")).unwrap();
        assert_eq!(Prefs::load(&d.join("prefs.toml")), p);
    }
}
