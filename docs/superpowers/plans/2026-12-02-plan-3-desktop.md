# Rencana 3 — Aplikasi Desktop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Aplikasi desktop Pray1st (`pray1st-desktop`) yang berdiri sendiri: jadwal + hitung mundur di jendela dan tray, mengunci aplikasi pilihan pengguna saat jendela kunci dengan menyembunyikan/meminimalkan aplikasi itu dan menampilkan layar kunci, lalu membuka kunci laptop dengan tombol "Saya sudah sholat" — macOS lengkap dan teruji di Mac ini, Windows dan Linux dari kode yang sama (dikompilasi, belum diuji).

**Architecture:** Satu proses pengguna biasa (tanpa hak admin). Logika tampilan yang sekarang ada di `crates/android-bridge` (katalog i18n, view model, riwayat, pengaturan, `DeferredHttp`, `Clock`) dan token/komponen Slint dipindah ke crate bersama baru `crates/ui` (`pray1st-ui`); Android me-re-export modul itu sehingga jalurnya tidak berubah. `crates/desktop` memegang satu `App` (satu `Engine` sebagai perangkat `Linked`) dan menjalankan event loop Slint di thread utama; semua keputusan (kunci, overlay, teks tray/notifikasi, urutan lokasi, isi berkas autostart) ada di modul Rust murni yang diuji di host, sedangkan panggilan OS ada di balik `trait Enforcer` dan fungsi per-OS (`macos.rs` / `windows.rs` / `linux.rs`, sisanya `fallback.rs`).

**Tech Stack:** Rust 1.100 (edition 2024), `pray1st-core`, `slint =1.19.1` (fitur bawaan + `unstable-winit-030`) + `slint-build =1.19.1`, `tray-icon` (+ `muda`), `dirs 6`, `serde`/`toml`/`serde_json`, `image` (png), `log`; macOS: `objc2 0.6`, `objc2-foundation 0.3`, `objc2-app-kit 0.3`, `objc2-core-location 0.3`, `objc2-user-notifications 0.3`, `block2 0.6`, `plist 1`; Windows: `windows` (Win32 + WinRT Geolocation), `notify-rust 4`; Linux: `x11rb 0.13`, `zbus 5` (blocking), `notify-rust 4`, `libc`. Versi di atas = batas bawah saat perencanaan; implementer memakai `cargo add` versi semver-kompatibel terbaru (tanpa dependensi git) dan versi `objc2*` harus satu mayor dengan yang dipakai winit di Slint 1.19.1 (`cargo tree -i objc2` hanya boleh menampilkan satu versi).

**Spec:** `docs/superpowers/specs/2026-12-01-pray1st-app-lock-design.md` (bagian laptop: §2.5, §4, §5 baris "Arah buka kunci", "Ketatnya kunci", "Lokasi laptop", "Bahasa", "Format jam"; §6.3 Laptop; §6.4 tabel penegak Windows/macOS/Linux; §6.5 tombol laptop; §6.6 tray; §8). Rencana sebelumnya: `docs/superpowers/plans/2026-12-01-plan-1-core.md`, `docs/superpowers/plans/2026-12-01-plan-2-android.md`. Desain: Figma `axhJO9QcVzuU2BUS3d13oN`, halaman `0:1`, frame desktop `21:2`, `23:2` … `23:576` (catatan di bagian "Catatan Figma desktop").

## Global Constraints

- Platform: macOS 13+ diimplementasi penuh dan diuji di Mac ini (Apple Silicon, macOS 27.2). Windows 10 1809+ dan Linux (X11; Wayland = tirai) dibangun dari kode yang sama; setiap commit/catatan menyebut "BELUM DIUJI di Windows/Linux" sampai diuji di mesin/VM sungguhan.
- Tata letak: `crates/ui` (package `pray1st-ui`, lib `pray1st_ui`), `crates/desktop` (package `pray1st-desktop`, lib `pray1st_desktop` + bin `pray1st-desktop`). Keduanya anggota workspace root. Bundle id / AUMID / nama berkas: `id.pray1st.desktop`; nama tampilan "Pray1st".
- Folder data per OS: `dirs::data_local_dir()` + `Pray1st` (macOS `~/Library/Application Support/Pray1st`, Windows `%LOCALAPPDATA%\Pray1st`, Linux `~/.local/share/Pray1st`); env `PRAY1ST_DATA_DIR` menggantinya (QA). Isi: `prayer.db`, `device-id`, `prefs.toml`, `pray1st.lock`, `inbox`, `logs/pray1st.log`.
- Pin `slint = "=1.19.1"`, `slint-build = "=1.19.1"`. Slint bersama dimuat lewat library path `@pray1st` → `crates/ui/slint` (`CompilerConfiguration::with_library_paths`) di kedua `build.rs`.
- Profil release root tetap: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`. Dilarang `panic = "abort"`.
- Setiap callback yang dipanggil OS (blok objc2, delegate, `WINEVENTPROC`, handler tray/menu) membungkus isinya dengan `std::panic::catch_unwind`; panic dicatat dan callback mengembalikan nilai netral. Mutex beracun dipulihkan dengan `into_inner()`.
- Tidak ada jaringan di bawah mutex `Engine`: HTTP Engine = `pray1st_ui::net::DeferredHttp`; geolokasi IP, pengambilan jadwal, dan panggilan OS yang bisa lambat (izin, notifikasi, enumerasi aplikasi) berjalan di thread latar atau di luar `app.engine()`.
- Penegakan: hanya **sembunyikan** (macOS `NSRunningApplication.hide`) atau **minimalkan** (Windows `SW_MINIMIZE`, X11 iconify) — tidak pernah menutup/membunuh aplikasi pengguna. `lock_decision`: `Err` dari Engine → terkunci (fail-closed); aplikasi `always_allowed`, Pray1st sendiri, aplikasi sistem, dan (macOS) aplikasi non-`Regular` → tidak pernah dikunci.
- Tanpa hak admin, tanpa service/daemon sistem: autostart per pengguna (macOS LaunchAgent, Windows Task Scheduler pengguna, Linux systemd `--user` atau XDG autostart).
- Privasi: hanya koordinat dibulatkan 2 desimal (Aladhan, sudah di core) atau ID kab/kota (myquran) yang keluar dari perangkat; layanan IP hanya menerima permintaan GET tanpa data; log tidak memuat koordinat lebih dari 2 desimal. Tidak ada rahasia di repo (identitas tanda tangan lewat env `PRAY1ST_SIGN_ID`, tidak ada sertifikat/kunci di git).
- i18n: setiap teks yang tampil berasal dari `pray1st_ui::i18n::K` (ID + EN); bawaan mengikuti bahasa sistem (`id`/`in` → Indonesia, selain itu English); string yang ditetapkan rencana ini diuji persis. Format jam mengikuti setelan 12/24 jam OS lewat `Loc::clock`; jam yang tampil memakai zona wilayah (`DaySchedule.tz`).
- Tunable baru di `crates/desktop/config/desktop.toml` (di-embed `include_str!`, divalidasi saat load: angka > 0, URL `https://`). Warna hanya di `crates/ui/slint/theme.slint` dengan sumber `docs/design/tokens.json`.
- Merek: Figma desktop masih menulis "Pengingat Sholat"; aplikasi memakai "Pray1st" (`K::AppName`) di semua tempat itu.
- Di luar cakupan: akun, QR, sinkron, lokasi terakhir HP, backend (Rencana 4); kamera/foto di desktop (frame 07 dan 08 tidak dipakai); MSI, notarisasi Apple, pembaruan otomatis, iOS.
- Setiap commit: `cargo test --workspace` dan `cargo clippy --workspace --all-targets -- -D warnings` hijau di Mac ini. Pesan commit bahasa Indonesia, conventional commit, diakhiri baris `Co-Authored-By` dari pengingat sistem; `git add` dengan path eksplisit.

### Lingkungan dan perintah (dipakai semua task)

```sh
export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH
APP=target/desktop/Pray1st.app                 # dibuat tools/desktop/macos/bundle.sh
BIN=$APP/Contents/MacOS/pray1st-desktop
QA=target/desktop/qa && mkdir -p $QA
DATA=$PWD/target/desktop/data                  # data QA terpisah dari data asli
LOG=$DATA/logs/pray1st.log
```

- Bangun + jalankan: `tools/desktop/macos/bundle.sh debug && open -n --env PRAY1ST_DATA_DIR=$DATA $APP` (lewat `open`, bukan menjalankan `$BIN` dari Terminal, agar izin TCC lokasi/notifikasi milik bundle `id.pray1st.desktop`, bukan Terminal).
- Perintah debug (hanya build debug, Task 2): `PRAY1ST_DATA_DIR=$DATA $BIN --cmd "<perintah>"` — instance kedua menulis ke `inbox` lalu keluar; instance utama menjalankannya pada tick berikutnya. Perintah: `show`, `loc -6.2088,106.8456`, `jump <lock|prelock|proof|end|reset|+N|-N>` (memakai `pray1st_ui::clock::debug_target`).
- Log: `: > $LOG` sebelum langkah, `cat $LOG` sesudahnya. Layar: `screencapture -x $QA/<nama>.png` (Terminal butuh izin Perekaman Layar sekali). Aplikasi depan: `lsappinfo info -only bundleid "$(lsappinfo front)"`.
- Aplikasi uji: TextEdit (`com.apple.TextEdit`) dan Safari (`com.apple.Safari`) = dikunci; FaceTime (`com.apple.FaceTime`) = selalu boleh; Finder = sistem.
- Keluar dari instance QA: menu tray "Keluar" (di luar jendela kunci) atau `pkill -f pray1st-desktop`.

## Review Focus

1. **Shell sistem atau alat aksesibilitas ikut dikunci** (Finder, Dock, loginwindow, Spotlight, Control Center, VoiceOver, dialog keamanan, Explorer/StartMenu, panel Linux): pengguna terjebak tanpa desktop. Yang diharapkan: tidak pernah disembunyikan, bahkan saat store error; aplikasi macOS non-`Regular` (agen menu bar) juga tidak. (Test: Task 5 `system_and_agent_apps_are_never_pushed`, `store_error_locks_user_choice_only`; daftar di `desktop.toml` per OS.)
2. **Overlay kunci menutupi aplikasi yang boleh atau tertinggal setelah kunci selesai**: WhatsApp/FaceTime tidak bisa dipakai, atau layar hijau tetap ada setelah bukti/akhir jendela. Yang diharapkan: overlay turun begitu aplikasi yang boleh aktif dan selalu hilang saat fase `Free`. (Test: Task 4 `overlay_table`; Task 5 langkah Cmd-Tab ke FaceTime.)
3. **Laptop tidur melewati mulai/akhir kunci**: bangun di tengah jendela tanpa aplikasi tersapu, atau dibanjiri notifikasi basi ("Kunci mulai 11:35" pukul 13:00). Yang diharapkan: tick pertama setelah bangun melihat transisi → sapu aplikasi terkunci + overlay; notifikasi yang terlambat lebih dari `notify.late_grace_secs` dibuang. (Test: Task 5 `transition_after_sleep_gap`; Task 7 `late_notices_are_dropped`.)
4. **Proses dibunuh, dibuka dua kali, atau autostart memulai instance kedua**: dua tray/dua Engine, atau aplikasi tidak hidup lagi. Yang diharapkan: satu instance utama; peluncuran biasa kedua hanya memunculkan jendela; instance autostart menunggu kunci berkas lalu mengambil alih saat yang utama mati. (Test: Task 2 `second_instance_action`, `inbox_round_trip`; Task 10 `launch_agent_keeps_alive_on_failure` + langkah `kill -9`.)
5. **Lokasi salah atau tidak ada** (izin lokasi ditolak, VPN membuat IP di luar negeri, offline sejak awal). Yang diharapkan: urutan OS > pilihan manual > IP; jadwal tetap muncul dari hitungan offline begitu ada lokasi; tanpa lokasi sama sekali tampil frame 03 dengan pencarian kab/kota. (Test: Task 8 `pick_order`, `ip_parse_rejects_garbage`, langkah perangkat izin ditolak.)

## Titik tinjau per task (untuk reviewer)

1. Task 1: hanya `git mv` + impor; jumlah test 105 → 106; Android `assembleDebug` sukses; tidak ada logika yang berubah (diff selain jalur/impor = 0).
2. Task 2: instance kedua tidak pernah membuka `prayer.db`; `--autostart` menunggu, bukan keluar; `Loc`/`Jump` ditolak di build release.
3. Task 3: semua teks dari `K` (grep string literal di `.slint` desktop = hanya angka/simbol); warna hanya di `theme.slint`; dua kolom/satu kolom pada 960 px.
4. Task 4: overlay tidak bisa ditutup saat terkunci; `press_done` tidak pernah dipanggil di bawah lock lain selain Engine; galat tampil sebagai teks `K`.
5. Task 5: tidak ada `terminate`/`forceTerminate`; semua blok objc dibungkus `catch_unwind`; tidak ada izin TCC diminta; daftar sistem dari `desktop.toml`, bukan literal.
6. Task 6: "Keluar" benar-benar nonaktif saat `Locked`; title tray tidak membaca store tiap detik selain `snapshot`.
7. Task 7: `post` di luar mutex dan di thread latar; notifikasi basi dibuang; tidak ada notifikasi kunci saat uzur.
   Task 5b: opsi presentasi sah (HideDock bersama DisableProcessSwitching), tanpa DisableForceQuit/DisableSessionTermination; selalu dipulihkan saat jendela kunci turun; tombol hanya untuk `openable` yang ada di `always_allowed`.
   Task 7b: perintah PAUSE (bukan toggle), diulang selama `media_hold` saja, tidak pernah resume; di luar mutex; tidak ada jeda saat uzur/jamak.
8. Task 8: tidak ada koordinat > 2 desimal di log; IP tidak menimpa OS/manual; core hanya bertambah (dua fungsi + test).
9. Task 9: Pengaturan menolak perubahan saat `Locked` lewat core, bukan hanya UI; enumerasi aplikasi di thread latar.
10. Task 10: berkas LaunchAgent sesuai test; autostart ditolak untuk build `target/`; mematikan autostart ditolak saat `Locked`.
11. Task 11: tidak ada identitas/sertifikat di repo; catatan Gatekeeper ada.
12. Task 12–13: kode per OS hanya di `cfg`; fungsi murni dites di host; label "BELUM DIUJI" di commit dan dokumen.
13. Task 14: CI tanpa rahasia; tabel QA mencantumkan setiap frame yang dipakai beserta berkas bukti.

## Catatan Figma desktop

Dibaca 2026-12-02 (metadata + screenshot semua frame, `get_design_context` untuk `21:2`). Tidak ada aset Figma yang disimpan ke repo oleh rencana ini; ikon yang dibutuhkan sudah ada di `ui/icons/` (home, history, settings, lock, pin, clock) dan logo di `docs/design/icon/figma-app-logo-glyph.svg`.

**Ukuran.** Semua frame 1440 × 960: navigasi kiri 240 (latar `#EDF3E9`), ruang kerja 1200 dengan padding 40, kepala halaman tinggi 100 (overline tanggal 11 px SemiBold, judul 32 px SemiBold, sub 14 px; chip lokasi 268 × 76 radius 16 di kanan), badan 1120 = kolom kiri 708 + jarak 24 + kolom kanan 388 (riwayat/aturan: 732 + 24 + 364). Kartu radius 24, baris radius 12, tombol tinggi 40–48 radius 12, item navigasi 208 × 48 radius 14 (terpilih `#DDE9D9`, teks `#135C4B` SemiBold). Keputusan: jendela utama `preferred` 1440 × 900 (dibatasi 90 % layar), `min` 960 × 640; dua kolom bila lebar badan ≥ 900 px, di bawahnya satu kolom (kolom kanan turun ke bawah); badan bergulir vertikal. Navigasi dan kepala tidak bergulir.

**Token.** Warna desktop Figma yang praktis sama dengan token mobile memakai token yang ada (latar `#F8F8F3`≈`background`, `#EDF3E9`≈`tonal`, muted `#52665A`→`muted-foreground` yang sudah lolos AA, garis `#E6ECE2`≈`divider`). Token baru (terang; gelap diturunkan dan dicek kontras seperti mobile): `sidebar #EDF3E9`, `nav-selected #DDE9D9`, `guard-card #E2EBDC`, `progress-track #C7D6C8`; radius baru `Radius.panel 24px`, `Radius.nav 14px`; ukuran baru di `Size`: `nav-width 240px`, `panel-right 388px`, `page-pad 40px`, `two-col-min 900px`.

| Frame | Dipakai sebagai | Catatan adaptasi |
|---|---|---|
| `21:2` Pengingat Sholat · Desktop | Beranda saat terkunci (sebelum/sesudah waktu masuk): kartu "Pengingat sholat · sekarang" (isi = `NotificationView`), kartu "Siapkan sholatmu" 3 langkah, tabel jadwal (Masuk/Status), kartu "Fokus tetap terjaga" | Langkah 3 = "Tekan “Saya sudah sholat”"; tombol abu "Foto bukti sholat" → tombol "Saya sudah sholat" (aktif bila waktu masuk) |
| `23:2` 01 Selamat datang | Layar `Welcome` sampai "Mulai menyiapkan" ditekan sekali | kartu 03 dan catatan kaki tanpa foto |
| `23:43` 02 Siapkan pengingat | Layar `Setup`: Lokasi, Notifikasi, Penjaga kunci, Jalan saat login | baris Kamera dihapus; kartu "Tetap berjalan tenang" = jalan saat login; "Buka jadwal sholat" selalu aktif (lokasi punya cadangan IP) |
| `23:84` 03 Menunggu lokasi | Layar `Location` (Beranda tanpa wilayah, juga dibuka dari chip lokasi) termasuk "Cari kota / kabupaten" | pencarian kab/kota = pilihan manual (Task 8) |
| `23:125` 05 Kunci sebelum waktu | Jendela kunci (overlay) sebelum waktu masuk | tanpa navigasi kiri (navigasi tidak berguna saat terkunci); tombol "Saya sudah sholat" nonaktif + "Bisa dipakai mulai 11:45" |
| `23:166` 06 Waktu sholat & jamak | Jendela kunci setelah waktu masuk + centang jamak | teks kartu tanpa kamera/galeri |
| `23:207` 07 Foto ditolak | **tidak dipakai** (tanpa foto) | — |
| `23:248` 08 Kamera belum kembali | **tidak dipakai** | — |
| `23:289` 09 Bukti diterima | Layar `Proof` setelah tombol | tanpa foto; catatan kaki "Kunci dibuka di perangkat ini."; daftar kanan "Catatan tetap di perangkatmu" |
| `23:330` 10 Riwayat sholat | Layar `History` | kolom TERCATAT = jam bukti; "Rentang waktu" statis "30 hari terakhir" (tanpa pemilih); ringkasan hari ini dari `CellKind` |
| `23:371` 11 Pengaturan | Layar `Settings` | perubahan langsung tersimpan seperti Android, jadi tombol "Simpan pengaturan" diganti kartu teks saja; kartu bahasa ditambah |
| `23:412` 12 Aturan aplikasi | Layar `Rules` | daftar = aplikasi terpasang OS; "Setelan" = Pengaturan Sistem |
| `23:453` 13 Mode uzur | Layar `Uzur` | sama dengan Android |
| `23:494` 14 Jadwal offline | Beranda bebas (tidak terkunci); spanduk offline hanya bila sumber = hitungan offline | "✓ Selesai" → status catatan seperti Android |
| `23:535` 15 Penjaga kunci mati | Beranda saat `GuardStatus::Off` | langkah 01 = mulai ulang penjaga, 02 = jalan saat login |
| `23:576` 16 Notifikasi | Spesifikasi isi notifikasi sistem, **bukan** layar aplikasi | notifikasi OS tidak bisa menampilkan hitung mundur hidup → hitung mundur ada di tray; isi notifikasi memakai jam absolut |

