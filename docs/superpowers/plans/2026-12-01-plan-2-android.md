# Rencana 2 — Aplikasi Android Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** APK Android (sideload) yang menampilkan jadwal + countdown, mengunci aplikasi pilihan pengguna saat jendela kunci lewat AccessibilityService, dan membuka kunci dengan foto langsung dari kamera — semua logika lewat `pray1st-core`.

**Architecture:** Satu proses Android. `crates/android-bridge` (cdylib `pray1st_android`) memegang satu `App` (berisi satu `Engine` di `Mutex`) di `static OnceLock`; UI Slint berjalan di `android.app.NativeActivity` lewat `android_main`; shim Kotlin tipis (Application, AccessibilityService, CaptureActivity, Foreground Service + alarm, receiver boot/waktu, lokasi, jaringan, Device Admin) hanya meneruskan kejadian ke JNI `Native.*` dan menjalankan aksi OS lewat `Shell.*`. Semua keputusan (kunci, teks UI, jadwal bangun, pesan galat) ada di modul Rust murni yang diuji di host; lem JNI/Slint dibuat setipis mungkin.

**Tech Stack:** Rust 1.100 (edition 2024), `pray1st-core` (Rencana 1), `slint =1.19.1` (feature `backend-android-activity-06`) + `slint-build =1.19.1`, `jni 0.21`, `android_logger 0.15`, `log 0.4`, `image 0.25` (jpeg), `toml 1`, `serde`, `chrono`/`chrono-tz`; Gradle 8.9 wrapper, AGP 8.5.2, Kotlin 2.0.21, JDK 17, `androidx.core:core:1.13.1` (hanya `FileProvider` + `ServiceCompat`), JUnit 4.13.2; cargo-ndk 4.1.2, NDK 30.0.16248370.

**Spec:** `docs/superpowers/specs/2026-12-01-pray1st-app-lock-design.md` (bagian Android: §2, §4, §5, §6.3–6.8, §8). Riwayat inti: `docs/superpowers/plans/2026-12-01-plan-1-core.md`. Hasil spike: `git show spike/android:spikes/android/REPORT.md` (kode spike: `git ls-tree -r --name-only spike/android spikes/android`).

## Global Constraints

- Platform: hanya Android di rencana ini. `minSdk 26`, `compileSdk 35`, `targetSdk 35`, `buildToolsVersion "35.0.0"`, `ndkVersion "30.0.16248370"`. Rilis 1 = APK sideload, bukan Play Store.
- `applicationId` / `namespace` = `id.pray1st.app` (sudah ada di `apps.always_allowed` core). Paket Kotlin sama. Label aplikasi: "Pray1st".
- Tata letak: `crates/core` (Rust murni; hanya perubahan aditif + test), `crates/android-bridge` (package `pray1st-android`, `[lib] name = "pray1st_android"`, `crate-type = ["cdylib"]`), `apps/android/` (proyek Gradle). Bridge masuk anggota workspace root.
- Satu proses (tanpa `android:process`), satu `App`/`Engine` per proses di `static APP: OnceLock<App>`, DB di `<filesDir>/prayer.db`. `PrayerApp.onCreate` (Kotlin `Application`) adalah satu-satunya pemanggil `Native.init`, jadi Engine ada sebelum Activity/Service/Receiver mana pun (termasuk setelah proses dibunuh dan dihidupkan ulang).
- Satu pintu build: `./gradlew assembleDebug|assembleRelease` di `apps/android`. Task Gradle `Exec` `cargoNdk` (dependsOn sebelum `preBuild`) menjalankan dari `crates/android-bridge`: `cargo ndk -t arm64-v8a -t x86_64 -P 26 -o <abs>/apps/android/app/src/main/jniLibs build --release`, dengan env `ANDROID_JAR=<sdk>/platforms/android-35/android.jar` (gotcha spike 1/2) dan `ANDROID_NDK_HOME` dari `android.ndkDirectory`. Daftar ABI dari properti Gradle `-Pabis=` (default `arm64-v8a,x86_64`); filter `ndk.abiFilters` mengikuti daftar yang sama.
- Pin `slint = "=1.19.1"` (feature `backend-android-activity-06`), `slint-build = "=1.19.1"`. `slint`, `jni`, `android_logger` hanya di `[target.'cfg(target_os = "android")'.dependencies]`; `build.rs` memanggil `slint_build::compile("ui/app.slint")` hanya bila `CARGO_CFG_TARGET_OS == "android"`. Kode Android ada di `src/android/` (`#[cfg(target_os = "android")]`), sisanya harus bisa `cargo test` di host.
- Profil release di `Cargo.toml` root: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"` (eksplisit; kalkulasi offline core memakai `catch_unwind`). Dilarang `panic = "abort"`.
- Setiap fungsi `extern "system"` JNI membungkus isinya dengan `std::panic::catch_unwind` (panic tidak boleh menyeberang ke JVM); nilai default saat panic disebut per fungsi. Mutex beracun dipulihkan dengan `into_inner()`.
- Penegakan: `isAppLocked` = `lock_decision(...)`: App belum ada → `false` (fail-open, karena tanpa Engine kita tidak bisa membedakan WA/launcher); `Err` dari Engine atau panic → `true` (fail-closed). Aplikasi `always_allowed` dan runtime-allowed sudah fail-open di core.
- Engine yang dipakai UI/penegak **tidak pernah** menunggu jaringan: HTTP ke Engine adalah `DeferredHttp` (Task 6) yang hanya menyajikan body yang sudah diambil thread latar; yang belum ada → `Err` seketika (Engine jatuh ke hitungan offline), lalu thread latar mengambil dan memanggil `refresh_schedules` lagi.
- Waktu "sekarang" di bridge selalu `app.now()` (`Clock`: `Utc::now()` + offset debug). Waktu ke Android (alarm, chronometer) dikonversi dengan `Clock::to_real`. Semua jam yang ditampilkan memakai `DaySchedule.tz` (zona wilayah), bukan zona perangkat.
- Foto: hanya `MediaStore.ACTION_IMAGE_CAPTURE` ke `<filesDir>/capture/pending.jpg` lewat `FileProvider` (authority `id.pray1st.app.files`); tidak pernah galeri; manifest **tidak** mendeklarasikan izin `CAMERA` (bila dideklarasikan dan belum diberi, intent kamera melempar `SecurityException`). Jurnal di `<filesDir>/journal/`; `android:allowBackup="false"`; foto tidak pernah dikirim ke mana pun.
- Tunable baru ada di `crates/android-bridge/config/android.toml` (di-embed `include_str!`, divalidasi semua angka > 0 saat load) — bukan literal di logika. Kotlin mendapat nilai yang ia perlukan lewat JNI (`Native.locationRequest()`), tidak menyalin angka.
- Teks UI dalam bahasa Indonesia yang polos dan mudah dibaca; string persis yang ditetapkan rencana ini ditulis dalam test.
- Log: Rust pakai tag `Pray1st` (android_logger, level Info), Kotlin pakai tag `Pray1stKt`. Baris log yang disebut di langkah verifikasi wajib persis.
- Di luar cakupan: akun, OTP email, QR, sinkron, backend (Rencana 4); desktop (Rencana 3); iOS. Tidak ada R8/minify (nama kelas JNI harus utuh).

### Lingkungan dan perintah perangkat (dipakai semua task)

```sh
export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH
export JAVA_HOME=/opt/homebrew/opt/openjdk@17
export ANDROID_HOME=$HOME/Library/Android/sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/30.0.16248370
export ANDROID_JAR=$ANDROID_HOME/platforms/android-35/android.jar
export PATH=$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/build-tools/35.0.0:$PATH
rustup target add aarch64-linux-android x86_64-linux-android   # sekali
PKG=id.pray1st.app
APK=apps/android/app/build/outputs/apk/debug/app-debug.apk
SHOTS=apps/android/build/shots && mkdir -p $SHOTS
```

- Emulator: `emulator -avd Pixel_4_API_31 -no-window -no-snapshot-save -no-audio &` lalu `adb wait-for-device && until [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done`. AVD ini arm64 API 31: ABI x86_64 dibangun tetapi tidak diuji; perilaku API 33+ (izin notifikasi, `USE_EXACT_ALARM`) dan API 34+ (tipe foreground service) **tidak** bisa diverifikasi di sini — setiap task menyebut apa yang diverifikasi di mana.
- Pasang + jalankan: `(cd apps/android && ./gradlew assembleDebug) && adb install -r $APK && adb shell am start -n $PKG/android.app.NativeActivity`
- Aksesibilitas: `adb shell settings put secure enabled_accessibility_services $PKG/$PKG.LockService && adb shell settings put secure accessibility_enabled 1`
- Hook debug (hanya build debug, Task 2): `adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456` (set lokasi Jakarta) dan `--es jump <lock|prelock|proof|end|reset|+N|-N>` (geser jam bridge).
- Log: `adb logcat -c` sebelum langkah, `adb logcat -d -s Pray1st:V Pray1stKt:V` sesudahnya. Layar: `adb exec-out screencap -p > $SHOTS/<nama>.png`. Aktivitas depan: `adb shell dumpsys activity activities | grep -E "mResumedActivity|ResumedActivity" | head -1`.

## Review Focus

1. **Launcher, keyboard (IME), SystemUI atau menu daya ikut terkunci** — pengguna terjebak (tidak bisa ke Home, tidak bisa mengetik di WA, tidak bisa mematikan HP). Yang diharapkan: paket-paket itu tidak pernah dikunci, bahkan saat store error, tetapi Pengaturan tetap terkunci walau muncul di daftar HOME (FallbackHome). (Test: Task 1 `runtime_allowed_*`, Task 4 `RuntimeAllowTest` + langkah perangkat Home/keyboard/tombol daya.)
2. **AccessibilityService dimatikan/dibunuh (penghemat baterai OEM, pengguna mematikan di luar jendela)** — penguncian diam-diam berhenti. Yang diharapkan: notifikasi menyatakan "Penjaga kunci mati" dan aplikasi menawarkan pengecualian baterai. (Test: Task 8 `notification_warns_when_guard_inactive` + langkah perangkat; Task 11 baris onboarding baterai.)
3. **Zona waktu/jam perangkat berubah saat terkunci** (mendarat di Makkah sebelum lokasi baru masuk, atau jam diubah manual). Yang diharapkan: status kunci tetap dihitung dari UTC + zona wilayah, jam di layar tetap jam wilayah, alarm dijadwal ulang. (Test: Task 5 `home_times_use_region_tz`, Task 8 `next_wake_*` + langkah `cmd alarm set-timezone`.)
4. **Aplikasi kamera tidak kembali** (pengguna pindah aplikasi, kamera crash, tombol ✓ tidak ditekan). Yang diharapkan: setelah masa grace kamera dikunci lagi, layar kunci menampilkan pesan dan tombol foto bisa dipakai ulang. (Test: Task 3 `capture_timeout_message_after_grace` + langkah perangkat.)
5. **Proses mati saat kamera di depan** (memori rendah). Yang diharapkan: hasil foto tetap diterima setelah proses hidup lagi, dan grace kamera tidak hilang sehingga kamera tidak diusir di tengah pemotretan. (Test: Task 3 `capture_marker_survives_restart` + langkah `kill` di perangkat.)

## Peta file

```
Cargo.toml                                   + member crates/android-bridge, [profile.release]
crates/core/src/engine.rs, lib.rs            + runtime allow-list, AppRule, settings() publik   (Task 1)
crates/core/tests/engine.rs                  + test Task 1
crates/android-bridge/
  Cargo.toml, build.rs, config/android.toml
  ui/app.slint (jendela + Screen)  ui/lock.slint  ui/home.slint  ui/settings.slint  ui/history.slint  ui/onboarding.slint
  src/lib.rs            deklarasi modul
  src/config.rs         AndroidConfig                                   (Task 2, ditambah 6/7/8/9/10)
  src/clock.rs          Clock, DebugJump, debug_target                  (Task 2)
  src/app.rs            App, APP, app(), lock_decision                  (Task 2, ditambah 3/6/8)
  src/testsupport.rs    #[cfg(test)] Engine/App Jakarta dari fixture core (Task 2)
  src/view.rs           format, Screen, lock/home/notifikasi, next_wake  (Task 3/5/8)
  src/proof.rs          kirim foto, jurnal, marker tangkapan             (Task 3)
  src/net.rs            DeferredHttp                                     (Task 6)
  src/settings_view.rs  baris pengaturan + aplikasi                      (Task 9)
  src/history.rs        baris riwayat                                    (Task 10)
  src/onboarding.rs     baris izin                                       (Task 11)
  src/android/mod.rs    logger, glue                                     (Task 2)
  src/android/exports.rs  semua fungsi JNI Java_id_pray1st_app_Native_*
  src/android/ui.rs     android_main, Timer, sambungan Slint
  src/android/shell.rs  panggilan Rust→Kotlin Shell.* via class loader Activity
apps/android/  (gradlew + wrapper disalin dari spike; settings/build.gradle.kts; gradle.properties; .gitignore)
  app/build.gradle.kts, app/src/main/AndroidManifest.xml, res/{values/strings.xml, xml/*, drawable/*}
  app/src/main/java/id/pray1st/app/
    PrayerApp.kt Native.kt Shell.kt LockService.kt RuntimeAllow.kt CaptureActivity.kt
    Net.kt Locator.kt PrayerService.kt Alarms.kt BootReceiver.kt AdminReceiver.kt
  app/src/debug/{AndroidManifest.xml, java/.../DebugReceiver.kt}
  app/src/test/java/id/pray1st/app/RuntimeAllowTest.kt
```

