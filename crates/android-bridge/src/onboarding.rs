//! Permission onboarding rows (pure, host-testable). The accessibility row is the prominent
//! disclosure: its text is shown before the user is sent to the system settings.

/// Keys `Shell.request` (Kotlin) understands. `app_info` is the accessibility row's second
/// button; `exact_alarm` is a row only while exact alarms are denied (API 31–32).
pub const STEPS: [&str; 8] = [
    "accessibility",
    "notifications",
    "location",
    "background_location",
    "battery",
    "device_admin",
    "app_info",
    "exact_alarm",
];

#[derive(Debug, Clone, PartialEq)]
pub struct StepRow {
    pub key: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub done: bool,
    pub button: &'static str,
}

const ROWS: [(&str, &str, &str, &str); 6] = [
    (
        "accessibility",
        "Izin Aksesibilitas",
        "Pengingat Sholat memakai layanan Aksesibilitas hanya untuk satu hal: mengetahui aplikasi dan jendela mana yang sedang tampil di layar (termasuk jendela mengambang dan layar terpisah), supaya aplikasi yang kamu kunci bisa ditutup saat waktu sholat. Aplikasi ini tidak membaca isi layar, ketikan, atau pesanmu, dan data aksesibilitas tidak dikirim ke mana pun. Jika saklarnya abu-abu (Android 13 ke atas): buka Info aplikasi › menu titik tiga di pojok kanan atas › Izinkan setelan terbatas, lalu kembali ke sini.",
        "Saya mengerti, buka Pengaturan Aksesibilitas",
    ),
    (
        "notifications",
        "Notifikasi",
        "Untuk hitung mundur ke sholat dan ke mulai kunci.",
        "Izinkan notifikasi",
    ),
    (
        "location",
        "Lokasi",
        "Untuk memilih jadwal kota/kabupaten yang tepat. Lokasi tidak dikirim ke mana pun kecuali koordinat kasar ke layanan jadwal sholat.",
        "Izinkan lokasi",
    ),
    (
        "background_location",
        "Lokasi sepanjang waktu",
        "Agar jadwal ikut berganti saat kamu bepergian walau aplikasi tidak dibuka. Pilih “Izinkan sepanjang waktu”.",
        "Buka pengaturan lokasi",
    ),
    (
        "battery",
        "Jangan dibatasi baterai",
        "Beberapa HP mematikan aplikasi di latar. Tanpa ini, kunci bisa berhenti diam-diam.",
        "Izinkan berjalan di latar",
    ),
    (
        "device_admin",
        "Persulit uninstall (opsional)",
        ADMIN_BODY,
        "Aktifkan admin perangkat",
    ),
];

/// Device Admin explanation: the admin row body and `EXTRA_ADD_EXPLANATION` (via JNI).
pub const ADMIN_BODY: &str = "Admin perangkat hanya mempersulit uninstall: aplikasi tidak bisa dihapus sebelum admin dicabut di Pengaturan. Di luar waktu kunci kamu tetap bisa mencabutnya. Ini alat disiplin diri, bukan pengaman anti-bongkar.";

/// `AdminReceiver.onDisableRequested` (via JNI).
pub const ADMIN_DISABLE_WARNING: &str = "Mencabut admin membuat aplikasi ini mudah dihapus. Yakin?";

/// Shown only on API 31–32 while `canScheduleExactAlarms` is false.
pub const EXACT_ALARM_ROW: StepRow = StepRow {
    key: "exact_alarm",
    title: "Alarm tepat waktu",
    body: "Izin alarm tepat sedang mati. Tanpa ini, notifikasi bisa terlambat berganti saat kunci mulai atau selesai. Penguncian aplikasi tetap berjalan.",
    done: false,
    button: "Izinkan alarm tepat",
};

/// The six permission rows in `state` order (accessibility, notifications, location,
/// background location, battery, device admin).
pub fn onboarding_rows(state: &[bool; 6]) -> Vec<StepRow> {
    ROWS.iter()
        .zip(state)
        .map(|(&(key, title, body, button), &done)| StepRow {
            key,
            title,
            body,
            done,
            button,
        })
        .collect()
}

/// The essentials are missing: accessibility (enforcement) or location (schedule).
pub fn needs_attention(state: &[bool; 6]) -> bool {
    !state[0] || !state[2]
}

/// Rows on screen: the exact-alarm warning goes after the battery row while denied.
pub fn screen_rows(state: &[bool; 6], exact_ok: bool) -> Vec<StepRow> {
    let mut rows = onboarding_rows(state);
    if !exact_ok {
        rows.insert(5, EXACT_ALARM_ROW);
    }
    rows
}

