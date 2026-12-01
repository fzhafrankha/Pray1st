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

/// First-run steps (R3). The variant order is the index into the persisted
/// `Progress::declines`: never reorder.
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

    pub fn from_key(key: &str) -> Option<Auto> {
        Auto::ALL.into_iter().find(|s| s.key() == key)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The setup screens (Figma 01–04): welcome, the accessibility disclosure, the main and the
/// extra permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Disclosure,
    Main,
    Extra,
}

impl Page {
    const PERMISSIONS: [Page; 3] = [Page::Disclosure, Page::Main, Page::Extra];

    /// The steps the page asks for (a page runs when one of them is wanted).
    pub fn steps(self) -> &'static [Auto] {
        match self {
            Page::Welcome => &[],
            Page::Disclosure => &[Auto::Accessibility],
            Page::Main => &[
                Auto::Accessibility,
                Auto::XiaomiPopup,
                Auto::Location,
                Auto::Notifications,
            ],
            Page::Extra => &[Auto::BackgroundLocation, Auto::Battery, Auto::ExactAlarm],
        }
    }

    /// Row keys of the page's cards, in order. Device admin is optional and never asked by
    /// itself; the Xiaomi and exact-alarm rows only exist where [`screen_rows`] has them.
    fn row_keys(self) -> &'static [&'static str] {
        match self {
            Page::Welcome | Page::Disclosure => &[],
            Page::Main => &["accessibility", "xiaomi_popup", "location", "notifications"],
            Page::Extra => &[
                "background_location",
                "battery",
                "exact_alarm",
                "device_admin",
            ],
        }
    }
}

/// The cards of a setup page, from the App permissions rows.
pub fn page_rows(
    page: Page,
    state: &[bool; 6],
    exact_ok: bool,
    popup: Popup,
    loc: Loc,
) -> Vec<StepRow> {
    let rows = screen_rows(state, exact_ok, popup, loc);
    page.row_keys()
        .iter()
        .filter_map(|k| rows.iter().find(|r| r.key == *k).cloned())
        .collect()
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

/// Persisted across app opens: whether the first run finished, the welcome screen was passed,
/// and declines per step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub done: bool,
    pub welcome: bool,
    pub declines: [u8; 7],
}

impl Progress {
    /// `"<done 0|1> <d0>,<d1>,… <welcome 0|1>"`; anything unreadable is a fresh first run. A
    /// file from before the welcome screen has no third field: a finished first run counts as
    /// welcomed (no welcome screen for existing users).
    pub fn parse(s: &str) -> Progress {
        let read = || -> Option<Progress> {
            let mut parts = s.split_whitespace();
            let done = parts.next()? == "1";
            let mut declines = [0u8; 7];
            let mut n = 0;
            for (slot, v) in declines.iter_mut().zip(parts.next()?.split(',')) {
                *slot = v.parse().ok()?;
                n += 1;
            }
            let welcome = parts.next().map_or(done, |w| w == "1");
            (n == 7).then_some(Progress {
                done,
                welcome,
                declines,
            })
        };
        read().unwrap_or_default()
    }

    pub fn encode(&self) -> String {
        let d: Vec<String> = self.declines.iter().map(u8::to_string).collect();
        format!(
            "{} {} {}",
            u8::from(self.done),
            d.join(","),
            u8::from(self.welcome)
        )
    }
}

/// The setup flow of one app session (Activity), shown as full screens instead of pop-ups.
///
/// Decided once per session on Home (never over a lock): it runs on the first open, and on a
/// later open when a required step is missing or an optional one was declined fewer than
/// `MAX_OPTIONAL_DECLINES` times; then only the pages holding such steps are shown (the
/// welcome screen only until it was passed once). A permission refused midway (the user comes
/// back from the system without it, or presses the page's button with it still missing) counts
/// as one decline for the session and the flow goes on; it stays "needs attention" on Home and
/// in App permissions.
#[derive(Debug, Default)]
pub struct FirstRun {
    pub progress: Progress,
    skipped: [bool; 7],
    /// Sent to a system dialog or settings page; settled on the next resume.
    pending: Option<Auto>,
    /// Whether the flow runs this session, decided on the first [`FirstRun::start`].
    entered: Option<bool>,
    pages: Vec<Page>,
    at: usize,
}

impl FirstRun {
    pub fn new(progress: Progress) -> FirstRun {
        FirstRun {
            progress,
            ..FirstRun::default()
        }
    }