---

### Task 1: Core — runtime allow-list, aturan aplikasi, getter settings

**Files:**
- Modify: `crates/core/src/engine.rs` (field `runtime_allowed: Vec<String>`, `runtime_camera: Vec<String>` di `Engine`, diisi kosong di `new`; doc "Shell contract" ditambah dua setter baru), `crates/core/src/lib.rs` (re-export `AppRule`, `records::Settings`)
- Test: `crates/core/tests/engine.rs`, modul `tests` di `crates/core/src/engine.rs`

**Interfaces:**
- Produces:
  - `pub enum AppRule { AlwaysAllowed, NeverAllowed, UserChoice }` (derive `Debug, Clone, Copy, PartialEq, Eq`)
  - `Engine::app_rule(&self, app_id: &str) -> AppRule` — urutan: `cfg.apps.always_allowed` → `AlwaysAllowed`; `cfg.apps.never_allowed` → `NeverAllowed` (mengalahkan runtime); `runtime_allowed` → `AlwaysAllowed`; selain itu `UserChoice`. Tidak membaca store.
  - `Engine::set_runtime_allowed(&mut self, ids: Vec<String>)` — mengganti (bukan menambah) daftar; hanya di memori.
  - `Engine::set_runtime_camera_apps(&mut self, ids: Vec<String>)` — mengganti daftar; diperlakukan seperti `cfg.apps.camera_apps` untuk grace kamera saja.
  - `Engine::settings(&self) -> Result<Settings, StoreError>` — fungsi privat yang sudah ada dijadikan `pub` (perilaku R13 tetap).
  - `is_app_locked` dihitung ulang di atas `app_rule`: `AlwaysAllowed` → `Ok(false)` sebelum baca store; `NeverAllowed` mengabaikan daftar izin pengguna; kamera grace berlaku untuk `cfg.apps.camera_apps ∪ runtime_camera`.

- [ ] **Step 1: Tulis test gagal** di `crates/core/tests/engine.rs` (import `AppRule`):

```rust
#[test]
fn runtime_allowed_apps_never_lock() {
    let mut e = phone_engine_jakarta();
    let t = wib(1, 11, 50);
    assert!(e.is_app_locked("com.google.android.apps.nexuslauncher", t).unwrap());
    e.set_runtime_allowed(vec![
        "com.google.android.apps.nexuslauncher".into(),
        "com.google.android.inputmethod.latin".into(),
    ]);
    assert!(!e.is_app_locked("com.google.android.apps.nexuslauncher", t).unwrap());
    assert!(!e.is_app_locked("com.google.android.inputmethod.latin", t).unwrap());
    assert!(e.is_app_locked("com.instagram.android", t).unwrap());
    assert_eq!(e.app_rule("com.google.android.apps.nexuslauncher"), AppRule::AlwaysAllowed);
}

#[test]
fn runtime_allowed_cannot_open_never_allowed() {
    let mut e = phone_engine_jakarta();
    e.set_runtime_allowed(vec!["com.android.settings".into()]); // FallbackHome ada di paket Settings
    assert!(e.is_app_locked("com.android.settings", wib(1, 11, 50)).unwrap());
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
    assert!(!e.is_app_locked("com.vivo.camera", wib(1, 11, 51)).unwrap());
    assert!(e.is_app_locked("com.vivo.camera", wib(1, 11, 53)).unwrap());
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
```

Dan di `mod tests` `engine.rs` (butuh `exec_raw`):

```rust
#[test]
fn runtime_allowed_fail_open_on_store_error() {
    let mut e = phone();
    e.set_runtime_allowed(vec!["com.google.android.apps.nexuslauncher".into()]);
    e.store.exec_raw("INSERT INTO events VALUES ('2026-12-01','Subuh','d','Button',0,'garbage')");
    let t = wib(1, 11, 50);
    assert!(e.is_app_locked("com.instagram.android", t).is_err());
    assert!(!e.is_app_locked("com.google.android.apps.nexuslauncher", t).unwrap());
}
```

- [ ] **Step 2: Jalankan** `cargo test -p pray1st-core` → FAIL (method/tipe belum ada).
- [ ] **Step 3: Implementasi** sesuai Interfaces. `is_app_locked` memakai `app_rule` lebih dulu; sisanya (fase, grace, daftar izin) tidak berubah.
- [ ] **Step 4: Jalankan** `cargo test -p pray1st-core && cargo clippy -p pray1st-core --all-targets -- -D warnings` → PASS, bersih (semua test lama tetap lulus).
- [ ] **Step 5: Commit** `git add crates/core && git commit -m "feat(core): runtime allow-list, AppRule, settings publik untuk shell Android"`

---

### Task 2: Kerangka bridge + proyek Gradle + satu pintu build + hook debug

**Files:**
- Modify: `Cargo.toml` root (member `crates/android-bridge`; `[profile.release]` sesuai Global Constraints)
- Create: `crates/android-bridge/{Cargo.toml, build.rs, config/android.toml}`, `src/{lib.rs, config.rs, clock.rs, app.rs, testsupport.rs}`, `src/android/{mod.rs, exports.rs, ui.rs}`, `ui/app.slint`
- Create: `apps/android/{settings.gradle.kts, build.gradle.kts, gradle.properties, .gitignore}`, wrapper (`git show spike/android:spikes/android/gradlew > apps/android/gradlew` + `gradlew.bat`, `gradle/wrapper/gradle-wrapper.jar`, `gradle-wrapper.properties`; `chmod +x gradlew`), `app/build.gradle.kts`, `app/src/main/AndroidManifest.xml`, `res/values/strings.xml`, `res/drawable/ic_launcher.xml` (vector sederhana), `java/id/pray1st/app/{PrayerApp.kt, Native.kt}`, `app/src/debug/AndroidManifest.xml`, `app/src/debug/java/id/pray1st/app/DebugReceiver.kt`

**Interfaces:**
- Consumes: `Engine`, `Config`, `Store`, `DeviceIdentity { kind: Primary }`, `LockPhase`, `Snapshot`, `HttpGet` (core)
- Produces (Rust):
  - `config.rs`: `pub struct AndroidConfig { pub ui: UiConfig, pub debug: DebugConfig }`, `pub struct UiConfig { pub tick_ms: u64 }`, `pub struct DebugConfig { pub jump_margin_secs: i64 }`; `AndroidConfig::embedded() -> AndroidConfig`; `AndroidConfig::from_toml_str(s: &str) -> Result<AndroidConfig, pray1st_core::config::ConfigError>` (semua angka > 0). Isi awal `android.toml`: `[ui] tick_ms = 1000`, `[debug] jump_margin_secs = 30`.
  - `clock.rs`: `pub struct Clock` (offset ms di `AtomicI64`) dengan `new() -> Clock`, `now(&self) -> DateTime<Utc>`, `shift(&self, by: chrono::Duration)`, `reset(&self)`, `to_real(&self, t: DateTime<Utc>) -> DateTime<Utc>` (= `t − offset`); `pub enum DebugJump { By(chrono::Duration), Reset }`; `pub fn debug_target(snap: &Snapshot, now: DateTime<Utc>, cmd: &str, margin: chrono::Duration) -> Option<DebugJump>` — `lock` → `countdown.until_lock + margin`; `prelock` → `until_lock − margin`; `proof` → ke `prayer_start + margin` (fase `Locked`) atau `countdown.prayer_at + margin` (fase `Free`); `end` → `Locked.end + margin`; `reset` → `Reset`; `+N`/`-N` → N detik; selain itu/target tidak ada → `None`.
  - `app.rs`: `pub struct App { pub cfg: AndroidConfig, pub core_cfg: Config, pub files: PathBuf, pub clock: Clock, engine: Mutex<Engine> }`; `App::new(files: &Path, device_id: &str, http: Box<dyn HttpGet>, now: DateTime<Utc>) -> Result<App, StoreError>` (DB `files/prayer.db`, `Config::embedded()`); `App::engine(&self) -> MutexGuard<'_, Engine>` (tahan racun); `App::now(&self) -> DateTime<Utc>`; `pub static APP: OnceLock<App>`; `pub fn app() -> Option<&'static App>`; `pub fn lock_decision(r: Option<Result<bool, StoreError>>) -> bool` (`None`→false, `Some(Err)`→true, `Some(Ok(b))`→b).
  - `view.rs` belum ada; `Screen` didefinisikan di Task 3.
- Produces (JNI, `object Native` di `Native.kt`, `init { System.loadLibrary("pray1st_android") }`; simbol Rust `Java_id_pray1st_app_Native_<nama>`):
  - `external fun init(filesDir: String, deviceId: String)` — `android_logger` init, `APP.set(App::new(..., Box::new(OfflineHttp), clock now))` sekali; log `engine ready device=<id> region=<key|none>` atau `engine init failed: <err>`. Panic → log saja.
  - `external fun isAppLocked(pkg: String): Boolean` — `lock_decision(app().map(|a| a.engine().is_app_locked(&pkg, a.now())))`; log `isAppLocked(<pkg>) -> <bool>`; panic → `true`.
  - `external fun setLocation(lat: Double, lon: Double)` — log `location <lat>,<lon> -> changed <Region::key>` / `location <lat>,<lon> -> unchanged` / `location rejected: <err>`.
  - `external fun debugJump(cmd: String): String` — terapkan `debug_target` ke `app.clock`; log & kembalikan `debug jump=<cmd> offset=<detik>s now=<rfc3339>` (atau `debug jump=<cmd> ignored`).
  - Sementara (diganti Task 6): `struct OfflineHttp` di `android/mod.rs` yang selalu `Err` — sama seperti `NoHttp` spike.
- Produces (Kotlin): `PrayerApp : Application` (`onCreate`: `Native.init(filesDir.absolutePath, Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID))`); `DebugReceiver` (extra `loc` → `Native.setLocation`, extra `jump` → `Native.debugJump`; log hasilnya `Pray1stKt`).
- Produces (Slint `ui/app.slint`): `export enum Screen { home, lock, settings, history, onboarding }`; `export component AppWindow inherits Window { in property <Screen> screen; in property <string> status; }` — sementara hanya teks judul "Pray1st" + `status`.

- [ ] **Step 1: Test gagal (host)**

```rust
// config.rs
#[test] fn embedded_android_config_loads() { assert_eq!(AndroidConfig::embedded().ui.tick_ms, 1000); }
#[test] fn rejects_zero_tick() {
    let bad = include_str!("../config/android.toml").replace("tick_ms = 1000", "tick_ms = 0");
    assert!(AndroidConfig::from_toml_str(&bad).is_err());
}
// app.rs
#[test] fn lock_decision_fail_modes() {
    assert!(!lock_decision(None));
    assert!(lock_decision(Some(Err(StoreError::Corrupt("x".into())))));
    assert!(!lock_decision(Some(Ok(false))));
}
#[test] fn app_persists_engine_in_files_dir() {
    let dir = temp_dir("app_persists");
    let a = jakarta_app(&dir);                       // testsupport: App + set_location Jakarta @ wib(1,0,0)
    assert!(a.engine().is_app_locked("com.instagram.android", wib(1, 11, 50)).unwrap());
    drop(a);
    let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 50)).unwrap();
    assert!(b.engine().snapshot(wib(1, 11, 50)).unwrap().region.is_some());
}
// clock.rs
#[test] fn to_real_undoes_shift() {
    let c = Clock::new(); c.shift(chrono::Duration::minutes(10));
    let t = wib(1, 12, 0); assert_eq!(c.to_real(t), wib(1, 11, 50));
}
#[test] fn debug_targets_from_snapshot() {
    let mut e = phone_engine();                      // testsupport: Engine Jakarta in-memory
    let m = chrono::Duration::seconds(30);
    let mut by = |t, cmd| match debug_target(&e.snapshot(t).unwrap(), t, cmd, m) { Some(DebugJump::By(d)) => d.num_seconds(), other => panic!("{other:?}") };
    assert_eq!(by(wib(1, 11, 21), "lock"), 14 * 60 + 30);
    assert_eq!(by(wib(1, 11, 21), "prelock"), 13 * 60 + 30);
    assert_eq!(by(wib(1, 11, 40), "proof"), 5 * 60 + 30);
    assert_eq!(by(wib(1, 11, 50), "end"), 3 * 3600 + 20 * 60 + 30);
    assert_eq!(by(wib(1, 11, 50), "+90"), 90);
    let s = e.snapshot(wib(1, 11, 50)).unwrap();
    assert_eq!(debug_target(&s, wib(1, 11, 50), "reset", m), Some(DebugJump::Reset));
    assert_eq!(debug_target(&s, wib(1, 11, 50), "bogus", m), None);
    let s = e.snapshot(wib(1, 11, 40)).unwrap();               // terkunci, Dzuhur belum masuk
    assert_eq!(debug_target(&s, wib(1, 11, 40), "lock", m), None);
}
```

