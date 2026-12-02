//! Menu-bar tray: the live countdown (OS notifications cannot count down) and the quit rule.
//! `tray_view` is host-tested; `Tray` is the `tray-icon` glue.
use chrono::{DateTime, Utc};
use pray1st_core::{LockPhase, Snapshot};
use pray1st_ui::i18n::{K, Loc};
use pray1st_ui::view::snap_tz;
use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// "00:23:14"; hours may pass 24 ("26:00:00"); negative is "00:00:00".
pub fn hms(secs: i64) -> String {
    let s = secs.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayView {
    pub title: String,
    pub line1: String,
    pub line2: String,
    pub prayed_enabled: bool,
    pub quit_enabled: bool,
}

pub fn tray_view(
    snap: &Snapshot,
    now: DateTime<Utc>,
    lead_minutes: [u32; 5],
    uzur: bool,
    loc: Loc,
) -> TrayView {
    let tz = snap_tz(snap);
    let clock = |t| loc.clock(t, tz);
    let waiting = TrayView {
        line1: loc.t(K::NotifWaitingTitle).into(),
        quit_enabled: true,
        ..TrayView::default()
    };
    if snap.region.is_none() {
        return waiting;
    }
    match &snap.phase {
        LockPhase::Locked {
            key,
            prayer_start,
            end,
            ..
        } => {
            let name = loc.prayer(key.prayer);
            let line1 = loc.f(K::DTrayLocked, &[&name, &clock(*prayer_start)]);
            if now < *prayer_start {
                let left = hms((*prayer_start - now).num_seconds());
                TrayView {
                    title: format!("{name} {left}"),
                    line1,
                    line2: format!("{} {left}", loc.t(K::NotifUntilPrayer)),
                    prayed_enabled: false,
                    quit_enabled: false,
                }
            } else {
                TrayView {
                    title: loc.f(K::LockAfter, &[&name]),
                    line1,
                    line2: loc.f(K::DTrayEnds, &[&clock(*end)]),
                    prayed_enabled: true,
                    quit_enabled: false,
                }
            }
        }
        LockPhase::Free => {
            let Some(c) = &snap.countdown else {
                return waiting;
            };
            let name = loc.prayer(c.next.prayer);
            let left = hms(c.until_prayer.num_seconds());
            let line2 = match c.until_lock.filter(|_| !uzur) {
                Some(l) => loc.f(
                    K::DTrayLock,
                    &[&hms(l.num_seconds()), &lead_minutes[c.next.prayer as usize]],
                ),
                None => loc.t(K::NoLock).into(),
            };
            TrayView {
                title: format!("{name} {left}"),
                line1: loc.f(K::DTrayNext, &[&name, &clock(c.prayer_at), &left]),
                line2,
                prayed_enabled: false,
                quit_enabled: true,
            }
        }
    }
}

/// What a tray menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Prayed,
    Quit,
}

/// The tray icon and the menu items that change.
pub struct Tray {
    icon: TrayIcon,
    line1: MenuItem,
    line2: MenuItem,
    open: MenuItem,
    prayed: MenuItem,
    quit: MenuItem,
    shown: TrayView,
    labels: Option<Loc>,
}

