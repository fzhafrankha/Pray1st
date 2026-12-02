# QA desain — Pray1st ("Waktu Tenang")

- **Proyek:** Pray1st (Android, Slint 1.19.1 + Rust + Kotlin)
- **Tanggal:** 2026-12-01
- **Diperiksa terhadap:** usulan versi 1 yang disetujui 2026-12-01 (`approval.md`), `design-brief.md`, `design-tokens.md` + `tokens.json`, `motion-specification.md` (semuanya 2026-12-01)

## Pernyataan kelengkapan

Semua layar yang diubah dirender di emulator Android `Pixel_API_35` (API 35, 1080 × 2280, 440 dpi ≈ 393 × 829 dp) dan diperiksa lewat screenshot dalam tema terang dan gelap, Indonesia dan English, 24 dan 12 jam, ukuran font 1.0 dan 2.0, dengan "hapus animasi" aktif. **Pembaca layar (TalkBack) tidak diuji, dan kemungkinan besar tidak bekerja** (lihat V-7). Animasi dengan animasi sistem menyala, keyboard/fokus, tablet, landscape, dan HP fisik juga tidak diperiksa.

## 1. Cakupan

- **Diubah:** token (`ui/theme.slint`), font Plus Jakarta Sans + OFL, komponen (`ui/components.slint`), kelima layar (`lock`, `home`, `settings`, `history`, `onboarding`), `app.slint`/`tr.slint`, view model Rust (`view.rs`, `history.rs`, `onboarding.rs`, `app.rs`, `proof.rs`, `config.rs`, `i18n.rs`, `android/ui.rs`), ikon launcher adaptif + monokrom, warna tombol dialog Kotlin (`Shell.kt`, `values*/colors.xml`).
- **Diperiksa:** setiap layar dan keadaan yang bisa dicapai di emulator lewat `DebugReceiver` (`loc`, `jump lock|prelock|proof|+N|reset`), kamera emulator, dan `pm clear` (keadaan tanpa lokasi + alur pertama kali).
- **Tidak diperiksa:** keadaan "Pengaturan terkunci" (Pengaturan tidak bisa dibuka saat terkunci; spanduk hanya teori), "Memuat jadwal" (terlalu singkat untuk ditangkap), gagal muat Riwayat/Pengaturan (butuh galat penyimpanan), Xiaomi pop-up (bukan HP Xiaomi), ikon bertema (themed icons mati di emulator).

## 2. Lingkungan

| Item | Detail |
|---|---|
| Build | `cargo ndk` (arm64-v8a) + Gradle `assembleDebug -Pabis=arm64-v8a`; akhir: `assembleDebug assembleRelease` dua ABI |
| Emulator | AVD `Pixel_API_35`, Android 15 (API 35), arm64, Google APIs; `adb emu geo fix 106.8456 -6.2088` + debug `loc` Jakarta |
| Build yang dilihat | debug |
| Screenshot | `adb exec-out screencap -p`, diperkecil `sips` |
| Screenshot dilihat peninjau | ya, semuanya |
| Tidak tersedia | TalkBack (tidak diuji), HP fisik (dilarang di tugas ini), pohon aksesibilitas Slint (tidak terekspos, V-7) |

## 3. Build, tes, analisis statis

