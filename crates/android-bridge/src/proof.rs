//! Photo proof: submit to the Engine, archive to the journal, and the capture marker that
//! keeps the camera grace alive across process death.
use std::ops::DerefMut;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use image::ImageFormat;
use prayer_core::config::PhotoConfig;
use prayer_core::engine::UnlockError;
use prayer_core::photo::photo_is_usable;
use prayer_core::{Engine, LockPhase, PrayerKey};

use crate::view::prayer_name;

const MARKER: &str = "started";

#[derive(Debug, Clone, PartialEq)]
pub enum ProofOutcome {
    Accepted(PrayerKey),
    Rejected(String),
    Cancelled,
}

pub const MISSING_PHOTO: &str = "Foto tidak ditemukan. Coba foto lagi.";
/// Also the JNI `submitPhoto` panic default.
pub const SAVE_FAILED: &str = "Gagal menyimpan bukti. Coba lagi.";

pub fn unlock_message(e: &UnlockError) -> &'static str {
    match e {
        UnlockError::NotLocked => "Tidak ada kunci yang aktif.",
        UnlockError::ProofNotOpen => {
            "Waktu sholat belum masuk. Foto bisa diambil setelah waktunya tiba."
        }
        UnlockError::WrongDevice => "Perangkat ini tidak bisa membuka kunci dengan foto.",
        UnlockError::JamakNotAllowed => "Jamak hanya bisa dari Dzuhur atau Maghrib.",
        UnlockError::PhotoRejected => {
            "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        }
        UnlockError::Photo(_) => "Foto tidak bisa dibaca. Coba foto lagi.",
        UnlockError::Store(_) => SAVE_FAILED,
    }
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
/// caller runs after releasing the Engine lock. `Err` is the user-facing message. The photo is
/// read and decoded before `engine` is called, so a shared Engine is locked only to record.
pub fn submit<E: DerefMut<Target = Engine>>(
    engine: impl FnOnce() -> E,
    photo: &PhotoConfig,
    pending: &Path,
    jamak: bool,
    now: DateTime<Utc>,
) -> Result<(PrayerKey, Vec<u8>), String> {
    let jpeg = std::fs::read(pending).map_err(|_| MISSING_PHOTO.to_string())?;
    let usable = photo_is_usable(&jpeg, photo);
    let mut engine = engine();
    let key = match engine.snapshot(now) {
        Ok(s) => match s.phase {
            LockPhase::Locked { key, .. } => key,
            LockPhase::Free => return Err(unlock_message(&UnlockError::NotLocked).into()),
        },
        Err(e) => return Err(unlock_message(&UnlockError::Store(e)).into()),
    };
    engine
        .submit_checked_photo(usable, jamak, now)
        .map_err(|e| unlock_message(&e).to_string())?;
    Ok((key, jpeg))
}

/// Moves the photo into the journal and writes its thumbnail (longest side `thumb_px`).
pub fn save_journal(
    pending: &Path,
    jpeg: &[u8],
    journal_dir: &Path,
    key: PrayerKey,
    thumb_px: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(journal_dir)?;
    let (photo, thumb) = journal_paths(journal_dir, key);
    std::fs::rename(pending, &photo)?;
    // shortcut: EXIF orientation is ignored, so a portrait thumbnail may lie sideways.
    image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg)?
        .thumbnail(thumb_px, thumb_px)
        .to_rgb8()
        .save_with_format(&thumb, ImageFormat::Jpeg)?;
    Ok(())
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
    use crate::testsupport::{jakarta_app, phone_engine, temp_dir};
    use prayer_core::photo::PhotoError;
    use prayer_core::store::StoreError;
    use prayer_core::testutil::{FakeHttp, black_jpeg, textured_jpeg, wib};
    use prayer_core::{Config, Prayer};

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
        save_journal(&pending, &jpeg, &dir.join("journal"), key, 160).unwrap();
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
        assert_eq!(
            err,
            "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        );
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
            "Foto tidak ditemukan. Coba foto lagi."
        );
    }

    #[test]
    fn unlock_messages() {
        assert_eq!(
            unlock_message(&UnlockError::ProofNotOpen),
            "Waktu sholat belum masuk. Foto bisa diambil setelah waktunya tiba."
        );
        assert_eq!(
            unlock_message(&UnlockError::NotLocked),
            "Tidak ada kunci yang aktif."
        );
        assert_eq!(
            unlock_message(&UnlockError::JamakNotAllowed),
            "Jamak hanya bisa dari Dzuhur atau Maghrib."
        );
        assert_eq!(
            unlock_message(&UnlockError::WrongDevice),
            "Perangkat ini tidak bisa membuka kunci dengan foto."
        );
        assert_eq!(
            unlock_message(&UnlockError::Photo(PhotoError("x".into()))),
            "Foto tidak bisa dibaca. Coba foto lagi."
        );
        assert_eq!(
            unlock_message(&UnlockError::Store(StoreError::Corrupt("x".into()))),
            "Gagal menyimpan bukti. Coba lagi."
        );
        assert_eq!(SAVE_FAILED, "Gagal menyimpan bukti. Coba lagi.");
    }

    #[test]
    fn capture_timeout_message_after_grace() {
        // Review Focus 4
        let dir = temp_dir("capture_timeout");
        let a = jakarta_app(&dir);
        let id = a.begin_capture(wib(1, 11, 50));
        assert_eq!(a.proof_message(wib(1, 11, 51)), "");
        assert_eq!(
            a.proof_message(wib(1, 11, 53)),
            "Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi."
        );
        a.cancel_capture(id);
        assert_eq!(
            a.proof_message(wib(1, 11, 53)),
            "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap."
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
            a.proof_message(wib(1, 11, 53)),
            "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        );
        let id = a.begin_capture(wib(1, 11, 51));
        let pending = dir.join("capture").join(format!("pending-{id}.jpg"));
        assert_eq!(a.proof_message(wib(1, 11, 51)), "");
        std::fs::write(&pending, textured_jpeg()).unwrap();
        let key = a
            .submit_photo(id, &pending, false, wib(1, 11, 51))
            .unwrap()
            .unwrap();
        assert_eq!(key.prayer, Prayer::Dzuhur);
        assert_eq!(
            a.proof_message(wib(1, 11, 51)),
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
        assert_eq!(a.proof_message(wib(1, 11, 51)), "");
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
        assert_eq!(a.proof_message(wib(1, 11, 51)), "");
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
            a.proof_message(wib(1, 11, 51)),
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