`testsupport.rs`: `phone_engine() -> Engine` (Store in-memory, `FakeHttp::with(MQ_URL, include_str!("../../core/tests/fixtures/myquran_1301_2026_12.json"))`, Primary `"phone"`, `set_location(-6.2088, 106.8456, wib(1,0,0))`), `jakarta_app(dir: &Path) -> App` (sama, lewat `App::new` + `engine().set_location`), `temp_dir(name: &str) -> PathBuf` (`std::env::temp_dir()/pray1st-android-<name>`, dihapus lalu dibuat ulang). Dev-dependency: `pray1st-core = { path = "../core", features = ["testutil"] }` (`wib`, `FakeHttp`, `textured_jpeg`, `black_jpeg`).

- [ ] **Step 2: Jalankan** `cargo test -p pray1st-android` → FAIL (modul belum ada).
- [ ] **Step 3: Implementasi modul host** (`config`, `clock`, `app`, `testsupport`) sesuai Interfaces → `cargo test -p pray1st-android` PASS; `cargo test --workspace` tetap PASS.
- [ ] **Step 4: Implementasi glue Android** — `android/exports.rs` (4 fungsi JNI di atas, tiap badan dalam `catch_unwind`), `android/ui.rs` (`#[unsafe(no_mangle)] fn android_main(app: slint::android::AndroidApp)`: `slint::android::init(app)`, `AppWindow::new()`, `slint::Timer` berulang tiap `cfg.ui.tick_ms` yang memasang `status = "<Free|Locked <Sholat>> | <Region::key|none>"` dari `snapshot`; App tidak ada → `status = "Gagal membuka data aplikasi"`). `snapshot` `Err` → log `snapshot failed: <err>`, tampilan lama dipertahankan.
- [ ] **Step 5: Proyek Gradle** — salin pola spike (AGP 8.5.2, Kotlin 2.0.21, JDK 17) dengan nilai Global Constraints; `gradle.properties` + `android.suppressUnsupportedCompileSdk=35`; task `cargoNdk` (Exec) seperti Global Constraints, `tasks.named("preBuild") { dependsOn(cargoNdk) }`. Manifest:

```xml
<application android:name=".PrayerApp" android:label="@string/app_name"
    android:icon="@drawable/ic_launcher" android:allowBackup="false" android:hasCode="true">
  <activity android:name="android.app.NativeActivity" android:exported="true"
      android:launchMode="singleTask"
      android:configChanges="orientation|screenSize|keyboardHidden">
    <meta-data android:name="android.app.lib_name" android:value="pray1st_android" />
    <intent-filter><action android:name="android.intent.action.MAIN" />
      <category android:name="android.intent.category.LAUNCHER" /></intent-filter>
  </activity>
</application>
```

Manifest debug menambah `<receiver android:name=".DebugReceiver" android:exported="true" />`. `.gitignore` app: `/app/src/main/jniLibs`, `/app/build`, `/build`, `/.gradle`, `/.kotlin`, `/local.properties`.

- [ ] **Step 6: Verifikasi perangkat**

```sh
(cd apps/android && ./gradlew assembleDebug) && adb install -r $APK
ls apps/android/app/src/main/jniLibs/{arm64-v8a,x86_64}/libpray1st_android.so   # dua-duanya ada
adb logcat -c && adb shell am start -n $PKG/android.app.NativeActivity
adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456
adb shell am broadcast -n $PKG/.DebugReceiver --es jump lock
adb logcat -d -s Pray1st:V Pray1stKt:V
adb exec-out screencap -p > $SHOTS/t2.png
```

Expected log berisi `engine ready device=` , `location -6.2088,106.8456 -> changed ID:1301` (atau `-> unchanged` bila sudah pernah), `debug jump=lock offset=`; `t2.png` menampilkan "Pray1st" dan status `Locked … | ID:1301` (dalam ≤1 detik setelah jump). Bila jendela berikutnya tidak punya `until_lock` (mis. sedang terkunci), log berisi `debug jump=lock ignored` — pakai `--es jump end` dulu.

- [ ] **Step 7: Commit** `git add Cargo.toml Cargo.lock crates/android-bridge apps/android && git commit -m "feat(android): kerangka bridge, proyek Gradle satu pintu build, hook debug"`

---

### Task 3: Layar kunci + bukti foto dari NativeActivity

**Files:**
- Create: `crates/android-bridge/src/{view.rs, proof.rs}`, `src/android/shell.rs`, `ui/lock.slint`, `apps/android/app/src/main/java/id/pray1st/app/{Shell.kt, CaptureActivity.kt}`, `res/xml/file_paths.xml`
- Modify: `app.rs`, `android/exports.rs`, `android/ui.rs`, `ui/app.slint`, `AndroidManifest.xml`, `app/build.gradle.kts` (`implementation("androidx.core:core:1.13.1")`)

**Interfaces:**
- Consumes: `Engine::{begin_photo_capture, submit_photo, snapshot}`, `UnlockError`, `LockPhase::Locked`, `App` (Task 2)
- Produces (Rust, `view.rs`):
  - `pub enum Screen { Home, Lock, Settings, History, Onboarding }`; `pub fn screen_for(phase: &LockPhase, requested: Screen) -> Screen` (`Locked` → `Lock`; `Free` + `Lock` diminta → `Home`; selain itu `requested`); `android/ui.rs` memetakan `view::Screen` ↔ enum Slint `Screen` (Task 2)
  - `pub enum BackAction { Consume, GoHome, Default }`; `pub fn back_action(s: Screen) -> BackAction` (`Lock`→`Consume`, `Home`→`Default` (Activity ditutup), lainnya→`GoHome`)
  - `pub fn prayer_name(p: Prayer) -> &'static str` ("Subuh"…"Isya"), `pub fn hhmm(t: DateTime<Utc>, tz: Tz) -> String`, `pub fn hms(d: chrono::Duration) -> String` ("00:05:00"; negatif → "00:00:00")
  - `pub struct LockView { pub title: String, pub subtitle: String, pub proof_enabled: bool, pub jamak_label: Option<String> }`; `pub fn lock_view(snap: &Snapshot, now: DateTime<Utc>) -> Option<LockView>` (`None` bila `Free`). Sebelum masuk: `subtitle = "masuk 11:45 — dalam 00:05:00"`; sesudah: `"masuk 11:45 (2 mnt lalu)"`; `jamak_label` `"Sekalian jamak Ashar"` (Dzuhur) / `"Sekalian jamak Isya"` (Maghrib), selain itu `None`.
- Produces (Rust, `proof.rs`):
  - `pub enum ProofOutcome { Accepted(PrayerKey), Rejected(String), Cancelled }`
  - `pub fn unlock_message(e: &UnlockError) -> &'static str` (teks persis di test)
  - `pub fn journal_paths(journal_dir: &Path, key: PrayerKey) -> (PathBuf, PathBuf)` → `<dir>/2026-12-01_Dzuhur.jpg`, `<dir>/2026-12-01_Dzuhur.thumb.jpg`
  - `pub fn submit(engine: &mut Engine, pending: &Path, jamak: bool, now: DateTime<Utc>, journal_dir: &Path, thumb_px: u32) -> Result<PrayerKey, String>` — baca file (tidak ada → `"Foto tidak ditemukan. Coba foto lagi."`); ambil `key` dari `snapshot` (`Locked`) sebelum `submit_photo`; `Err` → `unlock_message`; `Ok` → pindahkan file ke jurnal + tulis thumbnail (`image::imageops::thumbnail`, sisi terpanjang `thumb_px`, JPEG). Gagal menulis jurnal setelah bukti tercatat → log `journal save failed: <err>`, tetap `Ok` (bukti lebih penting dari arsip foto).
  - `pub fn write_marker(capture_dir: &Path, at: DateTime<Utc>) -> std::io::Result<()>` (file `capture/started`, isi RFC3339), `pub fn restore_marker(capture_dir: &Path, now: DateTime<Utc>, grace: chrono::Duration) -> Option<DateTime<Utc>>` (ada dan `now < at + grace` → `Some(at)`; basi → hapus, `None`), `pub fn clear_marker(capture_dir: &Path)`
  - `pub fn capture_timed_out(started: Option<DateTime<Utc>>, now: DateTime<Utc>, grace: chrono::Duration) -> bool`
- Produces (`App`, field baru `capture_started: Mutex<Option<DateTime<Utc>>>`, `outcome: Mutex<Option<ProofOutcome>>`):
  - `App::new` memanggil `restore_marker(files/capture, now, grace)` → bila `Some(at)`: `engine.begin_photo_capture(at)` dan `capture_started = Some(at)` (Review Focus 5)
  - `App::begin_capture(&self, now)` — `engine.begin_photo_capture(now)`, `write_marker`, `capture_started = Some(now)`, `outcome = None`; log `capture start`
  - `App::submit_photo(&self, pending: &Path, jamak: bool, now) -> Result<PrayerKey, String>` — `proof::submit`, lalu `clear_marker`, `capture_started = None`, simpan `outcome`; log `proof ok key=<date>/<Prayer> journal=<path>` atau `proof rejected: <pesan>`
  - `App::cancel_capture(&self)` — `outcome = Cancelled`, `clear_marker`, `capture_started = None`; log `capture cancelled`
  - `App::proof_message(&self, now) -> String` — `Accepted` → `"Alhamdulillah, tercatat tepat waktu."`, `Rejected(m)` → `m`, `Cancelled` → `"Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap."`, tidak ada outcome tetapi `capture_timed_out` → `"Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi."`, selain itu `""`
  - `android.toml` + `[ui] thumb_px = 160` (field `UiConfig::thumb_px: u32`); grace = `core_cfg.apps.photo_capture_grace_secs`
- Produces (JNI): `external fun submitPhoto(path: String, jamak: Boolean): String` (`""` bila diterima, selain itu pesan; panic → `"Gagal menyimpan bukti. Coba lagi."`), `external fun captureCancelled()`
- Produces (Rust→Kotlin, `shell.rs`): `pub fn call_shell(app: &AndroidApp, method: &str, sig: &str, args: &[JValue]) -> jni::errors::Result<JValueOwned>` — `JavaVM::from_raw(app.vm_as_ptr())`, attach, activity = `JObject::from_raw(app.activity_as_ptr())`, kelas dimuat lewat `activity.getClassLoader().loadClass("id.pray1st.app.Shell")` (**bukan** `FindClass`: di thread `android_main` FindClass memakai class loader sistem dan tidak menemukan kelas aplikasi), lalu `call_static_method` dengan activity sebagai argumen pertama. `pub fn start_capture(app: &AndroidApp, jamak: bool)` → `Shell.startCapture(Landroid/app/Activity;Z)V`.
- Produces (Kotlin): `object Shell { @JvmStatic fun startCapture(activity: Activity, jamak: Boolean) }` — `Intent(activity, CaptureActivity::class.java).putExtra("jamak", jamak).addFlags(FLAG_ACTIVITY_NEW_TASK or FLAG_ACTIVITY_CLEAR_TASK)`.
  `CaptureActivity : Activity` (manifest: `android:theme="@android:style/Theme.Translucent.NoTitleBar"`, `android:taskAffinity=""`, `android:excludeFromRecents="true"`, `exported="false"`): `onCreate` hanya bila `savedInstanceState == null` → hapus `capture/pending.jpg` lama, `FileProvider.getUriForFile(this, "$packageName.files", file)`, `ACTION_IMAGE_CAPTURE` + `EXTRA_OUTPUT` + flag grant read/write, `startActivityForResult`; tidak ada kamera → `Native.captureCancelled()`, `finish()`. `onActivityResult`: `RESULT_OK` dan file > 0 byte → di thread latar `Native.submitPhoto(path, intent.getBooleanExtra("jamak", false))`; selain itu `Native.captureCancelled()`; lalu `startActivity` NativeActivity (`setClassName(packageName, "android.app.NativeActivity")`, `FLAG_ACTIVITY_NEW_TASK`) dan `finish()`.
  Manifest: `<provider android:name="androidx.core.content.FileProvider" android:authorities="${applicationId}.files" android:exported="false" android:grantUriPermissions="true">` + meta `@xml/file_paths` (`<files-path name="capture" path="capture/" />` saja); `<queries><intent><action android:name="android.media.action.IMAGE_CAPTURE" /></intent></queries>`.