Judul/sub kepala per layar (dari screenshot; ID di `K`, EN di tabel salinan): Beranda bebas "Assalamu’alaikum" / "Ambil jeda, siapkan sholatmu." (offline: "Offline, pengingat tetap berjalan."), Beranda terkunci sebelum waktu "Fokus untuk sholat" / "Ambil jeda, siapkan sholatmu.", sesudah waktu "Waktunya Dzuhur" / sub `DSubLockAfter`, Welcome "Selamat datang", Setup "Siapkan pengingatmu", Location "Jadwal sholatmu", Proof "Alhamdulillah", History "Riwayat sholat", Settings "Pengaturan", Rules "Aturan aplikasi", Uzur "Mode uzur", Guard off "Penjaga kunci mati".

## Salinan teks desktop (kunci baru di `K`)

Kunci yang sudah ada dipakai ulang bila teksnya cocok (mis. `Greeting`, `LockHeader`, `LockBefore`, `LockAfter`, `LockBeforeTitle`, `PrayerTimeIn`, `JamakWith`, `JamakNote`, `WindowEnds`, `ProofOpensAt`, `ProofTitle`, `RecordedTitle`, `ProofAccepted`, `ProofHome`, `ProofHistory`, `ProofNextLock`, `NextOverline`, `ScheduleTitle`, `SunriseLine`, `SourceMyQuran`/`SourceAladhan`/`SourceOffline`, `OfflineTitle`, `OfflineBody`, `GuardOn`, `GuardOffTitle`, `GuardOffButton`, `GuardOffSchedule`, `KeepRunningTitle`, `PermsIncomplete`, `PermsAllOn`, `ReachableTitle`, `ReachableBody`, `WaitingLocation`, `AllowLocation`, `ScheduleHeader`, `LocationHint`, `LocationPrivacyTitle`, `LocationFootnote`, `NotifTitle`, `NotifBody`, `NotifButton`, `LocTitle`, `LocButton`, `Done`, `ExtraDone`, `WelcomeOverline`, `WelcomeHero`, `WelcomeBody`, `WelcomeStart`, `DisclosureHeadline`, `HistoryTitle`, `HistoryRange`, `HistoryLocal`, status/hari/bulan, semua kunci Pengaturan/Aturan/Uzur, `NotifLockOn`, `NotifUntilPrayer`, `NotifLockStarts`, `NotifOpenReminder`, `GuardInactive`, `NotifWaitingTitle`, `NoLock`, `AppName`). Kunci baru (awalan `D`), ID | EN:

```
DMenu            Menu utama | Main menu
DTagline         Lebih hadir, lebih tenang. | More present, more at peace.
DFooter          Pray1st · Desktop | Pray1st · Desktop
DGuardBody       Jeda yang membantu menjaga waktu sholat. | A pause that helps you keep prayer time.
DScheduleSaved   Jadwal tersimpan offline | Schedule saved offline
DGuardLimited    Penjaga terbatas | Limited guard
DGuardLimitedBody Layar kunci menutup semua jendela saat waktu sholat. | The lock screen covers every window at prayer time.
DLocalTime       {} · Waktu setempat | {} · Local time
DNoPlace         Lokasi belum dipilih | No location yet
DStartPlace      Mulai pengingatmu | Start your reminder
DIpShort         Perkiraan dari alamat internet | Estimated from internet address
DSubLockAfter    Selesaikan sholat, lalu tekan “Saya sudah sholat”. | Finish praying, then press “I have prayed”.
DPrayed          Saya sudah sholat | I have prayed
DPrayedCaption   Hanya membuka kunci di perangkat ini | Only unlocks this computer
DProofCard       Bukti sholat | Prayer proof
DProofCardBody   Tombol bisa ditekan saat waktu masuk. | The button works once the time has come.
DLockSubBefore   Masuk {} · dalam {} menit | Starts {} · in {} min
DLockSubAfter    Masuk {} · {} menit lalu | Started {} · {} min ago
DLockBeforeBody  Aplikasi pilihanmu dijeda. Tombol bisa ditekan setelah waktunya tiba. | Your chosen apps are paused. The button works once the time has come.
DLockAfterBody   Tombol ini hanya membuka kunci di perangkat ini dan mencatat sholatmu di riwayat. | This button only unlocks this computer and records your prayer in your history.
DProofNotOpen    Waktu sholat belum masuk. Tombol bisa ditekan setelah waktunya tiba. | Prayer time has not begun. The button works once the time has come.
DProofUnlocked   Kunci dibuka di perangkat ini. | This computer is unlocked.
DReturnTitle     Kembali dengan tenang | Return with peace
DReturnBody      Aplikasi pilihanmu bisa digunakan lagi. | Your chosen apps can be used again.
DReturnOnTime    ✓  {} tercatat tepat waktu | ✓  {} recorded on time
DReturnJamak     ✓  {} tercatat Jamak | ✓  {} recorded as jamak
DKeptLocal       ✓  Catatan tetap di perangkatmu | ✓  Records stay on your device
DReminderOverline Pengingat sholat · sekarang | Prayer reminder · now
DPrepTitle       Siapkan sholatmu | Get ready to pray
DPrepBody        Aplikasi pilihanmu dijeda sementara. | Your chosen apps are paused for now.
DStep1Body       Mulai {} · {} menit sebelum sholat | From {} · {} min before prayer
DStep2           Waktu sholat masuk | Prayer time begins
DStep3           Tekan “Saya sudah sholat” | Press “I have prayed”
DColPrayer       Waktu sholat | Prayer
DColTime         Masuk | Starts
DColStatus       Status | Status
DColRecorded     Tercatat | Recorded
DScheduled       Terjadwal | Scheduled
DAllTimesIn      Semua waktu dalam {} | All times in {}
DFocusTitle      Fokus tetap terjaga | Focus stays protected
DFocusBody       Aplikasi pilihanmu dijeda hingga kamu menekan “Saya sudah sholat”. | Your chosen apps stay paused until you press “I have prayed”.
DReachableShort  Akses penting tetap tersedia saat kunci aktif. | Essential apps stay available while locked.
DChipPhone       Telepon | Phone
DChipContacts    Kontak | Contacts
DManageRules     Kelola aturan aplikasi | Manage app rules
DOfflineSaved    Jadwal hari ini tersimpan offline. | Today’s schedule is saved offline.
DWelcomeTitle    Selamat datang | Welcome
DWelcomeSub      Sisihkan waktu. Hadir untuk sholat. | Set time aside. Be present for prayer.
DWelcome3Body    Tekan “Saya sudah sholat” setelah sholat. | Press “I have prayed” after praying.
DWelcomeFootnote Tanpa akun · Catatan hanya di perangkatmu | No account · Records stay on your device
DPrivateTitle    Ruang pribadi untuk kebiasaan baik | A private space for good habits
DPrivateBody     Catatan sholat tetap tersimpan di perangkat ini. | Prayer records stay on this device.
DSetupSub        Atur izin penting agar pengingat dan kunci dapat bekerja. | Set up key permissions so reminders and the lock can work.
DSetupOverline   Mulai · Siapkan perangkat | Start · Set up this computer
DSetupHeader     Izin penting | Key permissions
DLocShort        Untuk memilih jadwal kota/kabupaten yang tepat. | To pick the right city schedule.
DOpenSystem      Buka pengaturan sistem | Open system settings
DGuardRow        Penjaga kunci | Lock guard
DGuardRowBody    Jeda aplikasi pilihanmu saat waktu sholat. | Pauses your chosen apps at prayer time.
DGuardRestart    Mulai ulang penjaga | Restart the guard
DLoginRow        Jalan saat login | Start at login
DLoginBody       Pray1st mulai sendiri setiap kamu masuk ke komputer dan hidup lagi bila tertutup. | Pray1st starts whenever you log in and comes back if it is closed.
DLoginButton     Aktifkan jalan saat login | Turn on start at login
DLoginDevBuild   Jalan saat login hanya untuk aplikasi yang terpasang. | Start at login only works for the installed app.
DDisclosureBody  Penjaga hanya mengenali aplikasi yang sedang dibuka untuk menjeda aplikasi pilihanmu saat waktu sholat. | The guard only notices which app is open, to pause your chosen apps at prayer time.
DDisclosureNoRead Tidak membaca isi layar, ketikan, atau pesanmu. | It does not read your screen, typing or messages.
DNoSpecialPerm   Tidak perlu izin Aksesibilitas atau Perekaman Layar. | No Accessibility or Screen Recording permission needed.
DSetupTodo       Lengkapi izin untuk melanjutkan | Complete the permissions to continue
DSetupDone       Semua siap | All set
DSetupFooter     Izin dapat dikelola kembali lewat Pengaturan. | You can manage permissions again in Settings.
DManualOr        Atau pilih wilayah secara manual | Or choose your area manually
DCitySearch      Cari kota / kabupaten | Search city / regency
DLocPrivacyBody  Koordinat kasar dipakai layanan jadwal sholat. Catatan tetap tersimpan di perangkat ini. | Rough coordinates are used by the prayer schedule service. Records stay on this device.
DLocPrivacyNote  Kota dan zona waktu akan ditampilkan sebelum pengingat dimulai. | Your city and time zone are shown before reminders start.
DAfterLocTitle   Setelah lokasi tersedia | Once your location is known
DAfterLoc1       01  Jadwal hari ini muncul | 01  Today’s schedule appears
DAfterLoc2       02  Periksa waktu sholat | 02  Check the prayer times
DAfterLoc3       03  Mulai pengingatmu | 03  Start your reminder
DAfterLocNote    Jadwal yang sudah tersimpan tetap bisa dipakai saat offline. | Saved schedules still work offline.
DIpApprox        Perkiraan dari alamat internet — pilih wilayah bila salah. | Estimated from your internet address — choose your area if it is wrong.
DManualActive    Wilayah dipilih manual: {} | Area chosen manually: {}
DHistorySub      Catatan pribadi · Lokal di perangkat ini. | Private records · Local to this device.
DRangeTitle      Rentang waktu | Time range
DSummaryTitle    Ringkasan hari ini | Today’s summary
DNotYetTime      Belum masuk waktu | Not yet time
DJournalTitle    Catatanmu, untukmu | Your records, for you
DJournalBody     Catatan sholat tersimpan di perangkat ini dan tidak dikirim ke mana pun. | Prayer records are kept on this device and sent nowhere.
DJournalNote     Bukti di komputer berupa tombol, tanpa foto. | On a computer the proof is a button, with no photo.
DSettingsSub     Sesuaikan pengingat dengan kebiasaanmu. | Fit the reminder to your habits.
DOutsideLock     Atur di luar waktu kunci | Change outside lock times
DManageApps      Kelola aplikasi | Manage apps
DOpenUzur        Buka mode uzur | Open uzur mode
DPermsManage     Kelola izin dan proses latar belakang. | Manage permissions and background running.
DManagePerms     Kelola izin perangkat | Manage device permissions
DRulesSub        Pilih aplikasi yang dijeda saat waktu sholat. | Choose which apps pause at prayer time.
DRulesHeadline   Saklar aktif = dikunci saat waktu sholat. | Switch on = locked at prayer time.
DRulesFree       Di luar waktu kunci, aplikasi tetap bebas. | Outside lock times, apps stay free.
DOn              Aktif | On
DOff             Nonaktif | Off
DRulesSaved      Perubahan aturan tersimpan di perangkat ini. | Rule changes are saved on this device.
DSystemBody      Desktop, menu sistem, Pengaturan Sistem, layar login, Kontak, dan Pray1st tidak pernah dikunci. | The desktop, system menus, System Settings, the login screen, Contacts and Pray1st are never locked.
DSystemReach     Komunikasi penting tetap tersedia selama waktu sholat. | Essential communication stays available during prayer time.
DPolicyTitle     Sesuai pilihanmu | As you chose
DPolicyLocked    {} dijeda saat kunci aktif. | {} pause while the lock is on.
DPolicyFree      {} tetap bisa digunakan. | {} stay usable.
DPolicySettings  Pengaturan Sistem tetap bisa dibuka saat waktu sholat. | System Settings stays available at prayer time.
DPolicyOutside   Aturan hanya dapat diubah di luar waktu kunci. | Rules can only change outside lock times.
DAnd             dan | and
DMore            {} lainnya | {} more
DUzurSub         Ruang untuk beristirahat, tanpa kehilangan ritme. | Room to rest, without losing your rhythm.
DUzurOffOverline Mode uzur mati | Uzur mode off
DUzurOn          Nyalakan mode uzur | Turn on uzur mode
DScheduleRuns    Jadwal tetap berjalan | The schedule keeps running
DBeforeTitle     Sebelum melanjutkan | Before you continue
DGuardOffBody    Aplikasi pilihanmu tidak bisa dikunci. Mulai ulang penjaga kunci. | Your chosen apps cannot be locked. Restart the lock guard.
DGuardOffNote    Jadwal sholat dan catatanmu tetap tersedia. | Your prayer schedule and records are still available.
DGuardNeeded     Penjaga harus aktif agar penguncian bekerja. | The guard must be running for locking to work.
DCheckGuard      01  Periksa penjaga | 01  Check the guard
DCheckGuardBody  Mulai ulang penjaga. Bila tetap mati, buka ulang Pray1st. | Restart the guard. If it stays off, reopen Pray1st.
DLoginStep       02  Jalan saat login | 02  Start at login
DLoginStepBody   Agar penjaga hidup lagi setelah komputer menyala atau aplikasi tertutup. | So the guard comes back after the computer starts or the app closes.
DTrayNext        {}  {} — dalam {} | {}  {} — in {}
DTrayLock        Kunci mulai — dalam {}  ({} mnt sebelum) | Lock starts — in {}  ({} min before)
DTrayLocked      Kunci aktif — {} masuk {} | Lock on — {} starts {}
DTrayEnds        Berakhir {} | Ends {}
DTrayOpen        Buka Pray1st | Open Pray1st
DTrayQuit        Keluar | Quit
DNotifSoonBody   Ambil jeda sebelum waktu sholat. | Take a pause before prayer time.
DNotifLockBody   {} masuk {}. Tombol bisa ditekan saat waktu masuk. | {} starts {}. The button works once the time has come.
DNotifPrayed     Klik untuk menekan “Saya sudah sholat” | Click to press “I have prayed”
DLocUsage        Pray1st memakai lokasimu untuk memilih jadwal sholat kota/kabupaten. | Pray1st uses your location to pick your city’s prayer schedule.
```

## Peta file

```
Cargo.toml                                   + member crates/ui, crates/desktop                (Task 1, 2)
crates/core/src/region.rs, engine.rs, lib.rs + kabkota_search, kabkota_by_id                    (Task 8)
crates/ui/                                   pray1st-ui                                          (Task 1)
  Cargo.toml  src/lib.rs
  src/{clock,history,i18n,net,settings_view,view}.rs   dipindah dari android-bridge (git mv)
  src/proof_text.rs     unlock_message, is_error, journal_paths (dari android proof.rs)
  src/testsupport.rs    fixture Engine (phone_engine, linked_engine, temp_dir, MQ_URL, …)
  slint/{theme,components,tr}.slint  slint/fonts/  slint/icons/   dipindah dari android-bridge/ui
crates/android-bridge/                       re-export pray1st-ui; ui/*.slint impor @pray1st/…   (Task 1)
crates/desktop/
  Cargo.toml  build.rs  config/desktop.toml
  macos/Info.plist  macos/{en,id}.lproj/InfoPlist.strings  assets/{tray-template.png,icon-1024.png}
  ui/app.slint (AppWindow)  ui/lock.slint (LockWindow)  ui/shell.slint (SideNav, PageHeader, Panel)
  ui/home.slint  ui/proof.slint  ui/location.slint  ui/setup.slint  ui/history.slint  ui/settings.slint
  src/main.rs           pray1st_desktop::run()
  src/lib.rs            modul + run()
  src/config.rs         DesktopConfig                                    (Task 2, ditambah 6–10)
  src/paths.rs          data_dir()                                       (Task 2)
  src/prefs.rs          Prefs (prefs.toml)                               (Task 2, 8, 10)
  src/instance.rs       kunci single-instance, inbox, argumen CLI        (Task 2)
  src/logger.rs         log ke berkas                                    (Task 2)
  src/sysloc.rs         bahasa + 12/24 jam OS                            (Task 2)
  src/app.rs            App (Engine Linked, DeferredHttp, cache)         (Task 2, ditambah 4, 8)
  src/testsupport.rs    #[cfg(test)] desktop_app_jakarta                 (Task 4)
  src/dview.rs          view model desktop                               (Task 3, 4, 9, 10)
  src/ui.rs             lem Slint (bukan untuk test)                     (Task 3 …)
  src/overlay.rs        mesin keadaan overlay + penempatan jendela       (Task 4, 5)
  src/enforce/{mod,macos,windows,linux,fallback}.rs                      (Task 5, 12, 13)
  src/tray.rs           TrayView + tray-icon                             (Task 6)
  src/notify/{mod,macos,other}.rs                                        (Task 7)
  src/media/{mod,macos,windows,linux}.rs   media ditahan berhenti selama waktu sholat (Task 7b)
  src/location/{mod,macos,windows,linux,fallback}.rs                     (Task 8, 12, 13)
  src/apps/{mod,macos,windows,linux,fallback}.rs   daftar aplikasi terpasang (Task 9, 12, 13)
  src/autostart/{mod,macos,windows,linux,fallback}.rs                    (Task 10, 12, 13)
tools/desktop/macos/bundle.sh                .app debug/release, tanda tangan, zip/dmg          (Task 2, 11)
tools/desktop/linux/build.sh                 build Linux di Docker                               (Task 13)
.github/workflows/desktop.yml                build + test 3 OS, artefak                          (Task 14)
docs/design/figma-desktop.md                 frame → layar, penyimpangan, status QA              (Task 14)
```

---

### Task 1: Ekstrak `pray1st-ui` (Rust + Slint bersama), Android tetap hijau

**Alasan crate bersama:** desktop butuh katalog i18n, `home_view`/`lock_view`/`notification_view`/`proof_view`, riwayat, baris pengaturan, `DeferredHttp`, `Clock`, dan token/komponen Slint yang sama. Bergantung langsung pada `pray1st-android` (cdylib bernama Android, `App` milik perangkat Primary) mencampur dua shell; menyalin berarti dua katalog yang menyimpang. Memindah berkas apa adanya (`git mv`) + re-export di bridge adalah perubahan terkecil yang bersih: jalur `crate::view::…` di Android tetap berlaku.

