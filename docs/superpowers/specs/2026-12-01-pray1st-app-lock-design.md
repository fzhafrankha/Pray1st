# Desain: Pray1st dengan Pengunci Aplikasi

Tanggal: 2026-12-01
Status: disetujui pengguna (2026-12-01)

## 1. Maksud dan alasan

Aplikasi untuk **disiplin pribadi**: saat waktu sholat tiba, aplikasi yang mengganggu dikunci sampai pengguna menyatakan sudah sholat. Penggunanya mendisiplinkan dirinya sendiri — tidak ada orang tua/pengawas yang memeriksa. Validator sebenarnya adalah pengguna sendiri; foto/tombol adalah *jeda yang memaksa berhenti dan jujur*, bukan bukti yang diverifikasi.

Satu pengguna bisa punya beberapa perangkat (HP + laptop) yang saling sinkron.

## 2. Tujuan

1. Jadwal sholat dari sumber resmi (Kemenag untuk Indonesia, metode resmi negara setempat untuk luar negeri), otomatis menyesuaikan saat pengguna pindah lokasi (mis. Jakarta → Makkah), termasuk zona waktu.
2. Countdown ke sholat berikutnya dan ke mulai kunci.
3. Kunci aplikasi mulai **X menit sebelum** waktu sholat (X diatur pengguna).
4. Saat kunci aktif, membuka aplikasi yang dikunci → langsung dikeluarkan ke layar kunci.
5. Buka kunci: **HP = foto langsung dari kamera**, **laptop = tekan tombol "Saya sudah sholat"**.
6. Multiplatform, saling terhubung, **online-first dengan fallback offline penuh**.
7. Ditulis dalam Rust (klien); backend dalam Go.

## 3. Non-goal (rilis pertama)

- iPhone/iOS (menyusul; butuh lapisan Swift untuk FamilyControls).
- Validasi foto dengan AI/model (lihat §6.5 — bisa ditambah di versi berikutnya tanpa mengubah bagian lain).
- Pengawas/orang tua/pemeriksa pihak ketiga, fitur sosial.
- Mengirim foto ke server.

## 4. Anti-goal (gagal walau secara teknis jalan)

- Pengguna **tidak bisa menghubungi siapa pun saat darurat** → WA, Telepon, Kontak tidak boleh pernah terkunci.
- Aplikasi **salah menolak** buka kunci padahal pengguna sudah sholat.
- Kunci **mudah dikabur** hanya dengan mematikan saklar di pengaturan.
- Jadwal **tidak muncul saat offline**.

## 5. Keputusan pengguna (sebagaimana diputuskan)