- Produces (Slint `ui/lock.slint`, di-import `app.slint`): `AppWindow` + `in property <string> lock-title, lock-subtitle, message, jamak-label; in property <bool> proof-enabled; in-out property <bool> jamak; callback take-photo(bool); callback back-pressed() -> bool;` Root dibungkus `FocusScope` (fokus saat `init`) yang meneruskan `Key.Back` ke `back-pressed()` dan `accept` bila hasilnya `true` (`Key.Back` dipetakan backend android Slint 1.19.1; event yang tidak di-accept → NativeActivity menutup diri). Layar kunci: judul besar, subjudul, tombol "Foto bukti sholat" (`enabled: proof-enabled`), `CheckBox` jamak hanya bila `jamak-label != ""`, teks `message`.

- [ ] **Step 1: Test gagal**

```rust
// view.rs
#[test] fn lock_view_before_prayer_time() {
    let mut e = phone_engine(); let t = wib(1, 11, 40);
    let v = lock_view(&e.snapshot(t).unwrap(), t).unwrap();
    assert_eq!(v.title, "Waktunya Dzuhur");
    assert_eq!(v.subtitle, "masuk 11:45 — dalam 00:05:00");
    assert!(!v.proof_enabled);
    assert_eq!(v.jamak_label.as_deref(), Some("Sekalian jamak Ashar"));
}
#[test] fn lock_view_after_prayer_time() {
    let mut e = phone_engine(); let t = wib(1, 11, 47);
    let v = lock_view(&e.snapshot(t).unwrap(), t).unwrap();
    assert_eq!(v.subtitle, "masuk 11:45 (2 mnt lalu)");
    assert!(v.proof_enabled);
}
#[test] fn jamak_only_on_dzuhur_or_maghrib() {
    let mut e = phone_engine(); let t = wib(1, 15, 15);              // Ashar aktif
    assert_eq!(lock_view(&e.snapshot(t).unwrap(), t).unwrap().jamak_label, None);
    let t = wib(1, 18, 5);                                            // Maghrib aktif
    assert_eq!(lock_view(&e.snapshot(t).unwrap(), t).unwrap().jamak_label.as_deref(), Some("Sekalian jamak Isya"));
}
#[test] fn free_has_no_lock_view_and_locked_forces_lock_screen() {
    let mut e = phone_engine();
    let free = e.snapshot(wib(1, 11, 0)).unwrap();
    assert!(lock_view(&free, wib(1, 11, 0)).is_none());
    assert_eq!(screen_for(&free.phase, Screen::Lock), Screen::Home);
    let locked = e.snapshot(wib(1, 11, 40)).unwrap();
    assert_eq!(screen_for(&locked.phase, Screen::Settings), Screen::Lock);
    assert_eq!(back_action(Screen::Lock), BackAction::Consume);
    assert_eq!(back_action(Screen::Home), BackAction::Default);
    assert_eq!(back_action(Screen::History), BackAction::GoHome);
}
// proof.rs
#[test] fn accepted_photo_goes_to_journal() {
    let dir = temp_dir("proof_ok"); let mut e = phone_engine();
    let pending = dir.join("pending.jpg"); std::fs::write(&pending, textured_jpeg()).unwrap();
    let key = submit(&mut e, &pending, false, wib(1, 11, 50), &dir.join("journal"), 160).unwrap();
    assert_eq!(key.prayer, Prayer::Dzuhur);
    let (photo, thumb) = journal_paths(&dir.join("journal"), key);
    assert!(photo.ends_with("2026-12-01_Dzuhur.jpg") && photo.exists() && !pending.exists());
    let t = image::open(&thumb).unwrap(); assert!(t.width().max(t.height()) <= 160);
}
#[test] fn dark_photo_rejected_and_not_journaled() {
    let dir = temp_dir("proof_dark"); let mut e = phone_engine();
    let pending = dir.join("pending.jpg"); std::fs::write(&pending, black_jpeg()).unwrap();
    let err = submit(&mut e, &pending, false, wib(1, 11, 50), &dir.join("journal"), 160).unwrap_err();
    assert_eq!(err, "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang.");
    assert!(!dir.join("journal").join("2026-12-01_Dzuhur.jpg").exists());
}
#[test] fn missing_photo_file() {
    let dir = temp_dir("proof_missing"); let mut e = phone_engine();
    assert_eq!(submit(&mut e, &dir.join("nope.jpg"), false, wib(1, 11, 50), &dir, 160).unwrap_err(),
               "Foto tidak ditemukan. Coba foto lagi.");
}
#[test] fn unlock_messages() {
    assert_eq!(unlock_message(&UnlockError::ProofNotOpen), "Waktu sholat belum masuk. Foto bisa diambil setelah waktunya tiba.");
    assert_eq!(unlock_message(&UnlockError::NotLocked), "Tidak ada kunci yang aktif.");
    assert_eq!(unlock_message(&UnlockError::JamakNotAllowed), "Jamak hanya bisa dari Dzuhur atau Maghrib.");
    assert_eq!(unlock_message(&UnlockError::WrongDevice), "Perangkat ini tidak bisa membuka kunci dengan foto.");
    assert_eq!(unlock_message(&UnlockError::Photo(PhotoError("x".into()))), "Foto tidak bisa dibaca. Coba foto lagi.");
    // UnlockError::Store(_) -> "Gagal menyimpan bukti. Coba lagi."
}
#[test] fn capture_timeout_message_after_grace() {           // Review Focus 4
    let dir = temp_dir("capture_timeout"); let a = jakarta_app(&dir);
    a.begin_capture(wib(1, 11, 50));
    assert_eq!(a.proof_message(wib(1, 11, 51)), "");
    assert_eq!(a.proof_message(wib(1, 11, 53)), "Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi.");
    a.cancel_capture();
    assert_eq!(a.proof_message(wib(1, 11, 53)), "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap.");
}
#[test] fn capture_marker_survives_restart() {               // Review Focus 5
    let dir = temp_dir("capture_restart");
    let a = jakarta_app(&dir); a.begin_capture(wib(1, 11, 50)); drop(a);
    let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 51)).unwrap();
    assert!(!b.engine().is_app_locked("com.android.camera2", wib(1, 11, 51)).unwrap());
    drop(b);
    let c = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 53)).unwrap(); // marker basi
    assert!(c.engine().is_app_locked("com.android.camera2", wib(1, 11, 53)).unwrap());
    assert!(!dir.join("capture").join("started").exists());
}
```

- [ ] **Step 2: Jalankan** `cargo test -p pray1st-android` → FAIL.
- [ ] **Step 3: Implementasi** `view.rs`, `proof.rs`, tambahan `App` → `cargo test -p pray1st-android` PASS.
- [ ] **Step 4: Implementasi glue** — `shell.rs`, JNI `submitPhoto`/`captureCancelled`, `ui.rs`: `Cell<Screen>` "diminta" (awal `Home`), tiap tick `screen_for` + `lock_view` + `proof_message` → properti; `take-photo(jamak)` → `app.begin_capture(now)` lalu `shell::start_capture`; `back-pressed` → `back_action` (`GoHome` mengubah layar diminta). Kotlin `Shell`, `CaptureActivity`, manifest, `file_paths.xml`.
- [ ] **Step 5: Verifikasi perangkat** (AVD punya `com.android.camera2` dengan kamera emulasi bertekstur)

```sh
(cd apps/android && ./gradlew assembleDebug) && adb install -r $APK && adb shell am start -n $PKG/android.app.NativeActivity
adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456
adb shell am broadcast -n $PKG/.DebugReceiver --es jump lock;  adb exec-out screencap -p > $SHOTS/t3-lock-closed.png
adb shell am broadcast -n $PKG/.DebugReceiver --es jump proof; adb exec-out screencap -p > $SHOTS/t3-lock-open.png
# ketuk "Foto bukti sholat" (koordinat dari screencap), lalu di kamera:
adb shell input keyevent KEYCODE_CAMERA
adb shell uiautomator dump /sdcard/ui.xml && adb shell cat /sdcard/ui.xml | grep -o 'done_button[^>]*bounds="[^"]*"'   # ketuk tengah bounds
adb logcat -d -s Pray1st:V Pray1stKt:V | grep -E "capture start|proof ok|proof rejected"
adb shell run-as $PKG ls files/journal
```

Expected: `t3-lock-closed.png` = "Waktunya <Sholat>", subjudul "masuk HH:MM — dalam …", tombol nonaktif; `t3-lock-open.png` = tombol aktif (+ centang jamak hanya untuk Dzuhur/Maghrib); log `capture start` lalu `proof ok key=<tanggal>/<Sholat> journal=…/files/journal/<tanggal>_<Sholat>.jpg`; `ls` menampilkan `.jpg` dan `.thumb.jpg`; layar kembali ke beranda (fase `Free`). `adb shell dumpsys package $PKG | grep -c android.permission.CAMERA` → `0`.

Kamera tidak kembali (Review Focus 4): jump `reset`, `loc`, `lock`, `proof` lagi; ketuk tombol foto; `adb shell input keyevent KEYCODE_HOME`; `--es jump +150`; buka aplikasi lagi → pesan "Kamera belum kembali. …"; tombol foto berfungsi lagi (log `capture start` baru).

Proses mati saat kamera (Review Focus 5): ulangi sampai kamera terbuka, lalu `adb shell run-as $PKG kill $(adb shell pidof $PKG)`; ambil foto + ✓ → log `engine ready` baru lalu `proof ok`. (Offset jam debug hilang saat proses mati; lakukan langkah ini di dalam jendela kunci sungguhan, atau terima `proof rejected: Tidak ada kunci yang aktif.` sebagai bukti alur hidup-ulang bekerja.)

- [ ] **Step 6: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): layar kunci dan bukti foto kamera dari NativeActivity"`

---

### Task 4: Penegakan — AccessibilityService + runtime allow-list

**Files:**
- Create: `apps/android/app/src/main/java/id/pray1st/app/{LockService.kt, RuntimeAllow.kt}`, `res/xml/accessibility_config.xml`, `app/src/test/java/id/pray1st/app/RuntimeAllowTest.kt`
- Modify: `android/exports.rs`, `AndroidManifest.xml`, `res/values/strings.xml`, `app/build.gradle.kts` (`testImplementation("junit:junit:4.13.2")`), `DebugReceiver.kt` (setelah jump/loc panggil `LockService.instance?.recheck()`)

**Interfaces:**
- Consumes: `Engine::{set_runtime_allowed, set_runtime_camera_apps}` (Task 1), `Native.isAppLocked` (Task 2)
- Produces (JNI): `external fun setRuntimeAllowed(pkgs: Array<String>)` (log `runtime allowed: <n> pkgs [<daftar>]`), `external fun setRuntimeCameraApps(pkgs: Array<String>)` (log `runtime camera: [<daftar>]`)
- Produces (Kotlin):
  - `object RuntimeAllow` — fungsi murni `fun allowList(ownPkg: String, homePkgs: List<String>, imePkgs: List<String>): Array<String>` (gabungan tanpa duplikat: `ownPkg`, `"com.android.systemui"`, `"android"` (menu daya/dialog sistem), semua launcher, semua IME) dan `fun overlays(imePkgs: List<String>): Set<String>` (IME + `"com.android.systemui"`); pembungkus Android `fun collect(ctx: Context): Array<String>` (`queryIntentActivities(Intent(ACTION_MAIN).addCategory(CATEGORY_HOME), 0)` — semua launcher, termasuk FallbackHome Settings yang tetap terkunci karena `never_allowed`; IME dari `InputMethodManager.enabledInputMethodList`), `fun cameras(ctx: Context): Array<String>` (`queryIntentActivities(Intent(MediaStore.ACTION_IMAGE_CAPTURE), 0)`), `fun push(ctx: Context)` (memanggil dua JNI di atas).
  - `class LockService : AccessibilityService` — `companion object { @Volatile var instance: LockService? }`; `onServiceConnected`: `instance = this`, `RuntimeAllow.push(this)`, log `Pray1stKt: guard connected`; `onAccessibilityEvent`: hanya `TYPE_WINDOW_STATE_CHANGED`, abaikan paket sendiri, `lastPkg = pkg` kecuali `pkg in overlays` (agar pemeriksaan ulang saat kunci mulai menilai aplikasi di bawah shade/keyboard), lalu `if (Native.isAppLocked(pkg)) showLockScreen(pkg)`; `fun recheck()` = `lastPkg?.let { if (Native.isAppLocked(it)) showLockScreen(it) }`; `showLockScreen(pkg)`: `startActivity(Intent().setClassName(packageName, "android.app.NativeActivity").addFlags(FLAG_ACTIVITY_NEW_TASK or FLAG_ACTIVITY_REORDER_TO_FRONT))` + log `lock: <pkg> -> lock screen`; exception → `performGlobalAction(GLOBAL_ACTION_HOME)` + log `lock: <pkg> -> HOME`; `onDestroy`/`onUnbind` → `instance = null`.
  - Manifest: service seperti spike (`BIND_ACCESSIBILITY_SERVICE`, meta `@xml/accessibility_config`: `typeWindowStateChanged`, `feedbackGeneric`, `notificationTimeout=100`, `canRetrieveWindowContent=false`, `description=@string/a11y_desc`); `<queries>` + `<intent><action MAIN/><category HOME/></intent>` + `<intent><action android:name="android.view.InputMethod" /></intent>`.
  - `strings.xml`: `a11y_desc` = "Mengunci aplikasi yang kamu pilih saat waktu sholat. Tidak membaca isi layar, ketikan, atau pesan."

