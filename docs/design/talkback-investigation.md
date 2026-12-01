# Investigasi TalkBack (V-7)

Tanggal: 1 Desember 2026. Cabang: `feat/ui-redesign` (Slint 1.19.1, `backend-android-activity-06`).

## Ringkasan

- Slint 1.19.1 adalah rilis terbaru di crates.io. Backend Android-nya tidak punya kode aksesibilitas sama sekali, jadi TalkBack hanya melihat satu `View` kosong (V-7).
- Dukungan Android sedang dikerjakan di Slint sebagai seri 7 PR `[a11y n/7]` (penulis `fidderr`), memakai `accesskit_android` 0.9.1. Baru 1/7 yang di-merge (19 November 2026). 6/7 (#14976, inti dukungan Android) masih **terbuka**, belum ada keputusan review.
- **Spike:** aplikasi kita dibangun ulang tanpa satu baris kode pun diubah, hanya `Cargo.toml` diarahkan ke cabang PR #14976 (commit `a7e3398`, Slint 1.20.0-dev). Di emulator `Pixel_API_35` dengan TalkBack 15.0, TalkBack membaca label kita ("Settings. Button", "off. Uzur mode. Switch", "Prayer photo proof. Button"). Ketuk-dua lewat TalkBack membuka Pengaturan dan kamera bukti foto. Build cabang (1.19.1) dengan langkah yang sama tidak membaca apa pun.
- **Rekomendasi:** jangan membangun jalur sendiri. Tunggu seri ini masuk ke rilis Slint (perkiraan 1.20), lalu naikkan versi. Sambil menunggu, perbaiki hitung mundur kecil yang terbaca per digit (terlihat di spike). Pakai dependensi git ke cabang PR hanya untuk uji, jangan untuk rilis.

## Tabel opsi

| # | Pendekatan | Bukti / sumber | Hasil spike | Biaya | Risiko | Rekomendasi |
|---|---|---|---|---|---|---|
| a | Naik ke rilis Slint yang membawa dukungan Android | crates.io: terbaru `slint` 1.19.1 (24 Nov 2026). Seri PR: #15055 (1/7, merged 19 Nov), #15056, #15057, #14977, #15058, #14976 (6/7, Android), #15059 (7/7, cincin fokus): semuanya terbuka per 1 Des 2026. Laporan uji `tilladam` di #14976 (API 33): pohon terekspos, `ACTION_CLICK` jalan, ComboBox/LineEdit belum lengkap. | Ya, lewat cabang PR (lihat bagian Spike) | Kecil saat rilis keluar: di spike kode kita terkompilasi tanpa perubahan. Yang berubah hanya `Cargo.toml` dan `Cargo.lock` (resolusi ulang `icu_*` 2.4 → 2.3 karena `parley`). `rust-version` 1.95 (kita 1.100.1), `android-activity` tetap 0.6.1, `.so` arm64 naik ~0,77 MB (24,09 → 24,86 MB). | Waktu rilis tidak pasti (seri belum di-review penuh; rilis minor sebelumnya berjarak 2–3 bulan, jadi 1.20 diperkirakan awal 2027: perkiraan, bukan janji). Isi bisa berubah saat review. | **Ya, jalur utama.** |
| a′ | Dependensi git ke cabang PR (`fidderr/slint` `a7e3398`) sekarang | Sama dengan (a) | Ya (ini spike-nya) | Kecil untuk dicoba (2 baris `Cargo.toml`) | Kode belum di-review dan cabang di-rebase (commit bisa hilang). Basis master 1.20.0-dev, bukan rilis. Tidak ada cincin fokus (7/7). Tidak layak untuk APK rilis. | Hanya untuk uji lokal. |
| b | Memasang `accesskit_android` sendiri di atas Slint 1.19.1 | Pembangun pohon AccessKit 1.19.1 ada di dalam `i-slint-backend-winit` (`accesskit.rs`, 1026 baris, terikat ke winit). Backend Android 1.19.1 tidak punya kait apa pun (grep `accessib`/`accesskit` kosong). PR 1/7 baru memindahkan pembangun pohon ke `i-slint-core` setelah 1.19.1. PR 6/7 sendiri: +744 baris di backend Android (Rust + `SlintAndroidJavaHelper.java`, termasuk penerusan hover untuk explore-by-touch). | Tidak (biayanya sama dengan mem-fork Slint) | Besar: fork/`[patch]` `i-slint-core` + backend Android, port 1/7 dan 6/7 ke 1.19.1, lalu merawatnya. | Tinggi: API internal `i-slint-*` tidak stabil; tanpa hover dari backend, explore-by-touch tidak jalan. | Tidak. Ini (a) dengan biaya perawatan sendiri. |
| c | Lapisan native Kotlin: `View` tak terlihat / `AccessibilityNodeProvider` di atas NativeActivity, isi dari state Rust | Pola Android standar (`View.setAccessibilityDelegate`, `AccessibilityNodeProvider`). Slint tidak memberi posisi elemen ke Kotlin, jadi batas tiap node harus dihitung ulang atau ditulis tangan. | Tidak dibangun | Sedang–besar: daftar node per layar (kunci, Beranda, Pengaturan, Riwayat, Izin), batas, aksi, pembaruan saat tata letak berubah (ukuran huruf 200 %, lipat baris), dua bahasa. | Tinggi: dua sumber kebenaran untuk UI; batas salah = ketukan TalkBack mengenai tombol lain; `View` penutup bisa mencuri sentuhan dari Slint; dibuang begitu (a) tersedia. | Tidak, kecuali (a) mundur jauh dan ada pengguna TalkBack yang menunggu. Paling banter hanya tombol "Foto bukti sholat" + teks hitung mundur di layar kunci. |
| d | Lain-lain: tunggu (a) sambil merapikan UI agar siap; TalkBack "deskripsi gambar"/pengenalan layar | Spike menunjukkan apa yang akan dibaca begitu (a) masuk (lihat Temuan UI). Pengenalan layar TalkBack bergantung pada model dan tidak memberi aksi yang andal. | Ya untuk temuan UI | Kecil: `accessible-role`/label di komponen hitung mundur | Rendah | **Ya**, kerjakan perbaikan UI sekarang agar rilis (a) langsung layak. Jangan andalkan pengenalan layar. |

## Spike

Tidak di-commit. Dibangun di worktree sementara di scratchpad (`git worktree --detach`), dengan dua baris `crates/android-bridge/Cargo.toml`:

```toml
slint = { path = "<scratchpad>/slint-pr/api/rs/slint", features = ["backend-android-activity-06"] }
slint-build = { path = "<scratchpad>/slint-pr/api/rs/build" }
```

`slint-pr` adalah klon `fidderr/slint` di commit `a7e339888d0b4067f283789df3dc60b3f446e124` (kepala PR #14976: master `252ae6df2` + 5 commit Android). Fitur `accessibility` sudah ada di fitur bawaan `slint`, jadi tidak ada perubahan lain. `Cargo.lock` harus dibuat ulang. `./gradlew assembleDebug -Pabis=arm64-v8a` lulus tanpa perubahan kode Rust, Slint, atau Kotlin.

Lingkungan: emulator `Pixel_API_35` (arm64, Android 15), TalkBack 15.0.0.639625893. Explore-by-touch disimulasikan lewat `/dev/input/event1` (perlu `adb root`), karena `adb shell input tap` melewati touch explorer (ketukan `input` membuka Chrome langsung walau TalkBack aktif). Ucapan dibaca dari logcat TalkBack (Developer settings: "Display speech output", log VERBOSE).

| Uji | Build cabang (1.19.1) | Spike (PR #14976) |
|---|---|---|
| `uiautomator dump` Beranda | 8 node, tanpa label dari Slint | 42 node: `TextView` "KOTA JAKARTA · Kemenag (myquran)", "Next · Isha 7:13 PM", "1 h 3 min left", "Fajr 4:06 AM, passed" … "Isha 7:13 PM, next"; `Button` "History", "Settings" |
| TalkBack, sentuh baris Pengaturan | Fokus tanpa ucapan (`ttsOutput` kosong) | "Settings. Button" |
| TalkBack, ketuk-dua | — | `GESTURE_DOUBLE_TAP` → `CLICK_CURRENT success=true`, layar Pengaturan terbuka |
| Pengaturan | — | "off. Uzur mode. Switch", "Decrease Fajr. Button", "Increase Fajr. Button", "checked. Follow system. Radio button", "not checked. Bahasa Indonesia. Radio button" |
| Layar kunci, menjelang | — | "Photo opens at 7:13 PM. Button. disabled" |
| Layar kunci, waktu masuk | — | "Prayer photo proof. Button"; ketuk-dua membuka kamera (`com.android.camera.CaptureActivity`) |
| Crash / panic | — | Tidak ada di logcat |

Tidak diuji: HP fisik, Android selain 15, tema gelap/ukuran huruf 200 % dengan TalkBack, Riwayat dan Izin dengan TalkBack, Switch Access, bahasa Indonesia dengan TalkBack.

## Temuan UI dari spike (perlu dikerjakan sebelum/ketika naik versi)

1. **Hitung mundur kecil dibaca per digit.** *Sudah dikerjakan (1 Des 2026, lihat bagian berikut).* Komponen digit beranimasi mengekspos setiap digit sebagai `TextView`. Hitung mundur besar Beranda aman: induknya berlabel dan dibaca "0 h 57 min left". Hitung mundur "Lock starts 7:03 PM · in" di Beranda dibaca "in. 0. Colon. 4. 7. Colon …", dan di layar kunci "starts 7:13 PM — in. 0. Colon. 0. 9. Colon. 2. 0.". Keduanya tanpa label menit. Perbaikan: sembunyikan digit dari aksesibilitas dan beri label menit pada barisnya (pola label per menit yang sudah dipakai hitung mundur besar).
2. **Tidak ada cincin fokus yang terlihat** di NativeActivity. Ini PR 7/7 (#15059), bukan urusan kita.
3. `uiautomator` melaporkan tombol `clickable=false`, walau `ACTION_CLICK` lewat TalkBack berhasil. Ini hanya berpengaruh pada alat uji yang memfilter `clickable`.
4. Fokus pertama menambahkan "Window Prayer Reminder". Ini wajar.
5. Tick UI tiap detik mengirim `TYPE_WINDOW_CONTENT_CHANGED`, tetapi TalkBack tidak mengucapkannya (`ttsOutput` kosong). Tidak mengganggu.

## Persiapan UI yang sudah dikerjakan (opsi d)

- Digit hitung mundur (`DigitBox` di `components.slint`) disembunyikan dari aksesibilitas (`accessible-role: none`), jadi TalkBack hanya membaca label `Countdown`.
- Ketiga hitung mundur punya label per menit dari katalog i18n Rust (`CountdownA11y`: "0 jam 14 menit lagi" / "0 h 14 min left"): besar di Beranda (`countdown_a11y`), "Kunci mulai … · dalam" di Beranda (`lock_in_a11y`), dan "masuk … — dalam" di layar kunci (`until_start_a11y`). Teks persisnya diuji di `view.rs` (`home_before_dzuhur`, `lock_view_before_prayer_time`, `lock_view_after_prayer_time`, `home_while_locked`).
- Ditinjau ulang, tidak diubah: `Button`, `Switch`, `Stepper` (spinbox), `ListRow` (tombol hanya bila ada chevron), `Banner`, `SegmentOption` (radio), `CheckRow`, `TopBar` (tombol Kembali), baris hari di Beranda (teks berlabel, anak disembunyikan), sel Riwayat (gambar berlabel), ikon dan lencana (dekoratif, `none`). Temuan 2–5 di atas bukan urusan kode kita.

## Cara menyalakan saat Slint merilis dukungan Android

1. Cek bahwa rilis Slint di crates.io (perkiraan 1.20) memuat #14976 (6/7) di catatan rilisnya; 7/7 (#15059, cincin fokus) bagus tapi tidak wajib.
2. Naikkan versi yang dipatok di `crates/android-bridge/Cargo.toml` (sekarang `"=1.19.1"`): `slint` (tetap dengan fitur `backend-android-activity-06`) dan `slint-build`, ke versi persis yang sama. Jalankan `cargo update -p slint -p slint-build`, lalu periksa diff `Cargo.lock` (di spike: `icu_*` turun 2.4 → 2.3). Jangan pakai dependensi git ke cabang PR untuk rilis.
3. Jalankan semua pemeriksaan biasa: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, lalu dari `apps/android` `./gradlew :app:testDebugUnitTest assembleDebug assembleRelease`.
4. Uji di emulator dan HP fisik dengan TalkBack aktif (Developer settings: "Display speech output" untuk membaca ucapan dari logcat):
   - Beranda: hitung mundur besar dibaca "0 h 57 min left"; baris "Lock starts … · in" lalu "0 h 14 min left", **bukan** per digit; baris waktu sholat "Isha 7:13 PM, next".
   - Pengaturan: "Uzur mode. Switch", stepper menit, pilihan bahasa/tema sebagai radio; ketuk-dua mengubah nilainya.
   - Riwayat: sel dibaca dengan labelnya. Izin: tiap langkah dibaca dan bisa dibuka dengan ketuk-dua.
   - Layar kunci: "masuk … — dalam" lalu "0 jam 5 menit lagi"; tombol "Foto bukti sholat" bisa diketuk-dua dan membuka kamera.
   - Bahasa Indonesia dan Inggris, tema gelap, ukuran huruf 200 %. Logcat tanpa panic.
5. Catat hasilnya di `design-qa.md` dan tandai V-7 selesai.

## Sumber

- crates.io API: `slint` (versi terbaru 1.19.1), `accesskit_android` (0.9.1, 25 Okt 2026, dipakai `accesskit_winit` dan beberapa crate lain, bukan oleh Slint rilis).
- GitHub `slint-ui/slint`: PR #14976 (deskripsi, komentar 15–25 Nov 2026, laporan uji `tilladam` 21 Nov), #15055–#15059, #14977, #15203.
- Sumber lokal: `~/.cargo/registry/src/*/i-slint-backend-android-activity-1.19.1/` (tanpa kode aksesibilitas; `onConfigurationChanged` → `setNightMode`), `i-slint-backend-winit-1.19.1/accesskit.rs`.
- docs.rs `accesskit_android`: `InjectingAdapter` "injects itself into an Android view without requiring the view class to be modified".
