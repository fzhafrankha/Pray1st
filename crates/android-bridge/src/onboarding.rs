//! Permission onboarding rows and the first-run permission sequence (pure, host-testable).
//! The accessibility row (and its first-run pop-up) is the prominent disclosure: its text is
//! shown before the user is sent to the system settings.
use crate::i18n::{K, Loc};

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
    /// One sentence shown under the title, also once the step is done.
    pub summary: &'static str,
    /// The same essentials as [`needs_attention`] (accessibility, Xiaomi pop-up, location).
    pub required: bool,
}

/// `(key, title, body, button)` in `state` order.
const ROWS: [(&str, K, K, K); 6] = [
    ("accessibility", K::A11yTitle, K::A11yBody, K::A11yButton),
    ("notifications", K::NotifTitle, K::NotifBody, K::NotifButton),
    ("location", K::LocTitle, K::LocBody, K::LocButton),
    ("background_location", K::BgTitle, K::BgBody, K::BgButton),
    ("battery", K::BatteryTitle, K::BatteryBody, K::BatteryButton),
    ("device_admin", K::AdminTitle, K::AdminBody, K::AdminButton),
];

/// `(summary, required)` of a row key.
fn summary(key: &str) -> (K, bool) {
    match key {
        "accessibility" => (K::A11ySummary, true),
        "xiaomi_popup" => (K::PopupSummary, true),
        "location" => (K::LocSummary, true),
        "notifications" => (K::NotifBody, false),
        "background_location" => (K::BgSummary, false),
        "battery" => (K::BatterySummary, false),
        "exact_alarm" => (K::ExactSummary, false),
        _ => (K::AdminSummary, false),
    }
}

fn row(loc: Loc, key: &'static str, title: K, body: K, button: K, done: bool) -> StepRow {
    let (summary, required) = summary(key);
    StepRow {
        key,
        title: loc.t(title),
        body: loc.t(body),
        done,
        button: loc.t(button),
        summary: loc.t(summary),
        required,
    }
}

/// Shown only on API 31–32 while `canScheduleExactAlarms` is false.
pub fn exact_alarm_row(loc: Loc) -> StepRow {
    row(
        loc,
        "exact_alarm",
        K::ExactTitle,
        K::ExactBody,
        K::ExactButton,
        false,
    )
}

/// HyperOS/MIUI "show pop-up windows while running in the background" (op 10021), without
/// which the lock screen cannot open from the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    NotXiaomi,
    Allowed,
    Denied,
    /// The op could not be read (hidden API) or is MODE_DEFAULT: the row asks the user to check.
    Unknown,
}

/// Shown on Xiaomi only, right after the accessibility row (both decide whether locking works).
pub fn popup_row(loc: Loc, popup: Popup) -> Option<StepRow> {
    let (body, button) = match popup {
        Popup::NotXiaomi => return None,
        Popup::Unknown => (K::PopupUnknownBody, K::PopupUnknownButton),
        Popup::Allowed | Popup::Denied => (K::PopupBody, K::PopupButton),
    };
    let done = popup == Popup::Allowed;
    Some(row(loc, "xiaomi_popup", K::PopupTitle, body, button, done))
}

/// The six permission rows in `state` order (accessibility, notifications, location,
/// background location, battery, device admin).
pub fn onboarding_rows(state: &[bool; 6], loc: Loc) -> Vec<StepRow> {
    ROWS.iter()
        .zip(state)
        .map(|(&(key, title, body, button), &done)| row(loc, key, title, body, button, done))
        .collect()
}

/// The essentials are missing: accessibility or the Xiaomi pop-up (enforcement) or location
/// (schedule).
pub fn needs_attention(state: &[bool; 6], popup: Popup) -> bool {
    !state[0] || !state[2] || popup == Popup::Denied
}

/// Rows on screen: the exact-alarm warning goes after the battery row while denied, the
/// Xiaomi pop-up row after accessibility.
pub fn screen_rows(state: &[bool; 6], exact_ok: bool, popup: Popup, loc: Loc) -> Vec<StepRow> {
    let mut rows = onboarding_rows(state, loc);
    if !exact_ok {
        rows.insert(5, exact_alarm_row(loc));
    }
    if let Some(r) = popup_row(loc, popup) {
        rows.insert(1, r);
    }
    rows
}