- [ ] **Step 1: Test JVM gagal** (`RuntimeAllowTest.kt`)

```kotlin
@Test fun allowListHasSelfSystemUiPowerMenuLaunchersAndImes() {
    val l = RuntimeAllow.allowList("id.pray1st.app",
        listOf("com.google.android.apps.nexuslauncher", "com.android.settings"),
        listOf("com.google.android.inputmethod.latin"))
    assertTrue(l.containsAll(listOf("id.pray1st.app", "com.android.systemui", "android",
        "com.google.android.apps.nexuslauncher", "com.google.android.inputmethod.latin")))
}
@Test fun allowListHasNoDuplicates() {
    val l = RuntimeAllow.allowList("p", listOf("x", "x"), listOf("x"))
    assertEquals(l.size, l.toSet().size)
}
@Test fun overlaysAreImesAndSystemUi() {
    assertEquals(setOf("ime", "com.android.systemui"), RuntimeAllow.overlays(listOf("ime")))
}
```

- [ ] **Step 2: Jalankan** `(cd apps/android && ./gradlew :app:testDebugUnitTest)` → FAIL.
- [ ] **Step 3: Implementasi** `RuntimeAllow`, `LockService`, JNI, manifest → `./gradlew :app:testDebugUnitTest` PASS.
- [ ] **Step 4: Verifikasi perangkat**

```sh
(cd apps/android && ./gradlew assembleDebug) && adb install -r $APK
adb shell settings put secure enabled_accessibility_services $PKG/$PKG.LockService && adb shell settings put secure accessibility_enabled 1
adb shell am start -n $PKG/android.app.NativeActivity
adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456
adb shell am broadcast -n $PKG/.DebugReceiver --es jump lock
adb logcat -c
adb shell am start -a android.intent.action.VIEW -d https://example.com         # Chrome
adb shell dumpsys activity activities | grep -E "mResumedActivity|ResumedActivity" | head -1
adb shell am start -a android.settings.SETTINGS                                 # Pengaturan
adb shell input keyevent KEYCODE_HOME                                           # launcher
adb shell am start -a android.intent.action.DIAL                                # Telepon (selalu boleh)
adb shell input keyevent --longpress KEYCODE_POWER; adb shell input keyevent KEYCODE_BACK   # menu daya
adb logcat -d -s Pray1st:V Pray1stKt:V
```

Expected: log `runtime allowed: <n> pkgs [` memuat `com.google.android.apps.nexuslauncher`, `com.android.systemui`, `android`, dan IME dari `adb shell ime list -s`; `runtime camera: [` memuat `com.android.camera2`; `lock: com.android.chrome -> lock screen` dan `lock: com.android.settings -> lock screen`; aktivitas depan setelah Chrome = `id.pray1st.app/android.app.NativeActivity`; setelah HOME aktivitas depan = launcher dan **tidak ada** baris `lock: com.google.android.apps.nexuslauncher`; tidak ada `lock:` untuk dialer, `com.android.systemui`, `android`. Manual: di Telepon ketuk kolom cari → keyboard muncul, tidak ada layar kunci (screencap `$SHOTS/t4-ime.png`). Lalu `--es jump end` → buka Chrome lagi → tidak ada `lock:` baru. Grace kamera: jump `lock`+`proof`, ketuk foto → kamera tetap terbuka (tidak ada `lock: com.android.camera2`).

- [ ] **Step 5: Commit** `git add apps/android crates/android-bridge && git commit -m "feat(android): penegak AccessibilityService dengan runtime allow-list launcher/IME/SystemUI"`

---

### Task 5: Beranda, countdown, navigasi

**Files:**
- Create: `crates/android-bridge/ui/home.slint`
- Modify: `view.rs`, `android/ui.rs`, `ui/app.slint` (ganti placeholder `status`)

**Interfaces:**
- Consumes: `Snapshot`, `Countdown`, `Region`, `DaySchedule.source`, helper `view.rs` (Task 3)
- Produces:
  - `pub struct HomeView { pub region: String, pub source: String, pub times: Vec<(String, String, bool)>, pub next_line: String, pub lock_line: String, pub phase_line: String }` (`times` = (nama, "HH:MM", apakah sholat berikutnya))
  - `pub fn home_view(snap: &Snapshot, now: DateTime<Utc>) -> HomeView` — `region` = `kabkota.lokasi` atau `"<negara> (<tz>)"`; `source`: MyQuran → `"Kemenag (myquran)"`, Aladhan → `"Aladhan"`, Offline → `"Hitungan offline"`; `next_line` = `"Dzuhur 11:45 — dalam 00:24:00"`; `lock_line` = `"Kunci mulai — dalam 00:14:00 (10 mnt sebelum)"`, atau `"Tidak dikunci (uzur, jamak, atau sudah dibuktikan)"` bila `Free` dan `until_lock == None`, atau `""` bila sudah terkunci; `phase_line` = `"Tidak terkunci"` / `"Terkunci — Dzuhur"`. Tanpa wilayah: `region = "Menunggu lokasi…"`, `times` kosong, `next_line = "Izinkan lokasi agar jadwal muncul."`.
  - Slint: `export struct PrayerRow { name: string, time: string, next: bool }`; `AppWindow` + `in property <string> region, source, next-line, lock-line, phase-line; in property <[PrayerRow]> times; callback navigate(Screen);` (tombol ke halaman lain ditambahkan oleh Task 9–11).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn home_before_dzuhur() {
    let mut e = phone_engine(); let t = wib(1, 11, 21);
    let v = home_view(&e.snapshot(t).unwrap(), t);
    assert_eq!(v.region, "KOTA JAKARTA");
    assert_eq!(v.source, "Kemenag (myquran)");
    assert_eq!(v.next_line, "Dzuhur 11:45 — dalam 00:24:00");
    assert_eq!(v.lock_line, "Kunci mulai — dalam 00:14:00 (10 mnt sebelum)");
    assert_eq!(v.phase_line, "Tidak terkunci");
    assert_eq!(v.times[1], ("Dzuhur".into(), "11:45".into(), true));
}
#[test] fn home_while_locked() {
    let mut e = phone_engine(); let t = wib(1, 11, 40);
    let v = home_view(&e.snapshot(t).unwrap(), t);
    assert_eq!(v.phase_line, "Terkunci — Dzuhur");
    assert_eq!(v.lock_line, "");
}
#[test] fn home_uzur_says_no_lock() {
    let mut e = phone_engine(); e.set_uzur(true, wib(1, 9, 0)).unwrap();
    let t = wib(1, 11, 21);
    assert_eq!(home_view(&e.snapshot(t).unwrap(), t).lock_line, "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)");
}
#[test] fn home_times_use_region_tz() {                         // Review Focus 3
    let mut e = phone_engine_with_makkah();                     // testsupport: + fixture Aladhan, set_location Makkah
    let t = Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap();
    let v = home_view(&e.snapshot(t).unwrap(), t);
    assert_eq!(v.times[1].1, "12:10");                          // jam Riyadh, bukan WIB/UTC
    assert_eq!(v.source, "Aladhan");
}
#[test] fn home_without_location() {
    let mut e = Engine::new(Config::embedded(), Store::open_in_memory().unwrap(), Box::new(FakeHttp::empty()),
        DeviceIdentity { id: "phone".into(), kind: DeviceKind::Primary });
    let v = home_view(&e.snapshot(wib(1, 9, 0)).unwrap(), wib(1, 9, 0));
    assert_eq!(v.region, "Menunggu lokasi…");
    assert_eq!(v.next_line, "Izinkan lokasi agar jadwal muncul.");
}
```

`testsupport::phone_engine_with_makkah()` memakai `FakeHttp::with(MQ_URL, ..).and(AL_MAKKAH_URL, include_str!("../../core/tests/fixtures/aladhan_makkah_2026_12.json"))` dengan URL persis seperti `crates/core/tests/common/mod.rs`, lalu `set_location(21.4225, 39.8262, wib(1,6,0))` setelah Jakarta.

- [ ] **Step 2: Jalankan** → FAIL. **Step 3: Implementasi** `home_view` → PASS.
- [ ] **Step 4: Glue** — `home.slint` (wilayah, sumber, daftar 5 sholat dengan baris berikutnya ditebalkan, dua baris countdown, fase); `ui.rs` mengisi properti tiap tick.
- [ ] **Step 5: Verifikasi perangkat** — pasang, `loc` Jakarta, `jump reset`; `screencap $SHOTS/t5-home.png` → "KOTA JAKARTA", "Hitungan offline" (jaringan belum ada sampai Task 6), 5 jam sholat, countdown berubah antara dua screencap berjarak 2 detik. `--es jump lock` → layar kunci; `--es jump end` → beranda lagi. `adb shell input keyevent KEYCODE_BACK` di beranda → Activity tertutup (aktivitas depan = launcher).
- [ ] **Step 6: Commit** `git add crates/android-bridge && git commit -m "feat(android): beranda dengan jadwal, sumber, countdown, dan navigasi"`

---

### Task 6: Jaringan tanpa memblokir — `DeferredHttp`

**Files:**
- Create: `crates/android-bridge/src/net.rs`, `apps/android/app/src/main/java/id/pray1st/app/Net.kt`
- Modify: `config.rs` + `android.toml` (`[schedule] retry_failed_after_mins = 15` → `RefreshConfig { retry_failed_after_mins: i64 }` di field `AndroidConfig::schedule`), `app.rs`, `android/exports.rs` (ganti `OfflineHttp` dengan `DeferredHttp::spawn(Box::new(UreqHttp::new(core_cfg.schedule.http_timeout_secs)), ...)` dan simpan klon di `static NET: OnceLock<DeferredHttp>`), `PrayerApp.kt`, `AndroidManifest.xml` (`INTERNET`, `ACCESS_NETWORK_STATE`)

**Interfaces:**
- Consumes: `HttpGet`, `HttpError`, `UreqHttp` (core), `Engine::refresh_schedules`
- Produces:
  - `#[derive(Clone)] pub struct DeferredHttp` (isi `Arc<Mutex<..>>` + `Sender<String>`); `DeferredHttp::spawn(inner: Box<dyn HttpGet>, retry_after: std::time::Duration, on_batch: Box<dyn Fn() + Send>) -> DeferredHttp`; `reset_failures(&self)`; `clear_ready(&self)`; `impl HttpGet` — body siap → `Ok(body)`; URL gagal yang belum lewat `retry_after` → `Err` tanpa antre; selain itu antre sekali (set `pending`) dan `Err(HttpError("deferred"))`.
  - Thread pekerja: ambil URL dari channel, `inner.get`, catat `ready`/`failed(Instant)` dan log `fetch ok <url>` / `fetch failed <url>: <err>`; saat channel kosong panggil `on_batch()` sekali. Pekerja **tidak** memegang mutex state saat memanggil `inner.get` atau `on_batch` (on_batch mengunci Engine yang memanggil `get` lagi → deadlock bila dipegang).
  - `App::refresh_schedules(&self, now)` — `engine.refresh_schedules(now)`, log `schedules refreshed region=<key> source=<Source today>` (atau `refresh failed: <err>`).
  - `on_batch` produksi: `app().refresh_schedules(now)` lalu `NET.clear_ready()`.
  - JNI: `external fun onNetworkAvailable()` — `NET.reset_failures()` + `App::refresh_schedules`.
  - Kotlin `object Net { fun start(ctx: Context) }` — `ConnectivityManager.registerDefaultNetworkCallback` (sekali), `onAvailable` → `Native.onNetworkAvailable()` (callback di thread konektivitas, bukan main); dipanggil di `PrayerApp.onCreate`.

- [ ] **Step 1: Test gagal** (`net.rs`; `on_batch` mengirim ke `mpsc` yang ditunggu test dengan `recv_timeout(5s)`; fake penghitung membungkus `FakeHttp`)