/// Text Kotlin shows verbatim, by key (`device_admin`, `admin_disable`).
pub fn kotlin_text(key: &str) -> Option<&'static str> {
    match key {
        "device_admin" => Some(ADMIN_BODY),
        "admin_disable" => Some(ADMIN_DISABLE_WARNING),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_state_and_disclosure_comes_first() {
        let rows = onboarding_rows(&[false, true, true, false, false, false]);
        assert_eq!(rows[0].key, "accessibility");
        assert!(rows[0].body.contains("tidak membaca isi layar"));
        assert_eq!(
            rows[0].button,
            "Saya mengerti, buka Pengaturan Aksesibilitas"
        );
        assert!(!rows[0].done && rows[1].done && !rows[3].done);
    }

    #[test]
    fn attention_only_for_essentials() {
        assert!(needs_attention(&[false, true, true, true, true, true]));
        assert!(needs_attention(&[true, true, false, true, true, true]));
        assert!(!needs_attention(&[true, false, true, false, false, false]));
    }

    #[test]
    fn exact_copy_of_every_row() {
        let rows = onboarding_rows(&[true; 6]);
        let got: Vec<_> = rows
            .iter()
            .map(|r| (r.key, r.title, r.body, r.button, r.done))
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "accessibility",
                    "Izin Aksesibilitas",
                    "Pengingat Sholat memakai layanan Aksesibilitas hanya untuk satu hal: mengetahui aplikasi dan jendela mana yang sedang tampil di layar (termasuk jendela mengambang dan layar terpisah), supaya aplikasi yang kamu kunci bisa ditutup saat waktu sholat. Aplikasi ini tidak membaca isi layar, ketikan, atau pesanmu, dan data aksesibilitas tidak dikirim ke mana pun. Jika saklarnya abu-abu (Android 13 ke atas): buka Info aplikasi › menu titik tiga di pojok kanan atas › Izinkan setelan terbatas, lalu kembali ke sini.",
                    "Saya mengerti, buka Pengaturan Aksesibilitas",
                    true
                ),
                (
                    "notifications",
                    "Notifikasi",
                    "Untuk hitung mundur ke sholat dan ke mulai kunci.",
                    "Izinkan notifikasi",
                    true
                ),
                (
                    "location",
                    "Lokasi",
                    "Untuk memilih jadwal kota/kabupaten yang tepat. Lokasi tidak dikirim ke mana pun kecuali koordinat kasar ke layanan jadwal sholat.",
                    "Izinkan lokasi",
                    true
                ),
                (
                    "background_location",
                    "Lokasi sepanjang waktu",
                    "Agar jadwal ikut berganti saat kamu bepergian walau aplikasi tidak dibuka. Pilih “Izinkan sepanjang waktu”.",
                    "Buka pengaturan lokasi",
                    true
                ),
                (
                    "battery",
                    "Jangan dibatasi baterai",
                    "Beberapa HP mematikan aplikasi di latar. Tanpa ini, kunci bisa berhenti diam-diam.",
                    "Izinkan berjalan di latar",
                    true
                ),
                (
                    "device_admin",
                    "Persulit uninstall (opsional)",
                    "Admin perangkat hanya mempersulit uninstall: aplikasi tidak bisa dihapus sebelum admin dicabut di Pengaturan. Di luar waktu kunci kamu tetap bisa mencabutnya. Ini alat disiplin diri, bukan pengaman anti-bongkar.",
                    "Aktifkan admin perangkat",
                    true
                ),
            ]
        );
        assert!(rows.iter().all(|r| STEPS.contains(&r.key)));
    }

    #[test]
    fn exact_alarm_row_only_while_denied() {
        let state = [true, true, true, true, false, false];
        let keys = |rows: Vec<StepRow>| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        assert_eq!(
            keys(screen_rows(&state, true)),
            keys(onboarding_rows(&state))
        );
        let rows = screen_rows(&state, false);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[5], EXACT_ALARM_ROW);
        assert_eq!(rows[6].key, "device_admin");
        assert_eq!(
            (rows[5].title, rows[5].body, rows[5].button),
            (
                "Alarm tepat waktu",
                "Izin alarm tepat sedang mati. Tanpa ini, notifikasi bisa terlambat berganti saat kunci mulai atau selesai. Penguncian aplikasi tetap berjalan.",
                "Izinkan alarm tepat"
            )
        );
        assert!(STEPS.contains(&EXACT_ALARM_ROW.key) && STEPS.contains(&"app_info"));
    }

    #[test]
    fn device_admin_texts_for_kotlin() {
        assert_eq!(kotlin_text("device_admin"), Some(ADMIN_BODY));
        assert_eq!(
            kotlin_text("admin_disable"),
            Some("Mencabut admin membuat aplikasi ini mudah dihapus. Yakin?")
        );
        assert_eq!(kotlin_text("location"), None);
    }

    /// Static labels live in the Slint files (P5: asserted here).
    #[test]
    fn slint_labels() {
        let home = include_str!("../ui/home.slint");
        assert!(home.contains("\"Izin belum lengkap — Atur\""));
        assert!(home.contains("\"Izin aplikasi\""));
        let page = include_str!("../ui/onboarding.slint");
        for s in [
            "\"Izin aplikasi\"",
            "\"Kembali\"",
            "\"Sudah diatur\"",
            "\"Buka Info aplikasi\"",
        ] {
            assert!(page.contains(s), "{s}");
        }
        assert!(page.contains("root.request(\"app_info\")"));
    }
}