/// The App permissions screen: `(required, recommended)`, each in [`screen_rows`] order.
pub fn screen_sections(
    state: &[bool; 6],
    exact_ok: bool,
    popup: Popup,
    loc: Loc,
) -> (Vec<StepRow>, Vec<StepRow>) {
    screen_rows(state, exact_ok, popup, loc)
        .into_iter()
        .partition(|r| r.required)
}

/// First-run sequence steps (R3), in the order they are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auto {
    Notifications,
    Location,
    BackgroundLocation,
    Accessibility,
    XiaomiPopup,
    Battery,
    ExactAlarm,
}

impl Auto {
    pub const ALL: [Auto; 7] = [
        Auto::Notifications,
        Auto::Location,
        Auto::BackgroundLocation,
        Auto::Accessibility,
        Auto::XiaomiPopup,
        Auto::Battery,
        Auto::ExactAlarm,
    ];

    /// The `Shell.request` key.
    pub fn key(self) -> &'static str {
        match self {
            Auto::Notifications => "notifications",
            Auto::Location => "location",
            Auto::BackgroundLocation => "background_location",
            Auto::Accessibility => "accessibility",
            Auto::XiaomiPopup => "xiaomi_popup",
            Auto::Battery => "battery",
            Auto::ExactAlarm => "exact_alarm",
        }
    }

    /// The system runtime dialog is shown directly, without an in-app pop-up first.
    pub fn direct(self) -> bool {
        matches!(self, Auto::Notifications | Auto::Location)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// An in-app pop-up before a settings page: title, body, confirm and "later" buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub title: &'static str,
    pub body: &'static str,
    pub ok: &'static str,
    pub later: &'static str,
    /// Third button ("App info", accessibility only); Kotlin shows it on Android 13+ where
    /// restricted settings can grey out the switch. "" = none.
    pub extra: &'static str,
}

/// The pop-up of `step` (`None` for steps that show the system dialog directly). The texts are
/// those of the step's row; accessibility keeps the full disclosure.
pub fn prompt(step: Auto, popup: Popup, loc: Loc) -> Option<Prompt> {
    let (title, body) = match step {
        Auto::Notifications | Auto::Location => return None,
        Auto::BackgroundLocation => (K::BgTitle, K::BgBody),
        Auto::Accessibility => (K::A11yTitle, K::A11yBody),
        Auto::XiaomiPopup if popup == Popup::Unknown => (K::PopupTitle, K::PopupUnknownBody),
        Auto::XiaomiPopup => (K::PopupTitle, K::PopupBody),
        Auto::Battery => (K::BatteryTitle, K::BatteryBody),
        Auto::ExactAlarm => (K::ExactTitle, K::ExactBody),
    };
    let ok = match step {
        Auto::Accessibility => K::A11yPromptOk,
        _ => K::Continue,
    };
    Some(Prompt {
        title: loc.t(title),
        body: loc.t(body),
        ok: loc.t(ok),
        later: loc.t(K::Later),
        extra: match step {
            Auto::Accessibility => loc.t(K::OpenAppInfo),
            _ => "",
        },
    })
}

/// Not-yet-granted first-run steps in order, each with whether it is required (asked again on
/// every app open). Optional: background location, battery, exact alarms and a Xiaomi pop-up
/// whose state cannot be read.
pub fn missing(state: &[bool; 6], exact_ok: bool, popup: Popup) -> Vec<(Auto, bool)> {
    let [a11y, notif, loc, bg, battery, _admin] = *state;
    [
        (Auto::Notifications, !notif, true),
        (Auto::Location, !loc, true),
        (Auto::BackgroundLocation, !bg, false),
        (Auto::Accessibility, !a11y, true),
        (Auto::XiaomiPopup, popup == Popup::Denied, true),
        (Auto::XiaomiPopup, popup == Popup::Unknown, false),
        (Auto::Battery, !battery, false),
        (Auto::ExactAlarm, !exact_ok, false),
    ]
    .into_iter()
    .filter(|&(_, missing, _)| missing)
    .map(|(s, _, required)| (s, required))
    .collect()
}