**Files:**
- Create: `crates/ui/Cargo.toml` (deps: `pray1st-core`, `chrono`, `chrono-tz`, `log`; feature `testsupport = ["pray1st-core/testutil"]`; dev-dep `pray1st-core` + `testutil`), `crates/ui/src/lib.rs`, `crates/ui/src/proof_text.rs`
- Move (`git mv`): `crates/android-bridge/src/{clock,history,i18n,net,settings_view,view}.rs` → `crates/ui/src/`; `crates/android-bridge/src/testsupport.rs` → `crates/ui/src/testsupport.rs` (tanpa `jakarta_app`); `crates/android-bridge/ui/{theme,components,tr}.slint`, `ui/fonts/`, `ui/icons/` → `crates/ui/slint/`
- Modify: `Cargo.toml` root (member `crates/ui`), `crates/android-bridge/Cargo.toml` (dep `pray1st-ui`, dev-dep `pray1st-ui` + `testsupport`), `crates/android-bridge/src/lib.rs`, `src/proof.rs`, `src/app.rs` (tes yang membangun `App` dari `history.rs` pindah ke sini), `src/testsupport.rs` (sisa: `jakarta_app` + re-export fixture ui), `build.rs`, `ui/*.slint` (impor `@pray1st/theme.slint`, `@pray1st/components.slint`, `@pray1st/tr.slint`; ikon `@image-url("@pray1st/icons/…")` atau jalur relatif `../../ui/slint/icons/…` — pakai yang dikompilasi Slint 1.19.1), `docs/design/{tokens.json,figma-implementation.md,design-tokens.md,design-qa.md,motion-specification.md,design-brief.md}` (jalur `crates/android-bridge/ui/theme.slint` → `crates/ui/slint/theme.slint`; plan lama tidak diubah)

**Interfaces:**
- Produces:
  - `pray1st_ui::{clock, history, i18n, net, proof_text, settings_view, view}` — isi dan tanda tangan sama persis dengan sebelumnya; `use crate::proof` di `view.rs` dan `crate::proof::journal_paths` di `history.rs` menjadi `crate::proof_text`.
  - `pray1st_ui::proof_text::{unlock_message(e: &UnlockError) -> K, is_error(k: K) -> bool, journal_paths(dir: &Path, key: PrayerKey) -> (PathBuf, PathBuf)}` (dipindah dari bridge `proof.rs`; bridge `proof.rs` memakai `pub use pray1st_ui::proof_text::{is_error, journal_paths, unlock_message};`).
  - `pray1st_ui::testsupport` (`#[cfg(any(test, feature = "testsupport"))]`): `MQ_URL`, `MYQURAN`, `AL_MAKKAH_URL`, `ALADHAN_MAKKAH`, `phone_engine()`, `phone_engine_with_makkah()`, `temp_dir(name) -> PathBuf`, dan baru `linked_engine() -> Engine` (sama dengan `phone_engine` tetapi `DeviceKind::Linked`, id `"laptop"`).
  - Bridge `src/lib.rs`: `pub use pray1st_ui::{clock, history, i18n, net, settings_view, view};` (modul `app`, `config`, `onboarding`, `proof`, `android` tetap).
  - `build.rs` bridge: `slint_build::compile_with_config("ui/app.slint", CompilerConfiguration::new().with_library_paths(HashMap::from([("pray1st".into(), manifest_dir.join("../ui/slint"))])))` hanya untuk `target_os = "android"`; `cargo:rerun-if-changed=../ui/slint`.

- [ ] **Step 1: Catat jumlah test sebelum pindah**

Run: `cargo test -p pray1st-android 2>&1 | grep -E "^test result"`
Expected: total `105 passed` (config 4, history 6, clock 3, net 9, app 12, onboarding 19, settings_view 5, i18n 8, view 28, proof 11).

- [ ] **Step 2: Pindahkan berkas dengan `git mv`, buat `crates/ui`, perbaiki impor** sesuai Files/Interfaces. Tes `history.rs` yang memakai `App`/`jakarta_app` pindah ke `mod tests` di `crates/android-bridge/src/app.rs` tanpa mengubah isi assert.

- [ ] **Step 3: Tambah test `linked_engine` di `crates/ui/src/testsupport.rs`**

```rust
#[test]
fn linked_engine_can_press_done_but_phone_cannot() {
    use pray1st_core::testutil::wib;
    let mut l = linked_engine();
    assert!(l.press_done(false, wib(1, 11, 50)).is_ok());
    let mut p = phone_engine();
    assert!(matches!(p.press_done(false, wib(1, 11, 50)), Err(pray1st_core::UnlockError::WrongDevice)));
}
```

- [ ] **Step 4: Verifikasi host**

Run: `cargo test -p pray1st-ui -p pray1st-android 2>&1 | grep -E "^test result"` → jumlah total `106 passed` (105 + 1), 0 failed. `cargo clippy --workspace --all-targets -- -D warnings` bersih.

- [ ] **Step 5: Verifikasi Android tetap terbangun** (lingkungan Rencana 2): `(cd apps/android && ./gradlew assembleDebug)` → BUILD SUCCESSFUL; pasang di emulator `Pixel_4_API_31` (bukan HP fisik) dan bandingkan `adb exec-out screencap -p > apps/android/build/shots/t1-home.png` dengan `docs/design/qa-figma/06-beranda.jpg` (layar sama; huruf Inter/Lora tetap tampil).

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates/ui crates/android-bridge docs/design
git commit -m "refactor(ui): pindahkan view model, i18n, dan token Slint ke crate pray1st-ui"
```

---

### Task 2: Kerangka `pray1st-desktop`: config, data, single-instance, App, jendela kosong, bundle macOS debug

**Files:**
- Create: `crates/desktop/Cargo.toml`, `build.rs`, `config/desktop.toml`, `src/{main,lib,config,paths,prefs,instance,logger,sysloc,app,ui}.rs`, `ui/app.slint` (jendela kosong: `AppWindow` dengan `preferred-width: 1440px; preferred-height: 900px; min-width: 960px; min-height: 640px; title: "Pray1st"`), `macos/Info.plist`, `macos/en.lproj/InfoPlist.strings`, `macos/id.lproj/InfoPlist.strings`, `tools/desktop/macos/bundle.sh`
- Modify: `Cargo.toml` root (member `crates/desktop`)

**Keputusan:**
- `desktop.toml` (awal; task lain menambah bagian): `[ui] tick_ms = 1000, lead_step_minutes = 5, history_days = 30, lock_soon_mins = 10`; `[schedule] retry_failed_after_mins = 15, refresh_interval_mins = 60`; `[apps.macos]`, `[apps.windows]`, `[apps.linux]` masing-masing `always_allowed` dan `never_allowed`:
  - macOS always: `id.pray1st.desktop`, `net.whatsapp.WhatsApp`, `desktop.WhatsApp`, `com.apple.FaceTime`, `com.apple.AddressBook`, `com.apple.finder`, `com.apple.dock`, `com.apple.loginwindow`, `com.apple.systemuiserver`, `com.apple.controlcenter`, `com.apple.notificationcenterui`, `com.apple.Spotlight`, `com.apple.SecurityAgent`, `com.apple.CoreServicesUIAgent`, `com.apple.UserNotificationCenter`, `com.apple.VoiceOver`, `com.apple.ScreenSaver.Engine`, `com.apple.systempreferences`; never: kosong (keputusan pengguna 4).
  - Windows always: `pray1st-desktop.exe`, `whatsapp.exe`, `whatsapp.root.exe`, `explorer.exe`, `lockapp.exe`, `logonui.exe`, `searchhost.exe`, `searchapp.exe`, `startmenuexperiencehost.exe`, `shellexperiencehost.exe`, `textinputhost.exe`, `phoneexperiencehost.exe`, `narrator.exe`, `magnify.exe`, `osk.exe`, `systemsettings.exe`; never: kosong.
  - Linux always: `pray1st-desktop`, `whatsapp-for-linux`, `whatsdesk`, `gnome-shell`, `plasmashell`, `org.gnome.nautilus`, `nautilus`, `dolphin`, `orca`, `onboard`, `gnome-control-center`, `systemsettings`; never: kosong.
  Daftar OS yang sedang jalan menggantikan `core_cfg.apps.always_allowed` / `never_allowed` sebelum `Engine::new` (`camera_apps` dikosongkan).
- `Info.plist`: `CFBundleIdentifier id.pray1st.desktop`, `CFBundleName Pray1st`, `CFBundleExecutable pray1st-desktop`, `CFBundleShortVersionString`/`CFBundleVersion` = versi crate (diisi skrip), `LSMinimumSystemVersion 13.0`, `LSUIElement true` (aplikasi tray tanpa ikon Dock), `NSLocationUsageDescription` dan `NSLocationWhenInUseUsageDescription` = `DLocUsage` (ID di `id.lproj`, EN di `en.lproj` dan di plist), `CFBundleDevelopmentRegion en`, `CFBundleLocalizations [en, id]`, `NSHighResolutionCapable true`.
- `bundle.sh <debug|release>`: `cargo build -p pray1st-desktop [--release]`, susun `target/desktop/Pray1st.app/Contents/{MacOS,Resources}`, salin plist + lproj (+ ikon bila ada, Task 11), `codesign --force --sign "${PRAY1ST_SIGN_ID:--}" --timestamp=none target/desktop/Pray1st.app`. Debug selalu bundle (TCC lokasi/notifikasi dan `LSUIElement` butuh bundle).
- Single-instance: `std::fs::File::try_lock` pada `<data>/pray1st.lock`. Gagal mengunci → `second_instance_action`: argumen `--autostart` → `Wait` (blok `File::lock()` sampai yang utama mati, lalu menjadi utama); selain itu → `Forward` (tulis baris ke `inbox`: argumen `--cmd X` → `X`, tanpa argumen → `show`; keluar kode 0).
- `inbox`: instance utama setiap tick me-`rename` `inbox` → `inbox.reading`, membaca baris, menghapus berkas. (`shortcut: tulisan yang masuk di antara rename dan baca hilang sekali; cukup untuk perintah manusia, ganti socket lokal bila sinkron Rencana 4 memakainya`)
- Device id: `<data>/device-id`, dibuat sekali `format!("desktop-{:016x}", nanos ^ (pid << 32))` (`shortcut: unik cukup untuk satu pengguna; Rencana 4 memakai id dari server saat penautan`).
- Log: `logger.rs` menulis `log` ke `<data>/logs/pray1st.log` (dipotong saat start bila > 1 MB) dan ke stderr di build debug; level Info.
- `sysloc`: macOS `NSLocale.preferredLanguages[0]` + `NSDateFormatter.dateFormatFromTemplate("j", 0, currentLocale)`; Windows/Linux di Task 12/13 (sementara `fallback`: env `LANG` + 24 jam). Dibaca saat start dan tiap 60 tick, diteruskan ke `pray1st_ui::i18n::set_device`.
- `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` di `main.rs`.

**Interfaces:**
- Consumes: `pray1st_ui::{net::DeferredHttp, clock::{Clock, debug_target, DebugJump}, i18n::{set_device, device_loc, Loc}}`, `pray1st_core::{Engine, Store, Config, DeviceIdentity, DeviceKind::Linked, UreqHttp}`
- Produces:
  - `pub struct DesktopConfig { pub ui: UiConfig, pub schedule: RefreshConfig, pub apps: AppsByOs }` + `DesktopConfig::embedded()`, `from_toml_str(&str) -> Result<DesktopConfig, ConfigError>` (validasi: angka > 0, daftar `always_allowed` tiap OS tidak kosong), `AppsByOs::current(&self) -> &OsApps` (`OsApps { always_allowed: Vec<String>, never_allowed: Vec<String> }`).
  - `paths::data_dir() -> PathBuf` (env `PRAY1ST_DATA_DIR` menang).
  - `pub struct Prefs { pub welcomed: bool, pub setup_done: bool, pub manual_kabkota: Option<String>, pub autostart: bool }` (`#[derive(Default, Serialize, Deserialize)]`, `#[serde(default)]`), `Prefs::load(path) -> Prefs` (berkas rusak/absen → default), `Prefs::save(&self, path) -> io::Result<()>` (tulis `prefs.toml.tmp` lalu rename).
  - `pub enum SecondAction { Wait, Forward(String) }`; `pub fn second_instance_action(args: &[String]) -> SecondAction`; `pub fn push_inbox(dir, line) -> io::Result<()>`; `pub fn take_inbox(dir) -> Vec<String>`; `pub enum Command { Show, Loc(f64, f64), Jump(String) }`, `pub fn parse_command(line: &str) -> Option<Command>` (`Loc`/`Jump` hanya `cfg!(debug_assertions)`).
  - `sysloc::h24_from_pattern(p: &str) -> bool` (`true` bila memuat `H` atau `%H`/`%R`/`%T`, `false` bila `h`/`a`/`%I`/`%p`).
  - `pub struct App { pub cfg: DesktopConfig, pub core_cfg: Config, pub data: PathBuf, pub clock: Clock, … }`; `App::new(data: &Path, cfg: DesktopConfig, http: Box<dyn HttpGet>, now) -> Result<App, StoreError>` (Store `<data>/prayer.db`, `DeviceKind::Linked`, daftar aplikasi OS ke `core_cfg.apps`); `engine() -> MutexGuard<Engine>`, `now()`, `loc() -> Loc`, `language()`, `set_language`, `uzur()`, `set_uzur`, `refresh_schedules(now) -> String`, `refresh_if_due(now) -> bool` (aturan sama dengan Android `App::refresh_if_due`).
  - `pub fn run()` di `lib.rs`: data dir → logger → single-instance → `App` (HTTP = `DeferredHttp::spawn(UreqHttp, retry, on_batch = refresh_schedules)`) → Slint `AppWindow` → `Timer` per `tick_ms` (inbox, sysloc, refresh) → `slint::run_event_loop_until_quit()`. Menutup jendela utama hanya menyembunyikannya.

- [ ] **Step 1: Test gagal** (modul masing-masing):

```rust
#[test] fn embedded_config_is_valid() { let c = DesktopConfig::embedded(); assert_eq!(c.ui.tick_ms, 1000);
    assert!(c.apps.macos.always_allowed.contains(&"id.pray1st.desktop".into()));
    assert!(c.apps.macos.always_allowed.contains(&"com.apple.systempreferences".into()));
    assert!(c.apps.macos.never_allowed.is_empty()); }
#[test] fn config_rejects_zero_and_empty_lists() {
    let bad = include_str!("../config/desktop.toml").replace("tick_ms = 1000", "tick_ms = 0");
    assert!(DesktopConfig::from_toml_str(&bad).is_err()); }
#[test] fn prefs_survive_garbage_and_round_trip() {
    let d = temp_dir("prefs"); std::fs::write(d.join("prefs.toml"), "nonsense = [").unwrap();
    assert_eq!(Prefs::load(&d.join("prefs.toml")), Prefs::default());
    let p = Prefs { welcomed: true, manual_kabkota: Some("1301".into()), ..Prefs::default() };
    p.save(&d.join("prefs.toml")).unwrap(); assert_eq!(Prefs::load(&d.join("prefs.toml")), p); }
#[test] fn second_instance_action() {
    assert_eq!(super::second_instance_action(&["--autostart".into()]), SecondAction::Wait);
    assert_eq!(super::second_instance_action(&[]), SecondAction::Forward("show".into()));
    assert_eq!(super::second_instance_action(&["--cmd".into(), "jump lock".into()]), SecondAction::Forward("jump lock".into())); }
#[test] fn inbox_round_trip() { let d = temp_dir("inbox"); push_inbox(&d, "show").unwrap(); push_inbox(&d, "jump lock").unwrap();
    assert_eq!(take_inbox(&d), ["show", "jump lock"]); assert!(take_inbox(&d).is_empty()); }
#[test] fn parse_commands() { assert_eq!(parse_command("show"), Some(Command::Show));
    assert_eq!(parse_command("loc -6.2088,106.8456"), Some(Command::Loc(-6.2088, 106.8456)));
    assert_eq!(parse_command("loc 200,0"), None); assert_eq!(parse_command("rm -rf"), None); }
#[test] fn h24_patterns() { assert!(h24_from_pattern("HH:mm")); assert!(h24_from_pattern("%H:%M:%S"));
    assert!(!h24_from_pattern("h:mm a")); assert!(!h24_from_pattern("%I:%M:%S %p")); }
#[test] fn app_is_linked_and_uses_os_app_lists() {
    let a = App::new(&temp_dir("app"), DesktopConfig::embedded(), Box::new(FakeHttp::empty()), wib(1, 9, 0)).unwrap();
    let e = a.engine();
    assert_eq!(e.app_rule("id.pray1st.desktop"), AppRule::AlwaysAllowed);   // pada host macOS
    assert_eq!(e.app_rule("com.whatsapp"), AppRule::UserChoice);            // daftar Android tidak berlaku
}
```

(`app_is_linked_and_uses_os_app_lists` di-`#[cfg(target_os = "macos")]`; versi Windows/Linux ditambah di Task 12/13.)

- [ ] **Step 2: Run** `cargo test -p pray1st-desktop` → FAIL (modul belum ada).
- [ ] **Step 3: Implementasi** sesuai Keputusan/Interfaces.
- [ ] **Step 4: Run** `cargo test -p pray1st-desktop` → PASS; clippy bersih.
- [ ] **Step 5: Verifikasi Mac** — `tools/desktop/macos/bundle.sh debug && open -n --env PRAY1ST_DATA_DIR=$DATA $APP`: jendela "Pray1st" kosong 1440 × 900 (atau ≤ 90 % layar), tidak ada ikon Dock; `plutil -lint $APP/Contents/Info.plist` OK; `codesign -dv $APP 2>&1 | grep Identifier=id.pray1st.desktop`. `open -n $APP` kedua kali → tidak ada proses kedua (`pgrep -f pray1st-desktop | wc -l` = 1) dan jendela muncul lagi setelah ditutup. `$LOG` memuat `pray1st-desktop start data=…`. `$BIN --cmd "jump +5"` → log `debug jump +5`.
- [ ] **Step 6: Commit** `git add Cargo.toml Cargo.lock crates/desktop tools/desktop && git commit -m "feat(desktop): kerangka aplikasi desktop, single-instance, bundle macOS debug"`

---

### Task 3: Shell + Beranda (navigasi, kepala, chip lokasi, keadaan Beranda)

**Files:**
- Create: `crates/desktop/src/dview.rs`, `ui/shell.slint` (`SideNav`, `PageHeader`, `LocationChip`, `Panel` radius 24), `ui/home.slint`
- Modify: `crates/ui/src/i18n.rs` (kunci `D…` Beranda/shell dari tabel salinan), `crates/ui/slint/{theme.slint,tr.slint}` (token + label desktop), `docs/design/tokens.json` (token baru + pasangan kontras), `crates/desktop/ui/app.slint`, `src/ui.rs`

