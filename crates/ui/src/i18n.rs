//! The Rust string catalog (Indonesian + English) and the one clock-time formatter (R1, R2).
//! Every user-facing text the bridge produces (view models, notification, proof messages,
//! Slint labels, Device Admin texts and the notification) comes from [`K`].
use std::fmt::Display;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use pray1st_core::{Language, Prayer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Id,
    En,
}

/// Language and clock format of what is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loc {
    pub lang: Lang,
    /// Android `DateFormat.is24HourFormat`: "HH:mm", else "h:mm AM".
    pub h24: bool,
}

/// What Kotlin last reported about the device (`Native.setDevice`): system language, 24-hour.
static DEVICE: Mutex<(Lang, bool)> = Mutex::new((Lang::Id, true));

/// `in` is the legacy Java code for Indonesian.
pub fn system_lang(code: &str) -> Lang {
    match code {
        "id" | "in" => Lang::Id,
        _ => Lang::En,
    }
}

pub fn set_device(system_language: &str, h24: bool) {
    *DEVICE.lock().unwrap_or_else(|p| p.into_inner()) = (system_lang(system_language), h24);
}

/// The language choice applied to the device state.
pub fn device_loc(choice: Language) -> Loc {
    let (sys, h24) = *DEVICE.lock().unwrap_or_else(|p| p.into_inner());
    resolve(choice, sys, h24)
}

pub fn resolve(choice: Language, system: Lang, h24: bool) -> Loc {
    let lang = match choice {
        Language::System => system,
        Language::Indonesian => Lang::Id,
        Language::English => Lang::En,
    };
    Loc { lang, h24 }
}

impl Loc {
    pub const ID: Loc = Loc {
        lang: Lang::Id,
        h24: true,
    };
    pub const EN: Loc = Loc {
        lang: Lang::En,
        h24: true,
    };

    pub fn t(self, k: K) -> &'static str {
        text(self.lang, k)
    }

    /// `k` with each `{}` replaced by the next argument.
    pub fn f(self, k: K, args: &[&dyn Display]) -> String {
        let mut out = String::new();
        let mut args = args.iter();
        let mut parts = self.t(k).split("{}");
        out.push_str(parts.next().unwrap_or_default());
        for p in parts {
            if let Some(a) = args.next() {
                out.push_str(&a.to_string());
            }
            out.push_str(p);
        }
        out
    }

    /// The single clock-time format: "16:05" (24-hour) or "4:05 PM" (12-hour, both languages).
    pub fn clock(self, t: DateTime<Utc>, tz: Tz) -> String {
        let pattern = if self.h24 { "%H:%M" } else { "%-I:%M %p" };
        t.with_timezone(&tz).format(pattern).to_string()
    }

    pub fn prayer(self, p: Prayer) -> &'static str {
        self.t(match p {
            Prayer::Subuh => K::Subuh,
            Prayer::Dzuhur => K::Dzuhur,
            Prayer::Ashar => K::Ashar,
            Prayer::Maghrib => K::Maghrib,
            Prayer::Isya => K::Isya,
        })
    }
}

macro_rules! catalog {
    ($($key:ident => $id:expr, $en:expr;)*) => {
        /// Catalog keys.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum K { $($key),* }

        impl K {
            pub const ALL: &'static [K] = &[$(K::$key),*];
        }

        fn text(lang: Lang, k: K) -> &'static str {
            match (lang, k) {
                $((Lang::Id, K::$key) => $id, (Lang::En, K::$key) => $en,)*
            }
        }
    };
}

