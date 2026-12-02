mod common;

use common::*;
use pray1st_core::testutil::{FakeHttp, black_jpeg, textured_jpeg, wib};
use pray1st_core::{
    AppRule, Config, DeviceIdentity, DeviceKind, Engine, LocationError, LockPhase, Prayer,
    RegionChange, SettingsError, Status, Store, UnlockError,
};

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
    // Both records carry the proof time; a missed prayer has none.
    let t = wib(1, 11, 50);
    let recs = e.store().records_with_time_between(d(1), d(1)).unwrap();
    assert!(recs.contains(&(key(1, Prayer::Dzuhur), Status::TepatWaktu, Some(t))));
    assert!(recs.contains(&(key(1, Prayer::Ashar), Status::Jamak, Some(t))));
    assert!(
        recs.iter()
            .filter(|r| r.1 == Status::Terlewat)
            .all(|r| r.2.is_none())
    );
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
    let last = e.store().last_location().unwrap();
    assert_eq!(last, Some((-6.2088, 106.8456)));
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

#[test]
fn isya_past_midnight_keeps_its_date() {
    let mut e = phone_engine_jakarta();
    let locked = e.snapshot(wib(1, 22, 0)).unwrap().phase;
    assert!(matches!(locked, LockPhase::Locked { key: k, .. } if k == key(1, Prayer::Isya)));
    assert!(matches!(
        e.snapshot(wib(1, 23, 30)).unwrap().phase,
        LockPhase::Free
    ));
    e.snapshot(wib(2, 1, 0)).unwrap();
    let recs = e.store().records_between(d(1), d(1)).unwrap();
    assert!(recs.contains(&(key(1, Prayer::Isya), Status::Terlewat)));
}

#[test]
fn history_starts_at_first_location() {
    let mut e = phone_engine_jakarta_located_at(wib(1, 12, 0));
    e.snapshot(wib(1, 18, 0)).unwrap();
    let recs = e.store().records_between(d(1), d(1)).unwrap();
    let has = |p| recs.iter().any(|(k, _)| *k == key(1, p));
    assert!(!has(Prayer::Subuh) && !has(Prayer::Dzuhur));
    assert!(recs.contains(&(key(1, Prayer::Ashar), Status::Terlewat)));
    assert!(
        e.store()
            .records_between(d(1).pred_opt().unwrap(), d(1).pred_opt().unwrap())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn never_allowed_apps() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.set_app_allowed("com.android.settings", true, wib(1, 9, 0)),
        Err(SettingsError::NotAllowed)
    ));
    // Even if the store somehow lists it, it stays locked.
    e.store()
        .set_app_allowed("com.android.settings", true)
        .unwrap();
    assert!(
        e.is_app_locked("com.android.settings", wib(1, 11, 50))
            .unwrap()
    );
}

#[test]
fn allowed_app_while_free_stays_open_when_locked() {
    let mut e = phone_engine_jakarta();
    e.set_app_allowed("com.google.android.apps.maps", true, wib(1, 9, 0))
        .unwrap();
    assert!(
        !e.is_app_locked("com.google.android.apps.maps", wib(1, 11, 50))
            .unwrap()
    );
}

#[test]
fn uzur_unlocks_apps() {
    let mut e = phone_engine_jakarta();
    e.set_uzur(true, wib(1, 9, 0)).unwrap();
    assert!(
        !e.is_app_locked("com.instagram.android", wib(1, 11, 50))
            .unwrap()
    );
}

#[test]
fn jamak_only_on_dzuhur_or_maghrib() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.submit_photo(&textured_jpeg(), true, wib(1, 15, 20)),
        Err(UnlockError::JamakNotAllowed)
    ));
}

#[test]
fn press_done_on_phone_is_wrong_device() {
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.press_done(false, wib(1, 11, 50)),
        Err(UnlockError::WrongDevice)
    ));
}

#[test]
fn proof_between_windows_is_not_locked() {
    // 06:00: Subuh ended 05:25, Dzuhur locks 11:35.
    let mut e = phone_engine_jakarta();
    assert!(matches!(
        e.submit_photo(&textured_jpeg(), false, wib(1, 6, 0)),
        Err(UnlockError::NotLocked)
    ));
}

#[test]
fn new_restores_region_from_store() {
    let store = Store::open_in_memory().unwrap();
    store.set_last_location(-6.2088, 106.8456).unwrap();
    let device = DeviceIdentity {
        id: "phone".into(),
        kind: DeviceKind::Primary,
    };
    let mut e = Engine::new(
        Config::embedded(),
        store,
        Box::new(FakeHttp::empty()),
        device,
    );
    assert!(e.snapshot(wib(1, 9, 0)).unwrap().region.is_some());
}

#[test]
fn engine_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<Engine>();
}