    fn wanted(&self, &(s, required): &(Auto, bool)) -> bool {
        required || self.progress.declines[s.index()] < MAX_OPTIONAL_DECLINES
    }

    fn decline(&mut self, s: Auto) {
        if !std::mem::replace(&mut self.skipped[s.index()], true) {
            let d = &mut self.progress.declines[s.index()];
            *d = d.saturating_add(1);
        }
    }

    /// The first page when the flow starts now; `None` otherwise (also on every later call).
    pub fn start(&mut self, missing: &[(Auto, bool)]) -> Option<Page> {
        if self.entered.is_some() {
            return None;
        }
        let wanted: Vec<Auto> = missing
            .iter()
            .filter(|m| self.wanted(m))
            .map(|m| m.0)
            .collect();
        let entered = !self.progress.done || !wanted.is_empty();
        self.entered = Some(entered);
        if !entered {
            return None;
        }
        let welcome = (!self.progress.welcome).then_some(Page::Welcome);
        let asked = Page::PERMISSIONS
            .into_iter()
            .filter(|p| p.steps().iter().any(|s| wanted.contains(s)));
        self.pages = welcome.into_iter().chain(asked).collect();
        self.at = 0;
        if self.pages.is_empty() {
            self.finish();
        }
        self.page()
    }

    /// The setup page on screen, `None` when the flow is not running.
    pub fn page(&self) -> Option<Page> {
        self.pages.get(self.at).copied()
    }

    /// `(n, of)` for "Mulai · n dari of": among this session's permission pages.
    pub fn step_of(&self) -> (usize, usize) {
        let perms = |p: &&Page| **p != Page::Welcome;
        let of = self.pages.iter().filter(perms).count();
        let n = self.pages[..=self.at.min(self.pages.len().saturating_sub(1))]
            .iter()
            .filter(perms)
            .count();
        (n, of)
    }

    /// A card's button sent the user to the system for step `key`.
    pub fn requested(&mut self, key: &str) {
        if self.page().is_some() {
            self.pending = Auto::from_key(key);
        }
    }

    /// The activity resumed. A step sent to the system and still missing was refused (a
    /// decline). From the disclosure page the flow goes on either way. `true` when the page
    /// changed.
    pub fn resumed(&mut self, missing: &[(Auto, bool)]) -> bool {
        let Some(s) = self.pending.take() else {
            return false;
        };
        if missing.iter().any(|&(m, _)| m == s) {
            self.decline(s);
        }
        if self.page() == Some(Page::Disclosure) && s == Auto::Accessibility {
            self.next_page();
            return true;
        }
        false
    }

    /// The page's own button ("Mulai menyiapkan", "Lewati dulu", "Lanjutkan", "Buka jadwal
    /// sholat"): each wanted step of the page still missing is declined; returns the next page,
    /// `None` once the flow is finished.
    pub fn advance(&mut self, missing: &[(Auto, bool)]) -> Option<Page> {
        let page = self.page()?;
        if page == Page::Welcome {
            self.progress.welcome = true;
        }
        let refused: Vec<Auto> = missing
            .iter()
            .filter(|m| page.steps().contains(&m.0) && self.wanted(m))
            .map(|m| m.0)
            .collect();
        for s in refused {
            self.decline(s);
        }
        self.next_page();
        self.page()
    }

    fn next_page(&mut self) {
        self.pending = None;
        self.at += 1;
        if self.at >= self.pages.len() {
            self.finish();
        }
    }

    fn finish(&mut self) {
        self.progress.done = true;
        self.progress.welcome = true;
        self.pages.clear();
        self.at = 0;
    }