**Interfaces:**
- Consumes: `pray1st_ui::view::{home_view, HomeView, DayRow, notification_view, NotificationView, Phase}`, `Snapshot`, `Store::records_between`
- Produces:
  - `pray1st_ui::view::{snap_tz, clock_zone}` dijadikan `pub` (tanpa perubahan isi).
  - `pub enum Screen { Welcome, Setup, Location, Home, History, Settings, Rules, Uzur, Proof }`; `pub enum GuardStatus { Active, Limited, Off }` (dipakai Task 5).
  - `pub fn header(screen: Screen, phase: &LockPhase, now, offline: bool, guard: GuardStatus, loc: Loc) -> (String, String)` — judul/sub per layar (bagian Catatan Figma).
  - `pub fn location_chip(snap: &Snapshot, now, ip_source: bool, loc: Loc) -> (String, String)` — `("Kota Jakarta · WIB", "11:40 · Waktu setempat")`; jam = jam wilayah; tanpa wilayah: `(DNoPlace, "<jam lokal perangkat> · Waktu setempat")`; `ip_source` → baris 2 = `DIpShort`.
  - `pub struct SideGuard { pub title: String, pub body: String, pub footnote: String }`; `pub fn side_guard(guard: GuardStatus, has_schedule: bool, loc) -> Option<SideGuard>` (`Off` → `None`, seperti frame 15).
  - `pub enum RowBadge { Done, Active, Next, Scheduled, Plain }`; `pub struct DeskRow { pub name: String, pub time: String, pub status: String, pub badge: RowBadge }`; `pub fn desk_rows(home: &HomeView, phase: &LockPhase, loc) -> Vec<DeskRow>` — sholat yang sedang dikunci → `NotifLockOn` (`Active`); bebas: baris berikutnya `NextRow` (`Next`); catatan → status `HomeView` dengan "✓ " untuk tepat waktu/jamak (`Done`); belum lewat tanpa catatan → `DScheduled`; lewat tanpa catatan → "".
  - `pub enum StepState { Done, Current, Todo }`; `pub fn prep_steps(snap, now, loc) -> Option<[(String, String, StepState); 3]>` — `None` saat `Free`; langkah 1 `NotifLockOn` / `DStep1Body`, 2 `DStep2` / "Dzuhur · 11:45 WIB", 3 `DStep3` / `DProofCardBody`.
  - Slint: `AppWindow` + `in property <Screen> screen; in property <[DeskRowUi]> rows; in property <NotifUi> reminder;` dst.; `callback navigate(Screen); callback open-lock(); callback prayed(bool);` (`prayed` dipakai Task 4). Beranda memilih tata letak: `Free` = frame 14 (kartu "Sholat berikutnya" + tabel + kartu penjaga + kartu "Tetap ada"; spanduk offline hanya bila `offline`), `Locked` = frame `21:2`, `GuardStatus::Off` = frame 15 (spanduk atas `warning-container`), tanpa wilayah = layar `Location` (Task 8 menambah pencarian).

- [ ] **Step 1: Test gagal** (`dview.rs`, memakai `linked_engine`, `wib`):

```rust
#[test] fn chip_and_header_jakarta_free() {
    let mut e = linked_engine(); let s = e.snapshot(wib(1, 11, 21)).unwrap();
    assert_eq!(location_chip(&s, wib(1, 11, 21), false, Loc::ID), ("Kota Jakarta · WIB".into(), "11:21 · Waktu setempat".into()));
    assert_eq!(header(Screen::Home, &s.phase, wib(1, 11, 21), false, GuardStatus::Active, Loc::ID),
        ("Assalamu’alaikum".into(), "Ambil jeda, siapkan sholatmu.".into()));
    assert_eq!(header(Screen::Home, &s.phase, wib(1, 11, 21), true, GuardStatus::Active, Loc::EN).1, "Offline, reminders keep running"); // = OfflineTitle
}
#[test] fn header_while_locked_follows_prayer_time() {
    let mut e = linked_engine();
    let before = e.snapshot(wib(1, 11, 40)).unwrap();
    assert_eq!(header(Screen::Home, &before.phase, wib(1, 11, 40), false, GuardStatus::Active, Loc::ID).0, "Fokus untuk sholat");
    let after = e.snapshot(wib(1, 11, 50)).unwrap();
    assert_eq!(header(Screen::Home, &after.phase, wib(1, 11, 50), false, GuardStatus::Active, Loc::ID),
        ("Waktunya Dzuhur".into(), "Selesaikan sholat, lalu tekan “Saya sudah sholat”.".into()));
}
#[test] fn desk_rows_mark_active_lock_and_scheduled() {
    let mut e = linked_engine(); let now = wib(1, 11, 40); let s = e.snapshot(now).unwrap();
    let h = home_view(&s, now, false, chrono::Duration::minutes(10), &[], Loc::ID);
    let rows = desk_rows(&h, &s.phase, Loc::ID);
    assert_eq!((rows[1].status.as_str(), rows[1].badge), ("Kunci aktif", RowBadge::Active));
    assert_eq!((rows[2].status.as_str(), rows[2].badge), ("Terjadwal", RowBadge::Scheduled));
}
#[test] fn prep_steps_after_prayer_time() {
    let mut e = linked_engine(); let s = e.snapshot(wib(1, 11, 50)).unwrap();
    let st = prep_steps(&s, wib(1, 11, 50), Loc::ID).unwrap();
    assert_eq!(st[0].2, StepState::Done); assert_eq!(st[1].2, StepState::Done);
    assert_eq!((st[2].0.as_str(), st[2].2), ("Tekan “Saya sudah sholat”", StepState::Current));
    assert!(prep_steps(&e.snapshot(wib(1, 9, 0)).unwrap(), wib(1, 9, 0), Loc::ID).is_none());
}
#[test] fn side_guard_hidden_when_off() {
    assert!(side_guard(GuardStatus::Off, true, Loc::ID).is_none());
    let g = side_guard(GuardStatus::Active, true, Loc::EN).unwrap();
    assert_eq!((g.title.as_str(), g.footnote.as_str()), ("Guard on", "Schedule saved offline"));
}
#[test] fn desktop_keys_have_both_languages() {
    for k in K::ALL { assert!(!Loc::ID.t(*k).is_empty() && !Loc::EN.t(*k).is_empty(), "{k:?}"); }
    assert_eq!(Loc::EN.t(K::DPrayed), "I have prayed"); assert_eq!(Loc::ID.t(K::DPrayed), "Saya sudah sholat");
}
```

(Fixture Jakarta 1 Des 2026 = jam di frame Figma: Subuh 04:06, Terbit 05:25, Dzuhur 11:45, Ashar 15:10, Maghrib 17:58, Isya 19:13; kunci bawaan 10 menit → Dzuhur 11:35.)

- [ ] **Step 2–4:** FAIL → implementasi view model + Slint (`get_design_context` untuk `21:2`, `23:494`, `23:535` dengan `skillNames: "figma-design-to-code"`; terjemahkan ke komponen yang ada di `components.slint`, bukan posisi absolut) → PASS.
- [ ] **Step 5: Verifikasi Mac** — `--cmd "loc -6.2088,106.8456"`, lalu `--cmd "jump prelock"` (Beranda bebas, frame 14 tanpa spanduk), `jump lock` (frame `21:2`: kartu hijau muda, progres, langkah 1 aktif), `jump proof` (judul "Waktunya Dzuhur", langkah 3 aktif). Simpan `$QA/t3-home-free.png`, `t3-home-locked.png`, `t3-home-proof.png`; bandingkan dengan screenshot frame (struktur, urutan, warna). Ubah bahasa sistem ke English (Pengaturan Sistem › Umum › Bahasa & Wilayah, sementara) → teks Inggris setelah buka ulang; kembalikan. Ubah 24 jam mati → jam "11:40 AM" dalam ≤ 60 detik.
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop docs/design/tokens.json && git commit -m "feat(desktop): navigasi, kepala halaman, dan beranda sesuai Figma desktop"`

---

### Task 4: Jendela kunci, tombol "Saya sudah sholat", Bukti diterima (frame 05, 06, 09)

**Files:**
- Create: `crates/desktop/src/overlay.rs`, `ui/lock.slint` (`export component LockWindow inherits Window`, tanpa dekorasi), `ui/proof.slint`
- Modify: `src/app.rs`, `src/dview.rs`, `src/ui.rs`, `ui/app.slint`, `crates/ui/src/i18n.rs`

**Interfaces:**
- Consumes: `pray1st_ui::view::{lock_view, LockView, proof_view, ProofView}`, `pray1st_ui::proof_text::unlock_message`, `Engine::press_done`
- Produces:
  - `App::press_done(&self, jamak: bool, now) -> Result<Receipt, K>` — ambil `key` dari fase `Locked` sebelum memanggil `Engine::press_done`; `Err` = `desktop_unlock_message(&e)`; sukses mencatat `log::info!("proof button {key:?} jamak={jamak}")`. `pub struct Receipt { pub key: PrayerKey, pub at: DateTime<Utc>, pub jamak: bool }`.
  - `pub fn desktop_unlock_message(e: &UnlockError) -> K` — `ProofNotOpen` → `DProofNotOpen`, lainnya = `unlock_message`.
  - `pub struct DeskLock { pub view: LockView, pub sub: String, pub body_title: String, pub body: String, pub progress: Option<i64>, pub caption: String }`; `pub fn desk_lock(snap, now, loc) -> Option<DeskLock>` — sub `DLockSubBefore`/`DLockSubAfter` (menit dibulatkan ke atas sebelum waktu, ke bawah sesudah), body sebelum waktu `LockBeforeTitle`/`DLockBeforeBody` + progres permille, sesudah `DSubLockAfter`/`DLockAfterBody`; caption = `ProofOpensAt` sebelum waktu, `DPrayedCaption` sesudahnya.
  - `pub fn desk_proof(r: &Receipt, snap, now, loc) -> (ProofView, Vec<String>)` — `ProofView` dari `proof_view`, daftar kanan: `DReturnOnTime` (sholat yang dibuktikan), `DReturnJamak` (sholat pasangan bila jamak), `DKeptLocal`.
  - Test helper `crates/desktop/src/testsupport.rs` (`#[cfg(test)]`): `desktop_app_jakarta(dir: &Path) -> App` = `App::new(dir, DesktopConfig::embedded(), FakeHttp::with(MQ_URL, MYQURAN), wib(1, 0, 0))` + `set_location(-6.2088, 106.8456, LocSource::Os, wib(1, 0, 0))` (sebelum Task 8 ada: `engine().set_location` langsung).
  - `overlay.rs`: `pub enum Overlay { Hidden, Shown }`; `pub enum Front { Own, Locked, Allowed }`; `pub enum OverlayEvent { LockStarted, LockEnded, Front(Front), OpenRequested, ProofAccepted }`; `pub fn next_overlay(cur: Overlay, ev: OverlayEvent, can_detect_front: bool) -> Overlay`.
  - Slint `LockWindow`: properti kunci (judul, sub, hitung mundur detik, body, progres, jamak, caption, pesan galat, `proof-enabled`), `callback prayed(bool)`; menutup jendela ditolak (`CloseRequestResponse::KeepWindowShown`) selama fase `Locked`.
  - `ui.rs`: overlay `Shown` → `LockWindow.show()` di layar utama berukuran layar, lalu aktifkan aplikasi; `Hidden` → `hide()`. Penempatan level/Spaces macOS di Task 5. Tombol "Buka pengingat" (Beranda) dan menu tray (Task 6) = `OpenRequested`.

Tabel `next_overlay` (baris = event, `can_detect_front = true`; `false` hanya mengubah dua baris yang ditandai):

| Event | dari Hidden | dari Shown |
|---|---|---|
| `LockStarted` | Shown | Shown |
| `LockEnded`, `ProofAccepted` | Hidden | Hidden |
| `Front(Locked)`, `OpenRequested` | Shown | Shown |
| `Front(Allowed)` | Hidden | Hidden (`false`: Shown) |
| `Front(Own)` | Hidden | Shown |

- [ ] **Step 1: Test gagal**

```rust
#[test] fn overlay_table() {
    use Overlay::*; use OverlayEvent::*;
    assert_eq!(next_overlay(Hidden, LockStarted, true), Shown);
    assert_eq!(next_overlay(Shown, Front(super::Front::Allowed), true), Hidden);
    assert_eq!(next_overlay(Shown, Front(super::Front::Allowed), false), Shown); // Wayland: tirai
    assert_eq!(next_overlay(Shown, Front(super::Front::Own), true), Shown);
    assert_eq!(next_overlay(Hidden, Front(super::Front::Own), true), Hidden);
    assert_eq!(next_overlay(Shown, ProofAccepted, false), Hidden);
    assert_eq!(next_overlay(Shown, LockEnded, false), Hidden);
}
#[test] fn prayed_before_time_is_refused_with_desktop_text() {
    let a = desktop_app_jakarta(&temp_dir("prayed-early"));   // helper test: App + lokasi Jakarta
    let k = a.press_done(false, wib(1, 11, 40)).unwrap_err();
    assert_eq!(Loc::ID.t(k), "Waktu sholat belum masuk. Tombol bisa ditekan setelah waktunya tiba.");
}
#[test] fn prayed_after_time_records_and_frees() {
    let a = desktop_app_jakarta(&temp_dir("prayed"));
    let r = a.press_done(true, wib(1, 11, 50)).unwrap();
    assert_eq!(r.key.prayer, Prayer::Dzuhur); assert!(r.jamak);
    assert_eq!(a.engine().snapshot(wib(1, 11, 51)).unwrap().phase, LockPhase::Free);
    let s = a.engine().snapshot(wib(1, 15, 20)).unwrap();                 // Ashar ikut jamak
    assert_eq!(s.phase, LockPhase::Free);
}
#[test] fn desk_lock_texts() {
    let mut e = linked_engine();
    let b = desk_lock(&e.snapshot(wib(1, 11, 40)).unwrap(), wib(1, 11, 40), Loc::ID).unwrap();
    assert_eq!(b.sub, "Masuk 11:45 WIB · dalam 5 menit"); assert_eq!(b.caption, "Bisa dipakai mulai 11:45");
    assert_eq!(b.progress, Some(500));
    let a = desk_lock(&e.snapshot(wib(1, 11, 50)).unwrap(), wib(1, 11, 50), Loc::EN).unwrap();
    assert_eq!(a.sub, "Started 11:45 WIB · 5 min ago"); assert_eq!(a.caption, "Only unlocks this computer");
}
#[test] fn proof_footer_is_desktop() {
    let a = desktop_app_jakarta(&temp_dir("proof-footer"));
    let r = a.press_done(false, wib(1, 11, 50)).unwrap();
    let (_, lines) = desk_proof(&r, &a.engine().snapshot(wib(1, 11, 50)).unwrap(), wib(1, 11, 50), Loc::ID);
    assert_eq!(lines, ["✓  Dzuhur tercatat tepat waktu", "✓  Catatan tetap di perangkatmu"]);
}
```

(Jam berzona "11:45 WIB" berasal dari `pray1st_ui::view::clock_zone`, dijadikan `pub` di Task 3.)

