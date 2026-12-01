//! Permission onboarding rows (pure, host-testable). The accessibility row is the prominent
//! disclosure: its text is shown before the user is sent to the system settings.

/// Keys `Shell.request` (Kotlin) understands. `app_info` is the accessibility row's second
/// button; `exact_alarm` is a row only while exact alarms are denied (API 31–32);
/// `xiaomi_popup` is a row only on Xiaomi (HyperOS/MIUI).
pub const STEPS: [&str; 9] = [
    "accessibility",
    "notifications",
    "location",
    "background_location",
    "battery",
    "device_admin",
    "app_info",
    "exact_alarm",
    "xiaomi_popup",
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

/// HyperOS/MIUI "show pop-up windows while running in the background" (op 10021), without
/// which the lock screen cannot open from the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    NotXiaomi,
    Allowed,
    Denied,
    /// The op could not be read (hidden API): the row asks the user to check it.
    Unknown,
}

/// Shown on Xiaomi only, right after the accessibility row (both decide whether locking works).
pub const POPUP_ROW: StepRow = StepRow {
    key: "xiaomi_popup",
    title: "Tampil di atas aplikasi lain (Xiaomi)",
    body: "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Buka pengaturannya lalu izinkan pop-up di latar belakang.",
    done: false,
    button: "Buka izin Xiaomi",
};

/// [`POPUP_ROW`] when its state cannot be read.
const POPUP_UNKNOWN_ROW: StepRow = StepRow {
    body: "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Status izin ini tidak bisa dibaca di HP ini, jadi periksa sendiri bahwa pop-up di latar belakang sudah diizinkan.",
    button: "Periksa izin Xiaomi",
    ..POPUP_ROW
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

/// The essentials are missing: accessibility or the Xiaomi pop-up (enforcement) or location
/// (schedule).
pub fn needs_attention(state: &[bool; 6], popup: Popup) -> bool {
    !state[0] || !state[2] || popup == Popup::Denied
}

/// Rows on screen: the exact-alarm warning goes after the battery row while denied, the
/// Xiaomi pop-up row after accessibility.
pub fn screen_rows(state: &[bool; 6], exact_ok: bool, popup: Popup) -> Vec<StepRow> {
    let mut rows = onboarding_rows(state);
    if !exact_ok {
        rows.insert(5, EXACT_ALARM_ROW);
    }
    let popup_row = match popup {
        Popup::NotXiaomi => None,
        Popup::Allowed => Some(StepRow {
            done: true,
            ..POPUP_ROW
        }),
        Popup::Denied => Some(POPUP_ROW),
        Popup::Unknown => Some(POPUP_UNKNOWN_ROW),
    };
    if let Some(r) = popup_row {
        rows.insert(1, r);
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
        assert!(needs_attention(
            &[false, true, true, true, true, true],
            Popup::NotXiaomi
        ));
        assert!(needs_attention(
            &[true, true, false, true, true, true],
            Popup::NotXiaomi
        ));
        assert!(!needs_attention(
            &[true, false, true, false, false, false],
            Popup::NotXiaomi
        ));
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
            keys(screen_rows(&state, true, Popup::NotXiaomi)),
            keys(onboarding_rows(&state))
        );
        let rows = screen_rows(&state, false, Popup::NotXiaomi);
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
    fn xiaomi_popup_row_only_on_xiaomi() {
        let state = [true; 6];
        let keys = |rows: Vec<StepRow>| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        assert_eq!(
            keys(screen_rows(&state, true, Popup::NotXiaomi)),
            keys(onboarding_rows(&state))
        );
        let rows = screen_rows(&state, false, Popup::Denied);
        assert_eq!(rows[1], POPUP_ROW);
        assert_eq!(rows[6], EXACT_ALARM_ROW);
        assert_eq!(
            (rows[1].key, rows[1].title, rows[1].body, rows[1].button),
            (
                "xiaomi_popup",
                "Tampil di atas aplikasi lain (Xiaomi)",
                "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Buka pengaturannya lalu izinkan pop-up di latar belakang.",
                "Buka izin Xiaomi"
            )
        );
        assert!(screen_rows(&state, true, Popup::Allowed)[1].done);
        let unknown = &screen_rows(&state, true, Popup::Unknown)[1];
        assert!(!unknown.done);
        assert_eq!(
            (unknown.key, unknown.title, unknown.body, unknown.button),
            (
                "xiaomi_popup",
                "Tampil di atas aplikasi lain (Xiaomi)",
                "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Status izin ini tidak bisa dibaca di HP ini, jadi periksa sendiri bahwa pop-up di latar belakang sudah diizinkan.",
                "Periksa izin Xiaomi"
            )
        );
        assert!(STEPS.contains(&"xiaomi_popup"));
    }

    #[test]
    fn attention_when_xiaomi_popup_denied() {
        let ok = [true; 6];
        assert!(needs_attention(&ok, Popup::Denied));
        assert!(!needs_attention(&ok, Popup::Allowed));
        // Unknown cannot be resolved by the user from the banner: the row says "periksa".
        assert!(!needs_attention(&ok, Popup::Unknown));
        assert!(!needs_attention(&ok, Popup::NotXiaomi));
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
