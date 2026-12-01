//! Photo proof: submit to the Engine, archive to the journal, and the capture marker that
//! keeps the camera grace alive across process death.
use std::ops::DerefMut;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use image::ImageFormat;
use pray1st_core::config::PhotoConfig;
use pray1st_core::engine::UnlockError;
use pray1st_core::photo::photo_is_usable;
use pray1st_core::{Engine, LockPhase, PrayerKey};

use crate::i18n::K;
use crate::view::prayer_name;

const MARKER: &str = "started";

#[derive(Debug, Clone, PartialEq)]
pub enum ProofOutcome {
    Accepted(PrayerKey),
    Rejected(K),
    Cancelled,
}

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

/// Records the proof; returns the key and the photo bytes for `save_journal`, which the
/// caller runs after releasing the Engine lock. `Err` is the user-facing message key. The photo is
/// read and decoded before `engine` is called, so a shared Engine is locked only to record.
pub fn submit<E: DerefMut<Target = Engine>>(
    engine: impl FnOnce() -> E,
    photo: &PhotoConfig,
    pending: &Path,
    jamak: bool,
    now: DateTime<Utc>,
) -> Result<(PrayerKey, Vec<u8>), K> {
    let jpeg = std::fs::read(pending).map_err(|_| K::MissingPhoto)?;
    let usable = photo_is_usable(&jpeg, photo);
    let mut engine = engine();
    let key = match engine.snapshot(now) {
        Ok(s) => match s.phase {
            LockPhase::Locked { key, .. } => key,
            LockPhase::Free => return Err(K::NotLocked),
        },
        Err(e) => return Err(unlock_message(&UnlockError::Store(e))),
    };
    engine
        .submit_checked_photo(usable, jamak, now)
        .map_err(|e| unlock_message(&e))?;
    Ok((key, jpeg))
}

/// Moves the photo into the journal and writes its thumbnail (longest side `thumb_px`).
/// Returns the photo scaled to `receipt_px` for the "Proof accepted" screen (one decode).
pub fn save_journal(
    pending: &Path,
    jpeg: &[u8],
    journal_dir: &Path,
    key: PrayerKey,
    thumb_px: u32,
    receipt_px: u32,
) -> Result<image::RgbImage, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(journal_dir)?;
    let (photo, thumb) = journal_paths(journal_dir, key);
    std::fs::rename(pending, &photo)?;
    // shortcut: EXIF orientation is ignored, so a portrait thumbnail may lie sideways.
    let img = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg)?;
    img.thumbnail(thumb_px, thumb_px)
        .to_rgb8()
        .save_with_format(&thumb, ImageFormat::Jpeg)?;
    Ok(img.thumbnail(receipt_px, receipt_px).to_rgb8())
}

pub fn write_marker(capture_dir: &Path, at: DateTime<Utc>) -> std::io::Result<()> {
    std::fs::create_dir_all(capture_dir)?;
    std::fs::write(capture_dir.join(MARKER), at.to_rfc3339())
}

/// `Some(at)` while `now` is within `grace` of the marker, either side (a future-dated marker
/// must not keep the camera allowed); otherwise the marker is removed.
pub fn restore_marker(
    capture_dir: &Path,
    now: DateTime<Utc>,
    grace: chrono::Duration,
) -> Option<DateTime<Utc>> {
    let text = std::fs::read_to_string(capture_dir.join(MARKER)).ok()?;
    match DateTime::parse_from_rfc3339(text.trim()) {
        Ok(at) if now < at.to_utc() + grace && at.to_utc() <= now + grace => Some(at.to_utc()),
        _ => {
            clear_marker(capture_dir);
            None
        }
    }
}

pub fn clear_marker(capture_dir: &Path) {
    let _ = std::fs::remove_file(capture_dir.join(MARKER));
}