| Topik | Keputusan |
|---|---|
| Untuk siapa | Diri sendiri, disiplin pribadi |
| Platform rilis pertama | Android, Windows, macOS, Linux (tanpa iPhone) |
| Sumber jadwal | API dari sumber resmi; Kemenag untuk Indonesia; otomatis sesuai lokasi presisi |
| Countdown | Ada |
| Aplikasi yang dikunci | Pengguna memilih sendiri aplikasi mana yang dikunci |
| Jalan darurat | WA (utama) + Telepon + Kontak selalu bisa dipakai — tidak ada tombol darurat lain |
| Lama kunci tanpa bukti | Sampai waktu sholat itu habis, lalu lepas otomatis dan tercatat **"terlewat"** |
| Validasi foto | Tanpa AI. Foto harus dari kamera langsung (bukan galeri), tidak gelap/kosong, disimpan sebagai jurnal pribadi di HP |
| UI | **Slint** (Rust) |
| Backend | **Go** |
| Uzur & jamak | Ada **Mode uzur** (haid/nifas, aktif sampai dimatikan) dan opsi **Jamak** saat buka kunci Dzuhur/Maghrib; tercatat "uzur"/"jamak", bukan "terlewat" |
| Arah buka kunci | Buka di HP (foto) → laptop ikut terbuka. Tombol laptop **hanya** membuka laptop |
| Ketatnya kunci | Android: aplikasi Pengaturan sistem ikut dikunci selama jendela kunci. Laptop: proses biasa yang otomatis hidup lagi (tanpa service admin) |
| Batas Isya | Sampai **tengah malam** (pertengahan Maghrib–Subuh) |
| Distribusi Android | Rilis pertama **APK langsung** (sideload); Play Store menyusul |
| Lokasi laptop | Layanan lokasi OS (Wi-Fi) → lokasi terakhir HP via sinkron → IP |
| Akun & penautan | Akun pakai **email di perangkat utama (HP)**; perangkat lain **ditautkan ke HP lewat QR dinamis** seperti "Perangkat tertaut" WhatsApp |
| Bahasa | **Bahasa Indonesia + English**, dipilih di Pengaturan: "Ikuti sistem" (bawaan: Indonesia bila bahasa sistem id/in, selain itu English) / Bahasa Indonesia / English; berlaku langsung ke semua layar, notifikasi, dan dialog |
| Format jam | Mengikuti setelan 12/24 jam sistem (24 jam "HH:mm", 12 jam "h:mm AM/PM"); tanpa setelan sendiri di aplikasi |
| Izin pertama kali | Saat pertama dibuka, aplikasi meminta izin satu per satu seperti aplikasi lain: dialog sistem notifikasi dan lokasi, lalu pop-up Lanjut/Nanti untuk lokasi sepanjang waktu, Aksesibilitas (dengan teks pengungkapan penuh), izin pop-up Xiaomi, baterai, alarm tepat (API 31–32). "Nanti" melewati langkah itu untuk sesi ini; pembukaan berikutnya menanyakan lagi izin wajib (notifikasi, lokasi, Aksesibilitas, pop-up Xiaomi), dan izin opsional (baterai, lokasi sepanjang waktu, alarm tepat) ditanyakan di setiap pembukaan, walau izin wajib sudah lengkap, sampai ditolak dua kali. Pop-up Aksesibilitas di Android 13+ punya tombol ketiga "Buka Info aplikasi" untuk setelan terbatas. Layar Izin aplikasi tetap jadi jalan manual |

## 6. Desain

### 6.1 Arsitektur

```
┌────────────── Klien (Rust, satu workspace) ──────────────┐
│ core/      jadwal, countdown, aturan kunci, riwayat,      │
│            sinkron, SQLite lokal (tidak tahu soal OS)    │
│ ui/        Slint — layar utama, pengaturan, layar kunci   │
│ platform/  enforcer per OS (trait AppEnforcer)            │
│   ├ android  (Rust via JNI + shim Kotlin)                 │
│   ├ windows                                               │
│   ├ macos                                                 │
│   └ linux                                                 │
│ apps/      binary desktop + cdylib Android                │
└──────────────────────────┬───────────────────────────────┘
                           │ HTTPS (sinkron)
                ┌──────────▼──────────┐
                │ Backend Go          │
                │ akun anonim,        │
                │ perangkat, sinkron  │
                └─────────────────────┘
```

`core` adalah sumber kebenaran logika; `platform` hanya menjawab "aplikasi apa yang sedang di depan?" dan menjalankan "keluarkan / tampilkan layar kunci". Ini membuat `core` bisa diuji di desktop tanpa perangkat.

### 6.2 Jadwal sholat

Rantai sumber (berurutan):

1. **Di Indonesia → api.myquran.com** (API komunitas yang menyalin data Kemenag Bimas Islam; Kemenag sendiri tidak punya API publik). Data per kabupaten/kota (contoh `GET /v2/sholat/kota/cari/jakarta` → `{"id":"1301","lokasi":"KOTA JAKARTA"}`).
2. **Di luar Indonesia → api.aladhan.com** dengan metode resmi negara itu (terverifikasi: `method=4` Umm al-Qura Makkah — Subuh 18,5°, Isya 90 menit; `method=20` KEMENAG — Subuh 20°, Isya 18°).
3. **Offline / API gagal → hitung lokal** dengan crate Rust `salah`, parameter metode yang sama (+ ihtiyat Kemenag untuk Indonesia).
4. Setiap kali online, simpan jadwal **sebulan ke depan** di SQLite.

Catatan jujur: data Kemenag per kabupaten/kota, bukan per titik GPS — "lokasi presisi" dipakai untuk menentukan kabupaten/kota dan negara. Hasil hitungan offline bisa beda ±1–2 menit dari data Kemenag.

Konfigurasi (bukan literal di kode): URL API, peta negara → metode (default ID→20, SA→4, lainnya → metode default yang ditentukan builder), lama cache, ihtiyat.

### 6.3 Lokasi