| Langkah | Perintah | Hasil |
|---|---|---|
| Build | `./gradlew :app:testDebugUnitTest assembleDebug assembleRelease` | lulus |
| Tes Rust | `cargo test --workspace` | lulus (215 tes) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings`; `cargo ndk -t arm64-v8a clippy -p pray1st-android -- -D warnings`; `cargo fmt --check` | lulus, 0 peringatan |
| Kontras | `scripts/color-contrast-check.py --tokens docs/design/tokens.json` | 58 pasangan, 0 gagal |
| Pindai sumber | `scripts/design-audit.py scan .` | 3 sinyal "review": (1) literal warna di vektor ikon launcher dan `ic_stat.xml` — wajar, vektor Android tidak bisa membaca token Slint (cermin terdokumentasi); (2) 42 nilai warna — semua di `theme.slint`, `tokens.json`, ikon; (3) `padding-left/right` — Slint tidak punya start/end, RTL di luar cakupan. Tidak ada literal hex di luar `theme.slint` (dicek `grep`). |

## 4. Matriks uji

✓ diperiksa · ✗ tidak · n/a

| Layar | HP 393 dp | Tablet/lebar | Landscape | Terang | Gelap | Font 200 % | RTL | Hapus animasi | Pembaca layar |
|---|---|---|---|---|---|---|---|---|---|
| Beranda | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ | n/a | ✓ | ✗ |
| Layar kunci | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ (ID + EN) | n/a | ✓ | ✗ |
| Pengaturan | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ | n/a | ✓ | ✗ |
| Riwayat | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ | n/a | ✓ | ✗ |
| Izin aplikasi | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ | n/a | ✓ | ✗ |
| Dialog Kotlin | ✓ | ✗ | ✗ | ✓ | ✓ | ✗ | n/a | ✓ | ✗ |
| Ikon launcher | ✓ (dock) | ✗ | ✗ | ✓ | — | n/a | n/a | n/a | n/a |

## 5. Temuan terverifikasi

| # | Temuan | Di mana | Bukti | Tingkat | Status |
|---|---|---|---|---|---|
| V-1 | `Segmented` bahasa menimpa judul bagian berikutnya; label 2 baris terpotong | Pengaturan, semua konfigurasi | screenshot sebelum/sesudah; sebab: elemen `if` di dalam `Rectangle` tidak meneruskan tinggi | menurunkan | diperbaiki (root jadi `VerticalLayout`), diperiksa ulang |
| V-2 | Semua `ListRow` terkunci di 56 px; subjudul menempel tepi | Pengaturan, Beranda | screenshot; sebab: `min-height` di root komponen menggantikan minimum dari layout | menurunkan | diperbaiki (`min-height` dipindah ke layout dalam; juga `Button`, `SegmentOption`, `CheckRow`, baris menit), diperiksa ulang 100 % dan 200 % |
| V-3 | Isi melebar ke kanan dan terpotong pada font 200 % | Pengaturan (baris "Izin aplikasi": judul + status + chevron tidak muat) | `en12-dark-fs2-settings-*` | menghalangi | diperbaiki (status pindah ke bawah judul saat huruf besar; sama di langkah Izin), diperiksa ulang |
| V-4 | Hitung mundur layar kunci "menjelang" menempel di samping sub-judul yang terbungkus | Layar kunci, 200 % | `en12-dark-fs2-lock-before` | menurunkan | diperbaiki (hitung mundur di baris sendiri saat huruf besar), diperiksa ulang ID + EN |
| V-5 | Ikon di samping teks (gembok fase, chevron, jam, panah kembali) tidak ikut membesar pada 200 % | semua layar | screenshot 200 % | kosmetik | diperbaiki (ikon × 1rem / 14 px; panah dibatasi area 48 px), diperiksa ulang |
| V-6 | Dialog Kotlin tetap terang saat HP gelap, sehingga warna aksi malam `#86C9AE` jatuh di latar terang (kontras rendah) | pop-up izin pertama kali | `fr3` (build sementara) → `en-dark-dialog-fixed` | menurunkan | diperbaiki (tema dialog `DeviceDefault` terang/gelap mengikuti `uiMode`), diperiksa ulang |
| V-7 | **Slint 1.19.1 tidak mengekspos pohon aksesibilitas ke Android**: `uiautomator dump` hanya melihat `FrameLayout`/`View` kosong, tanpa satu pun label | seluruh UI Slint | `adb shell uiautomator dump` | menghalangi (pengguna pembaca layar) | **terbuka** — batas pustaka; semua komponen sudah membawa `accessible-role`/label, tetapi tidak sampai ke sistem. Investigasi + spike: `talkback-investigation.md` (cabang PR Slint #14976 membuat TalkBack membaca label tanpa perubahan kode) |
| V-8 | Mengganti tema terang/gelap HP membuat Activity dibuat ulang dan aplikasi kembali ke Beranda | semua layar | logcat `relaunch` 17:08:57 | kosmetik | diperbaiki: `uiMode` ditambahkan ke `configChanges` NativeActivity (backend Android Slint 1.19.1 sudah meneruskan `onConfigurationChanged` → `Palette.color-scheme`); pop-up Kotlin yang sedang terbuka ditanyakan ulang dengan tema baru (`ui.rs`, `Theme.dark` berubah → tutup + tanya lagi tanpa dihitung menolak). Diperiksa ulang di emulator dengan `adb shell cmd uimode night yes|no`: Pengaturan dan Riwayat tetap di layar, warna berganti langsung, logcat events tanpa `wm_relaunch_activity` untuk aplikasi; pop-up "Lokasi sepanjang waktu" berganti terang ↔ gelap |
| V-9 | Kepala kolom Riwayat terpotong ("Dh…", "Ma…") pada 200 % | Riwayat | `en12-dark-fs2-history` | kosmetik | terbuka; sesuai brief (`overflow: elide`), urutan kolom tetap |
| V-10 | Pada 200 % sub-judul "menjelang" diberi ruang 2 baris walau muat 1 baris, sehingga ada celah sebelum hitung mundur | Layar kunci | `id24-light-fs2-lock-before` | kosmetik | terbuka (sengaja: di luar `ScrollView` teks terbungkus diukur 1 baris) |

**Terverifikasi bekerja:**

- Token warna terang/gelap mengikuti HP secara langsung; ikon status bar ikut terang/gelap — `id24-light-*`, `en12-dark-*`.
- Plus Jakarta Sans termuat; tiga berat terlihat berbeda (hitung mundur 500, judul 600, isi 400) — semua screenshot.
- Hitung mundur raksasa dengan kotak digit; pada 200 % dibatasi lebar dan tetap satu baris — `en12-dark-fs2-home`.
- Garis hari: lewat redup, berikutnya kuningan + batang, garis "sekarang" di posisi benar (sebelum Subuh, di antara, setelah Isya tidak dicapai karena kunci Isya) — `id24-light-home-*`.
- Keadaan Beranda: bebas, menjelang kunci (kuningan 600), tanpa kunci, uzur (penanda "U"), konfirmasi bukti, spanduk izin, menunggu lokasi — screenshot masing-masing.
- Layar kunci: menjelang (tombol menunggu + ikon jam, terbaca), waktu masuk, jamak, pesan dibatalkan (muted), pesan galat (ikon + merah), kalimat pilihan-sendiri ID/EN; layout tahan 200 % ID — `id24-light-lock-*`, `en12-dark-lock-*`, `id24-light-fs2-lock-*`.
- Alur bukti foto lengkap di emulator: kamera → simpan → jamak → Beranda "Tidak dikunci" + konfirmasi; foto mini + penanda di Riwayat — `id24-light-home-confirmation`, `id24-light-history`.
- Pengaturan: segmen bahasa (ganti bahasa langsung), stepper, saklar uzur on/off (Beranda ikut), saklar aplikasi tetap nonaktif, baris Izin dengan status — `*-settings-*`.
- Navigasi: Izin dibuka dari Pengaturan → Kembali ke Pengaturan; dari spanduk Beranda → Kembali ke Beranda; Back Android tetap — `nav-onb-back-to-settings`.
- Izin aplikasi: bagian Wajib/Disarankan, tombol utama hanya pada langkah wajib pertama, teks pengungkapan Aksesibilitas utuh sebelum tombol, status berubah langsung setelah izin diberikan — `id24-light-onboarding*`.
- Format 12/24 jam dan bahasa ikut setelan — semua screenshot.
- Ikon launcher "Garis hari" terbaca di ukuran dock — `launcher-dock`.
- Dialog Kotlin: tombol berwarna aksi di terang dan gelap — `id24-light-dialog-a11y`, `en-dark-dialog-fixed`.

## 6. Temuan dugaan

| # | Dugaan | Dasar | Cara memastikan |
|---|---|---|---|
| S-1 | Pudar masuk layar (N-01) mungkin tidak beranimasi karena nilai diubah di `init` | hanya dilihat dengan animasi mati; perilaku `init` + `animate` tidak terdokumentasi | nyalakan animasi, rekam `adb shell screenrecord` saat pindah layar |
| S-2 | Pada Android 14+ teks Slint pada 200 % sedikit lebih besar daripada aplikasi native (skala linear vs non-linear) | brief §2; render 200 % lolos tetapi tidak dibandingkan | bandingkan dengan aplikasi Setelan pada 200 % |
| S-3 | Ikon monokrom (themed icon) — geometrinya sama, tetapi belum dilihat | tidak dinyalakan di emulator | Wallpaper & gaya → Ikon bertema, lihat dock |

## 7. Perilaku yang belum terverifikasi

| # | Perilaku | Kenapa | Cara memeriksa |
|---|---|---|---|
| U-1 | TalkBack membaca label, peran, dan aksi | V-7: tidak ada node aksesibilitas; TalkBack tidak dijalankan | nyalakan TalkBack di HP, sentuh hitung mundur, tombol foto, saklar |
| U-2 | Cincin fokus dan Tab keyboard | tidak ada keyboard fisik di sesi ini | emulator dengan keyboard: Tab melalui Pengaturan |
| U-3 | Animasi tekan 80/160 ms, kenop saklar, centang, pudar layar | QA dengan "hapus animasi" | matikan "hapus animasi", rekam layar |
| U-4 | Tablet/lebar (kolom 560 px di tengah, margin 24) dan landscape | satu AVD saja | AVD tablet |
| U-5 | HP fisik Xiaomi/HyperOS (pop-up latar, performa 60 fps) | dilarang menyentuh HP fisik | pasang build release di HP |
| U-6 | Spanduk "Pengaturan terkunci", galat muat Riwayat/Pengaturan, "Memuat jadwal" | keadaan tidak bisa dipicu di emulator | uji unit menutup string; perlu galat penyimpanan buatan |

## 8. Perbandingan dengan arah yang disetujui

| Aspek | Brief | Dibangun | Cocok | Catatan |
|---|---|---|---|---|
| Token warna | 23 peran + keadaan, terang/gelap | `theme.slint` sama persis dengan `tokens.json` (+ `surface-edge`) | ya | |
| Tipografi | Plus Jakarta Sans 400/500/600, `rem` | sama; SHA-256 ketiga file cocok dengan brief | ya | |
| Jarak dan bentuk | 4–32, radius 6/12/16 | sama | ya | |
| Komponen dan keadaan | 7 + komposit | semua dibuat; `std-widgets` hanya `ScrollView` | ya | API `Switch.checked` jadi `in` (data dari Rust), bukan `in-out` |
| Tata letak dan navigasi | tumpukan, Izin pindah ke Pengaturan + spanduk | sama; Back dari Izin ke layar asal | ya | fase + baris kunci dua baris (diagram brief juga terbungkus) |
| Gerak | I-01–I-05, N-01, kunci tanpa animasi | dibangun; N-01 belum terbukti (S-1) | sebagian | |
| Ciri khas | hitung mundur raksasa, garis hari | ada, tahan 200 % dan gelap | ya | |

**Penyimpangan kecil (hasil sama bagi pengguna, tidak membuka ulang keputusan):**

1. Baris "Berikutnya · …" dan "Kunci mulai … · dalam" dirangkai di Rust (aturan R1, diuji P5) alih-alih properti `next-name`/`next-at` terpisah.
2. `LockSubBefore` kehilangan `{}` terakhir ("masuk {} — dalam"); detik pindah ke `Countdown` sesuai kontrak brief §7.6.
3. Kunci katalog tambahan untuk label pembaca layar yang dituntut brief: `RowNext`, `RowPassed`, `NotRecorded`, `WithPhoto`. `PhaseFree`, `PhaseLocked`, `NextLine`, `LockLine` dihapus (tak terpakai); `Tr.app-name` dihapus (Beranda tanpa nama aplikasi, sesuai diagram).
4. Status "Perlu diatur" di baris Izin Pengaturan memakai penanda `needed` (cincin + tanda seru) alih-alih titik.
5. Langkah "Disarankan" yang belum selesai: cincin kosong tanpa teks status (hanya langkah wajib yang bertuliskan "Perlu diatur").
6. Dialog Kotlin kini memilih tema sistem terang/gelap sendiri (V-6); sebelumnya selalu terang.
7. Token tambahan bernilai dari brief: `badge-small` 16, `switch-width/height` 52/32, `stack-width` 340, `stack-rem` 18, `rem-base` 14, `stroke` 2, `line-em` 1.26, `Theme.surface-edge`.

## 9. Kritik pasca-implementasi

| Kualitas | Nilai | Bukti |
|---|---|---|
| Identitas visual | kuat | hitung mundur raksasa + garis hari kuningan + krem batu; tidak ada kubah/bulan sabit/gradien |
| Hierarki | kuat | uji picing Beranda → angka; layar kunci → judul lalu tombol hijau |
| Komposisi konsisten | kuat | satu kolom, margin 16, blok `surface` radius 16 di semua layar daftar |
| Tipografi khas | memadai | satu keluarga, hierarki dari ukuran; Pengaturan/Riwayat generik (diterima di brief) |
| Warna bertujuan | kuat | hijau hanya pada yang bisa diketuk/terpilih; kuningan hanya "berikutnya" |
| Interaksi bermakna | memadai | tombol menunggu menyebut kapan aktif; saklar menampilkan keadaan dengan posisi + ukuran + centang |
| Gerak | belum dinilai | hanya keadaan akhir terlihat (U-3) |
| Kegunaan | kuat untuk pengguna awas; **lemah untuk pembaca layar** (V-7) | |

- **Empat uji:** alasan — tiap elemen ada di brief; tukar — tidak cocok untuk bank (garis hari, kalimat pilihan-sendiri); picing — lolos; pemakaian — alur kunci → foto → Beranda lolos di emulator.
- **Pola bawaan yang ada:** blok baris membulat (kelompok kontrol nyata), pil hanya saklar/penanda, teks tengah hanya layar kunci.

## 10. Ringkasan aksesibilitas

| Area | Hasil | Kelas bukti |
|---|---|---|
| Nama, peran, keadaan | ditulis di setiap komponen, **tidak terekspos** ke Android | sumber + `uiautomator` |
| Kontras | 58 pasangan lolos; dialog gelap diperbaiki | skrip + render |
| Skala teks 200 % | semua layar terbaca, tidak terpotong horizontal setelah V-3 | render |
| Area ketuk | tombol ≥ 48 (utama 56), baris ≥ 56, saklar 48 tinggi | sumber + render |
| Fokus | cincin dibuat, tidak diuji | sumber |
| Kurangi gerak | Slint mematikan `animate` dengan "hapus animasi"; keadaan akhir jelas | render |
| Bukan hanya warna | penanda bentuk + warna (✓ ✕ J U ○ !), "berikutnya" juga berat + batang | render |
| Pembaca layar | tidak diuji | — |

Tidak mengklaim kesesuaian WCAG.

## 11. Log perbaikan

| Putaran | Perbaikan | Diperiksa ulang? | Hasil |
|---|---|---|---|
| 1 | `Segmented` jadi layout; stepper tidak meregang | ya | V-1 tertutup |
| 2 | `min-height` pindah ke layout dalam (5 komponen + baris menit) | ya, 100 % + 200 % | V-2 tertutup |
| 3 | status di bawah judul saat huruf besar (Pengaturan, Izin); hitung mundur kunci di baris sendiri; ikon ikut skala | ya, 200 % ID + EN | V-3, V-4, V-5 tertutup |
| 4 | tema dialog Kotlin mengikuti mode gelap | ya | V-6 tertutup |

## 12. Hal terbuka dan keputusan

- V-7 pembaca layar: Slint 1.19.1 di Android tidak meneruskan pohon aksesibilitas. Perlu keputusan pengguna: terima untuk sekarang, atau cari jalan (versi Slint baru / lapisan native). — pengguna
- V-8 tema berganti → kembali ke Beranda: diperbaiki atas keputusan pengguna ("Perbaiki"), lihat tabel temuan. — selesai
- Brief §8 menyebut Slint 1.19.1 tidak punya `accessible-live-region`; compiler 1.19.1 ternyata mengenalnya. Tidak dipakai (label per menit tetap), dan tidak berarti tanpa V-7. — catatan

## 13. Berkas yang diubah

- `crates/ui/slint/theme.slint`, `components.slint` (baru), `fonts/` (dulu di `crates/android-bridge/ui/`) (3 TTF + `OFL.txt`, baru)
- `crates/android-bridge/ui/{app,home,lock,settings,history,onboarding,tr}.slint`
- `crates/android-bridge/src/{view,history,onboarding,app,proof,config,i18n}.rs`, `src/android/ui.rs`, `config/android.toml`
- `apps/android/app/src/main/assets/licenses/PlusJakartaSans-OFL.txt` (baru)
- `apps/android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`, `res/drawable/ic_launcher_{background,foreground,monochrome}.xml` (baru); `res/drawable/ic_launcher.xml` dihapus; `AndroidManifest.xml`
- `apps/android/app/src/main/res/values{,-night}/colors.xml` (baru), `Shell.kt`
- `docs/design/design-qa.md`, `docs/design/qa/*.jpg` (28 screenshot 360 px, ±1 MB; set lengkap di `apps/android/build/shots/ui-*`)

## 14. Device check (Infinix X6882)

Tanggal: 1 Desember 2026. HP fisik Infinix X6882 (Android 14, XOS 14.5), serial adb `133137048Z002261`. APK uji: rilis bertanda tangan arm64 dari commit `85716c5` (hitung mundur kecil berlabel TalkBack).

**Tidak dijalankan: HP tidak tersambung.** `adb devices -l` kosong selama ±15 menit menunggu (setelah `adb kill-server`/`start-server`), dan macOS tidak melihat perangkat USB apa pun. APK tidak dipasang, tidak ada screenshot, mode gelap HP tidak disentuh.

- Terverifikasi: — (tidak ada).
- Dugaan: — (tidak ada).
- Belum terverifikasi (semua): Beranda, Pengaturan (atas + bagian izin), Riwayat, layar Izin, ikon peluncur (layar utama + laci aplikasi), layar kunci bila jendela kunci terbuka, Beranda/Pengaturan dalam mode gelap; layanan aksesibilitas tetap aktif setelah `adb install -r`; tampilan khusus XOS (kerapatan layar 1080×2460, font sistem, bilah navigasi) dibandingkan dengan screenshot emulator di `qa/`.

Untuk mengulang: sambungkan HP dengan USB debugging aktif, pasang `app-arm64-v8a-release.apk` dengan `adb install -r` (tanpa `am force-stop`), lalu periksa `enabled_accessibility_services` dan `dumpsys accessibility` sebelum mengambil screenshot.
