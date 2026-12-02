//! The data folder: `<data_local_dir>/Pray1st`, or `PRAY1ST_DATA_DIR` (QA).
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PRAY1ST_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Pray1st")
}