- **HP**: pantau lokasi (perubahan signifikan, bukan GPS terus-menerus demi baterai). Bila kabupaten/kota atau negara berubah → ambil jadwal baru + ganti zona waktu, langsung.
- **Laptop** (tanpa chip GPS, tapi OS punya layanan lokasi berbasis Wi-Fi — akurasi puluhan–ratusan meter, cukup untuk kabupaten/kota). Urutan:
  1. Layanan lokasi OS:
     - macOS: CoreLocation (crate `objc2-core-location`), perlu izin lokasi.
     - Windows: `Windows.Devices.Geolocation` (crate `windows`), Location di Privacy settings harus aktif.
     - Linux: GeoClue2 lewat D-Bus (crate `zbus`); paling lemah, sebagian distro jatuh ke lokasi IP.
  2. Bila ditolak/mati/tidak akurat → **lokasi terakhir HP** lewat sinkron.
  3. Bila belum pernah sinkron → lokasi dari IP.
- Penentuan kabupaten/kota (keputusan saya): **tabel bawaan** kabupaten/kota Indonesia beserta ID myquran dan koordinat titik pusatnya; pilih titik pusat terdekat. Bekerja offline dan menghindari pencocokan nama hasil geocoding yang rawan salah.

### 6.4 Penguncian

**Jendela kunci** per waktu sholat:
- Mulai: `waktu_sholat − X menit` (X bisa sama untuk semua sholat atau per sholat).
- Selesai: saat bukti diberikan, **atau** saat waktu sholat itu habis → status "terlewat".
  - Batas habis (disetujui pengguna): Subuh → **terbit (syuruq)**; Dzuhur → Ashar; Ashar → Maghrib; Maghrib → Isya; Isya → **tengah malam** (pertengahan Maghrib–Subuh).
  - Tumpang tindih (keputusan saya, direvisi saat implementasi): jendela tidak dipotong. Bila kunci sholat berikutnya mulai sebelum waktu sholat sekarang habis, kunci tetap menyambung dan yang diminta buktinya adalah sholat yang paling awal belum dibuktikan; sholat itu tetap bisa dibuktikan sampai waktunya habis. (Versi awal — menutup jendela lama sebagai "terlewat" — bisa membuat Maghrib tidak bisa dibuktikan bila jeda Maghrib–Isya pendek.)
- Tombol/foto bukti baru aktif **setelah waktu sholat masuk** (sholat belum sah sebelum waktunya), walau kunci sudah mulai X menit sebelumnya.
- **Jamak**: saat buka kunci Dzuhur atau Maghrib ada centang "sekalian jamak" → jendela Ashar/Isya hari itu tidak mengunci, tercatat "jamak".
- **Sholat yang mulai sebelum aplikasi dipasang** (keputusan pengguna): jendela yang mulai sebelum saat pertama aplikasi mendapat lokasi (awal riwayat) tidak mengunci dan tidak diminta buktinya; kunci pertama adalah sholat berikutnya. Dengan begitu pemasangan di tengah jendela tidak langsung mengunci dan menutupi onboarding.
- **Mode uzur** (haid/nifas): saklar di pengaturan, aktif sampai dimatikan; selama aktif tidak ada kunci, riwayat tercatat "uzur". Tidak bisa dinyalakan selama jendela kunci aktif.

**Daftar aplikasi** (per perangkat):
- Semua aplikasi terpasang ditampilkan dengan saklar "Dikunci saat waktu sholat". Default: semua dikunci.
- **WA, Telepon, Kontak selalu boleh** — tidak bisa dikunci. Laptop: default semua dikunci kecuali WhatsApp Desktop.
- **Pengaturan ikut terkunci selama jendela kunci aktif** (supaya tidak bisa kabur dengan mematikan saklar).
- **Android: aplikasi Pengaturan sistem ikut dikunci** selama jendela kunci (satu-satunya cara mencegah Accessibility dimatikan); konsekuensi: Wi-Fi dsb. tidak bisa diubah selama kunci.
- **Laptop**: proses tingkat pengguna dengan autostart dan restart otomatis; tidak ada service admin/watchdog (tujuan disiplin diri, bukan anti-hacker).