catalog! {
    // Prayer names.
    Subuh => "Subuh", "Fajr";
    Dzuhur => "Dzuhur", "Dhuhr";
    Ashar => "Ashar", "Asr";
    Maghrib => "Maghrib", "Maghrib";
    Isya => "Isya", "Isha";
    AppName => "Pray1st", "Pray1st";
    NotificationChannel => "Pray1st", "Pray1st";
    // Lock screen.
    LockBefore => "Menjelang {}", "{} is near";
    LockAfter => "Waktunya {}", "Time for {}";
    // The seconds countdown follows in fixed-width digit boxes (Slint).
    LockSubBefore => "masuk {} — dalam", "starts {} — in";
    LockSubAfter => "masuk {} ({} mnt lalu)", "started {} ({} min ago)";
    JamakWith => "Sekalian jamak {}", "Also pray {} (jamak)";
    TakePhoto => "Foto bukti sholat", "Prayer photo proof";
    ProofOpensAt => "Bisa dipakai mulai {}", "Available from {}";
    LockOverline => "Kunci aktif", "Lock on";
    LockHeader => "Fokus untuk sholat", "Focus on prayer";
    LockBeforeTitle => "Ambil jeda, siapkan sholatmu.", "Take a pause, get ready to pray.";
    LockBeforeBody => "Aplikasi pilihanmu dijeda. Foto bisa diambil setelah waktunya tiba.", "Your chosen apps are paused. The photo can be taken once the time has come.";
    LockAfterTitle => "Selesaikan sholat, lalu ambil foto.", "Finish your prayer, then take the photo.";
    LockAfterBody => "Foto diambil langsung lewat kamera, bukan dari galeri. Foto hanya disimpan di HP ini.", "The photo is taken with the camera, not from the gallery. It is stored on this phone only.";
    PrayerTimeIn => "Waktu sholat sudah masuk", "The prayer time has begun";
    EssentialsAllowed => "WhatsApp, Telepon, dan Kontak tetap boleh", "WhatsApp, Phone and Contacts stay allowed";
    PhotoNeverSent => "Foto tidak pernah dikirim ke internet", "Photos are never sent to the internet";
    JamakNote => "{} hari ini ikut tercatat Jamak dan tidak dikunci lagi.", "Today's {} is recorded as Jamak and will not lock again.";
    // Lock window end: prayer, then the clock time and zone ("15:10 WIB").
    WindowEnds => "Jendela {} berakhir {}", "The {} window ends {}";
    PhotoNotUsable => "Foto belum bisa dipakai", "The photo cannot be used yet";
    PhotoHint => "Arahkan kamera ke area yang terang dan bertekstur, misalnya sajadah.", "Point the camera at a bright, textured area, such as a prayer mat.";
    CameraNotBack => "Kamera belum kembali", "The camera has not come back";
    CameraGraceOver => "Akses sementara kamera sudah berakhir. Kunci tetap aktif sampai bukti diterima.", "The temporary camera access has ended. The lock stays on until the proof is accepted.";
    // Home.
    HomeTab => "Beranda", "Home";
    Greeting => "Assalamu’alaikum", "Assalamu’alaikum";
    NextOverline => "Sholat berikutnya", "Next prayer";
    ScheduleTitle => "Jadwal hari ini", "Today's schedule";
    GuardOn => "Penjaga aktif", "Guard on";
    ReachableTitle => "Tetap bisa dihubungi", "Still reachable";
    ReachableBody => "WhatsApp, Telepon, dan Kontak selalu boleh.", "WhatsApp, Phone and Contacts are always allowed.";
    OfflineTitle => "Offline, pengingat tetap berjalan", "Offline, reminders keep running";
    OfflineBody => "Jadwal diperbarui otomatis saat kembali online.", "The schedule updates by itself once you are back online.";
    // Proof accepted (Figma 11).
    ProofTitle => "Alhamdulillah", "Alhamdulillah";
    ProofJamakRecorded => "{} tercatat Jamak", "{} recorded as Jamak";
    ProofUnlocked => "Kunci dibuka. Foto tersimpan hanya di HP ini.", "Lock lifted. The photo is stored on this phone only.";
    ProofNext => "Berikutnya: {} {}", "Next: {} {}";
    ProofNextLock => "Kunci mulai {}.", "Lock starts {}.";
    ProofHome => "Kembali ke beranda", "Back to Home";
    ProofHistory => "Buka riwayat sholat", "Open prayer history";
    RecordedTitle => "Sholat tercatat.\nJeda yang berarti.", "Prayer recorded.\nA pause that matters.";
    SunriseLine => "Terbit {} · Tidak terkunci", "Sunrise {} · Not locked";
    NextRow => "Berikutnya", "Next";
    TomorrowAt => "besok {}", "tomorrow {}";
    LockStartsAt => "Kunci mulai {} · {} menit lagi", "Lock starts {} · in {} min";
    LockStartsAtLong => "Kunci mulai {} · {} jam {} menit lagi", "Lock starts {} · in {} h {} min";
    LockStartsAtHours => "Kunci mulai {} · {} jam lagi", "Lock starts {} · in {} h";
    LoadingSchedule => "Memuat jadwal…", "Loading the schedule…";
    CountdownA11y => "{} jam {} menit lagi", "{} h {} min left";
    RowNext => "berikutnya", "next";
    RowPassed => "sudah lewat", "passed";
    WaitingLocation => "Menunggu lokasi…", "Waiting for location…";
    AllowLocation => "Izinkan lokasi agar jadwal muncul.", "Allow location so the schedule appears.";
    ScheduleHeader => "Jadwal sholatmu", "Your prayer times";
    LocationHint => "Jadwal menyesuaikan wilayah dan zona waktumu, termasuk saat bepergian.", "The schedule follows your region and time zone, also when you travel.";
    LocationPrivacyTitle => "Lokasimu, seperlunya saja", "Your location, only as needed";
    LocationPrivacyBody => "Koordinat kasar dipakai layanan jadwal sholat. Foto dan jurnal tetap tersimpan di HP ini.", "Rough coordinates go to the prayer-time service. Photos and the journal stay on this phone.";
    LocationFootnote => "Belum muncul? Pastikan lokasi perangkat aktif, lalu buka kembali aplikasi.", "Still nothing? Make sure device location is on, then reopen the app.";
    GuardOffTitle => "Penjaga kunci mati", "Lock guard is off";
    GuardOffBody => "Aplikasi pilihanmu tidak bisa dikunci. Aktifkan kembali layanan Aksesibilitas.", "Your chosen apps cannot be locked. Turn the Accessibility service back on.";
    GuardOffButton => "Aktifkan penjaga kunci", "Turn on the lock guard";
    GuardOffFootnote => "Penghemat baterai bisa menghentikan penjaga.", "Battery saving can stop the guard.";
    KeepRunningTitle => "Jaga agar tetap aktif", "Keep it running";
    KeepRunningBody => "Izinkan berjalan di latar agar kunci tidak berhenti diam-diam.", "Allow running in the background so the lock does not quietly stop.";
    KeepRunningButton => "Atur pengecualian baterai", "Set the battery exception";
    GuardOffSchedule => "Jadwal tetap tersedia. Penjaga perlu diaktifkan untuk menjalankan kunci.", "The schedule is still here. The guard must be on for the lock to work.";
    GuardOffA11y => "Aksesibilitas harus aktif agar penguncian bekerja.", "Accessibility must be on for locking to work.";
    SourceMyQuran => "Kemenag (myquran)", "Kemenag (myquran)";
    SourceAladhan => "Aladhan", "Aladhan";
    SourceOffline => "Hitungan offline", "Offline calculation";
    NoLock => "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)", "No lock (uzur, jamak, or already proven)";
    NeedsSetup => "Izin belum lengkap — Atur", "Permissions incomplete — Set up";
    History => "Riwayat", "History";
    HistoryOverline => "Catatan pribadi", "Private journal";
    HistoryTitle => "Riwayat sholat", "Prayer history";
    HistoryRange => "{} hari terakhir", "Last {} days";
    HistoryLocal => "Lokal di perangkat ini", "Stored on this device";
    HistoryFootnote => "Foto hanya tampil jika tersimpan di perangkat ini.", "Photos only show when they are stored on this device.";
    Settings => "Pengaturan", "Settings";
    SettingsOverline => "Sesuaikan kebiasaanmu", "Make it your habit";
    LeadHelp => "Atur tiap sholat · Maksimal {} menit", "Per prayer · Up to {} minutes";
    // Uzur screen (Figma 15).
    UzurOverline => "Ruang untuk beristirahat", "Room to rest";
    UzurChangesTitle => "Yang berubah selama uzur", "What changes during uzur";
    UzurChange1 => "Aplikasi tidak dikunci", "Apps are not locked";
    UzurChange2 => "Riwayat ditandai Uzur saat jendela berakhir", "History is marked Uzur when the window ends";
    UzurChange3 => "Countdown sholat tetap berjalan", "The prayer countdown keeps running";
    UzurChangesNote => "Mode uzur bisa dimatikan kapan saja. Mengaktifkannya hanya bisa di luar waktu kunci.", "Uzur mode can be turned off at any time. Turning it on is only possible outside lock times.";
    UzurOff => "Matikan mode uzur", "Turn off uzur mode";
    UzurOffNote => "Saat dimatikan, kunci dapat langsung aktif jika masih ada jendela sholat yang belum dibuka.", "Once turned off, the lock can start right away if a prayer window is still open.";
    UzurOnOverline => "Mode uzur aktif", "Uzur mode on";
    UzurOnTitle => "Beristirahat,\ntanpa kehilangan ritme.", "Resting,\nwithout losing the rhythm.";
    UzurOnBody => "Kunci aplikasi dijeda. Jadwal sholat tetap ditampilkan seperti biasa.", "App locking is paused. Prayer times are still shown as usual.";
    AppRules => "Aturan aplikasi", "App rules";
    SearchApps => "Cari aplikasi…", "Search apps…";
    NoAppMatch => "Tidak ada aplikasi yang cocok.", "No matching apps.";
    AppRulesHelp => "Pilih aplikasi yang dijeda saat sholat.", "Choose which apps pause at prayer time.";
    PermsAllOn => "Semua izin utama aktif", "All main permissions are on";
    PermsIncomplete => "Izin belum lengkap", "Permissions incomplete";
    PermsManage => "Kelola izin dan penghemat baterai", "Manage permissions and battery saving";
    RulesOverline => "Saat waktu sholat", "At prayer time";
    RulesIntro => "Saklar aktif = dikunci saat waktu sholat.\nDi luar waktu kunci, aplikasi tetap bebas.", "Switch on = locked at prayer time.\nOutside lock times, apps stay free.";
    FixedLocked => "Terkunci", "Locked";
    FixedAllowed => "Tetap boleh", "Stays allowed";
    SystemTitle => "Sistem tetap bisa dipakai", "The system stays usable";
    SystemBody => "Home, keyboard, menu daya, Kontak, dan Pray1st tidak pernah dikunci.", "Home, keyboard, power menu, Contacts and Pray1st are never locked.";
    Permissions => "Izin aplikasi", "App permissions";
    PermsTitle => "Siapkan pengingatmu", "Set up your reminder";
    PermsIntro => "Aktifkan izin penting agar jadwal dan kunci dapat bekerja.", "Turn on the key permissions so the schedule and the lock can work.";
    Back => "Kembali", "Back";
    // Notification.
    NotifWaitingTitle => "Menunggu lokasi", "Waiting for location";
    NotifWaitingText => "Izinkan lokasi agar jadwal muncul", "Allow location so the schedule appears";
    NotifLockActive => "Kunci aktif — {} {}", "Lock active — {} {}";
    NotifProofLater => "Foto bukti bisa diambil saat waktu masuk.", "The photo proof can be taken once the prayer time begins.";
    // Collapsed text of the same state (Figma 2:716 has no full stop).
    NotifProofLaterShort => "Foto bukti bisa diambil saat waktu masuk", "The photo proof can be taken once the prayer time begins";
    NotifTapProof => "Ketuk untuk foto bukti sholat", "Tap to take the prayer photo proof";
    NotifLockStarts => "Kunci mulai {} ({} mnt sebelum)", "Lock starts {} ({} min before)";
    NotifOpenProof => "Buka untuk mengambil foto", "Open to take the photo";
    // Expanded notification (Figma 6:54).
    NotifPrayerAt => "Masuk {}", "Begins {}";
    NotifUntilPrayer => "menuju waktu sholat", "until prayer time";
    NotifUntilLock => "menuju mulai kunci", "until the lock starts";
    NotifLockOn => "Kunci aktif", "Lock active";
    NotifProgressStart => "{} · Mulai kunci", "{} · Lock starts";
    NotifProgressEnd => "{} · Waktu sholat", "{} · Prayer time";
    NotifOpenReminder => "Buka pengingat", "Open reminder";
    GuardInactive => "Penjaga kunci mati — buka aplikasi untuk mengaktifkan", "Lock guard is off — open the app to turn it on";
    // Proof.
    ProofAccepted => "Alhamdulillah, tercatat tepat waktu.", "Alhamdulillah, recorded on time.";
    ProofCancelled => "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap.", "Photo cancelled. Tap “Prayer photo proof” when you are ready.";
    CameraTimedOut => "Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi.", "The camera has not come back. Tap “Prayer photo proof” to try again.";
    NoApp => "Gagal membuka data aplikasi", "Could not open the app data";
    MissingPhoto => "Foto tidak ditemukan. Coba foto lagi.", "Photo not found. Try again.";
    SaveFailed => "Gagal menyimpan bukti. Coba lagi.", "Could not save the proof. Try again.";
    NotLocked => "Tidak ada kunci yang aktif.", "No lock is active.";
    ProofNotOpen => "Waktu sholat belum masuk. Foto bisa diambil setelah waktunya tiba.", "The prayer time has not begun yet. The photo can be taken once it has.";
    WrongDevice => "Perangkat ini tidak bisa membuka kunci dengan foto.", "This device cannot unlock with a photo.";
    JamakNotAllowed => "Jamak hanya bisa dari Dzuhur atau Maghrib.", "Jamak is only possible from Dhuhr or Maghrib.";
    PhotoRejected => "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang.", "The photo is too dark or plain. Try again somewhere brighter.";
    PhotoUnreadable => "Foto tidak bisa dibaca. Coba foto lagi.", "The photo could not be read. Try again.";
    // Settings.
    AlwaysAllowed => "Selalu boleh", "Always allowed";
    NeverAllowed => "Selalu dikunci saat waktu sholat", "Always locked at prayer time";
    AppLocked => "Dikunci saat waktu sholat", "Locked at prayer time";
    AppAllowed => "Boleh dipakai", "Allowed";
    SettingsLoadFailed => "Gagal memuat pengaturan.", "Could not load the settings.";
    SettingsLocked => "Pengaturan tidak bisa diubah selama waktu kunci.", "Settings cannot be changed during a lock.";
    SettingsNotAllowed => "Aplikasi ini selalu dikunci saat waktu sholat.", "This app is always locked at prayer time.";
    SettingsStoreFailed => "Gagal menyimpan pengaturan. Coba lagi.", "Could not save the settings. Try again.";
    Minutes => "{} mnt", "{} min";
    LeadHeader => "Mulai kunci sebelum sholat", "Start the lock before prayer";
    UzurMode => "Mode uzur", "Uzur mode";
    UzurHelp => "Jeda kunci sementara saat berhalangan.", "Pauses the lock while you are excused from prayer.";
    Decrease => "Kurangi", "Decrease";
    Increase => "Tambah", "Increase";
    LanguageHeader => "Bahasa / Language", "Bahasa / Language";
    LanguageSystem => "Ikuti sistem", "Follow system";
    LanguageId => "Bahasa Indonesia", "Bahasa Indonesia";
    LanguageEn => "English", "English";
    // History.
    NoHistory => "Belum ada riwayat", "No history yet";
    HistoryLoadFailed => "Gagal memuat riwayat.", "Could not load the history.";
    HistoryEmptyBody => "Riwayat terisi setelah waktu sholat pertama lewat.", "History fills in once the first prayer time has passed.";
    NotRecorded => "tidak tercatat", "not recorded";
    WithPhoto => "ada foto", "with photo";
    WithPrayer => "Dengan {}", "With {}";
    OnTime => "Tepat waktu", "On time";
    Jamak => "Jamak", "Jamak";
    Uzur => "Uzur", "Uzur";
    Missed => "Terlewat", "Missed";
    NotYet => "Belum", "Not yet";
    Monday => "Senin", "Monday";
    Tuesday => "Selasa", "Tuesday";
    Wednesday => "Rabu", "Wednesday";
    Thursday => "Kamis", "Thursday";
    Friday => "Jumat", "Friday";
    Saturday => "Sabtu", "Saturday";
    Sunday => "Minggu", "Sunday";
    January => "Januari", "January";
    February => "Februari", "February";
    March => "Maret", "March";
    April => "April", "April";
    May => "Mei", "May";
    June => "Juni", "June";
    July => "Juli", "July";
    August => "Agustus", "August";
    September => "September", "September";
    October => "Oktober", "October";
    November => "November", "November";
    December => "Desember", "December";
    // Permissions (rows, setup screens, Device Admin).
    Done => "Sudah aktif", "Turned on";
    PermsRequired => "Wajib", "Required";
    PermsRecommended => "Disarankan", "Recommended";
    AllPermissionsDone => "Semua izin sudah diatur.", "All permissions are set.";
    A11ySummary => "Agar aplikasi yang kamu kunci bisa ditutup saat waktu sholat.", "So the apps you lock can be closed at prayer time.";
    PopupSummary => "Agar layar kunci bisa muncul di HP Xiaomi.", "So the lock screen can appear on Xiaomi phones.";
    LocSummary => "Agar jadwal sesuai kota/kabupatenmu.", "So the schedule matches your city.";
    BgSummary => "Agar jadwal ikut berganti saat bepergian.", "So the schedule follows you when you travel.";
    BatterySummary => "Agar kunci tidak berhenti diam-diam.", "So the lock does not quietly stop.";
    ExactSummary => "Agar notifikasi berganti tepat waktu.", "So the notification changes on time.";
    AdminSummary => "Opsional: mempersulit uninstall.", "Optional: makes uninstalling harder.";
    OpenAppInfo => "Buka Info aplikasi", "Open App info";
    Continue => "Lanjutkan", "Continue";
    // Setup screens (Figma 01–04).
    WelcomeOverline => "Lebih hadir, lebih tenang", "More present, more at peace";
    WelcomeHero => "Sisihkan waktu.\nHadir untuk sholat.", "Set time aside.\nBe present for prayer.";
    WelcomeBody => "Pengingat yang membantumu berhenti sejenak dari layar.", "A reminder that helps you pause from the screen.";
    WelcomePoint1 => "01  /  Ikuti jadwal di tempatmu", "01  /  Follow the times where you are";
    WelcomePoint1Body => "Jadwal kota otomatis, tetap tersedia offline.", "Your city's schedule, automatic and offline too.";
    WelcomePoint2 => "02  /  Jeda aplikasi yang mengganggu", "02  /  Pause distracting apps";
    // Default lock lead minutes.
    WelcomePoint2Body => "Kunci dimulai {} menit sebelum sholat.", "The lock starts {} minutes before prayer.";
    WelcomePoint3 => "03  /  Kembali dengan tenang", "03  /  Come back calmly";
    WelcomePoint3Body => "Ambil foto langsung setelah sholat.", "Take a photo right after praying.";
    WelcomeStart => "Mulai menyiapkan", "Start setting up";
    WelcomeFootnote => "Tanpa akun · Foto hanya di perangkatmu", "No account · Photos stay on your device";
    SetupStep => "Mulai · {} dari {}", "Setup · {} of {}";
    DisclosureHeadline => "Kamu tetap memegang kendali.", "You stay in control.";
    // The three parts of A11yBody (the prominent disclosure), shown as paragraphs.
    DisclosureUse => "Pray1st memakai layanan Aksesibilitas hanya untuk satu hal: mengetahui aplikasi dan jendela mana yang sedang tampil di layar (termasuk jendela mengambang dan layar terpisah), supaya aplikasi yang kamu kunci bisa ditutup saat waktu sholat.",
        "Pray1st uses the Accessibility service for one thing only: knowing which app and window is on screen (including floating windows and split screen), so the apps you lock can be closed at prayer time.";
    DisclosureNoRead => "Aplikasi ini tidak membaca isi layar, ketikan, atau pesanmu, dan data aksesibilitas tidak dikirim ke mana pun.",
        "This app does not read your screen content, typing or messages, and accessibility data is sent nowhere.";
    DisclosureRestricted => "Jika saklarnya abu-abu (Android 13 ke atas): buka Info aplikasi › menu titik tiga di pojok kanan atas › Izinkan setelan terbatas, lalu kembali ke sini.",
        "If the switch is greyed out (Android 13 and later): open App info › three-dot menu at the top right › Allow restricted settings, then come back here.";
    DisclosureScopeTitle => "Khusus layanan Aksesibilitas", "About the Accessibility service";
    DisclosureScopeBody => "Permintaan jadwal memakai koordinat kasar. Foto bukti tidak pernah dikirim.", "Schedule requests use rough coordinates. Proof photos are never sent.";
    SkipForNow => "Lewati dulu", "Skip for now";
    ExtraTitle => "Tetap berjalan tenang", "Keep it running quietly";
    ExtraDone => "Buka jadwal sholat", "Open prayer times";
    ExtraFootnote => "Admin perangkat bisa diaktifkan nanti", "Device admin can be turned on later";
    A11yTitle => "Izin Aksesibilitas", "Accessibility permission";
    A11yBody => "Pray1st memakai layanan Aksesibilitas hanya untuk satu hal: mengetahui aplikasi dan jendela mana yang sedang tampil di layar (termasuk jendela mengambang dan layar terpisah), supaya aplikasi yang kamu kunci bisa ditutup saat waktu sholat. Aplikasi ini tidak membaca isi layar, ketikan, atau pesanmu, dan data aksesibilitas tidak dikirim ke mana pun. Jika saklarnya abu-abu (Android 13 ke atas): buka Info aplikasi › menu titik tiga di pojok kanan atas › Izinkan setelan terbatas, lalu kembali ke sini.",
        "Pray1st uses the Accessibility service for one thing only: knowing which app and window is on screen (including floating windows and split screen), so the apps you lock can be closed at prayer time. This app does not read your screen content, typing or messages, and accessibility data is sent nowhere. If the switch is greyed out (Android 13 and later): open App info › three-dot menu at the top right › Allow restricted settings, then come back here.";
    A11yButton => "Saya mengerti, buka Pengaturan Aksesibilitas", "I understand, open Accessibility settings";
    NotifTitle => "Notifikasi", "Notifications";
    NotifBody => "Untuk hitung mundur ke sholat dan ke mulai kunci.", "For the countdown to the prayer and to the lock start.";
    NotifButton => "Izinkan notifikasi", "Allow notifications";
    LocTitle => "Lokasi", "Location";
    LocBody => "Untuk memilih jadwal kota/kabupaten yang tepat. Lokasi tidak dikirim ke mana pun kecuali koordinat kasar ke layanan jadwal sholat.",
        "To pick the right city schedule. Your location is sent nowhere except rough coordinates to the prayer-time service.";
    LocButton => "Izinkan lokasi", "Allow location";
    BgTitle => "Lokasi sepanjang waktu", "Location all the time";
    BgBody => "Agar jadwal ikut berganti saat kamu bepergian walau aplikasi tidak dibuka. Pilih “Izinkan sepanjang waktu”.",
        "So the schedule follows you when you travel, even while the app is closed. Choose “Allow all the time”.";
    BgButton => "Buka pengaturan lokasi", "Open location settings";
    BatteryTitle => "Jangan dibatasi baterai", "No battery restriction";
    BatteryBody => "Beberapa HP mematikan aplikasi di latar. Tanpa ini, kunci bisa berhenti diam-diam.", "Some phones stop apps in the background. Without this, the lock can quietly stop working.";
    BatteryButton => "Izinkan berjalan di latar", "Allow running in the background";
    AdminTitle => "Persulit uninstall (opsional)", "Make uninstalling harder (optional)";
    AdminBody => "Admin perangkat hanya mempersulit uninstall: aplikasi tidak bisa dihapus sebelum admin dicabut di Pengaturan. Di luar waktu kunci kamu tetap bisa mencabutnya. Ini alat disiplin diri, bukan pengaman anti-bongkar.",
        "Device admin only makes uninstalling harder: the app cannot be removed until admin is revoked in Settings. Outside lock times you can still revoke it. This is a self-discipline tool, not tamper protection.";
    AdminButton => "Aktifkan admin perangkat", "Turn on device admin";
    AdminDisable => "Mencabut admin membuat aplikasi ini mudah dihapus. Yakin?", "Revoking admin makes this app easy to remove. Are you sure?";
    ExactTitle => "Alarm tepat waktu", "Exact alarms";
    ExactBody => "Izin alarm tepat sedang mati. Tanpa ini, notifikasi bisa terlambat berganti saat kunci mulai atau selesai. Penguncian aplikasi tetap berjalan.",
        "Exact alarms are off. Without them the notification may change late when a lock starts or ends. App locking keeps working.";
    ExactButton => "Izinkan alarm tepat", "Allow exact alarms";
    PopupTitle => "Tampil di atas aplikasi lain (Xiaomi)", "Show over other apps (Xiaomi)";
    PopupBody => "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Buka pengaturannya lalu izinkan pop-up di latar belakang.",
        "Xiaomi/Redmi/POCO phones (HyperOS/MIUI) hold back apps that open a screen from the background. Without the permission “Open new windows while running in the background” (Indonesian HyperOS: “Tampilkan jendela pop-up saat berjalan di latar belakang”), the lock screen cannot appear: a locked app is only sent to the home screen. Open its settings and allow pop-ups in the background.";
    PopupUnknownBody => "HP Xiaomi/Redmi/POCO (HyperOS/MIUI) menahan aplikasi yang membuka layar dari latar belakang. Tanpa izin “Tampilkan jendela pop-up saat berjalan di latar belakang” (HyperOS berbahasa Inggris: “Open new windows while running in the background”), layar kunci tidak bisa muncul: aplikasi yang terkunci hanya ditutup ke layar utama. Status izin ini tidak bisa dibaca di HP ini, jadi periksa sendiri bahwa pop-up di latar belakang sudah diizinkan.",
        "Xiaomi/Redmi/POCO phones (HyperOS/MIUI) hold back apps that open a screen from the background. Without the permission “Open new windows while running in the background” (Indonesian HyperOS: “Tampilkan jendela pop-up saat berjalan di latar belakang”), the lock screen cannot appear: a locked app is only sent to the home screen. This phone does not let the app read the permission, so check yourself that pop-ups in the background are allowed.";
    PopupButton => "Buka izin Xiaomi", "Open Xiaomi permission";
    PopupUnknownButton => "Periksa izin Xiaomi", "Check Xiaomi permission";
    // Desktop (plan 3). macOS location prompt (Info.plist / InfoPlist.strings carry a copy).
    DLocUsage => "Pray1st memakai lokasimu untuk memilih jadwal sholat kota/kabupaten.",
        "Pray1st uses your location to pick your city’s prayer schedule.";
    // Desktop screens (plan 3, "Salinan teks desktop").
    DMenu => "Menu utama", "Main menu";
    DTagline => "Lebih hadir, lebih tenang.", "More present, more at peace.";
    DFooter => "Pray1st · Desktop", "Pray1st · Desktop";
    DGuardBody => "Jeda yang membantu menjaga waktu sholat.", "A pause that helps you keep prayer time.";
    DScheduleSaved => "Jadwal tersimpan offline", "Schedule saved offline";
    DGuardLimited => "Penjaga terbatas", "Limited guard";
    DGuardLimitedBody => "Layar kunci menutup semua jendela saat waktu sholat.", "The lock screen covers every window at prayer time.";
    DLocalTime => "{} · Waktu setempat", "{} · Local time";
    DNoPlace => "Lokasi belum dipilih", "No location yet";
    DStartPlace => "Mulai pengingatmu", "Start your reminder";
    DIpShort => "Perkiraan dari alamat internet", "Estimated from internet address";
    DSubLockAfter => "Selesaikan sholat, lalu tekan “Saya sudah sholat”.", "Finish praying, then press “I have prayed”.";
    DPrayed => "Saya sudah sholat", "I have prayed";
    DPrayedCaption => "Hanya membuka kunci di perangkat ini", "Only unlocks this computer";
    DProofCard => "Bukti sholat", "Prayer proof";
    DProofCardBody => "Tombol bisa ditekan saat waktu masuk.", "The button works once the time has come.";
    DLockSubBefore => "Masuk {} · dalam {} menit", "Starts {} · in {} min";
    DLockSubAfter => "Masuk {} · {} menit lalu", "Started {} · {} min ago";
    DLockBeforeBody => "Aplikasi pilihanmu dijeda. Tombol bisa ditekan setelah waktunya tiba.", "Your chosen apps are paused. The button works once the time has come.";
    DLockAfterBody => "Tombol ini hanya membuka kunci di perangkat ini dan mencatat sholatmu di riwayat.", "This button only unlocks this computer and records your prayer in your history.";
    DProofNotOpen => "Waktu sholat belum masuk. Tombol bisa ditekan setelah waktunya tiba.", "Prayer time has not begun. The button works once the time has come.";
    DProofMoved => "Kunci sudah berganti ke sholat berikutnya. Tekan lagi setelah sholat itu.", "The lock moved on to the next prayer. Press again after that prayer.";
    DProofUnlocked => "Kunci dibuka di perangkat ini.", "This computer is unlocked.";
    DReturnTitle => "Kembali dengan tenang", "Return with peace";
    DReturnBody => "Aplikasi pilihanmu bisa digunakan lagi.", "Your chosen apps can be used again.";
    DReturnOnTime => "✓  {} tercatat tepat waktu", "✓  {} recorded on time";
    DReturnJamak => "✓  {} tercatat Jamak", "✓  {} recorded as jamak";
    DKeptLocal => "✓  Catatan tetap di perangkatmu", "✓  Records stay on your device";
    DReminderOverline => "Pengingat sholat · sekarang", "Prayer reminder · now";
    DPrepTitle => "Siapkan sholatmu", "Get ready to pray";
    DPrepBody => "Aplikasi pilihanmu dijeda sementara.", "Your chosen apps are paused for now.";
    DStep1Body => "Mulai {} · {} menit sebelum sholat", "From {} · {} min before prayer";
    DStep2 => "Waktu sholat masuk", "Prayer time begins";
    DStep3 => "Tekan “Saya sudah sholat”", "Press “I have prayed”";
    DColPrayer => "Waktu sholat", "Prayer";
    DColTime => "Masuk", "Starts";
    DColStatus => "Status", "Status";
    DColRecorded => "Tercatat", "Recorded";
    DScheduled => "Terjadwal", "Scheduled";
    DAllTimesIn => "Semua waktu dalam {}", "All times in {}";
    DFocusTitle => "Fokus tetap terjaga", "Focus stays protected";
    DFocusBody => "Aplikasi pilihanmu dijeda hingga kamu menekan “Saya sudah sholat”.", "Your chosen apps stay paused until you press “I have prayed”.";
    DReachableShort => "Akses penting tetap tersedia saat kunci aktif.", "Essential apps stay available while locked.";
    DChipWhatsApp => "WhatsApp", "WhatsApp";
    DChipPhone => "Telepon", "Phone";
    DChipContacts => "Kontak", "Contacts";
    DOpenableLine => "Tetap bisa dibuka: {}", "Can still be opened: {}";
    DOpenApp => "Buka {}", "Open {}";
    DManageRules => "Kelola aturan aplikasi", "Manage app rules";
    DOfflineSaved => "Jadwal hari ini tersimpan offline.", "Today’s schedule is saved offline.";
    DWelcomeTitle => "Selamat datang", "Welcome";
    DWelcomeSub => "Sisihkan waktu. Hadir untuk sholat.", "Set time aside. Be present for prayer.";
    DWelcome3Body => "Tekan “Saya sudah sholat” setelah sholat.", "Press “I have prayed” after praying.";
    DWelcomeFootnote => "Tanpa akun · Catatan hanya di perangkatmu", "No account · Records stay on your device";
    DPrivateTitle => "Ruang pribadi untuk kebiasaan baik", "A private space for good habits";
    DPrivateBody => "Catatan sholat tetap tersimpan di perangkat ini.", "Prayer records stay on this device.";
    DSetupSub => "Atur izin penting agar pengingat dan kunci dapat bekerja.", "Set up key permissions so reminders and the lock can work.";
    DSetupOverline => "Mulai · Siapkan perangkat", "Start · Set up this computer";
    DSetupHeader => "Izin penting", "Key permissions";
    DLocShort => "Untuk memilih jadwal kota/kabupaten yang tepat.", "To pick the right city schedule.";
    DOpenSystem => "Buka pengaturan sistem", "Open system settings";
    DGuardRow => "Penjaga kunci", "Lock guard";
    DGuardRowBody => "Jeda aplikasi pilihanmu saat waktu sholat.", "Pauses your chosen apps at prayer time.";
    DGuardRestart => "Mulai ulang penjaga", "Restart the guard";
    DLoginRow => "Jalan saat login", "Start at login";
    DLoginBody => "Pray1st mulai sendiri setiap kamu masuk ke komputer dan hidup lagi bila tertutup.", "Pray1st starts whenever you log in and comes back if it is closed.";
    DLoginButton => "Aktifkan jalan saat login", "Turn on start at login";
    DLoginOff => "Matikan jalan saat login", "Turn off start at login";
    DLoginDevBuild => "Jalan saat login hanya untuk aplikasi yang terpasang.", "Start at login only works for the installed app.";
    DDisclosureBody => "Penjaga hanya mengenali aplikasi yang sedang dibuka untuk menjeda aplikasi pilihanmu saat waktu sholat.", "The guard only notices which app is open, to pause your chosen apps at prayer time.";
    DDisclosureNoRead => "Tidak membaca isi layar, ketikan, atau pesanmu.", "It does not read your screen, typing or messages.";
    DNoSpecialPerm => "Tidak perlu izin Aksesibilitas atau Perekaman Layar.", "No Accessibility or Screen Recording permission needed.";
    DSetupTodo => "Lengkapi izin untuk melanjutkan", "Complete the permissions to continue";
    DSetupDone => "Semua siap", "All set";
    DSetupFooter => "Izin dapat dikelola kembali lewat Pengaturan.", "You can manage permissions again in Settings.";
    DManualOr => "Atau pilih wilayah secara manual", "Or choose your area manually";
    DCitySearch => "Cari kota / kabupaten", "Search city / regency";
    DLocPrivacyBody => "Koordinat kasar dipakai layanan jadwal sholat. Catatan tetap tersimpan di perangkat ini.", "Rough coordinates are used by the prayer schedule service. Records stay on this device.";
    DLocPrivacyNote => "Kota dan zona waktu akan ditampilkan sebelum pengingat dimulai.", "Your city and time zone are shown before reminders start.";
    DAfterLocTitle => "Setelah lokasi tersedia", "Once your location is known";
    DAfterLoc1 => "01  Jadwal hari ini muncul", "01  Today’s schedule appears";
    DAfterLoc2 => "02  Periksa waktu sholat", "02  Check the prayer times";
    DAfterLoc3 => "03  Mulai pengingatmu", "03  Start your reminder";
    DAfterLocNote => "Jadwal yang sudah tersimpan tetap bisa dipakai saat offline.", "Saved schedules still work offline.";
    DIpApprox => "Perkiraan dari alamat internet — pilih wilayah bila salah.", "Estimated from your internet address — choose your area if it is wrong.";
    DManualActive => "Wilayah dipilih manual: {}", "Area chosen manually: {}";
    DHistorySub => "Catatan pribadi · Lokal di perangkat ini.", "Private records · Local to this device.";
    DRangeTitle => "Rentang waktu", "Time range";
    DSummaryTitle => "Ringkasan hari ini", "Today’s summary";
    DNotYetTime => "Belum masuk waktu", "Not yet time";
    DJournalTitle => "Catatanmu, untukmu", "Your records, for you";
    DJournalBody => "Catatan sholat tersimpan di perangkat ini dan tidak dikirim ke mana pun.", "Prayer records are kept on this device and sent nowhere.";
    DJournalNote => "Bukti di komputer berupa tombol, tanpa foto.", "On a computer the proof is a button, with no photo.";
    DSettingsSub => "Sesuaikan pengingat dengan kebiasaanmu.", "Fit the reminder to your habits.";
    DOutsideLock => "Atur di luar waktu kunci", "Change outside lock times";
    DManageApps => "Kelola aplikasi", "Manage apps";
    DOpenUzur => "Buka mode uzur", "Open uzur mode";
    DPermsManage => "Kelola izin dan proses latar belakang.", "Manage permissions and background running.";
    DManagePerms => "Kelola izin perangkat", "Manage device permissions";
    DRulesSub => "Pilih aplikasi yang dijeda saat waktu sholat.", "Choose which apps pause at prayer time.";
    DRulesHeadline => "Saklar aktif = dikunci saat waktu sholat.", "Switch on = locked at prayer time.";
    DRulesFree => "Di luar waktu kunci, aplikasi tetap bebas.", "Outside lock times, apps stay free.";
    DOn => "Aktif", "On";
    DOff => "Nonaktif", "Off";
    DRulesSaved => "Perubahan aturan tersimpan di perangkat ini.", "Rule changes are saved on this device.";
    DSystemBody => "Desktop, menu sistem, Pengaturan Sistem, layar login, Kontak, dan Pray1st tidak pernah dikunci.", "The desktop, system menus, System Settings, the login screen, Contacts and Pray1st are never locked.";
    DSystemReach => "Komunikasi penting tetap tersedia selama waktu sholat.", "Essential communication stays available during prayer time.";
    DPolicyTitle => "Sesuai pilihanmu", "As you chose";
    DPolicyLocked => "{} dijeda saat kunci aktif.", "{} pause while the lock is on.";
    DPolicyFree => "{} tetap bisa digunakan.", "{} stay usable.";
    DPolicySettings => "Pengaturan Sistem tetap bisa dibuka saat waktu sholat.", "System Settings stays available at prayer time.";
    DPolicyOutside => "Aturan hanya dapat diubah di luar waktu kunci.", "Rules can only change outside lock times.";
    DAnd => "dan", "and";
    DMore => "{} lainnya", "{} more";
    DUzurSub => "Ruang untuk beristirahat, tanpa kehilangan ritme.", "Room to rest, without losing your rhythm.";
    DUzurOffOverline => "Mode uzur mati", "Uzur mode off";
    DUzurOn => "Nyalakan mode uzur", "Turn on uzur mode";
    DScheduleRuns => "Jadwal tetap berjalan", "The schedule keeps running";
    DBeforeTitle => "Sebelum melanjutkan", "Before you continue";
    DGuardOffBody => "Aplikasi pilihanmu tidak bisa dikunci. Mulai ulang penjaga kunci.", "Your chosen apps cannot be locked. Restart the lock guard.";
    DGuardOffNote => "Jadwal sholat dan catatanmu tetap tersedia.", "Your prayer schedule and records are still available.";
    DGuardNeeded => "Penjaga harus aktif agar penguncian bekerja.", "The guard must be running for locking to work.";
    DCheckGuard => "01  Periksa penjaga", "01  Check the guard";
    DCheckGuardBody => "Mulai ulang penjaga. Bila tetap mati, buka ulang Pray1st.", "Restart the guard. If it stays off, reopen Pray1st.";
    DLoginStep => "02  Jalan saat login", "02  Start at login";
    DLoginStepBody => "Agar penjaga hidup lagi setelah komputer menyala atau aplikasi tertutup.", "So the guard comes back after the computer starts or the app closes.";
    DTrayNext => "{}  {} — dalam {}", "{}  {} — in {}";
    DTrayLock => "Kunci mulai — dalam {}  ({} mnt sebelum)", "Lock starts — in {}  ({} min before)";
    DTrayLocked => "Kunci aktif — {} masuk {}", "Lock on — {} starts {}";
    DTrayEnds => "Berakhir {}", "Ends {}";
    DTrayOpen => "Buka Pray1st", "Open Pray1st";
    DTrayQuit => "Keluar", "Quit";
    DNotifSoonBody => "Ambil jeda sebelum waktu sholat.", "Take a pause before prayer time.";
    DNotifLockBody => "{} masuk {}. Tombol bisa ditekan saat waktu masuk.", "{} starts {}. The button works once the time has come.";
    DNotifPrayed => "Klik untuk menekan “Saya sudah sholat”", "Click to press “I have prayed”";
    DGuardCardBody => "Kunci tetap mengikuti jadwal hari ini meski tanpa koneksi internet.", "The lock follows today’s schedule, even without an internet connection.";
    DStayTitle => "Tetap ada, meski tanpa koneksi", "Still here, even offline";
    DStayBody => "Jadwal yang sudah tersedia disimpan di perangkatmu agar pengingat tidak terputus.", "Schedules already fetched are kept on your computer so reminders never stop.";
    DStayNote => "Catatan sholat juga tersimpan lokal. Tidak perlu menunggu koneksi untuk mencatat sholat.", "Prayer records are kept locally too. No need to wait for a connection to record a prayer.";
}