```rust
#[test] fn first_get_defers_then_serves_body() {
    let (h, batches, _) = deferred(FakeHttp::with("u", "body"), Duration::from_secs(900));
    assert!(h.get("u").is_err());
    batches.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(h.get("u").unwrap(), "body");
}
#[test] fn failed_url_not_refetched_until_reset() {
    let (h, batches, count) = deferred(FakeHttp::empty(), Duration::from_secs(900));
    assert!(h.get("u").is_err()); batches.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(h.get("u").is_err()); assert_eq!(count.load(SeqCst), 1);
    h.reset_failures();
    assert!(h.get("u").is_err()); batches.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(count.load(SeqCst), 2);
}
#[test] fn duplicate_gets_fetch_once() {
    let (h, batches, count) = deferred(FakeHttp::with("u", "b"), Duration::from_secs(900));
    let _ = h.get("u"); let _ = h.get("u");
    batches.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(count.load(SeqCst), 1);
}
#[test] fn clear_ready_defers_again() {
    let (h, batches, _) = deferred(FakeHttp::with("u", "b"), Duration::from_secs(900));
    let _ = h.get("u"); batches.recv_timeout(Duration::from_secs(5)).unwrap();
    h.clear_ready(); assert!(h.get("u").is_err());
}
#[test] fn engine_never_waits_and_upgrades_after_fetch() {
    let (h, batches, _) = deferred(FakeHttp::with(MQ_URL, MYQURAN), Duration::from_secs(900));
    let device = DeviceIdentity { id: "phone".into(), kind: DeviceKind::Primary };
    let mut e = Engine::new(Config::embedded(), Store::open_in_memory().unwrap(), Box::new(h.clone()), device);
    e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
    assert_eq!(e.snapshot(wib(1, 9, 0)).unwrap().today.unwrap().source, Source::Offline);
    batches.recv_timeout(Duration::from_secs(5)).unwrap();
    e.refresh_schedules(wib(1, 9, 0)).unwrap();
    assert_eq!(e.snapshot(wib(1, 9, 0)).unwrap().today.unwrap().source, Source::MyQuran);
}
```

Helper test `deferred(inner: FakeHttp, retry: Duration) -> (DeferredHttp, mpsc::Receiver<()>, Arc<AtomicUsize>)` membungkus `inner` dengan penghitung panggilan `get` dan memasang `on_batch` yang mengirim `()`; `MQ_URL`/`MYQURAN` diekspor dari `testsupport`.

- [ ] **Step 2: Jalankan** → FAIL. **Step 3: Implementasi** → PASS.
- [ ] **Step 4: Glue + Kotlin** sesuai Interfaces.
- [ ] **Step 5: Verifikasi perangkat**

```sh
adb shell pm clear $PKG && adb install -r $APK && adb logcat -c
adb shell am start -n $PKG/android.app.NativeActivity
adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456
adb logcat -d -s Prayer:V | grep -E "fetch ok|fetch failed|schedules refreshed"
```

Expected: `fetch ok https://api.myquran.com/v2/sholat/jadwal/1301/<yyyy>/<mm>` lalu `schedules refreshed region=ID:1301 source=MyQuran`; beranda menampilkan "Kemenag (myquran)". Offline: `adb shell svc wifi disable && adb shell svc data disable && adb shell pm clear $PKG`, jalankan + `loc` → beranda tampil seketika dengan "Hitungan offline", log `fetch failed`; layar tetap responsif (countdown berjalan). `adb shell svc wifi enable` → dalam ±10 dtk log `schedules refreshed … source=MyQuran`, beranda berganti sumber tanpa dibuka ulang.

- [ ] **Step 6: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): ambil jadwal online di latar tanpa memblokir UI/penegak"`

---

### Task 7: Lokasi lewat `LocationManager`

**Files:**
- Create: `apps/android/app/src/main/java/id/pray1st/app/Locator.kt`
- Modify: `config.rs` + `android.toml` (`[location] min_interval_mins = 15` → `LocationTuning { min_interval_mins: i64 }`), `android/exports.rs`, `PrayerApp.kt`, `AndroidManifest.xml` (`ACCESS_COARSE_LOCATION`, `ACCESS_FINE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`)

**Interfaces:**
- Consumes: `Native.setLocation` (Task 2), `core_cfg.location.significant_change_km`
- Produces:
  - `pub fn location_request(core: &Config, a: &AndroidConfig) -> (i64, i64)` di `config.rs` — `(min_interval_mins × 60_000 ms, significant_change_km × 1000 m dibulatkan)`
  - JNI: `external fun locationRequest(): LongArray` → `[minTimeMs, minDistanceM]`
  - Kotlin `object Locator { fun start(ctx: Context) }` — idempoten (flag hanya diset bila pendaftaran berhasil); tanpa izin lokasi → keluar diam-diam; provider: `NETWORK_PROVIDER` bila aktif, selain itu `GPS_PROVIDER` (butuh FINE), ditambah `PASSIVE_PROVIDER`; `getLastKnownLocation` terbaru → `Native.setLocation`; `requestLocationUpdates(p, minTimeMs, minDistanceM.toFloat(), listener, Looper.getMainLooper())`; `SecurityException` ditangkap dan di-log. Dipanggil dari `PrayerApp.onCreate` dan dari `ActivityLifecycleCallbacks.onActivityResumed` (agar mulai segera setelah izin diberikan). Tanpa Google Play Services.

- [ ] **Step 1: Test gagal** — `#[test] fn location_request_from_config() { assert_eq!(location_request(&Config::embedded(), &AndroidConfig::embedded()), (15 * 60_000, 5_000)); }`
- [ ] **Step 2–3:** FAIL → implementasi → PASS; lalu Kotlin + manifest.
- [ ] **Step 4: Verifikasi perangkat**

```sh
adb shell pm clear $PKG && adb install -r $APK
for p in ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION ACCESS_BACKGROUND_LOCATION; do adb shell pm grant $PKG android.permission.$p; done
adb emu geo fix 106.8456 -6.2088            # urutan: bujur lintang
adb logcat -c && adb shell am start -n $PKG/android.app.NativeActivity
adb logcat -d -s Prayer:V | grep "location "
adb emu geo fix 39.8262 21.4225
adb shell am force-stop $PKG && adb shell am start -n $PKG/android.app.NativeActivity
adb logcat -d -s Prayer:V | grep "location "; adb exec-out screencap -p > $SHOTS/t7-makkah.png
```

Expected: `location -6.2088,106.8456 -> changed ID:1301` (atau `unchanged` bila sudah ter-set), lalu setelah pindah `location 21.4225,39.8262 -> changed SA:21.4,39.8`; `t7-makkah.png` menampilkan wilayah `SA (Asia/Riyadh)` dan jam Riyadh. Tanpa izin (`pm clear`, tidak di-grant): tidak ada crash, beranda "Menunggu lokasi…".

- [ ] **Step 5: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): lokasi perubahan signifikan lewat LocationManager"`

---

### Task 8: Foreground service, notifikasi countdown, alarm tepat, boot/waktu

**Keputusan:** Foreground service tipe `specialUse` hanya memegang notifikasi berjalan (dan menjaga proses hidup); countdown di notifikasi memakai chronometer bawaan (`setUsesChronometer(true)` + `setChronometerCountDown(true)` + `setWhen(target)`, API 24+) sehingga SystemUI yang berdetak — kita tidak memperbarui notifikasi tiap detik (boros baterai dan dibatasi sistem). Transisi (kunci mulai, waktu masuk, jendela habis, refresh jadwal per jam) dibangunkan oleh `AlarmManager.setExactAndAllowWhileIdle(RTC_WAKEUP)`: menembus Doze dan alarm tepat termasuk pengecualian start-FGS-dari-latar (API 31+). Izin: `SCHEDULE_EXACT_ALARM` (`maxSdkVersion="32"`, diberikan default di 31–32) + `USE_EXACT_ALARM` (33+, tidak bisa dicabut; boleh untuk APK sideload); bila `canScheduleExactAlarms()` false → `setAndAllowWhileIdle` + log. Tipe `specialUse` (bukan `dataSync` yang dibatasi 6 jam di API 35; `specialUse` tidak termasuk tipe yang dilarang start dari `BOOT_COMPLETED` di API 35). Membawa lock screen ke depan saat kunci mulai dilakukan oleh `LockService.recheck()` (layanan aksesibilitas yang terikat sistem boleh memulai Activity dari latar; receiver alarm tidak).

**Files:**
- Create: `apps/android/app/src/main/java/id/pray1st/app/{PrayerService.kt, Alarms.kt, BootReceiver.kt}`, `res/drawable/ic_stat.xml`
- Modify: `view.rs`, `app.rs`, `config.rs` + `android.toml` (`[schedule] refresh_interval_mins = 60` → `RefreshConfig::refresh_interval_mins: i64`), `android/exports.rs`, `PrayerApp.kt` (channel notifikasi `prayer` importance LOW "Pengingat sholat"; `ActivityLifecycleCallbacks.onActivityStarted` → `PrayerService.start`), `DebugReceiver.kt` (setelah jump → `PrayerService.start`), `AndroidManifest.xml`

**Interfaces:**
- Consumes: `Snapshot`, `Clock::to_real`, `App::refresh_schedules`, `LockService.instance?.recheck()`, `RuntimeAllow.push`
- Produces (Rust):
  - `pub struct NotificationView { pub title: String, pub text: String, pub countdown_to: Option<DateTime<Utc>> }`; `pub fn notification_view(snap: &Snapshot, now: DateTime<Utc>, guard_active: bool) -> NotificationView` — `Free`+`until_lock`: title `"Dzuhur 11:45"`, text `"Kunci mulai 11:35 (10 mnt sebelum)"`, countdown ke `lock_start`; `Free` tanpa `until_lock`: title `"Dzuhur 11:45"`, text `"Tidak dikunci (uzur, jamak, atau sudah dibuktikan)"`, countdown ke `prayer_at`; `Locked` belum masuk: `"Kunci aktif — Dzuhur 11:45"`, `"Foto bukti bisa diambil saat waktu masuk"`, countdown ke `prayer_start`; `Locked` sudah masuk: `"Waktunya Dzuhur"`, `"Ketuk untuk foto bukti sholat"`, `None`; tanpa wilayah: `"Menunggu lokasi"`, `"Izinkan lokasi agar jadwal muncul"`, `None`. `guard_active == false` → text diganti `"Penjaga kunci mati — buka aplikasi untuk mengaktifkan"`.
  - `pub fn next_wake(snap: &Snapshot, now: DateTime<Utc>, refresh_every: chrono::Duration) -> DateTime<Utc>` — minimum dari `lock_start` mendatang, `prayer_at`, `Locked.end`, `now + refresh_every`; selalu `> now`.
  - `App::refresh_if_due(&self, now) -> bool` (field `last_refresh: Mutex<Option<DateTime<Utc>>>`) → `refresh_schedules` dan `true` bila belum pernah / sudah ≥ `refresh_interval_mins`, selain itu `false`.
  - JNI: `external fun onAlarm()` (`refresh_if_due` + `snapshot` yang juga memfinalisasi riwayat), `external fun notificationLines(guardActive: Boolean): Array<String>` (`[title, text]`), `external fun countdownTargetMillis(): Long` (`to_real(countdown_to)` ms, −1 bila `None`), `external fun nextWakeMillis(): Long` (`to_real(next_wake)` ms). Panic → nilai aman (`["Pray1st",""]`, −1, sekarang+refresh).
- Produces (Kotlin):
  - `PrayerService : Service` — `companion fun start(ctx)` (`startForegroundService`, `try/catch` → log `fgs start blocked: <e>` + `Alarms.schedule(ctx, now+1000)`); `onStartCommand`: `ServiceCompat.startForeground(this, 1, notif, FOREGROUND_SERVICE_TYPE_SPECIAL_USE)` (tipe hanya diteruskan di API 34+ oleh ServiceCompat), `Native.onAlarm()`, `RuntimeAllow.push(this)`, bangun notifikasi dari `notificationLines(LockService.instance != null)` + `countdownTargetMillis()` (chronometer hanya bila ≥ 0; tap → PendingIntent `FLAG_IMMUTABLE` ke NativeActivity; `setOngoing(true)`, `setOnlyAlertOnce(true)`), `Alarms.schedule(this, Native.nextWakeMillis())`, `LockService.instance?.recheck()`; `START_STICKY`. Log `fgs started`.
  - `object Alarms { fun schedule(ctx: Context, atMillis: Long) }` — satu `PendingIntent` ke `AlarmReceiver` (diganti tiap jadwal ulang); log `alarm at <ISO-8601>`. `class AlarmReceiver : BroadcastReceiver` → `PrayerService.start`.
  - `BootReceiver` untuk `BOOT_COMPLETED`, `MY_PACKAGE_REPLACED`, `TIME_SET`, `TIMEZONE_CHANGED` → `PrayerService.start`; log `boot/time <action>`.
  - Manifest: izin `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SPECIAL_USE`, `POST_NOTIFICATIONS`, `RECEIVE_BOOT_COMPLETED`, `SCHEDULE_EXACT_ALARM` (`maxSdkVersion="32"`), `USE_EXACT_ALARM`; `<service android:name=".PrayerService" android:foregroundServiceType="specialUse" android:exported="false"><property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE" android:value="Countdown waktu sholat dan penjaga kunci aplikasi" /></service>`; `AlarmReceiver` dan `BootReceiver` `exported="false"`/`true` sesuai aksi sistem.