**Media** (keputusan pengguna 2026-12-02): sejak waktu sholat masuk sampai sholat itu dibuktikan (foto di HP, "Saya sudah sholat" di laptop) atau jendela kuncinya berakhir, **semua media** (musik, video, podcast, media browser, pemutaran latar) dijeda, dan dijeda lagi bila mulai lagi; tidak pernah dilanjutkan otomatis; tidak saat uzur atau untuk sholat yang tercatat jamak. Android: Pray1st memegang audio focus (`AUDIOFOCUS_GAIN`, `USAGE_MEDIA`) dan memintanya lagi saat pemutar mengambilnya (dibatasi `media.refocus_min_secs`), tanpa izin baru. macOS: MediaRemote PAUSE lalu jeda ulang tiap `media.repause_secs`; Windows: GSMTC `TryPauseAsync`; Linux: MPRIS `Pause`. Batasan: pemutar yang mengabaikan audio focus (Android) atau tidak memakai kontrol media OS (desktop) tetap berbunyi; panggilan telepon tidak diganggu.

**Layar kunci:**
```
┌──────────────────────────┐
│   Waktunya Dzuhur 🕌      │
│   masuk 11:52 (2 mnt lalu)│
│                          │
│   [ 📷 Foto bukti sholat ]│  ← HP
│   [ ✔ Saya sudah sholat ] │  ← laptop
└──────────────────────────┘
```

**Penegak per platform:**

| Platform | Deteksi aplikasi depan | Tindakan |
|---|---|---|
| Android | AccessibilityService (shim Kotlin → JNI ke `core`) | Tampilkan layar kunci / kembali ke Home |
| Windows | Hook/polling jendela foreground (crate `windows`) | Minimize/tutup proses + jendela kunci layar penuh topmost |
| macOS | `NSWorkspace.frontmostApplication` (crate `objc2`), butuh izin Accessibility | Sembunyikan/tutup aplikasi + jendela kunci; selama jendela kunci tampil Dock dan menu bar disembunyikan dan Cmd-Tab dinonaktifkan (Force Quit, log out, matikan tetap ada); aplikasi yang selalu boleh dibuka lewat tombol "Tetap bisa dibuka" di jendela kunci |
| Linux X11 | `_NET_ACTIVE_WINDOW` | Seperti Windows |
| Linux Wayland | Tidak bisa tahu jendela aktif | **Jendela layar penuh yang menutupi semua** selama kunci (keputusan saya: versi terbatas, masih bisa dipindah; WA Desktop ikut tertutup — WA tetap ada di HP) |

**Bagian Android yang wajib Kotlin** (shim tipis, logika tetap di Rust): AccessibilityService (juga menjaga proses tetap hidup), tick dalam proses yang dipicu alarm tepat (bukan Foreground Service, agar tidak ada tombol "Stop" di daftar aplikasi aktif Android 13+), notifikasi countdown biasa yang tidak bisa dihapus (ongoing; di Android 14+ dipasang ulang begitu diusap), kategori notifikasi bernama "Pray1st", BroadcastReceiver saat boot, pemanggilan kamera (Intent `ACTION_IMAGE_CAPTURE` ke file privat via FileProvider), izin lokasi, Device Admin (mempersulit uninstall).

Batasan jujur: di Android pengguna selalu bisa mematikan izin Accessibility atau uninstall; Device Admin hanya mempersulit. Di Wayland, penguncian berupa tirai layar penuh, bukan penutupan aplikasi.

### 6.5 Bukti foto

- Hanya dari kamera langsung, bukan galeri.
- Cek ringan lokal: foto tidak terlalu gelap/kosong (ambang di konfigurasi).
- Disimpan di penyimpanan privat aplikasi sebagai **jurnal sholat** (bisa dilihat ulang). Tidak pernah dikirim ke server.
- Laptop: tombol "Saya sudah sholat".
- Masa depan (bukan rilis pertama): deteksi sajadah dengan model kecil di perangkat — cukup ganti fungsi validasi.

### 6.6 Countdown

- Layar utama: hitung mundur ke sholat berikutnya + ke mulai kunci.
- Android: di notifikasi countdown (tidak bisa dihapus: ongoing, dan di Android 14+ dipasang ulang begitu diusap; diperbarui tiap tick alarm; bukan Foreground Service). Desktop: di tray.

```
Dzuhur  11:52   — dalam 00:23:14
Kunci mulai     — dalam 00:13:14  (10 mnt sebelum)
```

### 6.7 Riwayat