pub fn capture_timed_out(
    started: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    grace: chrono::Duration,
) -> bool {
    started.is_some_and(|t| now >= t + grace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::i18n::Loc;
    use crate::testsupport::{jakarta_app, phone_engine, temp_dir};
    use pray1st_core::photo::PhotoError;
    use pray1st_core::store::StoreError;
    use pray1st_core::testutil::{FakeHttp, black_jpeg, textured_jpeg, wib};
    use pray1st_core::{Config, Prayer};

    /// The lock-screen message text ("" when there is none).
    fn msg(a: &App, loc: Loc, now: DateTime<Utc>) -> String {
        a.proof_message(now)
            .map_or_else(String::new, |k| loc.t(k).into())
    }

    #[test]
    fn accepted_photo_goes_to_journal() {
        let dir = temp_dir("proof_ok");
        let mut e = phone_engine();
        let pending = dir.join("pending.jpg");
        std::fs::write(&pending, textured_jpeg()).unwrap();
        let (key, jpeg) = submit(
            || &mut e,
            &Config::embedded().photo,
            &pending,
            false,
            wib(1, 11, 50),
        )
        .unwrap();
        assert_eq!(key.prayer, Prayer::Dzuhur);
        let receipt = save_journal(&pending, &jpeg, &dir.join("journal"), key, 160, 320).unwrap();
        assert!(receipt.width().max(receipt.height()) <= 320);
        let (photo, thumb) = journal_paths(&dir.join("journal"), key);
        assert!(photo.ends_with("2026-12-01_Dzuhur.jpg") && photo.exists() && !pending.exists());
        assert!(thumb.ends_with("2026-12-01_Dzuhur.thumb.jpg"));
        let t = image::open(&thumb).unwrap();
        assert!(t.width().max(t.height()) <= 160);
    }

    #[test]
    fn dark_photo_rejected_and_not_journaled() {
        let dir = temp_dir("proof_dark");
        let mut e = phone_engine();
        let pending = dir.join("pending.jpg");
        std::fs::write(&pending, black_jpeg()).unwrap();
        let err = submit(
            || &mut e,
            &Config::embedded().photo,
            &pending,
            false,
            wib(1, 11, 50),
        )
        .unwrap_err();
        assert_eq!(err, K::PhotoRejected);
        assert!(!dir.join("journal").join("2026-12-01_Dzuhur.jpg").exists());
    }

    #[test]
    fn missing_photo_file() {
        let dir = temp_dir("proof_missing");
        // The file is read before the Engine is locked.
        let no_lock = || -> std::sync::MutexGuard<'static, Engine> { unreachable!() };
        assert_eq!(
            submit(
                no_lock,
                &Config::embedded().photo,
                &dir.join("nope.jpg"),
                false,
                wib(1, 11, 50)
            )
            .unwrap_err(),
            K::MissingPhoto
        );
    }

    #[test]
    fn unlock_messages() {
        let both = |e: UnlockError| {
            let k = unlock_message(&e);
            (Loc::ID.t(k), Loc::EN.t(k))
        };
        assert_eq!(
            both(UnlockError::ProofNotOpen),
            (
                "Waktu sholat belum masuk. Foto bisa diambil setelah waktunya tiba.",
                "The prayer time has not begun yet. The photo can be taken once it has."
            )
        );
        assert_eq!(
            both(UnlockError::NotLocked),
            ("Tidak ada kunci yang aktif.", "No lock is active.")
        );
        assert_eq!(
            both(UnlockError::JamakNotAllowed),
            (
                "Jamak hanya bisa dari Dzuhur atau Maghrib.",
                "Jamak is only possible from Dhuhr or Maghrib."
            )
        );
        assert_eq!(
            both(UnlockError::WrongDevice),
            (
                "Perangkat ini tidak bisa membuka kunci dengan foto.",
                "This device cannot unlock with a photo."
            )
        );
        assert_eq!(
            both(UnlockError::PhotoRejected),
            (
                "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang.",
                "The photo is too dark or plain. Try again somewhere brighter."
            )
        );
        assert_eq!(
            both(UnlockError::Photo(PhotoError("x".into()))),
            (
                "Foto tidak bisa dibaca. Coba foto lagi.",
                "The photo could not be read. Try again."
            )
        );
        assert_eq!(
            both(UnlockError::Store(StoreError::Corrupt("x".into()))),
            (
                "Gagal menyimpan bukti. Coba lagi.",
                "Could not save the proof. Try again."
            )
        );
        assert_eq!(
            (Loc::ID.t(K::MissingPhoto), Loc::EN.t(K::MissingPhoto)),
            (
                "Foto tidak ditemukan. Coba foto lagi.",
                "Photo not found. Try again."
            )
        );
    }

    #[test]
    fn capture_timeout_message_after_grace() {
        // Review Focus 4
        let dir = temp_dir("capture_timeout");
        let a = jakarta_app(&dir);
        let id = a.begin_capture(wib(1, 11, 50));
        assert_eq!(msg(&a, Loc::ID, wib(1, 11, 51)), "");
        assert_eq!(
            msg(&a, Loc::ID, wib(1, 11, 53)),
            "Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi."
        );
        assert_eq!(
            msg(&a, Loc::EN, wib(1, 11, 53)),
            "The camera has not come back. Tap “Prayer photo proof” to try again."
        );
        a.cancel_capture(id);
        assert_eq!(
            msg(&a, Loc::ID, wib(1, 11, 53)),
            "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap."
        );
        assert_eq!(
            msg(&a, Loc::EN, wib(1, 11, 53)),
            "Photo cancelled. Tap “Prayer photo proof” when you are ready."
        );
    }

    #[test]
    fn capture_marker_survives_restart() {
        // Review Focus 5
        let dir = temp_dir("capture_restart");
        let a = jakarta_app(&dir);
        let id = a.begin_capture(wib(1, 11, 50));
        drop(a);
        let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 51)).unwrap();
        assert!(
            !b.engine()
                .is_app_locked("com.android.camera2", wib(1, 11, 51))
                .unwrap()
        );
        let other = dir.join("capture").join("pending-other.jpg");
        std::fs::write(&other, textured_jpeg()).unwrap();
        assert_eq!(b.submit_photo(id + 1, &other, false, wib(1, 11, 51)), None);
        drop(b);
        let c = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 53)).unwrap(); // marker basi
        assert!(
            c.engine()
                .is_app_locked("com.android.camera2", wib(1, 11, 53))
                .unwrap()
        );
        assert!(!dir.join("capture").join("started").exists());
    }

    #[test]
    fn restored_capture_accepts_its_result() {
        let dir = temp_dir("capture_restored");
        let id = jakarta_app(&dir).begin_capture(wib(1, 11, 50));
        let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 51)).unwrap();
        let pending = dir.join("capture").join(format!("pending-{id}.jpg"));
        std::fs::write(&pending, textured_jpeg()).unwrap();
        assert!(matches!(
            b.submit_photo(id, &pending, false, wib(1, 11, 51)),
            Some(Ok(_))
        ));
    }

    #[test]
    fn app_submit_sets_outcome_and_clears_marker() {
        let dir = temp_dir("app_submit");
        let a = jakarta_app(&dir);
        let id = a.begin_capture(wib(1, 11, 50));
        let pending = dir.join("capture").join(format!("pending-{id}.jpg"));
        std::fs::write(&pending, black_jpeg()).unwrap();
        assert!(matches!(
            a.submit_photo(id, &pending, false, wib(1, 11, 50)),
            Some(Err(_))
        ));
        assert!(!pending.exists(), "rejected photo removed");
        assert_eq!(
            msg(&a, Loc::ID, wib(1, 11, 53)),
            "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        );
        let id = a.begin_capture(wib(1, 11, 51));
        let pending = dir.join("capture").join(format!("pending-{id}.jpg"));
        assert_eq!(msg(&a, Loc::ID, wib(1, 11, 51)), "");
        std::fs::write(&pending, textured_jpeg()).unwrap();
        let key = a
            .submit_photo(id, &pending, false, wib(1, 11, 51))
            .unwrap()
            .unwrap();
        assert_eq!(key.prayer, Prayer::Dzuhur);
        assert_eq!(
            msg(&a, Loc::ID, wib(1, 11, 51)),
            "Alhamdulillah, tercatat tepat waktu."
        );
        assert!(!dir.join("capture").join("started").exists());
        assert!(dir.join("journal").join("2026-12-01_Dzuhur.jpg").exists());
        assert!(
            dir.join("journal")
                .join("2026-12-01_Dzuhur.thumb.jpg")
                .exists()
        );
        // A later lock must not show this lock's message.
        a.clear_proof_state();
        assert_eq!(msg(&a, Loc::ID, wib(1, 11, 51)), "");
    }

    #[test]
    fn journal_failure_still_accepts_proof() {
        let dir = temp_dir("journal_fail");
        let a = jakarta_app(&dir);
        std::fs::write(dir.join("journal"), "not a dir").unwrap();
        let id = a.begin_capture(wib(1, 11, 50));
        let pending = dir.join("capture").join(format!("pending-{id}.jpg"));
        std::fs::write(&pending, textured_jpeg()).unwrap();
        assert!(matches!(
            a.submit_photo(id, &pending, false, wib(1, 11, 50)),
            Some(Ok(_))
        ));
        assert!(
            !a.engine()
                .is_app_locked("com.instagram.android", wib(1, 11, 50))
                .unwrap()
        );
    }

    #[test]
    fn stale_capture_results_are_ignored() {
        let dir = temp_dir("capture_stale");
        let a = jakarta_app(&dir);
        let old = a.begin_capture(wib(1, 11, 50));
        let new = a.begin_capture(wib(1, 11, 51));
        assert_ne!(old, new);
        let old_file = dir.join("capture").join(format!("pending-{old}.jpg"));
        let new_file = dir.join("capture").join(format!("pending-{new}.jpg"));
        std::fs::write(&old_file, textured_jpeg()).unwrap();
        std::fs::write(&new_file, textured_jpeg()).unwrap();
        // The old CaptureActivity returns late: ignored, nothing recorded, newer file untouched.
        assert_eq!(a.submit_photo(old, &old_file, false, wib(1, 11, 51)), None);
        a.cancel_capture(old);
        assert_eq!(msg(&a, Loc::ID, wib(1, 11, 51)), "");
        assert!(
            a.engine()
                .is_app_locked("com.instagram.android", wib(1, 11, 51))
                .unwrap()
        );
        assert!(new_file.exists() && !old_file.exists());
        assert!(dir.join("capture").join("started").exists());
        // The current capture goes through once; a duplicate result is stale.
        assert!(matches!(
            a.submit_photo(new, &new_file, false, wib(1, 11, 51)),
            Some(Ok(_))
        ));
        a.cancel_capture(new);
        assert_eq!(
            msg(&a, Loc::ID, wib(1, 11, 51)),
            "Alhamdulillah, tercatat tepat waktu."
        );
    }

    #[test]
    fn marker_roundtrip() {
        let dir = temp_dir("marker").join("capture");
        let g = chrono::Duration::seconds(120);
        assert_eq!(restore_marker(&dir, wib(1, 11, 50), g), None);
        write_marker(&dir, wib(1, 11, 50)).unwrap();
        assert_eq!(
            restore_marker(&dir, wib(1, 11, 51), g),
            Some(wib(1, 11, 50))
        );
        clear_marker(&dir);
        assert!(!dir.join("started").exists());
        std::fs::write(dir.join("started"), "garbage").unwrap();
        assert_eq!(restore_marker(&dir, wib(1, 11, 51), g), None);
        assert!(!dir.join("started").exists());
        // Future-dated beyond the grace (clock moved back): dropped.
        write_marker(&dir, wib(1, 11, 55)).unwrap();
        assert_eq!(restore_marker(&dir, wib(1, 11, 50), g), None);
        assert!(!dir.join("started").exists());
        write_marker(&dir, wib(1, 11, 52)).unwrap();
        assert_eq!(
            restore_marker(&dir, wib(1, 11, 50), g),
            Some(wib(1, 11, 52))
        );
        assert!(!capture_timed_out(None, wib(1, 12, 0), g));
        assert!(!capture_timed_out(Some(wib(1, 11, 50)), wib(1, 11, 51), g));
        assert!(capture_timed_out(Some(wib(1, 11, 50)), wib(1, 11, 52), g));
    }
}