- [ ] **Step 1: Test gagal**

```rust
#[test] fn notification_before_lock() {
    let mut e = phone_engine(); let t = wib(1, 11, 21);
    let n = notification_view(&e.snapshot(t).unwrap(), t, true);
    assert_eq!((n.title.as_str(), n.text.as_str()), ("Dzuhur 11:45", "Kunci mulai 11:35 (10 mnt sebelum)"));
    assert_eq!(n.countdown_to, Some(wib(1, 11, 35)));
}
#[test] fn notification_locked_before_and_after_prayer() {
    let mut e = phone_engine();
    let n = notification_view(&e.snapshot(wib(1, 11, 40)).unwrap(), wib(1, 11, 40), true);
    assert_eq!(n.title, "Kunci aktif — Dzuhur 11:45"); assert_eq!(n.countdown_to, Some(wib(1, 11, 45)));
    let n = notification_view(&e.snapshot(wib(1, 11, 50)).unwrap(), wib(1, 11, 50), true);
    assert_eq!((n.title.as_str(), n.text.as_str()), ("Waktunya Dzuhur", "Ketuk untuk foto bukti sholat"));
    assert_eq!(n.countdown_to, None);
}
#[test] fn notification_warns_when_guard_inactive() {        // Review Focus 2
    let mut e = phone_engine(); let t = wib(1, 11, 21);
    assert_eq!(notification_view(&e.snapshot(t).unwrap(), t, false).text,
               "Penjaga kunci mati — buka aplikasi untuk mengaktifkan");
}
#[test] fn next_wake_points() {                               // Review Focus 3: semua titik absolut UTC
    let mut e = phone_engine(); let h = chrono::Duration::minutes(60);
    let w = |t| next_wake(&e.snapshot(t).unwrap(), t, h);
    assert_eq!(w(wib(1, 11, 21)), wib(1, 11, 35));   // kunci mulai
    assert_eq!(w(wib(1, 11, 40)), wib(1, 11, 45));   // waktu masuk
    assert_eq!(w(wib(1, 11, 50)), wib(1, 12, 50));   // refresh per jam lebih dulu dari akhir 15:10
    assert_eq!(w(wib(1, 23, 30)), wib(2, 0, 30));    // malam: refresh sebelum kunci Subuh 03:56
    assert!(w(wib(1, 11, 35)) > wib(1, 11, 35));
}
#[test] fn refresh_if_due_respects_interval() {
    let a = jakarta_app(&temp_dir("refresh_due")); let t = wib(1, 9, 0);
    assert!(a.refresh_if_due(t));
    assert!(!a.refresh_if_due(t + chrono::Duration::minutes(30)));
    assert!(a.refresh_if_due(t + chrono::Duration::minutes(60)));
}
```

- [ ] **Step 2: Jalankan** → FAIL. **Step 3: Implementasi** Rust → PASS; lalu Kotlin + manifest.
- [ ] **Step 4: Verifikasi perangkat (API 31)**

```sh
adb install -r $APK && adb shell am start -n $PKG/android.app.NativeActivity
adb shell am broadcast -n $PKG/.DebugReceiver --es loc -6.2088,106.8456
adb shell am broadcast -n $PKG/.DebugReceiver --es jump prelock
adb shell dumpsys activity services $PKG | grep -E "PrayerService|isForeground"
adb shell dumpsys notification --noredact | grep -A2 "android.title" | grep -B1 -A1 -i "dzuhur\|subuh\|ashar\|maghrib\|isya"
adb shell dumpsys alarm | grep -A3 $PKG
adb shell am start -a android.intent.action.VIEW -d https://example.com   # Chrome di depan
# tunggu ±40 dtk (margin 30 dtk) tanpa input
adb logcat -d -s Pray1st:V Pray1stKt:V | grep -E "alarm at|fgs started|lock: com.android.chrome"
```

Expected: `isForeground=true`; notifikasi berjudul `<Sholat> HH:MM` dengan teks `Kunci mulai HH:MM (10 mnt sebelum)`; `dumpsys alarm` memuat alarm `RTC_WAKEUP` milik `$PKG`; setelah ±30 dtk log `fgs started` (dari alarm) lalu `lock: com.android.chrome -> lock screen` dan judul notifikasi menjadi `Kunci aktif — …`.
Penjaga mati (Review Focus 2): `adb shell settings put secure enabled_accessibility_services ""` lalu `--es jump +1` → teks notifikasi `Penjaga kunci mati — buka aplikasi untuk mengaktifkan`; aktifkan lagi sesudahnya.
Zona waktu (Review Focus 3): saat terkunci, `adb shell cmd alarm set-timezone Asia/Riyadh` → log `boot/time android.intent.action.TIMEZONE_CHANGED` + `alarm at` baru; Chrome tetap dikunci; beranda tetap menampilkan jam Jakarta. Kembalikan dengan `set-timezone Asia/Jakarta`.
Boot: `adb reboot`, tunggu boot → log `boot/time android.intent.action.BOOT_COMPLETED`, `fgs started`, `isForeground=true`.
Tidak terverifikasi di AVD ini (catat di commit): izin `POST_NOTIFICATIONS` (33+), `USE_EXACT_ALARM` (33+), penegakan tipe FGS `specialUse` (34+) — wajib dicek di perangkat/emulator API 34–35 sebelum rilis (Task 12).

- [ ] **Step 5: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): foreground service, notifikasi countdown chronometer, alarm tepat, boot"`

---

### Task 9: Halaman pengaturan

**Files:**
- Create: `crates/android-bridge/src/settings_view.rs`, `ui/settings.slint`
- Modify: `config.rs` + `android.toml` (`[ui] lead_step_minutes = 5`), `android/ui.rs`, `android/shell.rs`, `Shell.kt`, `ui/home.slint` (tombol "Pengaturan"), `AndroidManifest.xml` (`<queries>` + `<intent><action MAIN/><category LAUNCHER/></intent>`)

**Interfaces:**
- Consumes: `Engine::{settings, app_rule, set_lead_minutes, set_uzur, set_app_allowed, store().allowed_apps()}`, `SettingsError`, `AppRule` (Task 1)
- Produces:
  - `pub enum AppState { AlwaysAllowed, NeverAllowed, Locked, Allowed }`; `pub struct AppRow { pub pkg: String, pub label: String, pub state: AppState, pub note: &'static str }`; `pub fn app_rows(engine: &Engine, installed: &[(String, String)], own_pkg: &str) -> Result<Vec<AppRow>, StoreError>` — urut label (tanpa beda huruf besar/kecil), paket sendiri disembunyikan; note: `"Selalu boleh"`, `"Selalu dikunci saat waktu sholat"`, `"Dikunci saat waktu sholat"`, `"Boleh dipakai"`.
  - `pub fn stepped(current: u32, delta: i32, step: u32) -> u32` (tidak di bawah 0; batas atas di-clamp core)
  - `pub fn settings_message(e: &SettingsError) -> &'static str` — `Locked` → `"Pengaturan tidak bisa diubah selama waktu kunci."`, `NotAllowed` → `"Aplikasi ini selalu dikunci saat waktu sholat."`, `Store` → `"Gagal menyimpan pengaturan. Coba lagi."`
  - Rust→Kotlin: `shell::installed_apps(app: &AndroidApp) -> Vec<(String, String)>` → `Shell.installedApps(Landroid/app/Activity;)[Ljava/lang/String;` (array berselang `pkg, label`; `queryIntentActivities(MAIN/LAUNCHER)`), dipanggil sekali tiap masuk halaman.
  - Slint: `export struct AppRowUi { pkg: string, label: string, note: string, toggle: bool, fixed: bool }`; `AppWindow` + `in property <[string]> lead-values; in property <bool> uzur, editable; in property <[AppRowUi]> apps; in property <string> settings-message; callback lead-step(int, int); callback set-uzur(bool); callback set-app-locked(string, bool);` — semua kontrol `enabled: editable` (Free), kecuali saklar uzur yang tetap bisa dimatikan saat terkunci; baris `fixed` tampil tanpa saklar aktif. Saat `Locked`, `screen_for` sudah memaksa layar kunci; `editable` tetap dihitung dari fase (jaga-jaga).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn app_rows_states_and_order() {
    let mut e = phone_engine();
    e.set_runtime_allowed(vec!["com.google.android.apps.nexuslauncher".into()]);
    e.set_app_allowed("com.google.android.apps.maps", true, wib(1, 9, 0)).unwrap();
    let installed = [("com.instagram.android", "Instagram"), ("com.whatsapp", "WhatsApp"),
        ("com.android.settings", "Setelan"), ("com.google.android.apps.maps", "maps"),
        ("com.google.android.apps.nexuslauncher", "Pixel Launcher"), ("id.pray1st.app", "Pray1st")]
        .map(|(p, l)| (p.to_string(), l.to_string()));
    let rows = app_rows(&e, &installed, "id.pray1st.app").unwrap();
    let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Instagram", "maps", "Pixel Launcher", "Setelan", "WhatsApp"]);
    assert_eq!(rows[0].state, AppState::Locked);       assert_eq!(rows[0].note, "Dikunci saat waktu sholat");
    assert_eq!(rows[1].state, AppState::Allowed);      assert_eq!(rows[1].note, "Boleh dipakai");
    assert_eq!(rows[2].state, AppState::AlwaysAllowed);assert_eq!(rows[2].note, "Selalu boleh");
    assert_eq!(rows[3].state, AppState::NeverAllowed); assert_eq!(rows[3].note, "Selalu dikunci saat waktu sholat");
}
#[test] fn stepped_never_negative() { assert_eq!(stepped(10, 1, 5), 15); assert_eq!(stepped(3, -1, 5), 0); }
#[test] fn settings_messages() {
    assert_eq!(settings_message(&SettingsError::Locked), "Pengaturan tidak bisa diubah selama waktu kunci.");
    assert_eq!(settings_message(&SettingsError::NotAllowed), "Aplikasi ini selalu dikunci saat waktu sholat.");
}
```

- [ ] **Step 2–3:** FAIL → implementasi → PASS; lalu Slint + glue + `Shell.installedApps`.
- [ ] **Step 4: Verifikasi perangkat** — `jump reset`, buka Pengaturan: `$SHOTS/t9-settings.png` menampilkan 5 baris menit (default 10) dengan −/+, saklar uzur, daftar aplikasi (WhatsApp/Telepon "Selalu boleh", Setelan "Selalu dikunci…", Chrome bersaklar). Matikan kunci Chrome → `--es jump lock` → buka Chrome → tidak ada `lock: com.android.chrome`. `+` pada Dzuhur dua kali → beranda `(20 mnt sebelum)` bila Dzuhur berikutnya. Saat terkunci layar kunci menutup pengaturan (tidak bisa diubah).
- [ ] **Step 5: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): pengaturan menit kunci, mode uzur, daftar aplikasi"`

---

### Task 10: Riwayat / jurnal

**Files:**
- Create: `crates/android-bridge/src/history.rs`, `ui/history.slint`
- Modify: `config.rs` + `android.toml` (`[ui] history_days = 30`), `android/ui.rs`, `ui/home.slint` (tombol "Riwayat")