- [ ] **Step 2–4:** FAIL → implementasi (Slint dari `get_design_context` `23:125`, `23:166`, `23:289`) → PASS.
- [ ] **Step 5: Verifikasi Mac** (tanpa penegakan) — `jump prelock` lalu tunggu 30 dtk → overlay muncul (`LockStarted`), tombol nonaktif, "Bisa dipakai mulai …" (`$QA/t4-lock-before.png` vs frame 05); `jump proof` → tombol aktif, centang jamak tampil untuk Dzuhur (`t4-lock-after.png` vs 06); centang + tekan → overlay hilang, jendela utama layar Bukti diterima (`t4-proof.png` vs 09: tanpa foto, "Kunci dibuka di perangkat ini."); log `proof button`. Riwayat Dzuhur = Tepat waktu, Ashar = Jamak (lihat di Task 9). Tutup overlay dengan Cmd-W saat terkunci → tetap tampil.
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop && git commit -m "feat(desktop): jendela kunci dan tombol saya sudah sholat"`

---

### Task 5: Penegakan — `trait Enforcer` + backend macOS + overlay di semua Space

**Izin macOS (keputusan, diverifikasi di Step 5):** tidak butuh Aksesibilitas maupun Perekaman Layar. Notifikasi aktivasi `NSWorkspace`, `frontmostApplication`, `runningApplications`, `NSRunningApplication.hide()`, dan mengaktifkan aplikasi sendiri adalah API publik tanpa TCC. Aksesibilitas hanya diperlukan untuk membaca/menutup jendela aplikasi lain — tidak dilakukan. Ini lebih longgar dari spec §6.4 ("butuh izin Accessibility"); dicatat di `docs/design/figma-desktop.md` (Task 14). Bila Step 5 membuktikan `hide()` gagal tanpa izin, task berhenti dan menanyakan pengguna (jangan diam-diam menambah izin).

**Perilaku macOS:**
- Cmd-Tab, klik Dock, Mission Control, klik jendela di layar lain → semuanya memicu `NSWorkspaceDidActivateApplicationNotification` → aplikasi terkunci disembunyikan + overlay `Shown`. Aplikasi yang baru diluncurkan juga lewat notifikasi aktivasi (`DidLaunch` dipantau juga untuk peluncuran tanpa aktivasi).
- Aplikasi layar penuh: `hide()` mengeluarkannya dari Space layar penuh; overlay punya `collectionBehavior = canJoinAllSpaces | fullScreenAuxiliary | stationary`, level `NSFloatingWindowLevel`, jadi tampil di Space mana pun pengguna berada.
- Beberapa layar: overlay hanya di layar utama (`NSScreen.mainScreen`, = layar dengan jendela aktif); layar lain menampilkan desktop karena aplikasi terkunci sudah tersembunyi di semua layar.
- Jaring pengaman: setiap tick saat `Locked`, `frontmost()` diperiksa ulang; aplikasi terkunci di depan → `push_away` lagi (idempoten) — menutup celah notifikasi yang terlewat.
- Saat kunci mulai (`Transition::Started`, termasuk tick pertama setelah bangun dari tidur): `sweep` menyembunyikan semua aplikasi `Regular` yang terkunci, lalu `OverlayEvent::LockStarted`.
- Aplikasi Pray1st sendiri `LSUIElement`: tidak ada Cmd-Q/Dock; dibunuh → LaunchAgent menghidupkan lagi (Task 10).

**Files:**
- Create: `crates/desktop/src/enforce/{mod.rs,macos.rs,fallback.rs}`
- Modify: `src/overlay.rs` (fungsi `place_overlay(window: &slint::Window)` per OS), `src/ui.rs`, `src/lib.rs`, `src/dview.rs`, `Cargo.toml` (deps macOS)

**Interfaces:**
- Consumes: `App::engine`, `next_overlay` (Task 4), `GuardStatus` (Task 3)
- Produces:
  - `pub struct FrontApp { pub id: String, pub regular: bool }` (Windows/Linux: `regular = true`).
  - `pub trait Enforcer { fn start(&mut self, on_front: Box<dyn Fn(FrontApp)>) -> GuardStatus; fn frontmost(&self) -> Option<FrontApp>; fn sweep(&self, locked: &dyn Fn(&str) -> bool) -> usize; fn push_away(&self, id: &str) -> bool; fn can_detect_front(&self) -> bool; }` — `on_front` dipanggil di thread utama (macOS: blok di `NSOperationQueue.mainQueue`; Windows/Linux: thread backend meneruskan lewat `slint::invoke_from_event_loop`).
  - `pub fn backend() -> Box<dyn Enforcer>` (macOS → `MacEnforcer`; lainnya `fallback::Unsupported` yang mengembalikan `GuardStatus::Off` sampai Task 12/13).
  - `pub fn front_kind(app: &FrontApp, own_id: &str, locked: Result<bool, StoreError>) -> Front` — `own_id` → `Own`; `!regular` → `Allowed`; `Err` → `Locked`; `Ok(b)` → `Locked`/`Allowed`.
  - `pub enum Transition { None, Started(PrayerKey), Ended }`; `pub fn transition(prev: Option<PrayerKey>, phase: &LockPhase) -> Transition` (kunci berganti langsung Dzuhur→Ashar = `Started(Ashar)`).
  - `App::is_locked_app(&self, id: &str, now) -> Result<bool, StoreError>` (`engine().is_app_locked`).
  - Log persis: `enforce: hide <id> ok|failed`, `enforce: sweep <n>`, `enforce: guard <Active|Limited|Off>`.

- [ ] **Step 1: Test gagal**

```rust
#[test] fn system_and_agent_apps_are_never_pushed() {
    let a = desktop_app_jakarta(&temp_dir("front")); let now = wib(1, 11, 40);
    let f = |id: &str, regular| front_kind(&FrontApp { id: id.into(), regular }, "id.pray1st.desktop", a.is_locked_app(id, now));
    assert_eq!(f("id.pray1st.desktop", true), Front::Own);
    assert_eq!(f("com.apple.finder", true), Front::Allowed);
    assert_eq!(f("com.apple.FaceTime", true), Front::Allowed);
    assert_eq!(f("com.example.menubar", false), Front::Allowed);
    assert_eq!(f("com.apple.TextEdit", true), Front::Locked);
    assert_eq!(f("com.apple.systempreferences", true), Front::Allowed); // keputusan pengguna 4
}
#[test] fn store_error_locks_user_choice_only() {
    let err = || Err(StoreError::Corrupt("x".into()));
    assert_eq!(front_kind(&FrontApp { id: "com.apple.TextEdit".into(), regular: true }, "id.pray1st.desktop", err()), Front::Locked);
    // always_allowed tidak pernah sampai ke store: Engine mengembalikan Ok(false) lebih dulu
    let a = desktop_app_jakarta(&temp_dir("front-err"));
    assert_eq!(a.is_locked_app("com.apple.finder", wib(1, 11, 40)).unwrap(), false);
}
#[test] fn transition_after_sleep_gap() {
    let mut e = linked_engine();
    let dz = match e.snapshot(wib(1, 11, 40)).unwrap().phase { LockPhase::Locked { key, .. } => key, _ => panic!() };
    // tidur 09:00 → bangun 11:40: tick pertama setelah bangun melihat Started
    assert_eq!(transition(None, &e.snapshot(wib(1, 11, 40)).unwrap().phase), Transition::Started(dz));
    assert_eq!(transition(Some(dz), &e.snapshot(wib(1, 11, 41)).unwrap().phase), Transition::None);
    // tidur 11:40 → bangun 16:00 (lewat akhir Dzuhur dan kunci Ashar 15:00 sudah berjalan)
    assert!(matches!(transition(Some(dz), &e.snapshot(wib(1, 15, 20)).unwrap().phase), Transition::Started(k) if k.prayer == Prayer::Ashar));
    // Isya berakhir tengah malam (±23:02); 01:00 hari berikutnya bebas
    let ashar = match e.snapshot(wib(1, 15, 20)).unwrap().phase { LockPhase::Locked { key, .. } => key, _ => panic!() };
    assert_eq!(transition(Some(ashar), &e.snapshot(wib(2, 1, 0)).unwrap().phase), Transition::Ended);
}
```

- [ ] **Step 2–3:** FAIL → implementasi `MacEnforcer` (objc2: `NSWorkspace::sharedWorkspace()`, `notificationCenter().addObserverForName_object_queue_usingBlock` dengan `NSWorkspaceDidActivateApplicationNotification` dan `NSWorkspaceDidLaunchApplicationNotification`, `userInfo[NSWorkspaceApplicationKey]` → `bundleIdentifier`, `activationPolicy() == Regular`; `runningApplicationsWithBundleIdentifier(id)` → `hide()`), `place_overlay` macOS (`slint::winit_030::WinitWindowAccessor::with_winit_window` → `raw_window_handle` AppKit → `NSView.window()` → `setLevel(NSFloatingWindowLevel)`, `setCollectionBehavior(...)`, frame = `NSScreen.mainScreen.frame`; `NSApplication.activate()`), dan sambungan di `ui.rs` (tick: `transition` → `sweep` → `LockStarted`; `on_front` → `front_kind` → `push_away` bila `Locked` → `next_overlay`).
- [ ] **Step 4: Run** `cargo test -p pray1st-desktop` → PASS; `cargo tree -p pray1st-desktop -i objc2` → satu versi.
- [ ] **Step 5: Verifikasi Mac** (TextEdit + Safari terbuka, FaceTime tersedia; data QA berlokasi Jakarta):
  1. `: > $LOG; $BIN --cmd "jump lock"` → dalam ≤ 2 dtk TextEdit dan Safari tersembunyi, overlay hijau di depan; log `enforce: sweep 2` dan tidak ada dialog izin TCC apa pun.
  2. Cmd-Tab ke TextEdit → ia hilang lagi, overlay di depan (`lsappinfo … front` = `id.pray1st.desktop`); log `enforce: hide com.apple.TextEdit ok`.
  3. Cmd-Tab ke FaceTime → FaceTime di depan dan **overlay turun**; Finder bisa dipakai.
  4. Safari layar penuh (Ctrl-Cmd-F) sebelum `jump lock`, lalu kunci → Safari keluar dari Space-nya; geser ke Space lain dengan Ctrl-→ → overlay ikut tampil.
  5. Dua layar (bila ada monitor eksternal; bila tidak, tulis "tidak diuji"): overlay di layar aktif, TextEdit tersembunyi di layar lain juga.
  6. `jump proof` → tekan "Saya sudah sholat" → overlay hilang, TextEdit bisa dibuka lagi (tidak ada `enforce: hide` baru).
  7. Mode tidur: `jump prelock`, tutup laptop/`pmset sleepnow`, bangun setelah waktu kunci (atau `jump lock` setelah bangun) → tick pertama menyapu (log `enforce: sweep`).
  Simpan `$QA/t5-overlay-fullscreen.png`.
- [ ] **Step 6: Commit** `git add crates/desktop && git commit -m "feat(desktop): penegak macOS menyembunyikan aplikasi terkunci tanpa izin khusus"`

---

### Task 5b: Dock disembunyikan dan pindah aplikasi diblokir selama jendela kunci (keputusan pengguna 6)

**Keputusan:** selama jendela kunci tampil dan Pray1st aktif, `NSApp.presentationOptions = HideDock | HideMenuBar | DisableProcessSwitching | DisableHideApplication | DisableAppleMenu` (`overlay::KIOSK`). Kombinasi sah menurut AppKit: `DisableProcessSwitching` dan `HideMenuBar` wajib bersama `HideDock` (kombinasi tidak sah melempar exception). **Tidak** memakai `DisableForceQuit` (Cmd-Opt-Esc tetap jalan darurat untuk aplikasi yang hang) dan **tidak** `DisableSessionTermination` (log out/matikan tetap bisa). Opsi sebelumnya disimpan dan dipulihkan saat jendela kunci turun (bukti diterima, akhir jendela, aplikasi yang boleh di depan, tutup jendela di luar kunci). AppKit menerapkan opsi hanya selama Pray1st aplikasi aktif; aplikasi lain di depan membawa opsinya sendiri. Pray1st adalah agen (`LSUIElement`): di macOS 27 opsi agen diabaikan sebagian (menu bar dan pengalih Cmd-Tab tetap muncul), jadi selama opsi dinaikkan Pray1st menjadi aplikasi `Regular` (`setActivationPolicy(Regular)` + aktif), lalu kembali `Accessory`.

Aplikasi yang selalu boleh tetap bisa dicapai (spec: tidak pernah terjebak): panel "Tetap bisa dihubungi" di jendela kunci mendapat baris **"Tetap bisa dibuka: <nama>"** dan satu tombol **"Buka <nama>"** per aplikasi `apps.<os>.openable` di `desktop.toml` yang terpasang (macOS: `["net.whatsapp.WhatsApp", "desktop.WhatsApp", "com.apple.FaceTime", "com.apple.AddressBook"]`, harus bagian dari `always_allowed`; dicari lewat `NSWorkspace.URLForApplicationWithBundleIdentifier`, nama dari `Info.plist`, Kontak memakai `K::DChipContacts`, satu tombol per nama). Tombol membuka aplikasi lewat `NSWorkspace.openApplicationAtURL_configuration_completionHandler`; aktivasinya menurunkan jendela kunci seperti aplikasi boleh lainnya (dan opsi pulih). Kembali ke aplikasi terkunci → penegak menyembunyikannya lagi dan jendela kunci naik. Mission Control (F3/Ctrl-↑) tidak diblokir `DisableProcessSwitching`; bila pengguna memilih aplikasi terkunci di sana, penegak menyembunyikannya.

**Files:**
- Modify: `src/overlay.rs` (`KIOSK`, `set_kiosk`), `src/ui.rs` (`show_lock` → `set_kiosk(true)` + `set_openable`; turun → `set_kiosk(false)`; `open_allowed`), `src/apps/mod.rs` (`installed_of`, `open`), `src/dview.rs` (`openable`), `src/config.rs` + `desktop.toml` (`openable`), `ui/lock.slint` (`OpenableApp`, `open-app`), `crates/ui/src/i18n.rs` (`DOpenableLine`, `DOpenApp`), `Cargo.toml` (fitur `NSURL`)

**Teks (persis):** `DOpenableLine` = "Tetap bisa dibuka: {}" / "Can still be opened: {}"; `DOpenApp` = "Buka {}" / "Open {}" (label pembaca layar tiap tombol). Gaya: baris teks `Type.small` `medium` lalu satu baris tombol chip bernama aplikasi (`OpenChip`: chip Figma "Lock details" — tinggi `Size.chip-row`, radius 10, `Type.caption` `medium` warna `primary` — berlatar `surface` bergaris `progress-track` karena panelnya sudah tonal). Tiga tombol bertumpuk (`DeskButton`) terpotong di layar 1440×900 saat ada pilihan jamak, jadi dipakai chip satu baris.

- [x] **Step 1: Test** — `kiosk_options_are_a_valid_escape_keeping_combination` (HideDock ada bila DisableProcessSwitching/HideMenuBar; tanpa DisableForceQuit/DisableSessionTermination), `openable_apps_line_and_buttons` (ID/EN persis, satu WhatsApp, Kontak), `installed_of_keeps_order_and_skips_missing`, `embedded_config_is_valid` (`openable`), `config_rejects_zero_and_empty_lists` (`openable` di luar `always_allowed` ditolak).
- [x] **Step 2: Implementasi** sesuai keputusan di atas.
- [x] **Step 3: Verifikasi Mac** (macOS 27.2, layar 1440×900 pt; data QA di scratchpad, `allowed_apps` berisi semua aplikasi pengguna, hanya Chess yang dikunci; build debug ad hoc):
  1. Versi pertama (agen `LSUIElement` tanpa ganti policy): log `kiosk on: system options 0x13a` tetapi menu bar Chrome tetap tampil dan Cmd-Tab memunculkan pengalih → diganti ke policy `Regular` selama kiosk.
  2. `jump lock` → `kiosk on: system options 0x13a`; tangkapan layar tanpa Dock dan tanpa menu bar (`target/desktop/qa/5b-kiosk-on.png`, `5b-lock-chips.png`); Cmd-Tab sintetis → tidak ada pengalih, `front` tetap `id.pray1st.desktop` (`5b-after-cmdtab.png`).
  3. Ctrl-↑ sintetis selama kiosk → Mission Control tidak terbuka (`5b-mission-control.png`; dokumentasi AppKit: `DisableProcessSwitching` juga mematikan Exposé). Gerakan trackpad sungguhan tidak diuji.
  4. Tombol chip "FaceTime" → log `open com.apple.FaceTime -> true`, FaceTime di depan, `overlay Hidden on Front(Allowed)`, `kiosk off`.
  5. `open -a Chess` (dikunci) → `enforce: hide com.apple.Chess ok`, `overlay Shown on Front(Locked)`, `kiosk on`.
  6. Akhir jendela → `overlay Hidden on LockEnded`, `kiosk off`; Dock dan menu bar kembali.
  Temuan: aplikasi yang boleh tetap bisa mengaktifkan dirinya sendiri (VS Code naik ±5 dtk setelah overlay tampil, log `front: com.microsoft.VSCode allowed`) dan menurunkan overlay; aplikasi terkunci yang mengaktifkan diri tetap disembunyikan lagi.
- [x] **Step 4: Commit** `feat(desktop): sembunyikan Dock dan blokir pindah aplikasi selama jendela kunci`

---

### Task 6: Tray + hitung mundur + aturan keluar

**Files:**
- Create: `crates/desktop/src/tray.rs`, `crates/desktop/assets/tray-template.png` (36 × 36, monokrom dari `docs/design/icon/figma-app-logo-glyph.svg`, dibuat sekali: `rsvg-convert -w 36 -h 36` — pasang `librsvg` via Homebrew hanya dengan izin pengguna; tanpa itu ekspor dari Figma node `21:139` ukuran 36 px)
- Modify: `src/ui.rs`, `src/lib.rs`, `Cargo.toml` (`tray-icon`, `image` feature `png`), `crates/ui/src/i18n.rs`

**Interfaces:**
- Consumes: `Snapshot`, `Countdown`, `Settings::lead_minutes`, `Loc::clock`, `overlay::OverlayEvent::OpenRequested`, `App::press_done`
- Produces:
  - `pub fn hms(secs: i64) -> String` — `"00:23:14"`, jam bisa > 24 (`"26:00:00"`), negatif → `"00:00:00"`.
  - `pub struct TrayView { pub title: String, pub line1: String, pub line2: String, pub prayed_enabled: bool, pub quit_enabled: bool }`; `pub fn tray_view(snap: &Snapshot, now, lead_minutes: [u32; 5], uzur: bool, loc) -> TrayView`:
    - tanpa wilayah: title `""`, line1 `NotifWaitingTitle`, line2 `""`.
    - bebas: title `"{sholat} {hms(sampai waktu sholat)}"`, line1 `DTrayNext` (`"Dzuhur  11:45 — dalam 00:23:14"`), line2 `DTrayLock` atau `NoLock` bila `until_lock = None`.
    - terkunci sebelum waktu: title `"{sholat} {hms}"`, line1 `DTrayLocked`, line2 `NotifUntilPrayer` + hitung mundur (`"menuju waktu sholat 00:05:00"`).
    - terkunci sesudah waktu: title = `LockAfter` (`"Waktunya Dzuhur"`), line1 sama, line2 `DTrayEnds` (`"Berakhir 15:10"`), `prayed_enabled = true`.
    - `quit_enabled = !Locked`.
  - Menu tray (`muda`): `line1` (nonaktif), `line2` (nonaktif), pemisah, `DTrayOpen`, `DPrayed` (aktif hanya `prayed_enabled`; memanggil `App::press_done(false, now)` — jamak hanya dari overlay), pemisah, `DTrayQuit` (aktif hanya `quit_enabled`; `slint::quit_event_loop()`). Title macOS lewat `TrayIcon::set_title` tiap tick; Windows/Linux lewat `set_tooltip("{line1}\n{line2}")`. Ikon template macOS (`with_icon_as_template(true)`).
  - Tray dibuat di thread utama setelah event loop berjalan (`slint::Timer::single_shot(Duration::ZERO, …)`); event menu lewat `MenuEvent::set_event_handler` → `slint::invoke_from_event_loop`. (Linux di Task 13: GTK di thread sendiri.)

- [ ] **Step 1: Test gagal**

```rust
#[test] fn hms_formats() { assert_eq!(hms(1394), "00:23:14"); assert_eq!(hms(93600), "26:00:00"); assert_eq!(hms(-5), "00:00:00"); }
#[test] fn tray_free_before_dzuhur() {
    let mut e = linked_engine(); let now = wib(1, 11, 21);
    let t = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], false, Loc::ID);
    assert_eq!(t.title, "Dzuhur 00:24:00");
    assert_eq!(t.line1, "Dzuhur  11:45 — dalam 00:24:00");
    assert_eq!(t.line2, "Kunci mulai — dalam 00:14:00  (10 mnt sebelum)");
    assert!(t.quit_enabled && !t.prayed_enabled);
}
#[test] fn tray_locked_after_prayer_time_12h_english() {
    let mut e = linked_engine(); let now = wib(1, 11, 50);
    let t = tray_view(&e.snapshot(now).unwrap(), now, [10; 5], false, Loc { lang: Lang::En, h24: false });
    assert_eq!(t.title, "Time for Dhuhr");
    assert_eq!(t.line2, "Ends 3:10 PM");
    assert!(t.prayed_enabled && !t.quit_enabled);
}
```

- [ ] **Step 2–4:** FAIL → implementasi → PASS.
- [ ] **Step 5: Verifikasi Mac** — menu bar menampilkan ikon + "Dzuhur 00:24:00" yang berdetak tiap detik; menu berisi dua baris + aksi. `jump lock` → "Keluar" abu-abu; `jump proof` → "Saya sudah sholat" aktif dan berfungsi dari tray (overlay hilang). Bebas → "Keluar" menutup proses (`pgrep` kosong). Mode gelap menu bar: ikon template berubah warna sendiri. `$QA/t6-tray.png`.
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop && git commit -m "feat(desktop): tray dengan hitung mundur sholat dan kunci"`

---

### Task 7: Notifikasi (frame 16)

**Files:**
- Create: `crates/desktop/src/notify/{mod.rs,macos.rs,other.rs}`
- Modify: `config.rs` + `desktop.toml` (`[notify] before_lock_mins = 10, late_grace_secs = 120`), `src/ui.rs`, `Cargo.toml` (`objc2-user-notifications` macOS; `notify-rust` Windows/Linux), `crates/ui/src/i18n.rs`

**Keputusan:** notifikasi OS tidak bisa menghitung mundur hidup, jadi isinya memakai jam absolut dan hitung mundur tetap di tray (penyimpangan dari pratinjau frame 16, dicatat). Empat jenis: `Soon` (pada `lock_start − before_lock_mins`): judul `"{sholat} {jam}"`, isi `NotifLockStarts` + `"\n"` + `DNotifSoonBody`; `LockStarted` (pada `lock_start`): judul `NotifLockOn`, isi `DNotifLockBody`; `PrayerTime` (pada waktu sholat saat masih terkunci): judul `LockAfter`, isi `DNotifPrayed`; `GuardOff` (saat penjaga berubah ke `Off`): judul `GuardOffTitle`, isi `GuardInactive`. Tidak ada notifikasi kunci selama uzur atau untuk sholat yang tidak akan mengunci. Klik notifikasi → `Command::Show` (macOS: delegate `UNUserNotificationCenterDelegate didReceiveNotificationResponse`; jendela kunci bila terkunci, kalau tidak Beranda).