    /// Back on a setup page: the previous page (`true`); `false` on the first one, where Back
    /// leaves the app as on Home.
    pub fn back(&mut self) -> bool {
        if self.page().is_some() && self.at > 0 {
            self.at -= 1;
            self.pending = None;
            true
        } else {
            false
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
            [K::PermsRequired, K::PermsRecommended, K::AllPermissionsDone,]
                .map(|k| (Loc::ID.t(k), Loc::EN.t(k))),
            [
                ("Wajib", "Required"),
                ("Disarankan", "Recommended"),
                ("Semua izin sudah diatur.", "All permissions are set."),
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
            "Tr.greeting",
            "Tr.next-overline",
            "Tr.waiting-location",
            "Tr.allow-location",
            "Tr.loading-schedule",
            "Tr.guard-off-title",
        ] {
            assert!(home.contains(p), "{p}");
        }
        let page = include_str!("../ui/onboarding.slint");
        for p in [
            "Tr.perms-title",
            "Tr.done",
            "Tr.open-app-info",
            "Tr.perms-required",
            "Tr.perms-recommended",
            "Tr.all-permissions-done",
        ] {
            assert!(page.contains(p), "{p}");
        }
        assert!(page.contains("root.request(\"app_info\")"));
        let lock = include_str!("../ui/lock.slint");
        assert!(lock.contains("Tr.take-photo") && lock.contains("Tr.essentials-allowed"));
        let settings = include_str!("../ui/settings.slint");
        for p in [
            "Tr.permissions",
            "Tr.settings-locked",
            "Tr.uzur-help",
            "Tr.perms-all-on",
            "Tr.app-rules",
        ] {
            assert!(settings.contains(p), "{p}");
        }
        let components = include_str!("../ui/components.slint");
        for p in ["Tr.back", "Tr.decrease", "Tr.increase", "Tr.home-tab"] {
            assert!(components.contains(p), "{p}");
        }
        let setup = include_str!("../ui/setup.slint");
        for p in [
            "Tr.welcome-start",
            "Tr.disclosure-use",
            "Tr.a11y-button",
            "Tr.skip-for-now",
            "Tr.extra-done",
            "root.request(\"accessibility\")",
        ] {
            assert!(setup.contains(p), "{p}");
        }
        let proof = include_str!("../ui/proof.slint");
        assert!(proof.contains("Tr.proof-home") && proof.contains("Tr.proof-history"));
        assert!(settings.contains("Tr.uzur-off") && settings.contains("Tr.search-apps"));
        let all = [
            home,
            page,
            lock,
            settings,
            components,
            setup,
            proof,
            include_str!("../ui/history.slint"),
        ];
        // No hard-coded label text: every `text: "..."` literal is a symbol (the countdown
        // colon, a check, warning or refresh mark), not a word.
        for f in all {
            for line in f.lines().filter(|l| l.contains("text: \"")) {
                let lit = line.split("text: \"").nth(1).unwrap();
                assert!(lit.starts_with([':', '✓', '!', '↻']), "{line}");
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
                "Sudah aktif",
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
                "Turned on",
                "Open App info",
                "Back",
                "Prayer photo proof"
            ]
        );
    }

    // --- R3: first-run setup screens ---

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
        assert!(
            Auto::ALL
                .iter()
                .all(|&s| Auto::from_key(s.key()) == Some(s))
        );
        assert_eq!(Auto::from_key("device_admin"), None);
    }

    #[test]
    fn page_rows_follow_the_device() {
        let k = |rows: Vec<StepRow>| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        let main = |popup| k(page_rows(Page::Main, &NONE, true, popup, Loc::ID));
        assert_eq!(
            main(Popup::NotXiaomi),
            ["accessibility", "location", "notifications"]
        );
        assert_eq!(
            main(Popup::Denied),
            ["accessibility", "xiaomi_popup", "location", "notifications"]
        );
        let extra = |exact_ok| {
            k(page_rows(
                Page::Extra,
                &NONE,
                exact_ok,
                Popup::NotXiaomi,
                Loc::ID,
            ))
        };
        assert_eq!(
            extra(true),
            ["background_location", "battery", "device_admin"]
        );
        assert_eq!(
            extra(false),
            [
                "background_location",
                "battery",
                "exact_alarm",
                "device_admin"
            ]
        );
        assert!(page_rows(Page::Welcome, &NONE, false, Popup::Denied, Loc::ID).is_empty());
        // The disclosure keeps the full text before the system settings open.
        let a11y = &page_rows(Page::Main, &NONE, true, Popup::NotXiaomi, Loc::EN)[0];
        assert_eq!(a11y.body, Loc::EN.t(K::A11yBody));
    }