**Interfaces:**
- Consumes: `Store::records_between`, `journal_paths` (Task 3), `Status`
- Produces:
  - `pub struct HistoryCell { pub prayer: &'static str, pub status: &'static str, pub thumb: Option<PathBuf> }`; `pub struct HistoryDay { pub date: String, pub cells: Vec<HistoryCell> }`
  - `pub fn history_rows(records: &[(PrayerKey, Status)], today: NaiveDate, days: u32, journal_dir: &Path) -> Vec<HistoryDay>` — terbaru dulu, 5 sel per hari urut sholat; status `"Tepat waktu"`, `"Jamak"`, `"Uzur"`, `"Terlewat"`, tanpa record `"Belum"`; `thumb` hanya bila file `.thumb.jpg` ada; tanggal `"Selasa, 1 Desember 2026"` (nama hari/bulan Indonesia).
  - `today` = tanggal lokal `now` di `snapshot.today.tz`; tanpa wilayah → halaman berisi "Belum ada riwayat".
  - Slint: `export struct HistoryCellUi { prayer: string, status: string, thumb: image, has-thumb: bool }`, `export struct HistoryDayUi { date: string, cells: [HistoryCellUi] }`; `AppWindow` + `in property <[HistoryDayUi]> history;` (thumbnail lewat `slint::Image::load_from_path`; model dibangun saat masuk halaman, bukan tiap tick).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn history_two_days_newest_first() {
    let dir = temp_dir("history");
    let d1 = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let subuh = PrayerKey { date: d1, prayer: Prayer::Subuh };
    let (_, thumb) = journal_paths(&dir, subuh);
    std::fs::create_dir_all(&dir).unwrap(); std::fs::write(&thumb, textured_jpeg()).unwrap();
    let recs = [(subuh, Status::TepatWaktu), (PrayerKey { date: d1, prayer: Prayer::Ashar }, Status::Terlewat)];
    let rows = history_rows(&recs, d1, 2, &dir);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
    assert_eq!(rows[1].date, "Senin, 30 November 2026");
    assert_eq!(rows[0].cells[0].status, "Tepat waktu"); assert_eq!(rows[0].cells[0].thumb.as_deref(), Some(thumb.as_path()));
    assert_eq!(rows[0].cells[1].status, "Belum");       assert!(rows[0].cells[1].thumb.is_none());
    assert_eq!(rows[0].cells[2].status, "Terlewat");
}
```

- [ ] **Step 2–3:** FAIL → implementasi → PASS; Slint + glue.
- [ ] **Step 4: Verifikasi perangkat** — setelah alur foto Task 3 + `--es jump end`: buka Riwayat → `$SHOTS/t10-history.png` menampilkan hari ini dengan sholat yang dibuktikan "Tepat waktu" + thumbnail, sholat yang lewat jendelanya "Terlewat" (finalisasi lewat `snapshot`), sisanya "Belum". Back → beranda.
- [ ] **Step 5: Commit** `git add crates/android-bridge && git commit -m "feat(android): riwayat sholat dengan thumbnail jurnal foto"`

---

### Task 11: Onboarding izin, pengungkapan Aksesibilitas, Device Admin

**Files:**
- Create: `crates/android-bridge/src/onboarding.rs`, `ui/onboarding.slint`, `apps/android/app/src/main/java/id/pray1st/app/AdminReceiver.kt`, `res/xml/device_admin.xml` (`<device-admin><uses-policies /></device-admin>` — tanpa kebijakan; aktif saja sudah mencegah uninstall)
- Modify: `android/ui.rs`, `android/shell.rs`, `Shell.kt`, `ui/home.slint` (banner "Izin belum lengkap — Atur" bila `needs_attention`), `AndroidManifest.xml` (`REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`; receiver `AdminReceiver` `android:permission="android.permission.BIND_DEVICE_ADMIN"` dengan meta `android.app.device_admin` dan intent-filter `DEVICE_ADMIN_ENABLED`)

**Interfaces:**
- Produces:
  - `pub const STEPS: [&str; 7] = ["accessibility", "notifications", "location", "background_location", "battery", "device_admin", "app_info"]` (kunci yang juga dipakai `Shell.request`); `pub struct StepRow { pub key: &'static str, pub title: &'static str, pub body: &'static str, pub done: bool, pub button: &'static str }`; `pub fn onboarding_rows(state: &[bool; 6]) -> Vec<StepRow>` (urut 6 izin pertama; `app_info` bukan baris sendiri, melainkan tombol kedua pada baris aksesibilitas); `pub fn needs_attention(state: &[bool; 6]) -> bool` (aksesibilitas atau lokasi belum).
  - Copy persis (baris aksesibilitas = pengungkapan menonjol, tampil **sebelum** pengguna dikirim ke Pengaturan):
    - title `"Izin Aksesibilitas"`, body: `"Pray1st memakai layanan Aksesibilitas hanya untuk satu hal: mengetahui aplikasi mana yang sedang dibuka, supaya aplikasi yang kamu kunci bisa ditutup saat waktu sholat. Aplikasi ini tidak membaca isi layar, ketikan, atau pesanmu, dan tidak mengirim apa pun ke internet. Jika saklarnya abu-abu (Android 13 ke atas): buka Info aplikasi › menu ⋮ › Izinkan setelan terbatas, lalu kembali ke sini."`, button `"Saya mengerti, buka Pengaturan Aksesibilitas"`
    - notifikasi: `"Notifikasi"` / `"Untuk hitung mundur ke sholat dan ke mulai kunci."` / `"Izinkan notifikasi"`
    - lokasi: `"Lokasi"` / `"Untuk memilih jadwal kota/kabupaten yang tepat. Lokasi tidak dikirim ke mana pun kecuali koordinat kasar ke layanan jadwal sholat."` / `"Izinkan lokasi"`
    - lokasi latar: `"Lokasi sepanjang waktu"` / `"Agar jadwal ikut berganti saat kamu bepergian walau aplikasi tidak dibuka. Pilih “Izinkan sepanjang waktu”."` / `"Buka pengaturan lokasi"`
    - baterai: `"Jangan dibatasi baterai"` / `"Beberapa HP mematikan aplikasi di latar. Tanpa ini, kunci bisa berhenti diam-diam."` / `"Izinkan berjalan di latar"`
    - admin: `"Persulit uninstall (opsional)"` / `"Admin perangkat hanya mempersulit uninstall: aplikasi tidak bisa dihapus sebelum admin dicabut di Pengaturan. Di luar waktu kunci kamu tetap bisa mencabutnya. Ini alat disiplin diri, bukan pengaman anti-bongkar."` / `"Aktifkan admin perangkat"`
  - Rust→Kotlin: `shell::permission_state(app) -> [bool; 6]` → `Shell.permissionState(Landroid/app/Activity;)[Z` (urut: aksesibilitas = `Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES` memuat `$packageName/${LockService::class.java.name}`; notifikasi = 33+ `POST_NOTIFICATIONS` granted, selain itu `areNotificationsEnabled()`; lokasi = COARSE granted; latar = 29+ `ACCESS_BACKGROUND_LOCATION` granted; baterai = `isIgnoringBatteryOptimizations`; admin = `isAdminActive(AdminReceiver)`), `shell::request(app, key: &str)` → `Shell.request(Landroid/app/Activity;Ljava/lang/String;)V` (`accessibility` → `ACTION_ACCESSIBILITY_SETTINGS`; `notifications` → `requestPermissions(POST_NOTIFICATIONS)` di 33+; `location` → `requestPermissions(FINE, COARSE)`; `background_location` → `requestPermissions(BACKGROUND)`; `battery` → `ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` + `package:` URI; `device_admin` → `ACTION_ADD_DEVICE_ADMIN` + `EXTRA_ADD_EXPLANATION` (= body admin); `app_info` → `ACTION_APPLICATION_DETAILS_SETTINGS`).
  - `AdminReceiver : DeviceAdminReceiver` — `onDisableRequested` mengembalikan `"Mencabut admin membuat aplikasi ini mudah dihapus. Yakin?"`.
  - Slint: `export struct StepUi { key: string, title: string, body: string, done: bool, button: string }`; `AppWindow` + `in property <[StepUi]> steps; in property <bool> needs-setup; callback request(string);` (state dibaca ulang tiap tick selama halaman terbuka — hasil dialog izin tidak perlu callback).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn rows_follow_state_and_disclosure_comes_first() {
    let rows = onboarding_rows(&[false, true, true, false, false, false]);
    assert_eq!(rows[0].key, "accessibility");
    assert!(rows[0].body.contains("tidak membaca isi layar"));
    assert_eq!(rows[0].button, "Saya mengerti, buka Pengaturan Aksesibilitas");
    assert!(!rows[0].done && rows[1].done && !rows[3].done);
}
#[test] fn attention_only_for_essentials() {
    assert!(needs_attention(&[false, true, true, true, true, true]));
    assert!(needs_attention(&[true, true, false, true, true, true]));
    assert!(!needs_attention(&[true, false, true, false, false, false]));
}
```

- [ ] **Step 2–3:** FAIL → implementasi → PASS; Slint + glue + Kotlin.
- [ ] **Step 4: Verifikasi perangkat** — `adb shell pm clear $PKG`, jalankan: beranda menampilkan banner; halaman izin menampilkan teks pengungkapan sebelum tombol (`$SHOTS/t11-disclosure.png`); tombol aksesibilitas membuka Pengaturan Aksesibilitas (aktivitas depan `com.android.settings/...`); tombol lokasi memunculkan dialog izin; tombol baterai memunculkan dialog sistem; tombol admin membuka layar "Aktifkan admin perangkat" berisi penjelasan; setelah diaktifkan `adb uninstall $PKG` gagal dengan `DELETE_FAILED_DEVICE_POLICY_MANAGER` (lalu cabut lewat Pengaturan › Keamanan › Aplikasi admin perangkat sebelum task berikut). Semua baris tercentang → banner hilang. Uji di API 31: dialog notifikasi tidak ada (izin selalu dianggap `areNotificationsEnabled`).
- [ ] **Step 5: Commit** `git add crates/android-bridge apps/android && git commit -m "feat(android): onboarding izin, pengungkapan aksesibilitas, device admin opsional"`

---

### Task 12: Build rilis + uji asap menyeluruh

**Keputusan:** APK rilis per-ABI (`splits.abi`, `isUniversalApk = false`); yang disebar = `arm64-v8a`. `packaging.jniLibs.useLegacyPackaging = true` agar `.so` (~20 MB) terkompresi di APK (ukuran unduh sideload lebih penting dari waktu mulai). Penandatanganan dari properti Gradle pengguna (`~/.gradle/gradle.properties`: `prayer.keystore`, `prayer.keystorePassword`, `prayer.keyAlias`, `prayer.keyPassword`); bila tidak ada, `assembleRelease` tetap jalan tetapi menghasilkan APK unsigned + peringatan. Keystore tidak pernah masuk repo. `isMinifyEnabled = false`.

**Files:**
- Modify: `apps/android/app/build.gradle.kts` (`signingConfigs`, `buildTypes.release`, `splits`, `packaging`, `versionCode = 1`, `versionName = "0.1.0"`)

- [ ] **Step 1: Siapkan keystore (sekali, oleh pengguna)** — `keytool -genkeypair -v -keystore ~/.prayerreminder/release.jks -alias prayer -keyalg RSA -keysize 4096 -validity 10000` dan isi empat properti di `~/.gradle/gradle.properties`.
  - *Catatan setelah ganti nama ke Pray1st:* keystore rilis yang sudah dibuat tidak diganti. Sertifikatnya tetap ber-CN "Pengingat Sholat" (CN tidak bisa diubah tanpa kunci baru, dan kunci baru memutus pembaruan APK yang sudah terpasang). Path `~/.prayerreminder/release.jks` dan kunci properti `prayer.keystore`, `prayer.keystorePassword`, `prayer.keyAlias`, `prayer.keyPassword` juga sengaja tetap berawalan lama karena tinggal di luar repo.
- [ ] **Step 2: Bangun** `(cd apps/android && ./gradlew assembleRelease)` → `app/build/outputs/apk/release/app-arm64-v8a-release.apk` dan `app-x86_64-release.apk`.
- [ ] **Step 3: Periksa**

```sh
apksigner verify --print-certs apps/android/app/build/outputs/apk/release/app-arm64-v8a-release.apk
unzip -l apps/android/app/build/outputs/apk/release/app-arm64-v8a-release.apk | grep "lib/"
ls -l apps/android/app/build/outputs/apk/release/
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
(cd apps/android && ./gradlew :app:testDebugUnitTest)
```

Expected: tanda tangan terverifikasi (bukan sertifikat debug); APK arm64 hanya berisi `lib/arm64-v8a/libpray1st_android.so`; catat ukuran di pesan commit (spike: 23,8 MB debug tanpa LTO) — bila APK arm64 > 20 MB, jalankan `cargo bloat` dan catat temuan, jangan ubah `panic`.
- [ ] **Step 4: Uji asap menyeluruh di emulator** (`adb uninstall $PKG` dulu — tanda tangan debug ≠ rilis; tanpa `DebugReceiver` di rilis, uji dilakukan pada waktu nyata): pasang APK rilis, onboarding semua izin (`pm grant` boleh untuk lokasi), `adb emu geo fix 106.8456 -6.2088`; pastikan: beranda + sumber "Kemenag (myquran)"; notifikasi FGS ada; `dumpsys alarm` punya alarm; bila sedang di dalam jendela kunci nyata: Chrome → layar kunci, Home/keyboard/Telepon bebas, foto bukti → "Alhamdulillah, tercatat tepat waktu.", riwayat menampilkan thumbnail. Bila di luar jendela: atur menit kunci sholat berikutnya agar kunci mulai ≤ 5 menit lagi lewat Pengaturan, lalu tunggu.
- [ ] **Step 5: Verifikasi API 34–35 (wajib sebelum distribusi, di luar AVD 31)** — di perangkat/emulator API 34+ (`sdkmanager "system-images;android-35;google_apis;arm64-v8a"` bila disetujui pengguna): FGS mulai tanpa `MissingForegroundServiceTypeException`, dialog `POST_NOTIFICATIONS` muncul dari onboarding, alarm tepat terjadwal (`USE_EXACT_ALARM`), toggle Aksesibilitas pada APK yang dipasang dari file manager memerlukan "Izinkan setelan terbatas" sesuai teks pengungkapan. Catat hasilnya di pesan commit.
- [ ] **Step 6: Commit** `git add apps/android && git commit -m "build(android): APK rilis per-ABI bertanda tangan, uji asap menyeluruh"`