**Interfaces:**
- Produces:
  - `pub enum NoticeKind { Soon, LockStarted, PrayerTime, GuardOff }`; `pub struct Notice { pub kind: NoticeKind, pub key: Option<PrayerKey>, pub title: String, pub body: String }`.
  - `pub struct Notifier { sent: HashSet<(NoticeKind, Option<PrayerKey>)>, guard_was: Option<GuardStatus> }`; `Notifier::tick(&mut self, snap: &Snapshot, now, guard: GuardStatus, cfg: &NotifyConfig, loc: Loc) -> Vec<Notice>` — tiap jenis sekali per kunci; dibuang bila `now − saatnya > late_grace_secs`; set `sent` dipangkas ke kunci hari ini dan kemarin.
  - `pub fn post(n: &Notice)` — macOS `UNUserNotificationCenter.currentNotificationCenter().addNotificationRequest_withCompletionHandler` (id = `"{kind:?}-{key}"`), lainnya `notify_rust::Notification::new().appname("Pray1st").summary(..).body(..).show()`. Dipanggil di luar mutex Engine, di thread latar (`std::thread::spawn`) agar tick tidak tertahan.
  - `pub fn request_permission(done: Box<dyn FnOnce(PermState) + Send>)` dan `pub fn permission(done: …)`; `pub enum PermState { Unknown, Granted, Denied }` (Windows/Linux selalu `Granted`).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn notices_fire_once_in_order() {
    let mut e = linked_engine(); let mut n = Notifier::default(); let cfg = NotifyConfig { before_lock_mins: 10, late_grace_secs: 120 };
    let at = |h, m, e: &mut Engine, n: &mut Notifier| n.tick(&e.snapshot(wib(1, h, m)).unwrap(), wib(1, h, m), GuardStatus::Active, &cfg, Loc::ID);
    assert!(at(11, 20, &mut e, &mut n).is_empty());
    let s = at(11, 25, &mut e, &mut n); assert_eq!(s[0].kind, NoticeKind::Soon);
    assert_eq!(s[0].title, "Dzuhur 11:45"); assert!(s[0].body.starts_with("Kunci mulai 11:35 (10 mnt sebelum)"));
    assert!(at(11, 26, &mut e, &mut n).is_empty());
    assert_eq!(at(11, 35, &mut e, &mut n)[0].kind, NoticeKind::LockStarted);
    let p = at(11, 45, &mut e, &mut n); assert_eq!((p[0].kind, p[0].title.as_str()), (NoticeKind::PrayerTime, "Waktunya Dzuhur"));
}
#[test] fn late_notices_are_dropped() {
    let mut e = linked_engine(); let mut n = Notifier::default(); let cfg = NotifyConfig { before_lock_mins: 10, late_grace_secs: 120 };
    // bangun 13:00: Soon/LockStarted/PrayerTime Dzuhur semuanya basi
    assert!(n.tick(&e.snapshot(wib(1, 13, 0)).unwrap(), wib(1, 13, 0), GuardStatus::Active, &cfg, Loc::ID).is_empty());
}
#[test] fn guard_off_notice_once() {
    let mut e = linked_engine(); let mut n = Notifier::default(); let cfg = NotifyConfig { before_lock_mins: 10, late_grace_secs: 120 };
    let s = e.snapshot(wib(1, 9, 0)).unwrap();
    assert!(n.tick(&s, wib(1, 9, 0), GuardStatus::Active, &cfg, Loc::ID).is_empty());
    let g = n.tick(&s, wib(1, 9, 0), GuardStatus::Off, &cfg, Loc::ID);
    assert_eq!(g[0].body, "Penjaga kunci mati — buka aplikasi untuk mengaktifkan");
    assert!(n.tick(&s, wib(1, 9, 1), GuardStatus::Off, &cfg, Loc::ID).is_empty());
}
```

- [ ] **Step 2–4:** FAIL → implementasi → PASS.
- [ ] **Step 5: Verifikasi Mac** — dari bundle: dialog izin notifikasi muncul saat diminta (Task 10 memasang tombolnya; sementara minta saat start bila `Unknown`). `jump prelock` dengan `before_lock_mins` default → notifikasi `Soon` (Pusat Notifikasi, `$QA/t7-soon.png`); `jump lock` → "Kunci aktif"; `jump proof` → "Waktunya Dzuhur"; klik → overlay di depan. Matikan izin di Pengaturan Sistem › Notifikasi › Pray1st → aplikasi tidak macet, log `notify: denied`. Catat bila tanda tangan ad-hoc membuat izin hilang setelah rebuild (risiko, lihat Task 11).
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop && git commit -m "feat(desktop): notifikasi sebelum kunci, kunci aktif, waktu sholat, penjaga mati"`

---

### Task 7b: Media ditahan berhenti selama waktu sholat (keputusan pengguna 1, direvisi keputusan 7)

**Keputusan (revisi 2026-12-02, menggantikan "sekali per waktu sholat"):** "semua media" = setiap pemutar (musik, video, podcast, media browser, pemutaran latar). Sejak waktu sholat masuk sampai sholat itu dibuktikan ("Saya sudah sholat" di desktop, foto di HP) atau jendela kuncinya berakhir, semua media dijeda; bila pemutaran mulai lagi di rentang itu, dijeda lagi. Tidak pernah dilanjutkan otomatis. Rentangnya `pray1st_ui::view::media_hold(phase, now)` = `LockPhase::Locked { prayer_start <= now }`, jadi tidak ada jeda selama uzur, untuk sholat yang tercatat jamak, atau sebelum waktu masuk (kunci mulai lebih awal). Bangun dari tidur di tengah rentang tetap menjeda (tenggat `late_grace_secs` dihapus). Panggilan OS di thread latar, satu per satu (`BUSY`), di luar mutex Engine.
- Desktop: `MediaHold::tick` → `Pause` saat rentang mulai (atau sholat lain), lalu `Repause` setiap `[media] repause_secs = 3`; `media::run` menjalankannya.
- macOS: `MRMediaRemoteSendCommand(kMRPause = 1, NULL)` dimuat dinamis (bukan `kMRTogglePlayPause`); `Repause` membaca `MRMediaRemoteGetNowPlayingApplicationPID`/`…IsPlaying` (dimuat dinamis, antre `dispatch_get_global_queue`, tunggu ≤ 1 dtk) dan mengirim PAUSE kecuali pemutar diketahui diam. Sejak macOS 15.4 keduanya menjawab 0/false ke aplikasi di luar Apple (terlihat di macOS 27.2: pid 0 walau Chrome memutar audio), jadi keadaan "tidak diketahui" tetap mengirim PAUSE tiap 3 dtk (PAUSE ke pemutar yang sudah diam tidak berbuat apa-apa). API privat; bisa berhenti bekerja di macOS berikutnya.
- Windows (BELUM DIUJI, lolos `cargo clippy --target x86_64-pc-windows-msvc` modul media): `GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()` → `GetSessions()` → `TryPauseAsync()?.join()` per sesi (`Repause`: hanya sesi `PlaybackStatus == Playing`).
- Linux (BELUM DIUJI, lolos clippy `x86_64-unknown-linux-gnu` modul media): `zbus` 5 blocking, bus sesi: `ListNames` → `org.mpris.MediaPlayer2.*` → `Player.Pause` (`Repause`: hanya `PlaybackStatus == "Playing"`).
- Android: lihat keputusan 7 — `MediaHold.kt` memegang audio focus selama `media_hold` (baris 17 `serviceState`).
- QA: build debug dengan env `PRAY1ST_MEDIA_DRY` hanya mencatat `media: dry <aksi> playing=<…>` tanpa mengirim PAUSE (agar QA tidak menjeda media milik pengguna).

**Files:**
- `crates/ui/src/view.rs` (`media_hold` + test), `crates/desktop/src/media/{mod.rs,macos.rs,windows.rs,linux.rs}` (`fallback.rs` dihapus; OS lain = modul `os` sebaris), `config.rs` + `desktop.toml` (`[media] pause_at_prayer = true, repause_secs = 3`), `src/ui.rs` (tick), `Cargo.toml` (`windows` 0.62 fitur `Foundation`, `Foundation_Collections`, `Media_Control` untuk `cfg(windows)`; `zbus` 5 `blocking-api` untuk Linux)

**Interfaces:**
- `pub fn media_hold(phase: &LockPhase, now) -> bool` (pray1st-ui); `pub enum MediaAction { None, Pause, Repause }`; `pub struct MediaHold` + `tick(&mut self, phase, now, cfg: &MediaConfig) -> MediaAction`; `pub fn run(MediaAction)`; per OS `pause_all() -> usize`, `repause() -> usize`.

- [x] **Test:** `media_hold_spans_prayer_time_to_proof_or_end` (ui), `media_held_from_prayer_time_until_proof`, `media_not_held_in_uzur_after_jamak_or_when_off` (desktop), `config_rejects_zero_and_empty_lists` (`repause_secs = 0` ditolak), `service_tick_converts_to_device_time` (Android baris 17–18).
- [x] **Verifikasi Mac:** dengan `PRAY1ST_MEDIA_DRY=1`: `jump lock` (lead 0 = waktu masuk) → `media: dry Pause playing=None`, lalu `media: dry Repause playing=None` tiap 3 dtk; akhir jendela → berhenti. `playing=None` = MediaRemote tidak menjawab aplikasi non-Apple (pid 0), jadi jeda ulang tetap mengirim PAUSE. PAUSE sungguhan sudah terbukti di Task 7b awal (pemutar QA menerima `PAUSE received`); tidak diulang karena Chrome pengguna sedang memutar audio (`pmset -g assertions`).
- [x] **Verifikasi Android** (emulator Pixel_API_35, pemutar QA yang mengikuti audio focus): waktu masuk → `media hold: focus granted`, pemutar `PAUSED: focus lost (permanent)`; diputar lagi (lock screen atau launcher di depan) → `focus lost (-1)` → `focus granted` → pemutar dijeda lagi; dua kali cepat → permintaan kedua menunggu 2 dtk; foto bukti → `media hold: end` dan pemutar tidak lanjut; diputar lagi → tetap jalan. Catatan: aplikasi latar tanpa foreground service dibekukan Android (freezer), sehingga notifikasi loss-nya baru diproses saat bangun; pemutar sungguhan memakai foreground service media.
- [x] **Commit** `feat(desktop): media ditahan berhenti dari waktu sholat sampai dibuktikan`, `feat(android): audio focus menahan media dari waktu sholat sampai foto bukti`

---

### Task 8: Lokasi — CoreLocation, cadangan IP, pilihan kab/kota manual (frame 03)

**Keputusan:**
- Urutan: lokasi OS > kab/kota pilihan manual (`prefs.manual_kabkota`) > IP. Lokasi HP (spec) menyusul di Rencana 4.
- IP: `https://get.geojs.io/v1/ip/geo.json` (HTTPS, tanpa kunci API, tanpa data dikirim selain permintaan GET; layanan melihat alamat IP — tidak terhindarkan dan disebut di teks privasi). Dipakai hanya bila belum ada fix OS dalam `location.os_timeout_secs = 30` sejak start (atau izin ditolak/tidak tersedia) dan tidak ada pilihan manual; diulang tiap `location.ip_refresh_mins = 360`. Diambil di thread latar lewat `UreqHttp` (bukan `DeferredHttp`, bukan di bawah mutex).
- CoreLocation: `CLLocationManager` di thread utama, `desiredAccuracy = kCLLocationAccuracyKilometer`, `distanceFilter = core.location.significant_change_km × 1000`, `requestWhenInUseAuthorization` (macOS menampilkan dialog dari bundle), `startUpdatingLocation` selama berizin. Delegate (`define_class!`) meneruskan `(lat, lon)` ke `App::set_location(lat, lon, LocSource::Os, now)`.
- Pilihan manual: hanya kab/kota Indonesia (tabel core); pencarian tanpa beda huruf besar/kecil, awalan "KOTA "/"KAB. " diabaikan untuk peringkat, hasil awalan cocok dulu lalu urut nama, maks `location.search_limit = 8`. Memilih → `prefs.manual_kabkota = id` + `set_location(centroid)`; tombol "Izinkan lokasi" tetap ada. Chip lokasi membuka layar ini kapan saja.
- Log lokasi hanya 2 desimal: `location: os -6.21,106.85`, `location: ip -6.21,106.85`, `location: manual 1301`.

**Files:**
- Modify: `crates/core/src/region.rs` (`RegionResolver::search`, `by_id`), `crates/core/src/engine.rs` (`pub fn kabkota_search`, `pub fn kabkota_by_id` memakai `resolver()`), `crates/core/src/lib.rs` (re-export `region::KabKota`, dua fungsi), `crates/core/tests/engine.rs`
- Create: `crates/desktop/src/location/{mod.rs,macos.rs,fallback.rs}`, `crates/desktop/ui/location.slint`
- Modify: `crates/desktop/src/{app.rs,config.rs,ui.rs,dview.rs}`, `config/desktop.toml` (`[location] os_timeout_secs = 30, ip_url = "https://get.geojs.io/v1/ip/geo.json", ip_refresh_mins = 360, search_limit = 8`), `Cargo.toml` (`objc2-core-location`, `serde_json`), `crates/ui/src/i18n.rs`

**Interfaces:**
- Produces (core): `pub fn kabkota_search(query: &str, limit: usize) -> Vec<KabKota>`, `pub fn kabkota_by_id(id: &str) -> Option<KabKota>`.
- Produces (desktop):
  - `pub enum LocSource { Os, Manual, Ip }`; `pub type Fix = (f64, f64)`; `pub fn pick(os: Option<Fix>, manual: Option<Fix>, ip: Option<Fix>) -> Option<(Fix, LocSource)>`.
  - `pub fn parse_geojs(body: &str) -> Option<Fix>` (field `latitude`/`longitude` string atau angka; di luar rentang/NaN → `None`).
  - `pub fn ip_due(has_os: bool, has_manual: bool, since_start: Duration, last_ip: Option<Duration>, cfg: &LocationConfig) -> bool`.
  - `App::set_location(&self, lat, lon, src: LocSource, now) -> Result<RegionChange, LocationError>` — mengabaikan (`Ok(Unchanged)`) `Ip` bila sudah ada fix `Os` atau pilihan `Manual`, dan `Manual` bila sudah ada fix `Os` di sesi ini; menyimpan `loc_source` di memori untuk `location_chip(ip_source)`.
  - `pub enum OsLocState { Unknown, Denied, Authorized, Unavailable }`; `location::start(on_fix: Box<dyn Fn(Fix)>, on_state: Box<dyn Fn(OsLocState)>)`; `location::request()` (dialog); `location::settings_url() -> &'static str` (macOS `x-apple.systempreferences:com.apple.preference.security?Privacy_LocationServices`).
  - Slint `location.slint` (frame 03): ikon pin, `WaitingLocation`, `AllowLocation`, `LocationHint`, tombol `LocButton`, `DManualOr`, kolom `DCitySearch` + daftar hasil, `LocationFootnote`, kartu privasi (`LocationPrivacyTitle`, `DLocPrivacyBody`, `DLocPrivacyNote`), kartu `DAfterLoc*`; bila sumber IP tampil `DIpApprox`, bila manual `DManualActive`.

- [ ] **Step 1: Test gagal**

```rust
// crates/core/tests/engine.rs
#[test] fn kabkota_search_and_lookup() {
    let r = pray1st_core::kabkota_search("jakarta", 8);
    assert_eq!(r[0].lokasi, "KOTA JAKARTA"); assert!(r.len() <= 8);
    assert!(pray1st_core::kabkota_search("JAKARTA", 8).iter().any(|k| k.id == "1301"));
    assert_eq!(pray1st_core::kabkota_by_id("1301").unwrap().lokasi, "KOTA JAKARTA");
    assert!(pray1st_core::kabkota_search("zzzz", 8).is_empty());
}
// crates/desktop/src/location/mod.rs
#[test] fn pick_order() {
    let (os, man, ip) = (Some((-6.2, 106.8)), Some((-6.9, 107.6)), Some((1.3, 103.8)));
    assert_eq!(pick(os, man, ip), Some(((-6.2, 106.8), LocSource::Os)));
    assert_eq!(pick(None, man, ip), Some(((-6.9, 107.6), LocSource::Manual)));
    assert_eq!(pick(None, None, ip), Some(((1.3, 103.8), LocSource::Ip)));
    assert_eq!(pick(None, None, None), None);
}
#[test] fn ip_parse_rejects_garbage() {
    assert_eq!(parse_geojs(r#"{"latitude":"-6.1750","longitude":"106.8286","country_code":"ID"}"#), Some((-6.175, 106.8286)));
    assert_eq!(parse_geojs(r#"{"latitude":"nan","longitude":"1"}"#), None);
    assert_eq!(parse_geojs(r#"{"latitude":"95","longitude":"1"}"#), None);
    assert_eq!(parse_geojs("<html>"), None);
}
#[test] fn ip_only_without_os_or_manual() {
    let c = DesktopConfig::embedded().location;
    assert!(!ip_due(false, false, Duration::seconds(10), None, &c));
    assert!(ip_due(false, false, Duration::seconds(31), None, &c));
    assert!(!ip_due(true, false, Duration::seconds(31), None, &c));
    assert!(!ip_due(false, true, Duration::seconds(31), None, &c));
    assert!(!ip_due(false, false, Duration::hours(1), Some(Duration::minutes(5)), &c));
}
#[test] fn manual_does_not_override_os() {
    let a = App::new(&temp_dir("manual"), DesktopConfig::embedded(), Box::new(FakeHttp::empty()), wib(1, 9, 0)).unwrap();
    a.set_location(-6.2088, 106.8456, LocSource::Os, wib(1, 9, 0)).unwrap();
    assert_eq!(a.set_location(-6.9, 107.6, LocSource::Manual, wib(1, 9, 1)).unwrap(), RegionChange::Unchanged);
    assert_eq!(a.set_location(1.3, 103.8, LocSource::Ip, wib(1, 9, 2)).unwrap(), RegionChange::Unchanged);
    assert_eq!(a.engine().snapshot(wib(1, 9, 3)).unwrap().region.unwrap().kabkota.unwrap().id, "1301");
}
```

(`App::set_location` mengabaikan sumber yang kalah urutan dengan `Ok(RegionChange::Unchanged)` tanpa menyentuh Engine; sumber `Os` tidak pernah diabaikan.)

- [ ] **Step 2–4:** FAIL → implementasi → PASS (`cargo test -p pray1st-core -p pray1st-desktop`).
- [ ] **Step 5: Verifikasi Mac** — data QA baru (`rm -rf $DATA`): dialog lokasi "Pray1st" (bukan Terminal) muncul; Izinkan → Beranda Jakarta (atau kota sebenarnya) ≤ 30 dtk, log `location: os`. Ulangi dengan `tccutil reset Location id.pray1st.desktop` lalu Tolak → setelah 30 dtk log `location: ip`, chip "Perkiraan dari alamat internet". Matikan Wi-Fi sejak start + tolak → layar Location (frame 03, `$QA/t8-location.png`); ketik "bandung" → pilih "KOTA BANDUNG" → jadwal muncul dari hitungan offline ("Hitungan offline"), log `location: manual`. Wi-Fi hidup lagi → sumber berganti ke myquran dalam ≤ 1 jam atau saat `refresh`.
- [ ] **Step 6: Commit** `git add crates/core crates/ui crates/desktop && git commit -m "feat(desktop): lokasi CoreLocation, cadangan IP, dan pilihan kab/kota manual"`

---

### Task 9: Riwayat, Pengaturan, Aturan aplikasi, Mode uzur (frame 10–13)

**Files:**
- Create: `crates/desktop/src/apps/{mod.rs,macos.rs,fallback.rs}`, `ui/history.slint`, `ui/settings.slint` (`SettingsScreen`, `RulesScreen`, `UzurScreen`)
- Modify: `src/{dview.rs,ui.rs}`, `Cargo.toml` (`plist` macOS), `crates/ui/src/i18n.rs`

