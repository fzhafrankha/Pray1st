mod common;

use common::*;
use prayer_core::testutil::{black_jpeg, textured_jpeg, wib};
use prayer_core::{LockPhase, Prayer, RegionChange, SettingsError, Status, UnlockError};

#[test]
fn locks_and_unlocks_dzuhur_with_photo() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.snapshot(wib(1, 11, 34)).unwrap().phase,
        LockPhase::Free
    ));
    assert!(matches!(
        e.snapshot(wib(1, 11, 36)).unwrap().phase,
        LockPhase::Locked {
            proof_open: false,
            ..
        }
    ));
    assert!(matches!(
        e.submit_photo(&textured_jpeg(), false, wib(1, 11, 40)),
        Err(UnlockError::ProofNotOpen)
    ));
    assert!(matches!(
        e.submit_photo(&black_jpeg(), false, wib(1, 11, 50)),
        Err(UnlockError::PhotoRejected)
    ));
    e.submit_photo(&textured_jpeg(), false, wib(1, 11, 50))
        .unwrap();
    assert!(matches!(
        e.snapshot(wib(1, 11, 51)).unwrap().phase,
        LockPhase::Free
    ));
    // Review Focus 5: a window already opened is no longer a proof target.
    assert!(matches!(
        e.submit_photo(&textured_jpeg(), false, wib(1, 11, 52)),
        Err(UnlockError::NotLocked)
    ));
    assert_eq!(e.store().events_between(d(1), d(1)).unwrap().len(), 1);
}

#[test]
fn app_rules_while_locked() {
    let mut e = phone_engine_jakarta();
    let t = wib(1, 11, 50);
    assert!(!e.is_app_locked("com.whatsapp", t).unwrap());
    assert!(e.is_app_locked("com.instagram.android", t).unwrap());
    assert!(e.is_app_locked("com.android.settings", t).unwrap());
    assert!(
        !e.is_app_locked("com.instagram.android", wib(1, 11, 0))
            .unwrap()
    );
}

#[test]
fn camera_grace() {
    // Review Focus 4
    let mut e = phone_engine_jakarta();
    e.begin_photo_capture(wib(1, 11, 50));
    assert!(
        !e.is_app_locked("com.android.camera2", wib(1, 11, 51))
            .unwrap()
    );
    assert!(
        e.is_app_locked("com.android.camera2", wib(1, 11, 53))
            .unwrap()
    );
}

#[test]
fn missed_ashar_recorded() {
    let mut e = phone_engine_jakarta();
    e.snapshot(wib(1, 18, 0)).unwrap();
    let recs = e.store().records_between(d(1), d(1)).unwrap();
    assert!(recs.contains(&(key(1, Prayer::Ashar), Status::Terlewat)));
}

#[test]
fn jamak_skips_ashar() {
    let mut e = phone_engine_jakarta();
    e.submit_photo(&textured_jpeg(), true, wib(1, 11, 50))
        .unwrap();
    assert!(matches!(
        e.snapshot(wib(1, 15, 5)).unwrap().phase,
        LockPhase::Free
    ));
    e.snapshot(wib(1, 18, 0)).unwrap();
    let recs = e.store().records_between(d(1), d(1)).unwrap();
    assert!(recs.contains(&(key(1, Prayer::Ashar), Status::Jamak)));
}

#[test]
fn uzur_rules() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.set_uzur(true, wib(1, 11, 40)),
        Err(SettingsError::Locked)
    ));
    e.set_uzur(true, wib(1, 9, 0)).unwrap();
    assert!(matches!(
        e.snapshot(wib(1, 11, 50)).unwrap().phase,
        LockPhase::Free
    ));
    assert!(e.set_uzur(false, wib(1, 11, 50)).is_ok());
}

#[test]
fn settings_locked_while_locked() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.set_app_allowed("com.google.android.apps.maps", true, wib(1, 11, 40)),
        Err(SettingsError::Locked)
    ));
    assert!(matches!(
        e.set_lead_minutes(Prayer::Ashar, 20, wib(1, 11, 40)),
        Err(SettingsError::Locked)
    ));
}

#[test]
fn laptop_button_only() {
    let mut l = laptop_engine_jakarta();
    assert!(matches!(
        l.submit_photo(&textured_jpeg(), false, wib(1, 11, 50)),
        Err(UnlockError::WrongDevice)
    ));
    l.press_done(false, wib(1, 11, 50)).unwrap();
    assert!(matches!(
        l.snapshot(wib(1, 11, 51)).unwrap().phase,
        LockPhase::Free
    ));
}

#[test]
fn moving_to_makkah_switches_schedule() {
    let mut e = phone_engine_with_both_fixtures();
    assert!(matches!(
        e.set_location(21.4225, 39.8262, wib(1, 6, 0)).unwrap(),
        RegionChange::Changed(_)
    ));
    let today = e.snapshot(wib(1, 6, 0)).unwrap().today.unwrap();
    assert_eq!(today.tz, chrono_tz::Asia::Riyadh);
}

#[test]
fn offline_still_locks() {
    let mut e = phone_engine_offline_jakarta();
    assert!(matches!(
        e.snapshot(wib(1, 11, 50)).unwrap().phase,
        LockPhase::Locked { .. }
    ));
}

#[test]
fn small_move_is_unchanged() {
    let mut e = phone_engine_jakarta();
    let moved = e.set_location(-6.21, 106.85, wib(1, 9, 0)).unwrap();
    assert!(matches!(moved, RegionChange::Unchanged));
}

#[test]
fn lead_minutes_clamped_to_max() {
    let mut e = phone_engine_jakarta();
    e.set_lead_minutes(Prayer::Ashar, 999, wib(1, 9, 0))
        .unwrap();
    let s = e.store().settings().unwrap().unwrap();
    assert_eq!(s.lead_minutes, [10, 10, 120, 10, 10]);
    assert_eq!(s.updated_at, wib(1, 9, 0));
}