/// An optional step declined this many times (in different sessions) is no longer asked.
pub const MAX_OPTIONAL_DECLINES: u8 = 2;

/// Persisted across app opens: whether the first run finished, declines per step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub done: bool,
    pub declines: [u8; 7],
}

impl Progress {
    /// `"<done 0|1> <d0>,<d1>,…"`; anything unreadable is a fresh first run.
    pub fn parse(s: &str) -> Progress {
        let read = || -> Option<Progress> {
            let (done, rest) = s.trim().split_once(' ')?;
            let mut declines = [0u8; 7];
            let mut n = 0;
            for (slot, v) in declines.iter_mut().zip(rest.split(',')) {
                *slot = v.parse().ok()?;
                n += 1;
            }
            (n == 7).then_some(Progress {
                done: done == "1",
                declines,
            })
        };
        read().unwrap_or_default()
    }

    pub fn encode(&self) -> String {
        let d: Vec<String> = self.declines.iter().map(u8::to_string).collect();
        format!("{} {}", u8::from(self.done), d.join(","))
    }
}

/// A pop-up answer (`Native.promptAnswer`: 1, 0, 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Continue,
    Later,
    /// The accessibility pop-up's "App info" (restricted settings, Android 13+).
    Again,
}

impl Answer {
    pub fn from_code(c: i32) -> Answer {
        match c {
            1 => Answer::Continue,
            2 => Answer::Again,
            _ => Answer::Later,
        }
    }
}

/// What the UI must do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Open the system dialog of the step (`Shell.request`).
    Request(Auto),
    /// Show the step's pop-up; its "continue" opens the step's settings page.
    Prompt(Auto),
}

/// The first-run sequence of one app session (Activity). "Later" (or coming back without the
/// permission) skips a step for this session and counts as a decline.
#[derive(Debug, Default)]
pub struct FirstRun {
    pub progress: Progress,
    skipped: [bool; 7],
    /// Sent to a system dialog or settings page; settled on the next resume.
    pending: Option<Auto>,
    /// Its pop-up is on screen.
    prompting: Option<Auto>,
    /// Decided at the session's first step: the sequence runs in this session.
    entered: Option<bool>,
}

impl FirstRun {
    pub fn new(progress: Progress) -> FirstRun {
        FirstRun {
            progress,
            ..FirstRun::default()
        }
    }

    pub fn prompting(&self) -> Option<Auto> {
        self.prompting
    }

    fn decline(&mut self, s: Auto) {
        self.skipped[s.index()] = true;
        let d = &mut self.progress.declines[s.index()];
        *d = d.saturating_add(1);
    }

    /// The activity resumed: a step sent to the system and still missing was declined.
    pub fn resumed(&mut self, missing: &[(Auto, bool)]) {
        if let Some(s) = self.pending.take()
            && missing.iter().any(|&(m, _)| m == s)
        {
            self.decline(s);
        }
    }

    /// The pop-up was answered (Kotlin already opened the page for `Continue` and `Again`).
    pub fn answered(&mut self, a: Answer) {
        if let Some(s) = self.prompting.take() {
            match a {
                Answer::Continue => self.pending = Some(s),
                Answer::Later => self.decline(s),
                // Asked again (the pop-up is back when the user returns), no decline.
                Answer::Again => {}
            }
        }
    }

    /// The pop-up was closed without an answer (a lock started): asked again later.
    pub fn interrupted(&mut self) {
        self.prompting = None;
    }