Per hari per sholat: `tepat waktu` (bukti diberikan), `jamak`, `uzur`, `terlewat`, `belum`. Ditampilkan sebagai jurnal; foto tertaut di HP.

### 6.8 Sinkron dan backend Go

- **Akun pakai email di perangkat utama (HP)**. Login dengan **kode OTP yang dikirim ke email**, tanpa password (keputusan saya: tidak ada password untuk diingat/bocor; backend butuh layanan kirim email — pilihan penyedia diserahkan ke builder).
- **Perangkat lain ditautkan ke HP lewat QR dinamis**, meniru "Perangkat tertaut" WhatsApp:
  1. Laptop membuka aplikasi → menampilkan QR berisi token sesi sekali pakai dari server; **QR berganti otomatis tiap ±20 detik** (interval di konfigurasi) sampai dipindai.
  2. HP (sudah login) → menu "Tautkan perangkat" → pindai QR → server mengikat laptop ke akun dan mengirim token perangkat ke laptop.
  3. HP menampilkan daftar perangkat tertaut (nama, OS, terakhir aktif) dan bisa **mengeluarkan** perangkat mana pun.
- Perangkat tertaut tetap berjalan walau HP mati/offline (sinkron lewat server, seperti WA multi-device).
- Hanya HP yang bisa login dengan email dan menautkan perangkat; laptop tidak bisa login email langsung.
- Ganti/hilang HP: login email di HP baru → akun dan riwayat kembali; perangkat tertaut tetap tertaut.
- Yang disinkron: pengaturan umum (X menit), daftar kunci per perangkat, **status buka kunci per waktu sholat** (buka di HP dengan foto → laptop ikut terbuka; tombol laptop **hanya** membuka laptop, tidak membuka HP), mode uzur, riwayat, lokasi terakhir HP. **Foto tidak**.
- Online-first: perubahan dikirim segera; saat offline masuk antrean di SQLite lalu dikirim saat online. Konflik: pengaturan → yang terakhir menang; event buka kunci/riwayat → append-only, "tepat waktu" mengalahkan "terlewat" untuk sholat yang sama.
- Backend Go: API HTTPS dengan token perangkat; kanal dorong (SSE/WebSocket) atau polling — pilihan builder. Database dan hosting — pilihan builder.

## 7. Pendekatan yang dipertimbangkan

| | UI | Kelebihan | Kekurangan |
|---|---|---|---|
| A | Tauri v2 + Leptos | Plugin Kotlin resmi, Android + desktop matang | UI berbasis web, lebih berat |
| B | Dioxus | Rust paling murni | Android masih muda, integrasi service manual |
| **C (dipilih)** | **Slint** | Ringan, terasa native, full Rust | Integrasi Android (service Kotlin, kamera, lokasi) dirakit manual lewat JNI; komponen UI siap pakai lebih sedikit |

Backend: diusulkan Rust (axum); **pengguna memilih Go**.

Dipilih: **C + backend Go**, keputusan pengguna. Risiko terbesar ada di integrasi Slint ↔ Android (android-activity + JNI + shim Kotlin) — sebaiknya dibuktikan paling awal.

## 8. Batasan

- Kemenag tidak punya API publik resmi; myquran adalah pihak ketiga yang bisa mati → fallback wajib.
- Rilis pertama Android disebar sebagai **APK langsung**, jadi kebijakan Play Store (AccessibilityService non-aksesibilitas, Device Admin, lokasi latar belakang) belum mengikat; penyesuaian Play Store menyusul.
- macOS butuh izin Accessibility dari pengguna; Linux Wayland terbatas. Di macOS Mission Control tidak bisa diblokir (aplikasi terkunci yang dipilih di sana disembunyikan lagi oleh penegak); jeda media macOS memakai API privat MediaRemote yang bisa berhenti bekerja di versi berikutnya.
- Semua nilai yang bisa disetel (X menit default, URL API, peta metode, ambang foto, interval sinkron, lama cache) hidup di satu konfigurasi, bukan literal di logika.

## 9. Diserahkan ke builder

- Struktur workspace Rust dan pembagian crate.
- Metode default negara di luar peta.
- Mekanisme dorong sinkron (SSE/WebSocket/polling), database dan hosting backend Go.
- Sumber data tabel kabupaten/kota + koordinat.
- Cara distribusi desktop (installer/paket) dan autostart.