    /// A fresh install: welcome, disclosure, main and extra permissions; a refusal midway
    /// moves on and counts once.
    #[test]
    fn first_run_walks_the_pages() {
        let mut f = FirstRun::new(Progress::default());
        let mut m = missing(&NONE, false, Popup::NotXiaomi);
        assert_eq!(f.start(&m), Some(Page::Welcome));
        assert_eq!(f.start(&m), None, "decided once per session");
        assert_eq!(f.step_of(), (0, 3));
        assert_eq!(f.advance(&m), Some(Page::Disclosure));
        assert!(f.progress.welcome && !f.progress.done);
        assert_eq!(f.step_of(), (1, 3));
        // Accessibility settings opened, the user came back without it: refused, next page.
        f.requested("accessibility");
        assert!(f.resumed(&m));
        assert_eq!(f.page(), Some(Page::Main));
        assert_eq!(f.step_of(), (2, 3));
        // Location granted from its card; notifications still missing at "Lanjutkan".
        f.requested("location");
        m.retain(|&(s, _)| s != Auto::Location);
        assert!(!f.resumed(&m));
        assert_eq!(f.page(), Some(Page::Main));
        assert_eq!(f.advance(&m), Some(Page::Extra));
        assert_eq!(f.step_of(), (3, 3));
        f.requested("battery");
        assert!(!f.resumed(&m)); // refused
        assert_eq!(f.advance(&m), None, "finished");
        assert!(f.progress.done && f.progress.welcome);
        // Each refused step counts once, even when refused twice in one session.
        assert_eq!(f.progress.declines, [1, 0, 1, 1, 0, 1, 1]);
    }

    #[test]
    fn back_goes_to_the_previous_page() {
        let mut f = FirstRun::new(Progress::default());
        let m = missing(&NONE, true, Popup::NotXiaomi);
        assert_eq!(f.start(&m), Some(Page::Welcome));
        assert!(!f.back(), "Back on the first page leaves the app");
        f.advance(&m);
        assert!(f.back());
        assert_eq!(f.page(), Some(Page::Welcome));
        assert!(!FirstRun::default().back());
    }