#[test]
fn invalid_location_rejected_before_any_write() {
    let device = DeviceIdentity {
        id: "phone".into(),
        kind: DeviceKind::Primary,
    };
    let mut e = Engine::new(
        Config::embedded(),
        Store::open_in_memory().unwrap(),
        Box::new(FakeHttp::empty()),
        device,
    );
    for (lat, lon) in [
        (f64::NAN, 106.0),
        (95.0, 106.0),
        (0.0, 181.0),
        (0.0, f64::INFINITY),
    ] {
        assert!(matches!(
            e.set_location(lat, lon, wib(1, 9, 0)),
            Err(LocationError::Invalid)
        ));
    }
    assert_eq!(e.store().history_start().unwrap(), None);
    assert_eq!(e.store().last_location().unwrap(), None);
}

#[test]
fn countdown_does_not_announce_a_lock_that_wont_happen() {
    // Call: `next` stays the next prayer; `until_lock` is None when that window won't lock.
    let mut e = phone_engine_jakarta();
    let c = e.snapshot(wib(1, 14, 0)).unwrap().countdown.unwrap();
    assert_eq!(c.next, key(1, Prayer::Ashar));
    assert!(c.until_lock.is_some());
    e.submit_photo(&textured_jpeg(), true, wib(1, 11, 50))
        .unwrap();
    let c = e.snapshot(wib(1, 14, 0)).unwrap().countdown.unwrap();
    assert_eq!(c.next, key(1, Prayer::Ashar));
    assert_eq!(c.until_lock, None);

    let mut u = phone_engine_jakarta();
    u.set_uzur(true, wib(1, 9, 0)).unwrap();
    let c = u.snapshot(wib(1, 10, 0)).unwrap().countdown.unwrap();
    assert_eq!(c.next, key(1, Prayer::Dzuhur));
    assert_eq!(c.until_lock, None);
}

#[test]
fn camera_grace_ignored_while_free() {
    let mut e = phone_engine_jakarta();
    e.begin_photo_capture(wib(1, 11, 34)); // Dzuhur locks 11:35
    assert!(
        e.is_app_locked("com.android.camera2", wib(1, 11, 35))
            .unwrap()
    );
}

#[test]
fn camera_grace_ignored_on_linked_device() {
    let mut l = laptop_engine_jakarta();
    l.begin_photo_capture(wib(1, 11, 50));
    assert!(
        l.is_app_locked("com.android.camera2", wib(1, 11, 51))
            .unwrap()
    );
}

#[test]
fn late_dzuhur_proof_moves_lock_to_ashar() {
    // R8: at 15:05 both Dzuhur (until 15:10) and Ashar (lock 15:00) are active.
    let mut e = phone_engine_jakarta();
    let t = wib(1, 15, 5);
    assert!(matches!(
        e.snapshot(t).unwrap().phase,
        LockPhase::Locked { key: k, .. } if k == key(1, Prayer::Dzuhur)
    ));
    e.submit_photo(&textured_jpeg(), false, t).unwrap();
    assert!(matches!(
        e.snapshot(t).unwrap().phase,
        LockPhase::Locked { key: k, proof_open: false, .. } if k == key(1, Prayer::Ashar)
    ));
}

#[test]
fn runtime_allowed_apps_never_lock() {
    let mut e = phone_engine_jakarta();
    let t = wib(1, 11, 50);
    assert!(
        e.is_app_locked("com.google.android.apps.nexuslauncher", t)
            .unwrap()
    );
    e.set_runtime_allowed(vec![
        "com.google.android.apps.nexuslauncher".into(),
        "com.google.android.inputmethod.latin".into(),
    ]);
    assert!(
        !e.is_app_locked("com.google.android.apps.nexuslauncher", t)
            .unwrap()
    );
    assert!(
        !e.is_app_locked("com.google.android.inputmethod.latin", t)
            .unwrap()
    );
    assert!(e.is_app_locked("com.instagram.android", t).unwrap());
    assert_eq!(
        e.app_rule("com.google.android.apps.nexuslauncher"),
        AppRule::AlwaysAllowed
    );
}

#[test]
fn runtime_allowed_cannot_open_never_allowed() {
    let mut e = phone_engine_jakarta();
    e.set_runtime_allowed(vec!["com.android.settings".into()]); // FallbackHome ada di paket Settings
    assert!(
        e.is_app_locked("com.android.settings", wib(1, 11, 50))
            .unwrap()
    );
    assert_eq!(e.app_rule("com.android.settings"), AppRule::NeverAllowed);
}

#[test]
fn set_runtime_allowed_replaces_previous_list() {
    let mut e = phone_engine_jakarta();
    e.set_runtime_allowed(vec!["a.launcher".into()]);
    e.set_runtime_allowed(vec!["b.launcher".into()]);
    assert!(e.is_app_locked("a.launcher", wib(1, 11, 50)).unwrap());
    assert!(!e.is_app_locked("b.launcher", wib(1, 11, 50)).unwrap());
}

#[test]
fn runtime_camera_gets_capture_grace() {
    let mut e = phone_engine_jakarta();
    e.set_runtime_camera_apps(vec!["com.vivo.camera".into()]);
    e.begin_photo_capture(wib(1, 11, 50));
    // Grace is 120 s (apps.photo_capture_grace_secs in config/default.toml): 11:51 in, 11:53 out.
    assert!(!e.is_app_locked("com.vivo.camera", wib(1, 11, 51)).unwrap());
    assert!(e.is_app_locked("com.vivo.camera", wib(1, 11, 53)).unwrap());
}

