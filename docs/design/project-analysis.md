# Analisis proyek — Pengingat Sholat (Prayer Reminder)

> **Catatan arsip (docs/design):** disalin dari draf Fase 1–2 (2026-12-01). Gambar dan tangkapan layar yang disebut (`refs/`, `i1.png`, `i3.png`, `i4.png`, `s9.png`) ada di folder kerja sesi di luar repo; screenshot toko pihak ketiga sengaja **tidak** disimpan di repo.

- **Proyek:** Pengingat Sholat — repo ini, branch `main` (commit `056aa3d`)
- **Tanggal:** 2026-12-01
- **Mode:** Full design — perombakan UI/UX menyeluruh; identitas visual belum pernah diputuskan (UI sekarang = gaya bawaan widget Slint + beberapa warna literal).
- **Permintaan:** desain ulang UI/UX penuh aplikasi Android; desain yang sama nanti dipakai ulang di desktop (Slint).
- **Status draf:** fase 1–3 saja. Belum ada kode yang diubah. Belum ada file di repo.

## 1. Produk dan pengguna

- **Untuk apa:** saat waktu sholat, aplikasi pilihan pengguna dikunci sampai pengguna mengambil foto langsung dari kamera sebagai tanda sudah sholat. Ini alat **disiplin diri** — tidak ada pengawas; fotonya "jeda yang memaksa berhenti dan jujur", bukan bukti yang diverifikasi (spec §1, §6.5).
- **Pengguna:** muslim Indonesia (sebagian besar), satu orang mendisiplinkan dirinya sendiri. Bahasa Indonesia + English. Jam ikut setelan 12/24 jam sistem.
- **Konteks pakai:** (a) melirik layar utama — "sholat berikutnya jam berapa, berapa lama lagi, kunci mulai kapan"; (b) **layar kunci** muncul saat sedang membuka aplikasi lain — momen paling emosional (terganggu, mungkin kesal, mungkin sedang buru-buru); (c) sesekali pengaturan; (d) melihat riwayat 30 hari sebagai jurnal.
- **Tugas inti:** lihat jadwal + hitung mundur; buka kunci dengan foto (opsi jamak); atur menit kunci, mode uzur, aplikasi yang dikunci, bahasa; lihat riwayat; lengkapi izin.
- **Sumber:** `docs/superpowers/specs/2026-12-01-prayer-reminder-app-lock-design.md`, `crates/android-bridge/src/i18n.rs`, file `.slint`, tangkapan layar HP asli (i3, i4, i1, s9).

## 2. Profil teknis

| Item | Temuan | Bukti |
|---|---|---|
| UI framework | Slint **=1.19.1** (dikunci versi pasti), backend `backend-android-activity-06` | `crates/android-bridge/Cargo.toml` |
| Edisi bahasa Slint | tidak diset → bawaan compiler; jangan diubah saat desain | `build.rs` (`slint_build::compile("ui/app.slint")`) |
| Bahasa | Rust (view model + logika), Slint (markup), Kotlin (shim Android) | `crates/android-bridge/src/*.rs`, `apps/android/app/src/main/java/id/prayerreminder/app/*.kt` |
| Platform | Android minSdk 26, target/compile 35 (APK sideload); desktop menyusul (Windows/macOS/Linux) | `aapt dump badging` APK debug; spec §5 |
| Navigasi | satu `AppWindow`, `enum Screen { home, lock, settings, history, onboarding }`, `if root.screen == …`; tombol Back Android lewat `FocusScope` → `back-pressed()` | `ui/app.slint` |
| State | properti `in` di `AppWindow` diisi Rust tiap tick; label statis di global `Tr` | `ui/app.slint`, `ui/tr.slint`, `src/view.rs` |
| Komponen UI | `std-widgets`: `Button`, `CheckBox`, `Switch`, `ScrollView`. **Tidak ada `SLINT_STYLE`** → gaya bawaan `fluent` (tampak di tangkapan layar: tombol abu-abu kotak, tombol "primary" hijau) | grep `SLINT_STYLE` kosong; i3.png, i4.png |
| Animasi / gestur | tidak ada `animate`, tidak ada gestur | `ui/*.slint` |
| Ikon & font | tidak ada ikon; tidak ada font dibundel (font sistem: Roboto di Pixel) | `ui/*.slint` |
| Bagian native (Kotlin) | `AlertDialog` pop-up izin saat pertama dibuka (tema dialog sistem, lihat i1.png), notifikasi hitung mundur, `CaptureActivity` → kamera sistem | spec §5, §6.4 |
| Build / cek | `cargo ndk` dipanggil Gradle (`preBuild`), `./gradlew assembleDebug`; `cargo test` di host melewati Slint | `apps/android/app/build.gradle.kts`, `build.rs` |

