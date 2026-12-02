//! Proof texts shared by the shells: the unlock error message and the journal file names.
use std::path::{Path, PathBuf};

use pray1st_core::PrayerKey;
use pray1st_core::engine::UnlockError;

use crate::i18n::K;
use crate::view::prayer_name;

pub fn unlock_message(e: &UnlockError) -> K {
    match e {
        UnlockError::NotLocked => K::NotLocked,
        UnlockError::ProofNotOpen => K::ProofNotOpen,
        UnlockError::WrongDevice => K::WrongDevice,
        UnlockError::JamakNotAllowed => K::JamakNotAllowed,
        UnlockError::PhotoRejected => K::PhotoRejected,
        UnlockError::Photo(_) => K::PhotoUnreadable,
        UnlockError::Store(_) => K::SaveFailed,
    }
}

/// Whether the lock-screen message `k` reports a failure (shown as an error) rather than
/// information (a cancelled photo, an accepted proof).
pub fn is_error(k: K) -> bool {
    !matches!(k, K::ProofCancelled | K::ProofAccepted)
}

/// `<dir>/<date>_<Sholat>.jpg` and `<dir>/<date>_<Sholat>.thumb.jpg`.
pub fn journal_paths(journal_dir: &Path, key: PrayerKey) -> (PathBuf, PathBuf) {
    let stem = format!("{}_{}", key.date, prayer_name(key.prayer));
    (
        journal_dir.join(format!("{stem}.jpg")),
        journal_dir.join(format!("{stem}.thumb.jpg")),
    )
}