    /// Later opens: required steps again, optional ones until declined twice; no welcome.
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
            welcome: true,
            declines: [0, 0, 2, 1, 0, 1, 0],
        };
        let mut f = FirstRun::new(progress);
        // Background location was declined twice; battery once: the extra page still runs.
        assert_eq!(f.start(&m), Some(Page::Disclosure));
        assert_eq!(f.advance(&m), Some(Page::Main));
        assert_eq!(f.advance(&m), Some(Page::Extra));
        assert_eq!(f.advance(&m), None);
        assert_eq!(f.progress.declines, [0, 0, 2, 2, 0, 2, 0]);
        // Another open: only the required accessibility is left.
        let mut f = FirstRun::new(f.progress);
        assert_eq!(f.start(&m), Some(Page::Disclosure));
        assert_eq!(f.advance(&m), Some(Page::Main));
        assert_eq!(f.advance(&m), None);
    }

    /// Ruling I-1: after the first run, optional steps re-enter on every open (even with every
    /// required step granted) until declined twice.
    #[test]
    fn optional_steps_reenter_until_declined_twice() {
        let m = missing(
            &[true, true, true, false, false, true],
            true,
            Popup::NotXiaomi,
        );
        let mut once = FirstRun::new(Progress {
            done: true,
            welcome: true,
            declines: [0, 0, 1, 0, 0, 1, 0],
        });
        assert_eq!(once.start(&m), Some(Page::Extra));
        assert_eq!(once.step_of(), (1, 1));
        assert_eq!(once.advance(&m), None);
        let mut twice = FirstRun::new(once.progress);
        assert_eq!(twice.progress.declines, [0, 0, 2, 0, 0, 2, 0]);
        assert_eq!(twice.start(&m), None);
        assert!(twice.page().is_none());
        // A first run shows everything that is missing, after the welcome screen.
        let mut first = FirstRun::new(Progress::default());
        assert_eq!(first.start(&m), Some(Page::Welcome));
        assert_eq!(first.advance(&m), Some(Page::Extra));
    }

    #[test]
    fn first_run_with_everything_granted_only_welcomes() {
        let mut f = FirstRun::new(Progress::default());
        assert_eq!(f.start(&[]), Some(Page::Welcome));
        assert_eq!(f.advance(&[]), None);
        assert!(f.progress.done);
        let mut again = FirstRun::new(f.progress);
        assert_eq!(again.start(&[]), None);
        // Welcomed but not finished (the app was closed mid-flow): no second welcome.
        let mut f = FirstRun::new(Progress {
            done: false,
            welcome: true,
            declines: [0; 7],
        });
        assert_eq!(f.start(&[]), None);
        assert!(f.progress.done);
    }

    #[test]
    fn xiaomi_step_only_on_xiaomi() {
        let state = [true; 6];
        let mut f = FirstRun::new(Progress {
            done: true,
            welcome: true,
            declines: [0; 7],
        });
        assert_eq!(f.start(&missing(&state, true, Popup::NotXiaomi)), None);
        let mut f = FirstRun::new(f.progress);
        let m = missing(&state, true, Popup::Denied);
        assert_eq!(f.start(&m), Some(Page::Main));
    }

    #[test]
    fn progress_roundtrip_and_garbage() {
        let p = Progress {
            done: true,
            welcome: false,
            declines: [0, 1, 2, 0, 0, 3, 0],
        };
        assert_eq!(p.encode(), "1 0,1,2,0,0,3,0 0");
        assert_eq!(Progress::parse(&p.encode()), p);
        // Before the welcome screen existed: a finished first run counts as welcomed.
        assert!(Progress::parse("1 0,1,2,0,0,3,0").welcome);
        assert!(!Progress::parse("0 0,0,0,0,0,0,0").welcome);
        assert_eq!(Progress::parse(""), Progress::default());
        assert_eq!(Progress::parse("1 0,1"), Progress::default());
        assert_eq!(Progress::parse("x y"), Progress::default());
    }

    #[test]
    fn disclosure_page_says_the_whole_disclosure() {
        for loc in [Loc::ID, Loc::EN] {
            let joined = [
                K::DisclosureUse,
                K::DisclosureNoRead,
                K::DisclosureRestricted,
            ]
            .map(|k| loc.t(k))
            .join(" ");
            assert_eq!(joined, loc.t(K::A11yBody));
        }
    }

    #[test]
    fn setup_texts_both_languages() {
        let both = |k| (Loc::ID.t(k), Loc::EN.t(k));
        assert_eq!(
            [
                K::WelcomeOverline,
                K::WelcomeHero,
                K::WelcomeBody,
                K::WelcomePoint1,
                K::WelcomePoint1Body,
                K::WelcomePoint2,
                K::WelcomePoint3,
                K::WelcomePoint3Body,
                K::WelcomeStart,
                K::WelcomeFootnote,
                K::DisclosureHeadline,
                K::DisclosureScopeTitle,
                K::DisclosureScopeBody,
                K::SkipForNow,
                K::Continue,
                K::ExtraTitle,
                K::ExtraDone,
                K::ExtraFootnote,
            ]
            .map(both),
            [
                ("Lebih hadir, lebih tenang", "More present, more at peace"),
                (
                    "Sisihkan waktu.\nHadir untuk sholat.",
                    "Set time aside.\nBe present for prayer."
                ),
                (
                    "Pengingat yang membantumu berhenti sejenak dari layar.",
                    "A reminder that helps you pause from the screen."
                ),
                (
                    "01  /  Ikuti jadwal di tempatmu",
                    "01  /  Follow the times where you are"
                ),
                (
                    "Jadwal kota otomatis, tetap tersedia offline.",
                    "Your city's schedule, automatic and offline too."
                ),
                (
                    "02  /  Jeda aplikasi yang mengganggu",
                    "02  /  Pause distracting apps"
                ),
                ("03  /  Kembali dengan tenang", "03  /  Come back calmly"),
                (
                    "Ambil foto langsung setelah sholat.",
                    "Take a photo right after praying."
                ),
                ("Mulai menyiapkan", "Start setting up"),
                (
                    "Tanpa akun · Foto hanya di perangkatmu",
                    "No account · Photos stay on your device"
                ),
                ("Kamu tetap memegang kendali.", "You stay in control."),
                (
                    "Khusus layanan Aksesibilitas",
                    "About the Accessibility service"
                ),
                (
                    "Permintaan jadwal memakai koordinat kasar. Foto bukti tidak pernah dikirim.",
                    "Schedule requests use rough coordinates. Proof photos are never sent."
                ),
                ("Lewati dulu", "Skip for now"),
                ("Lanjutkan", "Continue"),
                ("Tetap berjalan tenang", "Keep it running quietly"),
                ("Buka jadwal sholat", "Open prayer times"),
                (
                    "Admin perangkat bisa diaktifkan nanti",
                    "Device admin can be turned on later"
                ),
            ]
        );
        assert_eq!(
            Loc::ID.f(K::WelcomePoint2Body, &[&10]),
            "Kunci dimulai 10 menit sebelum sholat."
        );
        assert_eq!(
            Loc::EN.f(K::WelcomePoint2Body, &[&10]),
            "The lock starts 10 minutes before prayer."
        );
        assert_eq!(Loc::ID.f(K::SetupStep, &[&1, &3]), "Mulai · 1 dari 3");
        assert_eq!(Loc::EN.f(K::SetupStep, &[&2, &3]), "Setup · 2 of 3");
    }
}