    /// The next step, or `None` (nothing to do, or waiting for the user). The sequence runs on
    /// the first app open, and on a later open when a required step is missing or an optional
    /// one was declined fewer than `MAX_OPTIONAL_DECLINES` times (even with every required step
    /// granted); then every such step not skipped this session is asked. Finishing the first
    /// run sets `progress.done`.
    pub fn next(&mut self, missing: &[(Auto, bool)]) -> Option<Action> {
        if self.pending.is_some() || self.prompting.is_some() {
            return None;
        }
        let wanted = |&(s, req): &(Auto, bool)| {
            req || self.progress.declines[s.index()] < MAX_OPTIONAL_DECLINES
        };
        let entered = !self.progress.done || missing.iter().any(wanted);
        let active = *self.entered.get_or_insert(entered);
        let step = missing
            .iter()
            .filter(|&&(s, _)| !self.skipped[s.index()])
            .find(|m| wanted(m))
            .filter(|_| active)
            .map(|&(s, _)| s);
        let Some(s) = step else {
            self.progress.done = true;
            return None;
        };
        if s.direct() {
            self.pending = Some(s);
            Some(Action::Request(s))
        } else {
            self.prompting = Some(s);
            Some(Action::Prompt(s))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_state_and_disclosure_comes_first() {
        let rows = onboarding_rows(&[false, true, true, false, false, false], Loc::ID);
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

    type Copy4 = (&'static str, &'static str, &'static str, &'static str);

    fn copy(rows: &[StepRow]) -> Vec<Copy4> {
        rows.iter()
            .map(|r| (r.key, r.title, r.body, r.button))
            .collect()
    }

    #[test]
    fn exact_copy_of_every_row() {
        let rows = onboarding_rows(&[true; 6], Loc::ID);
        assert!(rows.iter().all(|r| r.done));
        assert_eq!(
            copy(&rows),
            vec![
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
                    "Admin perangkat hanya mempersulit uninstall: aplikasi tidak bisa dihapus sebelum admin dicabut di Pengaturan. Di luar waktu kunci kamu tetap bisa mencabutnya. Ini alat disiplin diri, bukan pengaman anti-bongkar.",
                    "Aktifkan admin perangkat",
                ),
            ]
        );
        assert_eq!(
            copy(&onboarding_rows(&[true; 6], Loc::EN)),
            vec![
                (
                    "accessibility",
                    "Accessibility permission",
                    "Prayer Reminder uses the Accessibility service for one thing only: knowing which app and window is on screen (including floating windows and split screen), so the apps you lock can be closed at prayer time. This app does not read your screen content, typing or messages, and accessibility data is sent nowhere. If the switch is greyed out (Android 13 and later): open App info › three-dot menu at the top right › Allow restricted settings, then come back here.",
                    "I understand, open Accessibility settings",
                ),
                (
                    "notifications",
                    "Notifications",
                    "For the countdown to the prayer and to the lock start.",
                    "Allow notifications",
                ),
                (
                    "location",
                    "Location",
                    "To pick the right city schedule. Your location is sent nowhere except rough coordinates to the prayer-time service.",
                    "Allow location",
                ),
                (
                    "background_location",
                    "Location all the time",
                    "So the schedule follows you when you travel, even while the app is closed. Choose “Allow all the time”.",
                    "Open location settings",
                ),
                (
                    "battery",
                    "No battery restriction",
                    "Some phones stop apps in the background. Without this, the lock can quietly stop working.",
                    "Allow running in the background",
                ),
                (
                    "device_admin",
                    "Make uninstalling harder (optional)",
                    "Device admin only makes uninstalling harder: the app cannot be removed until admin is revoked in Settings. Outside lock times you can still revoke it. This is a self-discipline tool, not tamper protection.",
                    "Turn on device admin",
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
            keys(screen_rows(&state, true, Popup::NotXiaomi, Loc::ID)),
            keys(onboarding_rows(&state, Loc::ID))
        );
        let rows = screen_rows(&state, false, Popup::NotXiaomi, Loc::ID);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[5], exact_alarm_row(Loc::ID));
        assert!(!rows[5].done);
        assert_eq!(rows[6].key, "device_admin");
        assert_eq!(
            copy(&[exact_alarm_row(Loc::ID), exact_alarm_row(Loc::EN)]),
            [
                (
                    "exact_alarm",
                    "Alarm tepat waktu",
                    "Izin alarm tepat sedang mati. Tanpa ini, notifikasi bisa terlambat berganti saat kunci mulai atau selesai. Penguncian aplikasi tetap berjalan.",
                    "Izinkan alarm tepat"
                ),
                (
                    "exact_alarm",
                    "Exact alarms",
                    "Exact alarms are off. Without them the notification may change late when a lock starts or ends. App locking keeps working.",
                    "Allow exact alarms"
                ),
            ]
        );
        assert!(STEPS.contains(&"exact_alarm") && STEPS.contains(&"app_info"));
    }

    #[test]
    fn xiaomi_popup_row_only_on_xiaomi() {
        let state = [true; 6];
        let keys = |rows: Vec<StepRow>| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        assert_eq!(
            keys(screen_rows(&state, true, Popup::NotXiaomi, Loc::ID)),
            keys(onboarding_rows(&state, Loc::ID))
        );
        let rows = screen_rows(&state, false, Popup::Denied, Loc::ID);
        assert_eq!(rows[6], exact_alarm_row(Loc::ID));
        assert!(!rows[1].done);
        let denied = |loc| screen_rows(&state, true, Popup::Denied, loc)[1].clone();
        let unknown = |loc| screen_rows(&state, true, Popup::Unknown, loc)[1].clone();
        assert_eq!(
            copy(&[denied(Loc::ID), unknown(Loc::ID)]),
            [
                (
                    "xiaomi_popup",
                    "Tampil di atas aplikasi lain (Xiaomi)",
                    "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Buka pengaturannya lalu izinkan pop-up di latar belakang.",
                    "Buka izin Xiaomi"
                ),
                (
                    "xiaomi_popup",
                    "Tampil di atas aplikasi lain (Xiaomi)",
                    "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Status izin ini tidak bisa dibaca di HP ini, jadi periksa sendiri bahwa pop-up di latar belakang sudah diizinkan.",
                    "Periksa izin Xiaomi"
                ),
            ]
        );
        assert_eq!(
            copy(&[denied(Loc::EN), unknown(Loc::EN)]),
            [
                (
                    "xiaomi_popup",
                    "Show over other apps (Xiaomi)",
                    "Xiaomi/Redmi/POCO phones (HyperOS/MIUI) hold back apps that open a screen from the background. Without the permission “Open new windows while running in the background” (Indonesian HyperOS: “Tampilkan jendela pop-up saat berjalan di latar belakang”), the lock screen cannot appear: a locked app is only sent to the home screen. Open its settings and allow pop-ups in the background.",
                    "Open Xiaomi permission"
                ),
                (
                    "xiaomi_popup",
                    "Show over other apps (Xiaomi)",
                    "Xiaomi/Redmi/POCO phones (HyperOS/MIUI) hold back apps that open a screen from the background. Without the permission “Open new windows while running in the background” (Indonesian HyperOS: “Tampilkan jendela pop-up saat berjalan di latar belakang”), the lock screen cannot appear: a locked app is only sent to the home screen. This phone does not let the app read the permission, so check yourself that pop-ups in the background are allowed.",
                    "Check Xiaomi permission"
                ),
            ]
        );
        assert!(screen_rows(&state, true, Popup::Allowed, Loc::ID)[1].done);
        assert!(!unknown(Loc::ID).done);
        assert!(STEPS.contains(&"xiaomi_popup"));
    }

    #[test]
    fn sections_put_essentials_first() {
        let keys = |rows: &[StepRow]| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        let (req, rec) = screen_sections(&[false; 6], false, Popup::Denied, Loc::ID);
        assert_eq!(keys(&req), ["accessibility", "xiaomi_popup", "location"]);
        assert_eq!(
            keys(&rec),
            [
                "notifications",
                "background_location",
                "battery",
                "exact_alarm",
                "device_admin"
            ]
        );
        let summaries = |loc| {
            let (req, rec) = screen_sections(&[false; 6], false, Popup::Denied, loc);
            req.iter()
                .chain(&rec)
                .map(|r| r.summary)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            summaries(Loc::ID),
            [
                "Agar aplikasi yang kamu kunci bisa ditutup saat waktu sholat.",
                "Agar layar kunci bisa muncul di HP Xiaomi.",
                "Agar jadwal sesuai kota/kabupatenmu.",
                "Untuk hitung mundur ke sholat dan ke mulai kunci.",
                "Agar jadwal ikut berganti saat bepergian.",
                "Agar kunci tidak berhenti diam-diam.",
                "Agar notifikasi berganti tepat waktu.",
                "Opsional: mempersulit uninstall.",
            ]
        );
        assert_eq!(
            summaries(Loc::EN),
            [
                "So the apps you lock can be closed at prayer time.",
                "So the lock screen can appear on Xiaomi phones.",
                "So the schedule matches your city.",
                "For the countdown to the prayer and to the lock start.",
                "So the schedule follows you when you travel.",
                "So the lock does not quietly stop.",
                "So the notification changes on time.",
                "Optional: makes uninstalling harder.",
            ]
        );
        let (req, _) = screen_sections(&[true; 6], true, Popup::NotXiaomi, Loc::EN);
        assert_eq!(keys(&req), ["accessibility", "location"]);
        assert_eq!(
            [
                K::PermsRequired,
                K::PermsRecommended,
                K::AllPermissionsDone,
                K::PermsNeeded,
                K::PermsComplete
            ]
            .map(|k| (Loc::ID.t(k), Loc::EN.t(k))),
            [
                ("Wajib", "Required"),
                ("Disarankan", "Recommended"),
                ("Semua izin sudah diatur.", "All permissions are set."),
                ("Perlu diatur", "Needs setup"),
                ("Lengkap", "Complete"),
            ]
        );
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

    /// Static labels are bound from the catalog (`Tr` global in app.slint) (P5: asserted here).
    #[test]
    fn slint_labels_come_from_the_catalog() {
        let home = include_str!("../ui/home.slint");
        for p in [
            "Tr.needs-setup",
            "Tr.history",
            "Tr.settings",
            "Tr.waiting-location",
            "Tr.allow-location",
            "Tr.loading-schedule",
        ] {
            assert!(home.contains(p), "{p}");
        }
        let page = include_str!("../ui/onboarding.slint");
        for p in [
            "Tr.permissions",
            "Tr.done",
            "Tr.perms-needed",
            "Tr.open-app-info",
            "Tr.perms-required",
            "Tr.perms-recommended",
            "Tr.all-permissions-done",
        ] {
            assert!(page.contains(p), "{p}");
        }
        assert!(page.contains("root.request(\"app_info\")"));
        let lock = include_str!("../ui/lock.slint");
        assert!(lock.contains("Tr.take-photo") && lock.contains("Tr.self-choice"));
        let settings = include_str!("../ui/settings.slint");
        for p in [
            "Tr.permissions",
            "Tr.settings-locked",
            "Tr.uzur-help",
            "Tr.perms-complete",
        ] {
            assert!(settings.contains(p), "{p}");
        }
        let components = include_str!("../ui/components.slint");
        for p in ["Tr.back", "Tr.decrease", "Tr.increase"] {
            assert!(components.contains(p), "{p}");
        }
        let all = [
            home,
            page,
            lock,
            settings,
            components,
            include_str!("../ui/history.slint"),
        ];
        // No hard-coded label text: every `text: "..."` literal is a symbol (the countdown
        // colon), not a word.
        for f in all {
            for line in f.lines().filter(|l| l.contains("text: \"")) {
                let lit = line.split("text: \"").nth(1).unwrap();
                assert!(lit.starts_with(':'), "{line}");
            }
        }
        assert_eq!(
            [
                K::NeedsSetup,
                K::Permissions,
                K::Done,
                K::OpenAppInfo,
                K::Back,
                K::TakePhoto
            ]
            .map(|k| Loc::ID.t(k)),
            [
                "Izin belum lengkap — Atur",
                "Izin aplikasi",
                "Sudah diatur",
                "Buka Info aplikasi",
                "Kembali",
                "Foto bukti sholat"
            ]
        );
        assert_eq!(
            [
                K::NeedsSetup,
                K::Permissions,
                K::Done,
                K::OpenAppInfo,
                K::Back,
                K::TakePhoto
            ]
            .map(|k| Loc::EN.t(k)),
            [
                "Permissions incomplete — Set up",
                "App permissions",
                "Done",
                "Open App info",
                "Back",
                "Prayer photo proof"
            ]
        );
    }

    // --- R3: first-run sequence ---

    const NONE: [bool; 6] = [false; 6];

    fn keys(m: &[(Auto, bool)]) -> Vec<Auto> {
        m.iter().map(|&(s, _)| s).collect()
    }

    #[test]
    fn missing_steps_in_order_with_required_flag() {
        let m = missing(&NONE, false, Popup::Denied);
        assert_eq!(
            m,
            [
                (Auto::Notifications, true),
                (Auto::Location, true),
                (Auto::BackgroundLocation, false),
                (Auto::Accessibility, true),
                (Auto::XiaomiPopup, true),
                (Auto::Battery, false),
                (Auto::ExactAlarm, false),
            ]
        );
        assert_eq!(
            missing(&NONE, true, Popup::Unknown)[4],
            (Auto::XiaomiPopup, false)
        );
        assert!(missing(&[true; 6], true, Popup::Allowed).is_empty());
        assert!(
            missing(
                &[true, true, true, true, true, false],
                true,
                Popup::NotXiaomi
            )
            .is_empty()
        );
        assert_eq!(
            Auto::ALL.map(Auto::key),
            [
                "notifications",
                "location",
                "background_location",
                "accessibility",
                "xiaomi_popup",
                "battery",
                "exact_alarm"
            ]
        );
        assert!(Auto::ALL.iter().all(|s| STEPS.contains(&s.key())));
    }

    /// Walks a fresh install: system dialogs directly, pop-ups for the rest, resumes continue.
    #[test]
    fn first_run_walks_every_step_once() {
        let mut f = FirstRun::new(Progress::default());
        let mut m = missing(&NONE, false, Popup::Denied);
        assert_eq!(f.next(&m), Some(Action::Request(Auto::Notifications)));
        assert_eq!(f.next(&m), None, "waits for the resume");
        m.remove(0); // granted in the system dialog
        f.resumed(&m);
        assert_eq!(f.next(&m), Some(Action::Request(Auto::Location)));
        f.resumed(&m); // denied: still missing
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::BackgroundLocation)));
        assert_eq!(f.prompting(), Some(Auto::BackgroundLocation));
        f.answered(Answer::Later); // Nanti
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        f.answered(Answer::Continue); // Saya mengerti, buka
        assert_eq!(f.next(&m), None, "waits for the return from settings");
        m.retain(|&(s, _)| s != Auto::Accessibility);
        f.resumed(&m);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::XiaomiPopup)));
        f.answered(Answer::Later);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Battery)));
        f.answered(Answer::Later);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::ExactAlarm)));
        f.answered(Answer::Later);
        assert!(!f.progress.done);
        assert_eq!(f.next(&m), None);
        assert!(f.progress.done, "first run finished");
        assert_eq!(f.progress.declines, [0, 1, 1, 0, 1, 1, 1]);
    }

    /// Next app open: required steps again, optional ones until declined twice.
    #[test]
    fn later_opens_ask_required_and_optional_until_declined_twice() {
        let m = missing(
            &[false, true, true, false, false, true],
            true,
            Popup::NotXiaomi,
        );
        assert_eq!(
            keys(&m),
            [Auto::BackgroundLocation, Auto::Accessibility, Auto::Battery]
        );
        let progress = Progress {
            done: true,
            declines: [0, 0, 2, 1, 0, 1, 0],
        };
        let mut f = FirstRun::new(progress);
        // Background location was declined twice: skipped; accessibility is required.
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        f.answered(Answer::Later);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Battery)));
        f.answered(Answer::Later);
        assert_eq!(f.next(&m), None);
        assert_eq!(f.progress.declines, [0, 0, 2, 2, 0, 2, 0]);
        // Another open: battery is now out, accessibility asked again.
        let mut f = FirstRun::new(f.progress);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        f.answered(Answer::Later);
        assert_eq!(f.next(&m), None);
    }

    /// Ruling I-1: after the first run, optional steps re-enter the sequence on every open
    /// (even with every required step granted) until declined twice.
    #[test]
    fn optional_steps_reenter_until_declined_twice() {
        let m = missing(
            &[true, true, true, false, false, true],
            true,
            Popup::NotXiaomi,
        );
        let mut once = FirstRun::new(Progress {
            done: true,
            declines: [0, 0, 1, 0, 0, 1, 0],
        });
        assert_eq!(
            once.next(&m),
            Some(Action::Prompt(Auto::BackgroundLocation))
        );
        once.answered(Answer::Later);
        assert_eq!(once.next(&m), Some(Action::Prompt(Auto::Battery)));
        once.answered(Answer::Later);
        assert_eq!(once.next(&m), None);
        let mut twice = FirstRun::new(once.progress);
        assert_eq!(twice.progress.declines, [0, 0, 2, 0, 0, 2, 0]);
        assert_eq!(twice.next(&m), None);
        let mut first = FirstRun::new(Progress::default());
        assert_eq!(
            first.next(&m),
            Some(Action::Prompt(Auto::BackgroundLocation))
        );
    }

    /// "App info" in the accessibility pop-up: no decline, asked again.
    #[test]
    fn app_info_answer_asks_again() {
        let m = missing(
            &[false, true, true, true, true, true],
            true,
            Popup::NotXiaomi,
        );
        let mut f = FirstRun::new(Progress::default());
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        f.answered(Answer::Again);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        assert_eq!(f.progress.declines, [0; 7]);
        assert_eq!(
            [1, 0, 2, 9].map(Answer::from_code),
            [
                Answer::Continue,
                Answer::Later,
                Answer::Again,
                Answer::Later
            ]
        );
    }

    #[test]
    fn interrupted_prompt_is_asked_again_without_decline() {
        let m = missing(
            &[false, true, true, true, true, true],
            true,
            Popup::NotXiaomi,
        );
        let mut f = FirstRun::new(Progress::default());
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        f.interrupted();
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
        assert_eq!(f.progress.declines, [0; 7]);
        // A stray answer with no pop-up open changes nothing.
        f.interrupted();
        f.answered(Answer::Continue);
        assert_eq!(f.next(&m), Some(Action::Prompt(Auto::Accessibility)));
    }

    #[test]
    fn progress_roundtrip_and_garbage() {
        let p = Progress {
            done: true,
            declines: [0, 1, 2, 0, 0, 3, 0],
        };
        assert_eq!(p.encode(), "1 0,1,2,0,0,3,0");
        assert_eq!(Progress::parse(&p.encode()), p);
        assert_eq!(Progress::parse(""), Progress::default());
        assert_eq!(Progress::parse("1 0,1"), Progress::default());
        assert_eq!(Progress::parse("x y"), Progress::default());
    }

    #[test]
    fn prompt_texts_both_languages() {
        let p = |s, loc| prompt(s, Popup::Denied, loc).unwrap();
        assert_eq!(prompt(Auto::Notifications, Popup::NotXiaomi, Loc::ID), None);
        assert_eq!(prompt(Auto::Location, Popup::NotXiaomi, Loc::EN), None);
        let a = p(Auto::Accessibility, Loc::ID);
        assert_eq!(
            (a.title, a.ok, a.later, a.extra),
            (
                "Izin Aksesibilitas",
                "Saya mengerti, buka",
                "Nanti",
                "Buka Info aplikasi"
            )
        );
        assert_eq!(a.body, Loc::ID.t(K::A11yBody)); // the full prominent disclosure
        let a = p(Auto::Accessibility, Loc::EN);
        assert_eq!(
            (a.title, a.ok, a.later, a.extra),
            (
                "Accessibility permission",
                "I understand, open",
                "Later",
                "Open App info"
            )
        );
        assert_eq!(p(Auto::Battery, Loc::ID).extra, "");
        assert!(a.body.contains("does not read your screen content"));
        let b = p(Auto::BackgroundLocation, Loc::ID);
        assert_eq!(
            (b.title, b.body, b.ok, b.later),
            (
                "Lokasi sepanjang waktu",
                "Agar jadwal ikut berganti saat kamu bepergian walau aplikasi tidak dibuka. Pilih “Izinkan sepanjang waktu”.",
                "Lanjut",
                "Nanti"
            )
        );
        let b = p(Auto::Battery, Loc::EN);
        assert_eq!(
            (b.title, b.body, b.ok, b.later),
            (
                "No battery restriction",
                "Some phones stop apps in the background. Without this, the lock can quietly stop working.",
                "Continue",
                "Later"
            )
        );
        assert_eq!(p(Auto::ExactAlarm, Loc::ID).title, "Alarm tepat waktu");
        assert_eq!(p(Auto::XiaomiPopup, Loc::EN).body, Loc::EN.t(K::PopupBody));
        assert_eq!(
            prompt(Auto::XiaomiPopup, Popup::Unknown, Loc::ID)
                .unwrap()
                .body,
            Loc::ID.t(K::PopupUnknownBody)
        );
    }
}