- **Adapter dimuat:** `frameworks/slint-rust.md`
- **Deteksi (`design-audit.py detect`):** Slint (Rust), keyakinan kuat — `crates/android-bridge/Cargo.toml` + 7 file `.slint`.

## 3. Sistem UI yang ada

- **Token / tema:** tidak ada global token. Warna ditulis literal di tiap layar (`#0f2a22` latar di 6 file, `#e8d9a8` judul, `#a8c4b8` teks sekunder, `#f2c48d` pesan, `#17382d` sel riwayat, `#8fd19e` "selesai", `white`).
- **Warna:** satu tema gelap hijau tua + krem/emas. `Palette.color-scheme` **dipaksa gelap** (`init => { Palette.color-scheme = ColorScheme.dark; }`) agar widget terbaca. Tidak ada tema terang; tidak mengikuti sistem.
- **Tipografi:** font sistem; 10 ukuran berbeda (12, 13, 14, 16, 18, 20, 22, 26, 28, 34 px), tanpa peran bernama. Ukuran dalam `px`, bukan `rem` → tidak ada satu titik untuk menskalakan teks. Angka waktu tidak tabular (hitung mundur bisa "bergoyang").
- **Jarak / bentuk / elevasi:** 8 nilai jarak (2, 4, 8, 10, 12, 18, 24, 32) tanpa skala; padding layar beda-beda (32 di Home/Lock, 24 di lainnya). Sudut & permukaan sepenuhnya dari gaya `fluent`.
- **Komponen:** tidak ada komponen buatan sendiri; semua tombol sama berat (History/Settings/Permissions setara dengan aksi utama).
- **Gerak:** tidak ada. (Slint di Android otomatis menghormati "Hapus animasi" untuk blok `animate`.)
- **Aksesibilitas (dari kode):** 0 anotasi `accessible-*` (std-widgets punya peran sendiri; elemen `Text`/`Image` sel riwayat tidak). Ukuran target bergantung `fluent` (tombol ±32 px tinggi di layar HP — di bawah 48 dp yang dianjurkan Android). Ukuran huruf sistem (font scale) **tidak diikuti** — tidak terdokumentasi di Slint; perlu diambil dari platform.
- **Keterbatasan yang sudah ditemukan di kode:** Slint 1.19.1 di Android mengukur teks ber-`wrap` sebagai satu baris di luar `ScrollView` → solusi `vertical-stretch` di `lock.slint` (dan `vertical-stretch: 0.3` untuk pesan di Settings/History). Di dalam `ScrollView` pembungkusan teks benar (sudah dicek di perangkat). Desain baru harus tetap menghormati ini.
- **Hasil `design-audit.py scan`:** 34 literal warna di 8 file (REVIEW); 7 warna berbeda; 10 ukuran font; 8 nilai jarak; 0 anotasi aksesibilitas.
- **Kesimpulan koherensi:** **sebagian koheren** — ada nuansa (hijau tua + krem) yang konsisten, tapi tanpa token, tanpa hierarki, dan widget bergaya desktop Windows (fluent) di HP.

### Kesan dari tangkapan layar (HP asli + emulator)

- **Home (i3):** daftar 5 waktu rapi dan terbaca; "sholat berikutnya" ditandai tebal + krem. Tapi baris hitung mundur, status kunci, dan status "Not locked" ditumpuk sebagai teks setara; tiga tombol abu-abu sama besar di tengah; separuh bawah layar kosong. Hal terpenting ("berapa lama lagi") tidak paling menonjol.
- **Settings (i4):** pilihan bahasa berupa tiga tombol lebar (yang aktif hijau terang — satu-satunya hijau terang di aplikasi); tombol −/+ kecil; daftar aplikasi panjang tanpa ikon aplikasi, tanpa pencarian.
- **Pop-up Aksesibilitas (i1):** dialog sistem terang di atas aplikasi gelap — teks panjang padat; tiga tombol teks. Ini Kotlin `AlertDialog`, bukan Slint.
- **Layar kunci (s9):** judul besar krem di tengah, subjudul putih, tombol abu-abu tipis, centang jamak. Tenang, tapi tombol utama (satu-satunya jalan keluar) terlihat seperti tombol sekunder; tidak ada bantuan "kenapa saya di sini / aplikasi darurat tetap bisa".

## 4. Batasan