/// Kotlin-shown texts by key (`Native.text`): Device Admin texts, app name, channel name.
pub fn kotlin_text(loc: Loc, key: &str) -> Option<&'static str> {
    let k = match key {
        "device_admin" => K::AdminBody,
        "admin_disable" => K::AdminDisable,
        "app_name" => K::AppName,
        "channel" => K::NotificationChannel,
        _ => return None,
    };
    Some(loc.t(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;

    #[test]
    fn every_key_has_both_languages() {
        for &k in K::ALL {
            assert!(!Loc::ID.t(k).is_empty(), "{k:?} id");
            assert!(!Loc::EN.t(k).is_empty(), "{k:?} en");
            // Same placeholders in both languages.
            assert_eq!(
                Loc::ID.t(k).matches("{}").count(),
                Loc::EN.t(k).matches("{}").count(),
                "{k:?}"
            );
        }
    }

    #[test]
    fn prayer_names_both_languages() {
        assert_eq!(
            Prayer::ALL.map(|p| Loc::ID.prayer(p)),
            ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"]
        );
        assert_eq!(
            Prayer::ALL.map(|p| Loc::EN.prayer(p)),
            ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"]
        );
    }

    #[test]
    fn clock_follows_24_hour_flag() {
        let tz = chrono_tz::Asia::Jakarta;
        let h12 = |lang| Loc { lang, h24: false };
        assert_eq!(Loc::ID.clock(wib(1, 4, 6), tz), "04:06");
        assert_eq!(Loc::EN.clock(wib(1, 16, 5), tz), "16:05");
        assert_eq!(h12(Lang::En).clock(wib(1, 16, 5), tz), "4:05 PM");
        assert_eq!(h12(Lang::Id).clock(wib(1, 4, 6), tz), "4:06 AM");
        assert_eq!(h12(Lang::Id).clock(wib(1, 0, 30), tz), "12:30 AM");
        assert_eq!(h12(Lang::En).clock(wib(1, 12, 0), tz), "12:00 PM");
    }

    #[test]
    fn placeholders_fill_in_order() {
        assert_eq!(
            Loc::EN.f(K::LockSubAfter, &[&"11:45", &2]),
            "started 11:45 (2 min ago)"
        );
        assert_eq!(Loc::ID.f(K::Minutes, &[&10]), "10 mnt");
    }

    #[test]
    fn follow_system_resolves_from_device_language() {
        assert_eq!(system_lang("in"), Lang::Id);
        assert_eq!(system_lang("id"), Lang::Id);
        assert_eq!(system_lang("en"), Lang::En);
        assert_eq!(system_lang("de"), Lang::En);
        let h12 = |lang| Loc { lang, h24: false };
        assert_eq!(resolve(Language::System, Lang::Id, false), h12(Lang::Id));
        assert_eq!(resolve(Language::English, Lang::Id, false), h12(Lang::En));
        assert_eq!(resolve(Language::Indonesian, Lang::En, true), Loc::ID);
        // The global only ever gets 24-hour here: other tests read it in parallel.
        set_device("en", true);
        assert_eq!(device_loc(Language::System), Loc::EN);
        assert_eq!(device_loc(Language::Indonesian), Loc::ID);
    }

    /// Texts of the Figma design (docs/design/figma-implementation.md), both languages.
    #[test]
    fn figma_texts() {
        let both = |k| (Loc::ID.t(k), Loc::EN.t(k));
        assert_eq!(
            [
                K::LockHeader,
                K::PrayerTimeIn,
                K::EssentialsAllowed,
                K::UzurHelp,
                K::FixedAllowed,
                K::Decrease,
                K::Increase,
            ]
            .map(both),
            [
                ("Fokus untuk sholat", "Focus on prayer"),
                ("Waktu sholat sudah masuk", "The prayer time has begun"),
                (
                    "WhatsApp, Telepon, dan Kontak tetap boleh",
                    "WhatsApp, Phone and Contacts stay allowed"
                ),
                (
                    "Jeda kunci sementara saat berhalangan.",
                    "Pauses the lock while you are excused from prayer."
                ),
                ("Tetap boleh", "Stays allowed"),
                ("Kurangi", "Decrease"),
                ("Tambah", "Increase"),
            ]
        );
        assert_eq!(
            Loc::ID.f(K::WindowEnds, &[&"Dzuhur", &"15:10 WIB"]),
            "Jendela Dzuhur berakhir 15:10 WIB"
        );
        assert_eq!(Loc::EN.f(K::HistoryRange, &[&30]), "Last 30 days");
        assert_eq!(
            Loc::ID.f(K::LeadHelp, &[&120]),
            "Atur tiap sholat · Maksimal 120 menit"
        );
    }

    /// Uzur screen (Figma 15) and the history detail line, both languages.
    #[test]
    fn uzur_and_history_texts() {
        let both = |k| (Loc::ID.t(k), Loc::EN.t(k));
        assert_eq!(
            [
                K::UzurOverline,
                K::UzurChangesTitle,
                K::UzurChange1,
                K::UzurChange2,
                K::UzurChange3,
                K::UzurChangesNote,
                K::UzurOff,
                K::UzurOffNote,
            ]
            .map(both),
            [
                ("Ruang untuk beristirahat", "Room to rest"),
                ("Yang berubah selama uzur", "What changes during uzur"),
                ("Aplikasi tidak dikunci", "Apps are not locked"),
                (
                    "Riwayat ditandai Uzur saat jendela berakhir",
                    "History is marked Uzur when the window ends"
                ),
                (
                    "Countdown sholat tetap berjalan",
                    "The prayer countdown keeps running"
                ),
                (
                    "Mode uzur bisa dimatikan kapan saja. Mengaktifkannya hanya bisa di luar waktu kunci.",
                    "Uzur mode can be turned off at any time. Turning it on is only possible outside lock times."
                ),
                ("Matikan mode uzur", "Turn off uzur mode"),
                (
                    "Saat dimatikan, kunci dapat langsung aktif jika masih ada jendela sholat yang belum dibuka.",
                    "Once turned off, the lock can start right away if a prayer window is still open."
                ),
            ]
        );
        assert_eq!(Loc::ID.f(K::WithPrayer, &[&"Dzuhur"]), "Dengan Dzuhur");
        assert_eq!(Loc::EN.f(K::WithPrayer, &[&"Dhuhr"]), "With Dhuhr");
    }

    #[test]
    fn kotlin_texts() {
        assert_eq!(
            kotlin_text(Loc::ID, "admin_disable"),
            Some("Mencabut admin membuat aplikasi ini mudah dihapus. Yakin?")
        );
        assert_eq!(
            kotlin_text(Loc::EN, "admin_disable"),
            Some("Revoking admin makes this app easy to remove. Are you sure?")
        );
        assert_eq!(kotlin_text(Loc::EN, "channel"), Some("Pray1st"));
        assert_eq!(kotlin_text(Loc::ID, "channel"), Some("Pray1st"));
        assert_eq!(kotlin_text(Loc::EN, "app_name"), Some("Pray1st"));
        assert_eq!(kotlin_text(Loc::ID, "app_name"), Some("Pray1st"));
        assert_eq!(kotlin_text(Loc::ID, "location"), None);
    }
}