impl Tray {
    /// Must run on the main thread with the event loop running.
    pub fn new() -> Result<Tray, String> {
        let png = include_bytes!("../assets/tray-template.png");
        let img = image::load_from_memory(png)
            .map_err(|e| e.to_string())?
            .into_rgba8();
        let (w, h) = img.dimensions();
        let icon = Icon::from_rgba(img.into_raw(), w, h).map_err(|e| e.to_string())?;
        let line = || MenuItem::new("", false, None);
        let (line1, line2) = (line(), line());
        let open = MenuItem::with_id("open", "", true, None);
        let prayed = MenuItem::with_id("prayed", "", false, None);
        let quit = MenuItem::with_id("quit", "", true, None);
        let menu = Menu::with_items(&[
            &line1,
            &line2,
            &PredefinedMenuItem::separator(),
            &open,
            &prayed,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|e| e.to_string())?;
        let builder = TrayIconBuilder::new();
        // macOS: a template image follows the light/dark menu bar by itself.
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon);
        let icon = builder
            .with_menu(Box::new(menu))
            .with_tooltip("Pray1st")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Tray {
            icon,
            line1,
            line2,
            open,
            prayed,
            quit,
            shown: TrayView::default(),
            labels: None,
        })
    }

    /// Copies `v` into the tray; unchanged parts are not touched.
    pub fn update(&mut self, v: &TrayView, loc: Loc) {
        if self.labels != Some(loc) {
            self.open.set_text(loc.t(K::DTrayOpen));
            self.prayed.set_text(loc.t(K::DPrayed));
            self.quit.set_text(loc.t(K::DTrayQuit));
            self.labels = Some(loc);
        }
        let old = std::mem::replace(&mut self.shown, v.clone());
        if old.title != v.title && cfg!(target_os = "macos") {
            self.icon.set_title(Some(&v.title));
        }
        if old.line1 != v.line1 || old.line2 != v.line2 {
            self.line1.set_text(&v.line1);
            self.line2.set_text(&v.line2);
            if !cfg!(target_os = "macos") {
                let _ = self
                    .icon
                    .set_tooltip(Some(format!("{}\n{}", v.line1, v.line2)));
            }
        }
        if old.prayed_enabled != v.prayed_enabled {
            self.prayed.set_enabled(v.prayed_enabled);
        }
        if old.quit_enabled != v.quit_enabled {
            self.quit.set_enabled(v.quit_enabled);
        }
    }

    pub fn action(id: &MenuId) -> Option<TrayAction> {
        match id.as_ref() {
            "open" => Some(TrayAction::Open),
            "prayed" => Some(TrayAction::Prayed),
            "quit" => Some(TrayAction::Quit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;
    use pray1st_ui::i18n::Lang;
    use pray1st_ui::testsupport::linked_engine;

    #[test]
    fn hms_formats() {
        assert_eq!(hms(1394), "00:23:14");
        assert_eq!(hms(93600), "26:00:00");
        assert_eq!(hms(-5), "00:00:00");
    }

    #[test]
    fn tray_free_before_dzuhur() {
        let mut e = linked_engine();
        let now = wib(1, 11, 21);
        let t = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], false, Loc::ID);
        assert_eq!(t.title, "Dzuhur 00:24:00");
        assert_eq!(t.line1, "Dzuhur  11:45 — dalam 00:24:00");
        assert_eq!(t.line2, "Kunci mulai — dalam 00:14:00  (10 mnt sebelum)");
        assert!(t.quit_enabled && !t.prayed_enabled);
        let u = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], true, Loc::ID);
        assert_eq!(
            u.line2,
            "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)"
        );
    }

    #[test]
    fn tray_locked_before_prayer_time() {
        let mut e = linked_engine();
        let now = wib(1, 11, 40);
        let t = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], false, Loc::ID);
        assert_eq!(t.title, "Dzuhur 00:05:00");
        assert_eq!(t.line1, "Kunci aktif — Dzuhur masuk 11:45");
        assert_eq!(t.line2, "menuju waktu sholat 00:05:00");
        assert!(!t.quit_enabled && !t.prayed_enabled);
    }

    #[test]
    fn tray_locked_after_prayer_time_12h_english() {
        let mut e = linked_engine();
        let now = wib(1, 11, 50);
        let loc = Loc {
            lang: Lang::En,
            h24: false,
        };
        let t = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], false, loc);
        assert_eq!(t.title, "Time for Dhuhr");
        assert_eq!(t.line1, "Lock on — Dhuhr starts 11:45 AM");
        assert_eq!(t.line2, "Ends 3:10 PM");
        assert!(t.prayed_enabled && !t.quit_enabled);
    }

    #[test]
    fn tray_without_region_waits() {
        // A fresh engine without a location: no region.
        let dir = pray1st_ui::testsupport::temp_dir("tray-none");
        let store = pray1st_core::Store::open(&dir.join("p.db")).unwrap();
        let mut fresh = pray1st_core::Engine::new(
            pray1st_core::Config::embedded(),
            store,
            Box::new(pray1st_core::testutil::FakeHttp::empty()),
            pray1st_core::DeviceIdentity {
                id: "x".into(),
                kind: pray1st_core::DeviceKind::Linked,
            },
        );
        let now = wib(1, 9, 0);
        let t = tray_view(&fresh.snapshot(now).unwrap(), now, [10; 5], false, Loc::EN);
        assert_eq!(
            (t.title.as_str(), t.line1.as_str()),
            ("", "Waiting for location")
        );
        assert!(t.quit_enabled);
    }
}