- **Merek:** tidak ada panduan merek; hanya nama "Pengingat Sholat" / "Prayer Reminder" dan ikon launcher vektor (`res/drawable/ic_launcher.xml`).
- **Aksesibilitas:** tidak ada target formal; usulan: WCAG 2.2 AA + panduan Android (kontras 4.5:1, target 48 dp, font sampai 200%).
- **Bahasa & aksara:** Indonesia + English, aksara Latin, angka Arab (0–9). Tidak ada RTL. Teks Indonesia rata-rata lebih panjang dari English ("Menit kunci sebelum sholat" vs "Lock minutes before prayer").
- **Perangkat:** HP Android murah–menengah (contoh nyata: Xiaomi/HyperOS dengan pop-up khusus), minSdk 26; renderer GPU Slint.
- **Konvensi tim:** semua nilai yang bisa disetel di satu konfigurasi, bukan literal (spec §8 + aturan pengguna "No magic numbers") → token desain wajib di satu global.
- **Di luar cakupan:** logika kunci, izin, kamera, notifikasi (perilaku), arsitektur Rust↔Slint↔Kotlin. Teks pengungkapan Aksesibilitas wajib tetap lengkap.
- **Desktop nanti:** desain yang sama dipakai ulang di Windows/macOS/Linux (Slint) dengan tombol "Saya sudah sholat" menggantikan foto → token dan komponen harus netral platform dan bekerja dengan mouse/keyboard (hover, fokus) dan jendela lebar.

## 5. Yang dipertahankan, yang diubah

| Area | Pertahankan | Ubah | Alasan |
|---|---|---|---|
| Arsitektur | `AppWindow` + `Screen` enum, properti dari Rust, `Tr` global, Back via `FocusScope` | — | Sudah jalan dan teruji di perangkat |
| Teks & bahasa | katalog `i18n.rs`, format jam sistem | mungkin beberapa label lebih pendek (usul, bukan wajib) | |
| Token | — | buat satu global `Theme` (warna terang+gelap, ukuran huruf dalam `rem`, jarak, radius, durasi) | 34 literal, 10 ukuran tanpa peran |
| Komponen | `ScrollView` (pembungkusan teks benar di dalamnya) | tombol, saklar, langkah −/+, baris aplikasi, sel riwayat dibuat sendiri dari elemen dasar | `fluent` = tampilan Windows; `Palette` read-only |
| Layar kunci | solusi `vertical-stretch` untuk teks panjang | hierarki & tombol utama | satu-satunya jalan keluar harus paling jelas |
| Tema | — | ikuti terang/gelap sistem (hapus paksaan gelap) — tergantung opsi | |
| Dialog Kotlin | `AlertDialog` (fungsi) | samakan warna aksen dialog dengan token (opsional) | konsistensi |

## 6. Strategi implementasi (setelah disetujui)

1. `ui/theme.slint`: `export global Theme` — warna per mode (membaca `Palette.color-scheme`), skala huruf `rem` (`Window.default-font-size` diisi Rust dari font scale Android), jarak 4-8-12-16-24-32, radius, durasi gerak + `reduce-motion`.
2. Font OFL dibundel lewat `import "./fonts/….ttf";`.
3. Komponen dasar sendiri (tombol utama/sekunder, saklar, stepper, baris daftar, chip status) dengan `accessible-role/label`, target ≥48 px.
4. Susun ulang layar satu per satu; Rust view model hanya ditambah properti bila desain butuh (mis. sisa detik terpisah dari label).
5. Desktop memakai `Theme` dan komponen yang sama; tata letak lebar diatur dengan `root.width`.

## 7. Lingkungan dan kemampuan

- **Bisa build:** ya — toolchain ada (cargo-ndk, Gradle, NDK 30, JDK 17). Fase ini tidak membangun ulang; memakai APK debug yang sudah ada (dibangun 15:17, setelah perubahan `.slint` terakhir `4a02856` 15:07 → tampilan `.slint` sama dengan HEAD).
- **Bisa menjalankan & merender:** emulator `Pixel_API_35` (arm64) tersedia; lihat research report untuk hasil penangkapan layar.
- **Bisa melihat gambar:** ya.

## 8. Pertanyaan terbuka untuk pengguna

1. Hijau tua + krem yang sekarang: sudah terasa "milik" aplikasi ini dan ingin dipertahankan, atau bebas diganti?
2. Perlu tema terang (ikut sistem), atau cukup gelap saja?
3. Lokasi catatan desain `docs/design/` — setuju?
4. Boleh menambah ikon aplikasi (nama + ikon launcher) di daftar aplikasi terkunci? Butuh sedikit kerja Kotlin/JNI.

## 9. Risiko

- **Skala huruf sistem** tidak otomatis di Slint → harus dibaca dari Android dan dikirim ke `default-font-size`; pembungkusan teks di luar `ScrollView` sudah bermasalah → setiap layar sebaiknya di dalam `ScrollView`/`Flickable`.
- **Angka tabular** tidak bisa dinyalakan (properti `Text` di Slint 1.19 tidak punya fitur OpenType) → hitung mundur perlu font yang angkanya sudah sama lebar, atau tiap digit di kotak lebar tetap.
- **Pembaca layar (TalkBack)** di Slint Android tidak terdokumentasi → dilaporkan "belum terverifikasi" sampai diuji.
- **Ukuran APK** naik ±100–400 KB per file font yang dibundel.