**Interfaces:**
- Consumes: `history::{load_history, HistoryDay, CellKind}` (`journal_dir` = `<data>/journal`, tidak pernah ada → tanpa thumbnail), `settings_view::{app_rows, filter_rows, stepped, change_lead, lead_rows, settings_message, LANGUAGES, AppState}`, `App::{set_uzur, set_language}`
- Produces:
  - `apps::installed() -> Vec<(String, String)>` (id, nama) — macOS: `/Applications`, `/Applications/Utilities`, `/System/Applications`, `/System/Applications/Utilities`, `~/Applications` (satu tingkat + satu subfolder), `*.app/Contents/Info.plist`; dijalankan di thread latar saat layar Aturan dibuka, hasil di-cache sampai layar ditutup.
  - `pub fn app_from_info_plist(v: &plist::Value) -> Option<(String, String)>` — `CFBundleIdentifier` wajib; nama `CFBundleDisplayName` → `CFBundleName` → `None`; `LSUIElement`/`LSBackgroundOnly` true → `None`.
  - `pub fn today_summary(day: &HistoryDay, loc) -> Vec<(usize, String)>` — hitungan per `CellKind` urut OnTime, Jamak, Uzur, Missed, NotYet; nol dilewati; label `OnTime`, `Jamak`, `Uzur`, `Missed`, `DNotYetTime`.
  - `pub fn join_names(names: &[&str], loc) -> String` — ID: `A`, `A dan B`, `A, B, dan C`, `A, B, C, dan N lainnya`; EN: `A`, `A and B`, `A, B and C`, `A, B, C and N more`.
  - `pub fn policy_lines(rows: &[AppRow], loc) -> (String, String)` — `DPolicyLocked`(nama `Locked`) dan `DPolicyFree`(nama `Allowed`); string kosong bila tidak ada.
  - Pengaturan: perubahan langsung lewat `change_lead`/`set_uzur`/`set_language`; saat `Locked` semua kontrol nonaktif dan kartu `DOutsideLock` menampilkan `SettingsLocked`; tidak ada tombol "Simpan pengaturan". Kartu izin: `PermsAllOn`/`PermsIncomplete` + `DManagePerms` → layar Setup (Task 10).
  - Aturan: baris saklar dengan `DOn`/`DOff`; `AlwaysAllowed` → `FixedAllowed`, `NeverAllowed` → `FixedLocked`; kolom cari `SearchApps` (`filter_rows`); kartu `SystemTitle`/`DSystemBody`/`DSystemReach`; kartu `DPolicyTitle` dengan `policy_lines`, `DPolicySettings`, `DPolicyOutside`.
  - Uzur: kartu aktif (`UzurOnOverline`, saklar, `UzurOnTitle`, `UzurOnBody`, `UzurOff`) atau mati (`DUzurOffOverline`, `DUzurOn`); kartu `UzurChanges*`; kartu `DScheduleRuns` dengan 5 jam sholat; kartu `DBeforeTitle` (`UzurChangesNote`, `UzurOffNote`, warna `warning-container`).

- [ ] **Step 1: Test gagal**

```rust
#[test] fn info_plist_rules() {
    let v = |s: &str| plist::Value::from_reader_xml(s.as_bytes()).unwrap();
    let chrome = v(r#"<plist><dict><key>CFBundleIdentifier</key><string>com.google.Chrome</string><key>CFBundleName</key><string>Google Chrome</string></dict></plist>"#);
    assert_eq!(app_from_info_plist(&chrome), Some(("com.google.Chrome".into(), "Google Chrome".into())));
    let agent = v(r#"<plist><dict><key>CFBundleIdentifier</key><string>x.agent</string><key>CFBundleName</key><string>A</string><key>LSUIElement</key><true/></dict></plist>"#);
    assert_eq!(app_from_info_plist(&agent), None);
}
#[test] fn join_names_both_languages() {
    assert_eq!(join_names(&["Chrome", "Instagram"], Loc::ID), "Chrome dan Instagram");
    assert_eq!(join_names(&["A", "B", "C"], Loc::ID), "A, B, dan C");
    assert_eq!(join_names(&["A", "B", "C", "D", "E"], Loc::ID), "A, B, C, dan 2 lainnya");
    assert_eq!(join_names(&["A", "B", "C"], Loc::EN), "A, B and C");
}
#[test] fn policy_lines_follow_rows() {
    let mut e = linked_engine();
    e.set_app_allowed("com.google.Maps", true, wib(1, 9, 0)).unwrap();
    let inst = [("com.google.Chrome", "Chrome"), ("com.burbn.instagram", "Instagram"), ("com.google.Maps", "Maps")].map(|(a, b)| (a.to_string(), b.to_string()));
    let rows = app_rows(&e, &inst, "id.pray1st.desktop", Loc::ID).unwrap();
    assert_eq!(policy_lines(&rows, Loc::ID), ("Chrome dan Instagram dijeda saat kunci aktif.".into(), "Maps tetap bisa digunakan.".into()));
}
#[test] fn summary_counts_today() {
    let a = desktop_app_jakarta(&temp_dir("summary"));
    a.press_done(false, wib(1, 11, 50)).unwrap();
    let days = load_history(&mut a.engine(), wib(1, 12, 0), 30, &a.data.join("journal"), Loc::ID).unwrap();
    let s = today_summary(&days[0], Loc::ID);
    assert!(s.contains(&(1, "Tepat waktu".into())));
    assert!(s.contains(&(3, "Belum masuk waktu".into())));   // Ashar, Maghrib, Isya
}
```