#[test]
fn camera_grace_does_not_unlock_never_allowed_or_other_apps() {
    let mut e = phone_engine_jakarta();
    e.set_runtime_camera_apps(vec!["com.android.settings".into()]);
    e.begin_photo_capture(wib(1, 11, 50));
    assert!(
        e.is_app_locked("com.android.settings", wib(1, 11, 51))
            .unwrap()
    );
    assert!(
        e.is_app_locked("com.instagram.android", wib(1, 11, 51))
            .unwrap()
    );
}

#[test]
fn app_rule_for_config_lists() {
    let e = phone_engine_jakarta();
    assert_eq!(e.app_rule("com.whatsapp"), AppRule::AlwaysAllowed);
    assert_eq!(e.app_rule("com.android.settings"), AppRule::NeverAllowed);
    assert_eq!(e.app_rule("com.instagram.android"), AppRule::UserChoice);
}

#[test]
fn settings_getter_defaults_then_stored() {
    let mut e = phone_engine_jakarta();
    assert_eq!(e.settings().unwrap().lead_minutes, [10; 5]);
    e.set_lead_minutes(Prayer::Ashar, 20, wib(1, 9, 0)).unwrap();
    assert_eq!(e.settings().unwrap().lead_minutes, [10, 10, 20, 10, 10]);
}

/// R1: the UI language is a stored setting, default "follow system", changeable even while locked.
#[test]
fn language_setting_defaults_to_system_and_persists() {
    let mut e = phone_engine_jakarta();
    assert_eq!(
        e.settings().unwrap().language,
        pray1st_core::Language::System
    );
    e.set_language(pray1st_core::Language::English, wib(1, 11, 40))
        .unwrap();
    assert_eq!(
        e.settings().unwrap().language,
        pray1st_core::Language::English
    );
    assert_eq!(e.settings().unwrap().lead_minutes, [10; 5]);
}

/// The photo check can run before taking a lock on the Engine; the window rules still apply.
#[test]
fn checked_photo_records_with_precomputed_result() {
    let mut e = phone_engine_jakarta();
    e.snapshot(wib(1, 11, 36)).unwrap();
    assert!(matches!(
        e.submit_checked_photo(Ok(true), false, wib(1, 11, 40)),
        Err(UnlockError::ProofNotOpen)
    ));
    assert!(matches!(
        e.submit_checked_photo(Ok(false), false, wib(1, 11, 50)),
        Err(UnlockError::PhotoRejected)
    ));
    e.submit_checked_photo(Ok(true), false, wib(1, 11, 50))
        .unwrap();
    assert!(matches!(
        e.snapshot(wib(1, 11, 51)).unwrap().phase,
        LockPhase::Free
    ));
}

#[test]
fn prayer_started_before_first_install_never_locks() {
    // Installed (first located) at 11:40, inside Dzuhur's window (lock 11:35, prayer 11:45).
    let mut e = phone_engine_jakarta_located_at(wib(1, 11, 40));
    assert!(matches!(
        e.snapshot(wib(1, 11, 50)).unwrap().phase,
        LockPhase::Free
    ));
    assert!(
        !e.is_app_locked("com.instagram.android", wib(1, 11, 50))
            .unwrap()
    );
    assert!(matches!(
        e.submit_photo(&textured_jpeg(), false, wib(1, 11, 50)),
        Err(UnlockError::NotLocked)
    ));
    let c = e.snapshot(wib(1, 11, 50)).unwrap().countdown.unwrap();
    assert_eq!(c.next.prayer, Prayer::Ashar);
    // The next prayer locks normally.
    assert!(matches!(
        e.snapshot(wib(1, 15, 1)).unwrap().phase,
        LockPhase::Locked { key: k, .. } if k == key(1, Prayer::Ashar)
    ));
    assert!(
        e.is_app_locked("com.instagram.android", wib(1, 15, 1))
            .unwrap()
    );
}

#[test]
fn kabkota_search_and_lookup() {
    let r = pray1st_core::kabkota_search("jakarta", 8);
    assert_eq!(r[0].lokasi, "KOTA JAKARTA");
    assert!(r.len() <= 8);
    assert!(
        pray1st_core::kabkota_search("JAKARTA", 8)
            .iter()
            .any(|k| k.id == "1301")
    );
    assert_eq!(
        pray1st_core::kabkota_by_id("1301").unwrap().lokasi,
        "KOTA JAKARTA"
    );
    assert!(pray1st_core::kabkota_search("zzzz", 8).is_empty());
    assert!(pray1st_core::kabkota_search("  ", 8).is_empty());
    // Prefix matches (ignoring KOTA/KAB.) first, then by name; the limit holds.
    let b: Vec<String> = pray1st_core::kabkota_search("bandung", 8)
        .into_iter()
        .map(|k| k.lokasi)
        .collect();
    assert_eq!(
        b[..3],
        ["KAB. BANDUNG", "KOTA BANDUNG", "KAB. BANDUNG BARAT"]
    );
    assert_eq!(pray1st_core::kabkota_search("a", 3).len(), 3);
}