- [ ] **Step 2–4:** FAIL → implementasi (Slint dari `get_design_context` `23:330`, `23:371`, `23:412`, `23:453`) → PASS.
- [ ] **Step 5: Verifikasi Mac** — Riwayat setelah alur Task 4 (`$QA/t9-history.png` vs 10: kolom Tercatat berisi jam tombol, tanpa foto); Pengaturan `+` Dzuhur dua kali → Beranda "Kunci mulai 11:25…" (bila Dzuhur berikutnya), `jump lock` → semua kontrol nonaktif (`t9-settings-locked.png`); Aturan menampilkan aplikasi /Applications, "Pengaturan Sistem" = Tetap boleh, FaceTime/WhatsApp (bila ada) = Tetap boleh, cari "saf" → Safari; matikan TextEdit → `jump lock` → TextEdit tidak disembunyikan (log tanpa `hide com.apple.TextEdit`) (`t9-rules.png`); Uzur nyala di luar kunci → `jump lock` tidak menyembunyikan apa pun dan tray "Tidak dikunci …"; saat terkunci saklar uzur hanya bisa dimatikan (`t9-uzur.png`).
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop && git commit -m "feat(desktop): riwayat, pengaturan, aturan aplikasi, dan mode uzur"`

---

### Task 10: Sambutan + Siapkan pengingat (frame 01–02) + autostart macOS

**Keputusan:**
- `Welcome` tampil selama `prefs.welcomed == false`; "Mulai menyiapkan" → `welcomed = true` → `Setup`. `Setup` tampil saat start selama `prefs.setup_done == false`; "Buka jadwal sholat" (selalu aktif) → `setup_done = true` → Beranda/Location. Setelah itu izin yang kurang hanya tampil di kartu izin Pengaturan dan kartu penjaga.
- Baris Setup (urut): `location` (`LocTitle`/`DLocShort`; tombol `LocButton` bila `Unknown` → dialog, `DOpenSystem` bila `Denied` → URL pengaturan; selesai bila `Authorized`), `notifications` (`NotifTitle`/`NotifBody`; `NotifButton` / `DOpenSystem` → `x-apple.systempreferences:com.apple.Notifications-Settings.extension`), `guard` (`DGuardRow`/`DGuardRowBody`; `Active`/`Limited` = selesai, `Off` → `DGuardRestart`), `autostart` (`DLoginRow`/`DLoginBody`; `DLoginButton`, atau teks `DLoginDevBuild` tanpa tombol bila bukan aplikasi terpasang). Kartu kanan: `DisclosureHeadline`, `DDisclosureBody`, `DDisclosureNoRead`, `DNoSpecialPerm` (macOS saja). Kaki: `DSetupTodo`/`DSetupDone`, `DSetupFooter`, tombol `ExtraDone`.
- Autostart macOS: LaunchAgent `~/Library/LaunchAgents/id.pray1st.desktop.plist` — `Label id.pray1st.desktop`, `ProgramArguments [<exe>, --autostart]`, `RunAtLoad true`, `KeepAlive {SuccessfulExit false}`, `LimitLoadToSessionType Aqua`, `ProcessType Interactive`, `StandardErrorPath ~/Library/Logs/Pray1st/launchd.log`. Aktif: tulis berkas lalu `launchctl bootstrap gui/<uid> <plist>` (bila sudah termuat: `bootout` dulu). Instance yang dimulai launchd menunggu kunci berkas (Task 2) sehingga mengambil alih begitu yang utama mati; "Keluar" (kode 0) tidak dihidupkan lagi sampai login berikutnya. Hanya bila `current_exe` di dalam `*.app/Contents/MacOS/`. Mematikan autostart hanya di luar jendela kunci (`SettingsError::Locked`). Tidak aktif otomatis pada peluncuran pertama; hanya lewat tombol baris Setup (keputusan pengguna 3).

**Files:**
- Create: `crates/desktop/src/autostart/{mod.rs,macos.rs,fallback.rs}`, `ui/setup.slint` (`WelcomeScreen`, `SetupScreen`)
- Modify: `src/{dview.rs,ui.rs,prefs.rs}`, `crates/ui/src/i18n.rs`

**Interfaces:**
- Produces:
  - `pub struct Perms { pub location: OsLocState, pub notifications: PermState, pub guard: GuardStatus, pub autostart: bool, pub installed: bool }`; `pub struct SetupRow { pub key: &'static str, pub title: String, pub body: String, pub done: bool, pub button: Option<String> }`; `pub fn setup_rows(p: &Perms, loc) -> Vec<SetupRow>`; `pub fn all_done(p: &Perms) -> bool`.
  - `pub fn launch_agent_plist(exe: &Path, home: &Path) -> String`; `pub fn is_installed_exe(exe: &Path) -> bool`; `autostart::{enable(exe) -> io::Result<()>, disable() -> io::Result<()>, enabled() -> bool}`.

- [ ] **Step 1: Test gagal**

```rust
#[test] fn launch_agent_keeps_alive_on_failure() {
    let p = launch_agent_plist(Path::new("/Applications/Pray1st.app/Contents/MacOS/pray1st-desktop"), Path::new("/Users/u"));
    let v = plist::Value::from_reader_xml(p.as_bytes()).unwrap(); let d = v.as_dictionary().unwrap();
    assert_eq!(d["Label"].as_string(), Some("id.pray1st.desktop"));
    assert_eq!(d["KeepAlive"].as_dictionary().unwrap()["SuccessfulExit"].as_boolean(), Some(false));
    assert_eq!(d["ProgramArguments"].as_array().unwrap()[1].as_string(), Some("--autostart"));
    assert_eq!(d["StandardErrorPath"].as_string(), Some("/Users/u/Library/Logs/Pray1st/launchd.log"));
}
#[test] fn only_installed_bundle_autostarts() {
    assert!(is_installed_exe(Path::new("/Applications/Pray1st.app/Contents/MacOS/pray1st-desktop")));
    assert!(!is_installed_exe(Path::new("/Users/u/src/target/debug/pray1st-desktop")));
}
#[test] fn setup_rows_buttons() {
    let p = Perms { location: OsLocState::Denied, notifications: PermState::Unknown, guard: GuardStatus::Active, autostart: false, installed: false };
    let r = setup_rows(&p, Loc::ID);
    assert_eq!(r.iter().map(|r| r.key).collect::<Vec<_>>(), ["location", "notifications", "guard", "autostart"]);
    assert_eq!(r[0].button.as_deref(), Some("Buka pengaturan sistem"));
    assert_eq!(r[1].button.as_deref(), Some("Izinkan notifikasi"));
    assert!(r[2].done && r[2].button.is_none());
    assert_eq!((r[3].body.as_str(), r[3].button.is_none()), ("Jalan saat login hanya untuk aplikasi yang terpasang.", true));
    assert!(!all_done(&p));
}
```

- [ ] **Step 2–4:** FAIL → implementasi (Slint dari `get_design_context` `23:2`, `23:43`) → PASS.
- [ ] **Step 5: Verifikasi Mac** — `rm -rf $DATA`: Welcome (`$QA/t10-welcome.png` vs 01) → Setup (`t10-setup.png` vs 02); tiap tombol membuka dialog/pengaturan yang benar. Uji autostart dengan bundle release di `/Applications` (dari Task 11, atau salin bundle debug sementara ke `~/Applications/Pray1st.app` dan pakai jalur itu): tekan `DLoginButton` → `launchctl print gui/$(id -u)/id.pray1st.desktop | grep state` = running; `pgrep -f pray1st-desktop` = 2 (utama + penunggu); `kill -9 <pid utama>` → ≤ 2 dtk tray kembali (penunggu mengambil alih), log `start`; `kill -9` instance launchd → launchd menghidupkannya lagi ≤ 10 dtk. Logout/login → Pray1st jalan. "Keluar" di luar kunci → tidak hidup lagi sampai login. Bersihkan: matikan autostart dari Setup, hapus salinan.
- [ ] **Step 6: Commit** `git add crates/ui crates/desktop && git commit -m "feat(desktop): sambutan, izin awal, dan jalan saat login di macOS"`

---

### Task 11: Paket rilis macOS (.app universal, ikon, tanda tangan, zip/dmg)

**Tanda tangan (keputusan pengguna 2026-12-02: "Buat sertifikat pribadi (Recommended)"):** identitas tanda tangan kode buatan sendiri **"Pray1st Code Signing"** di keychain login pengguna (`~/Library/Keychains/login.keychain-db`), RSA 2048, berlaku 10 tahun, `extendedKeyUsage = codeSigning`, tanpa mengubah pengaturan kepercayaan sistem (`codesign` memakainya walau `security find-identity` menandainya `CSSMERR_TP_NOT_TRUSTED`). Dibuat ulang dengan `tools/desktop/macos/make-sign-id.sh` (kunci privat hanya ada di folder sementara yang dihapus setelah `security import … -T /usr/bin/codesign`; tidak ada kunci/sertifikat di repo). Dihapus dengan `security delete-identity -c "Pray1st Code Signing"`. `tools/desktop/macos/bundle.sh` (debug dan release) menandatangani dengan `codesign --force --options runtime --timestamp=none --sign <id>`: `PRAY1ST_SIGN_ID` bila diisi, selain itu "Pray1st Code Signing" bila ada di keychain, selain itu ad-hoc `-` (CI). Persyaratan tertunjuk (`identifier "id.pray1st.desktop" and certificate leaf = H"…"`) tetap sama antar-build, jadi jawaban izin lokasi/notifikasi tidak diminta ulang setelah setiap build. Bukan Developer ID: Mac lain tetap menolak lewat Gatekeeper (lihat catatan di bawah).

**Keputusan (asli):** tanpa akun Apple Developer → tanda tangan ad-hoc (`-`) atau identitas pribadi lewat `PRAY1ST_SIGN_ID` (mis. sertifikat "Pray1st Dev" buatan sendiri di Keychain Access — disarankan, karena tanda tangan ad-hoc berganti setiap build dan izin TCC lokasi/notifikasi bisa diminta ulang setelah pembaruan). Tanpa notarisasi: berkas yang diunduh dari internet ditolak Gatekeeper sampai pengguna klik kanan › Buka (atau `xattr -dr com.apple.quarantine /Applications/Pray1st.app`); ini ditulis di catatan rilis. Artefak: `dist/Pray1st-<versi>-macos-universal.zip` (ditto) dan `.dmg` (hdiutil UDZO, isi `Pray1st.app` + symlink `/Applications`).

**Files:**
- Create: `crates/desktop/assets/icon-1024.png` (logo frame `21:137` pada 1024 px: kotak `#135C4B` radius 22 % + glyph putih; diekspor sekali lewat `get_screenshot`/`download_assets` saat task ini, bukan sebelumnya)
- Modify: `tools/desktop/macos/bundle.sh` (mode `release`: `rustup target add x86_64-apple-darwin` sekali, build `aarch64-apple-darwin` + `x86_64-apple-darwin`, `lipo -create`, `AppIcon.icns` dari `icon-1024.png` lewat `sips` + `iconutil`, `CFBundleIconFile AppIcon`, versi dari `cargo metadata`, codesign `--options runtime` bila `PRAY1ST_SIGN_ID` diisi, `ditto -c -k --keepParent`, `hdiutil create`), `.gitignore` (`dist/`)

- [ ] **Step 1: Bangun** `tools/desktop/macos/bundle.sh release`
- [ ] **Step 2: Periksa**

```sh
lipo -archs target/desktop/Pray1st.app/Contents/MacOS/pray1st-desktop     # x86_64 arm64
codesign --verify --deep --strict target/desktop/Pray1st.app && echo signed
plutil -lint target/desktop/Pray1st.app/Contents/Info.plist
spctl -a -vv target/desktop/Pray1st.app 2>&1 | head -2                    # "rejected" diharapkan (tanpa notarisasi), dicatat
ls -l dist/                                                                # .zip + .dmg; catat ukuran
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
```

- [ ] **Step 3: Uji pasang** — buka `.dmg`, seret ke `/Applications`, jalankan dari Launchpad: ikon aplikasi di dialog izin, tidak ada ikon Dock, tray muncul; alur Task 10 (autostart) diulang dengan jalur ini. Catat apakah izin lokasi/notifikasi dari build debug terbawa atau diminta ulang.
Hasil 2026-12-02 (Mac ini): `lipo -archs` = `x86_64 arm64`; `codesign --verify --deep --strict` lolos, `Authority=Pray1st Code Signing`, flag `runtime`; `plutil -lint` OK; `spctl -a -vv` = `rejected` (diharapkan: bukan Developer ID, tanpa notarisasi). `dist/Pray1st-0.1.0-macos-universal.zip` 22 MB, `.dmg` 23 MB (berisi `Pray1st.app` + symlink `Applications`). Aplikasi dari `.dmg` yang di-mount berjalan, jendela Sambutan muncul, izin lokasi/notifikasi dari build debug bertanda tangan sama terbawa (tidak diminta ulang). Ikon `AppIcon.icns` dari `crates/desktop/assets/icon.svg` (kotak `#135C4B` 824/1024 radius 185 + glyph krem Figma 12:20 pada 62,5 %), PNG 1024 dibuat sekali dengan `rsvg-convert` dan di-commit.

Jendela instal `.dmg` (Figma 26:97, 2026-12-02): `.dmg` kini dibuat `dmgbuild==2.0.0` (venv `target/desktop/dmgbuild-venv`, dipasang sekali; menulis `.DS_Store` langsung, tanpa skrip Finder) dengan `tools/desktop/macos/dmg/settings.py`: volume "Pray1st", ikon volume `AppIcon.icns`, tampilan ikon 128 (petak ikon aplikasi 824/1024 jadi ~104 seperti desain), teks 16, pusat ikon `Pray1st.app` (247,303) dan `Applications` (683,303), toolbar/sidebar/status/path bar disembunyikan, ekstensi `.app` TIDAK disembunyikan lewat `hide_extensions` (atribut FinderInfo merusak `codesign --verify --strict`; Finder sudah menyembunyikannya secara bawaan), jendela 960×668 (judul 32 pt + isi 960×636). Latar = ekspor Figma node 26:99 1× dan 2× tanpa dua ikon dan dua judulnya (Finder menggambar yang asli), dibuat `tools/desktop/macos/dmg/make-background.py` → `background.png` + `background@2x.png` (di-commit), digabung `tiffutil -cathidpicheck` saat build. Teks hanya bahasa Inggris (jendela DMG tidak bisa dilokalkan). Dibandingkan berdampingan di Mac ini: tata letak, ikon dan latar cocok; selisih: label Finder reguler 16 pt ~6 pt lebih tinggi dari judul desain (semibold 17), ikon Applications = folder sistem dengan panah alias, bilah judul gelap saat mode gelap, dan path bar muncul bila pengguna menyalakannya global di Finder (`ShowPathbar`, menutupi baris kaki).

- [ ] **Step 4: Commit** `git add crates/desktop/assets tools/desktop .gitignore && git commit -m "build(desktop): paket macOS universal bertanda tangan ad-hoc, zip dan dmg"`

---

### Task 12: Backend Windows (dikompilasi dari Mac, BELUM DIUJI)

Sudah ada lebih dulu: `media/windows.rs` (Task 7b, revisi keputusan 7). Tombol "Tetap bisa dibuka" (Task 5b) di Windows menunggu `apps::installed_of`/`apps::open` versi Windows di task ini.

**Files:**
- Create: `crates/desktop/src/{enforce,location,apps,autostart}/windows.rs`, `crates/desktop/src/sysloc_windows.rs` (atau cabang `cfg` di `sysloc.rs`)
- Modify: `Cargo.toml` (`[target.'cfg(windows)'.dependencies] windows` fitur `Win32_UI_Accessibility`, `Win32_UI_WindowsAndMessaging`, `Win32_System_Threading`, `Win32_Foundation`, `Win32_UI_Shell`, `Win32_System_Com`, `Win32_Globalization`, `Devices_Geolocation`, `Foundation`; `notify-rust`), modul `mod.rs` masing-masing (cabang `cfg(windows)`)

**Keputusan:**
- Penegak: thread `pray1st-enforce` dengan `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, …, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)` + loop `GetMessageW`. Id = nama berkas exe huruf kecil (`QueryFullProcessImageNameW` dengan `PROCESS_QUERY_LIMITED_INFORMATION`); `applicationframehost.exe` → exe jendela anak dari proses lain (`EnumChildWindows`). `push_away` = `ShowWindow(hwnd, SW_MINIMIZE)` semua jendela top-level terlihat milik exe itu (`EnumWindows`); `sweep` sama untuk semua exe terkunci. Overlay: winit `WindowLevel::AlwaysOnTop` (HWND_TOPMOST), tanpa dekorasi, ukuran monitor utama.
- Lokasi: `Geolocator::RequestAccessAsync()?.get()`, `GetGeopositionAsync()?.get()` di thread latar; ditolak/mati → `Denied` → cadangan IP. URL pengaturan `ms-settings:privacy-location`.
- Autostart: Task Scheduler per pengguna lewat `schtasks /Create /TN "Pray1st" /XML <file> /F` — pemicu saat logon + pengulangan `PT5M` tanpa batas, `MultipleInstancesPolicy IgnoreNew`, `LogonType InteractiveToken`, aksi `<exe> --autostart` (penunggu kunci berkas membuat restart cepat; bila mati, pengulangan 5 menit memulai lagi). Tanpa kunci Run, tanpa admin. `windows.restart_minutes = 5` di `desktop.toml [autostart]`.
- Daftar aplikasi: `.lnk` di `%ProgramData%\Microsoft\Windows\Start Menu\Programs` dan `%APPDATA%\Microsoft\Windows\Start Menu\Programs` → `IShellLinkW::GetPath` → nama exe huruf kecil; nama = nama berkas `.lnk`; target bukan `.exe` dilewati; aplikasi Store (UWP) tidak terdaftar (dicatat).
- Notifikasi: `notify-rust` (AUMID PowerShell bawaan karena tanpa installer — sumber notifikasi tampil "Windows PowerShell"; dicatat).
- Locale: `GetUserDefaultLocaleName` (2 huruf pertama) + `GetLocaleInfoEx(LOCALE_STIMEFORMAT)` → `h24_from_pattern`.

**Interfaces:**
- Produces: `pub fn exe_id(path: &str) -> String` (nama berkas huruf kecil; `C:\Program Files\Google\Chrome\Application\chrome.exe` → `chrome.exe`); `pub fn task_xml(exe: &Path, user: &str, restart_minutes: u32) -> String`.

- [ ] **Step 1: Test gagal (host, modul murni tanpa `cfg(windows)`)**

```rust
#[test] fn exe_ids() { assert_eq!(exe_id(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), "chrome.exe");
    assert_eq!(exe_id(r"C:\Windows\explorer.EXE"), "explorer.exe"); }
#[test] fn task_xml_restarts_and_never_needs_admin() {
    let x = task_xml(Path::new(r"C:\Users\u\AppData\Local\Programs\Pray1st\pray1st-desktop.exe"), r"PC\u", 5);
    assert!(x.contains("<Interval>PT5M</Interval>")); assert!(x.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
    assert!(x.contains("<LogonType>InteractiveToken</LogonType>")); assert!(x.contains("--autostart"));
    assert!(!x.contains("HighestAvailable"));
}
```

- [ ] **Step 2–3:** FAIL → implementasi → PASS di host.
- [ ] **Step 4: Kompilasi silang** (butuh `brew install mingw-w64` — minta izin pengguna sebelum memasang):

```sh
rustup target add x86_64-pc-windows-gnu
cargo build -p pray1st-desktop --release --target x86_64-pc-windows-gnu
file target/x86_64-pc-windows-gnu/release/pray1st-desktop.exe    # PE32+ executable (GUI) x86-64
mkdir -p dist && (cd target/x86_64-pc-windows-gnu/release && zip -9 ../../../dist/Pray1st-<versi>-windows-x64.zip pray1st-desktop.exe)
```

Bila mingw tidak diizinkan: `cargo check -p pray1st-desktop --target x86_64-pc-windows-gnu` sejauh mungkin dan andalkan CI Windows (Task 14); catat di commit.
- [ ] **Step 5: Daftar uji manual untuk nanti** (tulis ke `docs/design/figma-desktop.md` §QA Windows, status "belum diuji"): jalankan zip di Windows 11; Edge/Notepad terkunci → diminimalkan + overlay topmost; WhatsApp tetap; Alt-Tab, Win+Tab, Snap; dua monitor; lokasi ditolak → IP; toast muncul; `schtasks /Query /TN Pray1st`; matikan proses lewat Task Manager → hidup lagi ≤ 5 menit.
- [ ] **Step 6: Commit** `git add crates/desktop Cargo.lock docs/design/figma-desktop.md && git commit -m "feat(desktop): backend Windows (dikompilasi, BELUM DIUJI)"`

---

### Task 13: Backend Linux (X11 + tirai Wayland; build di Docker, BELUM DIUJI)

Sudah ada lebih dulu: `media/linux.rs` (MPRIS, Task 7b revisi keputusan 7). Tombol "Tetap bisa dibuka" (Task 5b) menunggu `apps::installed_of`/`apps::open` versi Linux.

**Files:**
- Create: `crates/desktop/src/{enforce,location,apps,autostart}/linux.rs`, `tools/desktop/linux/build.sh`, `crates/desktop/linux/pray1st-desktop.desktop`
- Modify: `Cargo.toml` (`[target.'cfg(target_os = "linux")'.dependencies] x11rb`, `zbus` fitur `blocking-api`, `notify-rust`, `libc`), `src/tray.rs` (GTK: `gtk::init()` + `gtk::main()` di thread `pray1st-tray`, tray dibuat di thread itu; menu event tetap lewat `invoke_from_event_loop`), modul `mod.rs`

**Keputusan:**
- Sesi: `XDG_SESSION_TYPE == "wayland"` (atau `WAYLAND_DISPLAY` tanpa `DISPLAY`) → `CurtainEnforcer` (`can_detect_front = false`, `GuardStatus::Limited`; overlay `Shown` sepanjang fase `Locked`, menutup semua termasuk WhatsApp — keputusan spec). X11 → `X11Enforcer`: koneksi `x11rb`, `PropertyChangeMask` di root, perubahan `_NET_ACTIVE_WINDOW` → id = kelas `WM_CLASS` huruf kecil (cadangan `_NET_WM_PID` → `/proc/<pid>/comm`); `push_away` = `ClientMessage WM_CHANGE_STATE IconicState` ke root; `sweep` lewat `_NET_CLIENT_LIST`.
- Lokasi: GeoClue2 (`zbus` blocking): `Manager.GetClient` → `DesktopId = "pray1st-desktop"`, `RequestedAccuracyLevel = 4` (kota) → `Start` → sinyal `LocationUpdated` → `Latitude`/`Longitude`. Gagal → `Unavailable` → IP.
- Autostart: bila `systemctl --user show-environment` berhasil → unit `~/.config/systemd/user/pray1st.service` (`ExecStart=<exe> --autostart`, `Restart=on-failure`, `WantedBy=graphical-session.target`) + `systemctl --user enable pray1st.service`; selain itu `~/.config/autostart/pray1st-desktop.desktop` (tanpa restart; dicatat).
- Daftar aplikasi: `.desktop` di `/usr/share/applications`, `/usr/local/share/applications`, `~/.local/share/applications`, `/var/lib/flatpak/exports/share/applications`; `NoDisplay=true`/`Hidden=true` dilewati; id = `StartupWMClass` huruf kecil, cadangan nama dasar `Exec` pertama tanpa argumen.
- Locale: `LC_ALL` → `LC_TIME`/`LC_MESSAGES` → `LANG`; 24 jam = `setlocale(LC_TIME, "")` + `nl_langinfo(T_FMT)` → `h24_from_pattern`.
- Build: `tools/desktop/linux/build.sh` menjalankan `docker run --rm --platform linux/amd64 -v "$PWD":/src -w /src rust:1.100-bookworm bash -c "apt-get update && apt-get install -y libgtk-3-dev libxdo-dev libayatana-appindicator3-dev libxkbcommon-dev libfontconfig1-dev libdbus-1-dev && cargo build -p pray1st-desktop --release --target-dir target/linux"` lalu mengemas `dist/Pray1st-<versi>-linux-x64.tar.gz` (biner + `.desktop` + ikon PNG). `.deb`/AppImage tidak dibuat di rencana ini.

**Interfaces:**
- Produces: `pub fn parse_desktop_entry(text: &str) -> Option<(String, String)>`; `pub fn is_wayland(env: &dyn Fn(&str) -> Option<String>) -> bool`; `pub fn systemd_unit(exe: &Path) -> String`.

- [ ] **Step 1: Test gagal (host)**

```rust
#[test] fn desktop_entries() {
    let f = "[Desktop Entry]\nName=Firefox\nExec=firefox %u\nStartupWMClass=firefox\n";
    assert_eq!(parse_desktop_entry(f), Some(("firefox".into(), "Firefox".into())));
    assert_eq!(parse_desktop_entry("[Desktop Entry]\nName=X\nExec=/usr/bin/Foo --x\n"), Some(("foo".into(), "X".into())));
    assert_eq!(parse_desktop_entry("[Desktop Entry]\nName=H\nExec=h\nNoDisplay=true\n"), None);
}
#[test] fn wayland_detection() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string());
    assert!(is_wayland(&env(&[("XDG_SESSION_TYPE", "wayland")])));
    assert!(!is_wayland(&env(&[("XDG_SESSION_TYPE", "x11"), ("DISPLAY", ":0")])));
    assert!(is_wayland(&env(&[("WAYLAND_DISPLAY", "wayland-0")])));
}
#[test] fn unit_restarts_on_failure() { let u = systemd_unit(Path::new("/opt/pray1st/pray1st-desktop"));
    assert!(u.contains("Restart=on-failure")); assert!(u.contains("ExecStart=/opt/pray1st/pray1st-desktop --autostart")); }
```

- [ ] **Step 2–3:** FAIL → implementasi → PASS di host.
- [ ] **Step 4: Build Linux** — bila Docker berjalan (`docker info` sukses): `tools/desktop/linux/build.sh` → `file target/linux/release/pray1st-desktop` = `ELF 64-bit … x86-64`; bila tidak, andalkan CI (Task 14) dan catat.
- [ ] **Step 5: Daftar uji manual untuk nanti** (di `docs/design/figma-desktop.md` §QA Linux, "belum diuji"): Ubuntu X11 (Firefox diminimalkan + overlay), Ubuntu Wayland (tirai menutup semua, termasuk WhatsApp; status "Penjaga terbatas"), GNOME tanpa ekstensi AppIndicator (tray tidak tampil; jendela dibuka dengan menjalankan aplikasi lagi), GeoClue ditolak → IP, `systemctl --user status pray1st`, notifikasi D-Bus.
- [ ] **Step 6: Commit** `git add crates/desktop tools/desktop Cargo.lock docs/design/figma-desktop.md && git commit -m "feat(desktop): backend Linux X11 dan tirai Wayland (BELUM DIUJI)"`

---

### Task 14: CI tiga OS, artefak rilis, QA menyeluruh macOS vs Figma

**Files:**
- Create: `.github/workflows/desktop.yml`, `docs/design/figma-desktop.md` (bila belum dibuat Task 12)
- Modify: —

**Keputusan:** workflow `desktop.yml` dipicu `push` ke cabang `feat/plan-3-desktop`/`main` (path `crates/**`, `tools/desktop/**`) dan tag `desktop-v*`; matrix `macos-14`, `windows-2022`, `ubuntu-22.04` (apt: paket yang sama dengan `build.sh` Linux); langkah: `dtolnay/rust-toolchain@stable` (versi 1.100), `cargo test -p pray1st-core -p pray1st-ui -p pray1st-desktop`, `cargo build -p pray1st-desktop --release`, unggah biner/`.app` zip sebagai artefak. Pada tag: lampirkan `dist/*` ke GitHub Release lewat `gh release upload` (draf; rilis publik diputuskan pengguna). Tanpa rahasia (tanpa tanda tangan di CI).

- [ ] **Step 1: Tulis workflow, push cabang, tunggu** `gh run watch` → tiga job hijau; Windows/Linux = bukti kompilasi + tes host, bukan uji perilaku.
- [ ] **Step 2: QA menyeluruh macOS** dengan build release terpasang di `/Applications`, data asli dikosongkan dulu atas izin pengguna (atau `PRAY1ST_DATA_DIR` QA): untuk tiap frame dipakai (`21:2`, `23:2`, `23:43`, `23:84`, `23:125`, `23:166`, `23:289`, `23:330`, `23:371`, `23:412`, `23:453`, `23:494`, `23:535`, isi notifikasi `23:576`) ambil `screencapture` dalam keadaan yang sama (perintah `jump`/`loc` di build debug), bandingkan berdampingan dengan `get_screenshot` frame, dan isi tabel di `docs/design/figma-desktop.md`: frame → layar → hasil (cocok/penyimpangan + alasan) → berkas QA. Ulang dalam English, 12 jam, mode gelap, jendela 960 × 640 (satu kolom), teks besar tidak berlaku (macOS tanpa skala teks sistem untuk Slint — dicatat).
- [ ] **Step 3: Uji asap kunci nyata** (tanpa `jump`, waktu nyata): atur menit kunci sholat berikutnya agar kunci mulai ≤ 5 menit lagi; notifikasi `Soon` → kunci mulai → aplikasi tersembunyi + overlay; FaceTime/WhatsApp bisa; tunggu waktu masuk → "Saya sudah sholat" → riwayat Tepat waktu; tray benar sepanjang jalan; tidur–bangun sekali di tengah.
- [ ] **Step 4: Tulis `docs/design/figma-desktop.md`**: tabel frame (dari bagian Catatan Figma + hasil QA), penyimpangan (tanpa foto; overlay tanpa navigasi; notifikasi tanpa hitung mundur hidup; "Simpan pengaturan" dihapus; rentang riwayat statis; merek Pray1st; izin macOS tidak butuh Aksesibilitas — beda dari spec §6.4/§8), status uji per OS (macOS teruji; Windows/Linux belum diuji + daftar uji), batasan jujur (aplikasi masih berjalan saat tersembunyi — media ditahan berhenti dari waktu sholat sampai dibuktikan (Task 7b), tetapi pemutar yang tidak mendukung kontrol media OS tetap bunyi; Mission Control tidak diblokir (Task 5b); pengguna bisa menghapus LaunchAgent; Gatekeeper).
- [ ] **Step 5: Final** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`; `(cd apps/android && ./gradlew assembleDebug)` masih sukses.
- [ ] **Step 6: Commit** `git add .github/workflows/desktop.yml docs/design/figma-desktop.md && git commit -m "ci(desktop): build dan tes tiga OS, catatan QA desktop vs Figma"`

---

## Keputusan pengguna (dijawab 2026-12-02)

1. **Dikunci, bukan ditutup.** Pengguna: "misal di kunci apakah tidak bisa? danjuga music otomatis mati saat adzan tiba". Aplikasi terkunci tetap **berjalan** (pekerjaan yang belum disimpan aman), disembunyikan/diminimalkan dan ditutup jendela kunci yang selalu di atas, dan tidak bisa dipakai sampai "Saya sudah sholat" ditekan (atau jendela kunci berakhir). Tidak pernah menutup/membunuh aplikasi. **Baru:** pemutaran media dijeda otomatis saat waktu sholat masuk ("saat adzan tiba" = waktu sholat itu sendiri, bukan awal kunci) — Task 7b: macOS MediaRemote `MRMediaRemoteSendCommand(kMRPause)` dimuat dinamis (API privat, boleh di luar App Store), selalu PAUSE sungguhan (bukan toggle play/pause), tanpa cadangan bila framework/simbol tidak ada (dicatat); Windows `GlobalSystemMediaTransportControlsSessionManager` → `TryPauseAsync` per sesi; Linux MPRIS D-Bus `Pause` ke setiap `org.mpris.MediaPlayer2.*`. Sekali per waktu sholat; tidak pernah dilanjutkan otomatis.
2. **Pilihan kab/kota manual: ya** (frame 03), urutan lokasi OS → kab/kota manual → IP (Task 8).
3. **Jalan saat login hanya lewat tombol** di layar Siapkan pengingat; tidak aktif otomatis (Task 10).
4. **"Keluar" di tray nonaktif selama jendela kunci: ya** (Task 6). **Pengaturan Sistem tidak dikunci** selama jendela kunci (pengguna tidak memilihnya): `com.apple.systempreferences` pindah ke `always_allowed` dan `never_allowed` kosong. Demi konsistensi rencana juga memperlakukan `systemsettings.exe` (Windows) dan `gnome-control-center`/`systemsettings` (Linux) sama — perlu dikonfirmasi pengguna (Task 2 `desktop.toml`, Task 5 test, Task 9 `DPolicySettings`/`DSystemBody`).
5. **Pengaturan langsung tersimpan**; tombol "Simpan pengaturan" frame 11 dihapus (Task 9).
6. **Dock disembunyikan selama kunci (2026-12-02).** Pengguna: "untuk di mac, aku mau ini membuat menghide dock agar tidak bisa ganti app". Selama jendela kunci tampil: Dock dan menu bar disembunyikan, Cmd-Tab dan Sembunyikan dinonaktifkan; Force Quit, log out, dan matikan tetap ada. Aplikasi yang selalu boleh (WhatsApp, FaceTime, Kontak bila terpasang) dibuka lewat tombol di jendela kunci (Task 5b).
7. **Semua media berhenti di Android dan desktop (2026-12-02).** Pengguna: "aku mau semua media ter stop di both android dand esktop". Menggantikan "sekali per waktu sholat" di keputusan 1: dari waktu sholat masuk sampai dibuktikan atau jendela kunci berakhir, semua pemutar dijeda dan dijeda lagi bila mulai lagi; tidak pernah dilanjutkan; tidak saat uzur (Task 7b). Android: `MediaHold.kt` meminta `AUDIOFOCUS_GAIN` (`USAGE_MEDIA`/`CONTENT_TYPE_MUSIC`, gain permanen agar pemutar mendapat loss permanen dan tidak melanjutkan sendiri) selama `serviceState[17] == "1"`, meminta lagi saat `AUDIOFOCUS_LOSS`/`LOSS_TRANSIENT` paling cepat tiap `[media] refocus_min_secs = 2` (`android.toml`), dan melepasnya saat rentang selesai. Tanpa izin baru dan tanpa NotificationListenerService; batasan: pemutar yang mengabaikan audio focus tetap berbunyi, panggilan telepon tidak diganggu, loss "boleh redam" (notifikasi/navigasi) tidak dilawan.
