# Usulan arah desain — disetujui (Pilihan A)

> **Catatan arsip (docs/design):** ini usulan Fase 3 yang **disetujui pengguna pada 2026-12-01**. Rincian pilihan B dan C diringkas menjadi "Alternatif yang tidak dipilih". Catatan persetujuan di akhir dokumen disalin apa adanya. Gambar referensi (`refs/`) adalah screenshot toko pihak ketiga dan sengaja **tidak** disimpan di repo.


- **Proyek:** Pengingat Sholat (Android sekarang, desktop menyusul)
- **Tanggal:** 2026-12-01
- **Versi usulan:** 1 (draf)
- **Cakupan persetujuan:** seluruh aplikasi — Beranda, Layar kunci, Pengaturan, Riwayat, Izin; plus warna aksen pop-up izin Kotlin. Logika kunci, izin, kamera, dan notifikasi **tidak** berubah.
- **Dokumen pendukung:** `project-analysis.md`, `research-report.md` (folder yang sama), gambar referensi di `refs/`.

> Istilah singkat: **token** = satu daftar nilai desain bernama (warna, ukuran huruf, jarak) yang dipakai semua layar, jadi ganti sekali berlaku di mana-mana. **Kontras** = beda terang teks dan latar; minimal 4.5:1 agar mudah dibaca. **Inset** = bagian layar yang tertutup status bar, poni kamera, atau garis navigasi.

## 1. Ringkasan kondisi sekarang

- Aplikasi satu tugas: mengunci aplikasi pilihan saat waktu sholat, dibuka dengan foto langsung dari kamera. Ini alat **disiplin diri**, bukan pengawas.
- UI dibuat dengan Slint 1.19.1. Semua tombol dan saklar memakai gaya bawaan Slint "fluent", yaitu gaya Windows. Karena itu tombol terlihat abu-abu, tipis, dan kecil di HP.
- Warna hijau tua + krem sudah konsisten, tapi ditulis langsung di 8 file (34 kali). Ada 10 ukuran huruf tanpa aturan. Tema selalu gelap, dan ukuran huruf sistem tidak diikuti.
- **Beranda:** hitung mundur (hal terpenting) sama besar dengan teks lain. Tiga tombol sama berat. Separuh layar kosong.
- **Layar kunci:** sudah tenang, tapi satu-satunya jalan keluar ("Foto bukti sholat") tampak seperti tombol sekunder.
- **Riwayat:** isinya kotak kosong dan teks kecil. "Tepat waktu" tanpa foto tidak bisa dibedakan dari "Belum" sekilas.
- **Izin:** berupa dinding teks.

## 2. Temuan riset (singkat)

Saya mengamati 7 aplikasi yang sudah rilis lewat screenshot toko aplikasi, bukan dengan memasangnya. Gerakan dan animasinya tidak bisa saya lihat.

- **Aplikasi sholat** (Pillars, Muslim Pro, Athan) sepakat soal beberapa hal: waktu adalah bintang layar, dan satu baris "sekarang/berikutnya" diberi tanda kuat. Tapi visualnya seragam: bulan sabit, kubah, hijau-putih, kartu bertumpuk, dan banyak fitur. **Peluang kita: menjadi yang paling tenang di kategorinya.**
- **Aplikasi pemblokir** (one sec, Opal, ScreenZen, Digital Wellbeing) punya pola layar jeda yang matang: **satu kalimat, satu aksi utama, satu jalan lain**. Bahasanya faktual. Opal bahkan mengingatkan bahwa aturan itu pilihan pengguna sendiri ("You set this rule yesterday"). Ini cocok persis dengan maksud aplikasi ini. Gaya mereka (gradien ungu, kaca buram) tidak cocok untuk ibadah.
- **Android mewajibkan atau menganjurkan:** konten tidak tertutup status bar/poni/garis navigasi, huruf bisa diperbesar sampai 200%, area ketuk minimal 48 dp, dan kontras teks minimal 4.5:1.
- **Prinsip yang saya ambil:**
  1. Satu pertanyaan per layar.
  2. Angka waktu paling besar.
  3. Bahasa yang mengingatkan "ini pilihanmu", tanpa menghakimi.
  4. Status tidak hanya dibedakan dengan warna.
  5. Hari digambarkan sebagai satu garis waktu.

## 3. Perbandingan referensi

| Referensi | Tipe | Yang diambil | Yang ditinggal |
|---|---|---|---|
| [Pillars](https://apps.apple.com/us/app/pillars-prayer-times-qibla/id1559086853) | rilis | baris "sekarang" yang beda tegas; hari sebagai satu garis; tombol jeda haid bernama lugas | bulan sabit + navy, kurva matahari mereka, streak |
| [Muslim Pro](https://apps.apple.com/us/app/muslim-pro-quran-athan/id388389451) | rilis | ejaan dan urutan Subuh–Isya, jam "15.17", "Maghrib dalam 2j 26m" | dasbor padat, tab 5 menu, dekorasi |
| [Athan (IslamicFinder)](https://play.google.com/store/apps/details?id=com.athan) | rilis, Android | pasangan "Sekarang / Berikutnya"; tema terang juga lazim | siluet kubah, video, kartu bertumpuk |
| [one sec](https://apps.apple.com/us/app/one-sec-screen-time-focus/id1532875441) + [blog](https://one-sec.app/blog/friction-will-change-your-behavior/) | rilis | layar jeda: satu kalimat, satu tombol, gesekan secukupnya | gradien ungu, emoji, latihan napas |
| [Opal](https://apps.apple.com/us/app/opal-screen-time-control/id1497465230) | rilis | "aturan ini pilihanmu" di layar blokir; satu angka besar | kaca buram/3D (berat untuk Slint, kontras rendah) |
| [ScreenZen](https://apps.apple.com/us/app/screenzen-screen-time-control/id1541027222) | rilis | label tombol menyebut kapan aktif | indigo, timer tunggu buatan |
| [Digital Wellbeing](https://play.google.com/store/apps/details?id=com.google.android.apps.wellbeing) | rilis, sistem Android | bahasa faktual: apa yang terjadi + kapan berakhir | Material polos tanpa identitas |
| [Android: edge-to-edge](https://developer.android.com/develop/ui/views/layout/edge-to-edge), [huruf 200%](https://developer.android.com/about/versions/14/features#non-linear-font-scaling), [aksesibilitas](https://developer.android.com/guide/topics/ui/accessibility/apps) | dok resmi | inset, skala huruf, 48 dp, kontras | — |

## 4. Arah visual — tiga pilihan

Ketiganya memakai **struktur layar yang sama** (bagian 7). Bedanya ada di warna, huruf, rasa, dan biaya. Semua warna sudah dicek dengan `color-contrast-check.py`, dan **tidak ada pasangan yang gagal** (rincian Pilihan A di `palettes/option-a.json`; nilai final di `tokens.json`).

### Pilihan A — "Waktu Tenang" ★ direkomendasikan

**Identitas:** jadwal seperti lembar waktu yang tenang. Ada angka besar, satu warna hijau khusus untuk tombol aksi, dan tema yang ikut terang/gelap HP.

- **Kenapa:** hijau tua yang sudah ada tetap dipakai, tapi hanya untuk aksi. Jadi tombol foto langsung terlihat sebagai jalan keluar. Tema terang membantu di luar ruangan siang hari, dan tema gelap nyaman untuk Subuh/Isya. Tidak ada kubah, bulan sabit, atau gradien, sehingga beda dari semua aplikasi sholat lain.
- **Ciri khas (2):**
  1. **Hitung mundur raksasa**: satu angka paling besar di Beranda.
  2. **Garis hari**: 5 waktu tersusun vertikal. Waktu yang lewat diredupkan, waktu berikutnya ditandai warna kuningan (brass), dan ada garis tipis "sekarang" di antaranya.
- **Warna:**

| Peran | Terang | Gelap |
|---|---|---|
| Latar | `#F3EFE6` (krem batu) | `#0E1512` (hijau-hitam) |
| Permukaan (baris/panel) | `#FBF8F2` | `#16201C` |
| Teks utama | `#1A1E1B` | `#ECE7DC` |
| Teks kedua | `#575F59` | `#A3ACA5` |
| Aksi (tombol utama) | `#1D5A45` + teks `#FFFFFF` | `#86C9AE` + teks `#0B1F17` |
| Penanda "berikutnya" (kuningan) | `#85570F` | `#DDB46A` |
| Status: tepat waktu / jamak / terlewat | `#22643E` / `#2D5677` / `#A3301D` | `#8AD3A2` / `#9CC3E6` / `#F0A493` |

  Kontras terendah teks: 5.4:1 (terang) dan 6.4:1 (gelap). Batasnya 4.5:1.
- **Huruf:** **Plus Jakarta Sans** (lisensi OFL, gratis dibundel). Dirancang Gumpita Rahayu (Tokotype) untuk identitas kota Jakarta 2020. Hurufnya lengkap untuk Indonesia dan English. Dipakai satu keluarga, 3 ketebalan. Hierarki dibangun dari ukuran: angka raksasa, nama sholat sedang, keterangan kecil.
- **Biaya:** **sedang**.
  - Satu file token.
  - ±7 komponen buatan sendiri: tombol utama, tombol kedua, saklar, stepper −/+, baris daftar, penanda status, kotak angka.
  - 5 layar disusun ulang.
  - 1 font (±3 file .ttf).
  - Di Rust/Kotlin: meneruskan skala huruf sistem, berhenti memaksa tema gelap, dan beberapa kalimat baru di `i18n.rs`.

### Alternatif yang tidak dipilih (ringkas)

- **Pilihan B — "Malam Hijau, dirapikan":** tampilan gelap yang sekarang dirapikan; hanya tema gelap; huruf Atkinson Hyperlegible Next; biaya kecil. Tidak dipilih.
- **Pilihan C — "Langit Lima Waktu":** latar berganti warna per waktu sholat (10 palet), Fraunces + Plus Jakarta Sans, transisi warna latar; biaya besar. Tidak dipilih.
- Rincian lengkap B dan C (warna, huruf, biaya) ada di draf usulan versi 1 di luar repo; palet B/C tidak disalin ke repo.

**Rekomendasi saya: A.** Pilihan ini memperbaiki masalah nyata (hierarki, tombol keluar, keterbacaan siang hari, huruf sistem) dan punya identitas sendiri tanpa klise. Biayanya juga sedang. Bila nanti ingin lebih ekspresif, palet C bisa ditambahkan di atas A, karena tokennya sama.

## 5. Warna — aturan bersama

- Satu warna aksi, hanya untuk hal yang bisa diketuk dan yang utama. Penanda "berikutnya" memakai warna kedua. Status riwayat memakai warna **plus bentuk/ikon** (contoh: ✓ tepat waktu, J jamak, U uzur, ✕ terlewat, ○ belum), jadi pengguna buta warna tetap bisa membedakannya.
- Tema gelap disusun sendiri, bukan sekadar tema terang yang dibalik.
- Tanpa gradien, kaca buram, atau bayangan tebal. Permukaan dibedakan dengan beda nada dan garis tipis.

## 6. Huruf — aturan bersama

- Font dibundel ke aplikasi (OFL, aman secara lisensi). Hanya aksara Latin dan angka 0–9; **tidak ada tulisan Arab**. Bila nanti ingin tulisan Arab, perlu font tambahan dan uji khusus.
- Ukuran huruf dalam satuan `rem`, satu satuan yang ikut satu angka dasar. Kotlin membaca ukuran huruf sistem lalu mengirimkannya ke Slint, jadi pengaturan "Ukuran font" di HP berlaku di aplikasi. Angka raksasa dibatasi agar tidak pecah baris pada ukuran 200%.
- **Batasan Slint 1.19.1:** angka tabular (semua digit sama lebar) tidak bisa dinyalakan. Tanpa itu, hitung mundur "bergoyang" tiap detik. Solusinya: tiap digit diletakkan di kotak selebar tetap. Ini sudah masuk hitungan biaya.

## 7. Tata letak — per layar (sama untuk A/B/C)

- **Navigasi:** tetap tumpukan sederhana, Beranda → layar lain → Kembali (tombol Back Android tetap jalan). Tidak ada tab bar, karena hanya ada 4 layar dan satu tugas utama.
- **Beranda:**
  - Atas: kota + sumber jadwal (kecil).
  - Tengah: "Berikutnya: Maghrib 17.33" lalu **hitung mundur raksasa**, dan di bawahnya satu baris "Kunci mulai 17.23 · dalam 1:33:04" dengan penanda status (Bebas / Terkunci / Uzur).
  - Lalu **garis hari** berisi 5 waktu.
  - Bawah: Riwayat dan Pengaturan sebagai dua baris yang bisa diketuk.
  - **Perubahan navigasi (perlu persetujuan):** tombol "Izin aplikasi" pindah ke bagian bawah Pengaturan. Di Beranda, izin hanya muncul sebagai **spanduk** "Izin belum lengkap — Atur" bila memang belum lengkap (spanduk ini sudah ada di kode).
- **Layar kunci (pola layar jeda):**
  - Tengah atas: "Waktunya Dzuhur" (besar) dan "masuk 11.18 · 2 mnt lalu".
  - Di area ibu jari, bawah: **satu tombol utama lebar** "Foto bukti sholat". Bila waktu belum masuk, tombol tampak nonaktif dan bertuliskan kapan bisa dipakai.
  - Centang jamak tepat di atas tombol.
  - Satu baris kecil: "Kunci ini pilihanmu sendiri. WhatsApp, Telepon, dan Kontak tetap bisa dibuka." Ini **kalimat baru** (ID + EN) dan perlu persetujuan isi.
  - Pesan kesalahan foto muncul di bawah tombol.
- **Pengaturan:**
  - Bagian bertajuk: Bahasa, Kunci, Aplikasi, Izin.
  - Bahasa: tiga pilihan dalam satu baris tersegmen. Pada huruf besar, pilihannya ditumpuk ke bawah.
  - Menit kunci: stepper −/+ dengan area ketuk 48 dp.
  - Mode uzur: saklar + satu kalimat penjelas.
  - Saat kunci aktif: spanduk "Pengaturan terkunci sampai …" di atas, dan semua kontrol tampak nonaktif.
- **Riwayat:**
  - Satu baris per hari: tanggal, lalu 5 kotak.
  - Tiap kotak berisi foto mini (bila ada) dengan **penanda status bentuk + warna**.
  - Keterangan simbol ditaruh sekali di atas.
- **Izin:**
  - Berupa daftar centang: judul, status (✓ / perlu), dan satu kalimat ringkas.
  - Teks lengkap (termasuk pengungkapan Aksesibilitas, wajib utuh) tampil di bawahnya beserta tombolnya.
  - Urutan: yang wajib dulu, lalu yang opsional.
- **Pop-up Kotlin:** tetap dialog sistem Android; hanya warna tombolnya disamakan dengan warna aksi.
- **Jarak:** skala 4 · 8 · 12 · 16 · 24 · 32. Margin layar 16 (HP) / 24 (tablet/desktop).
- **Desktop nanti:** token dan komponen yang sama.
  - Bila jendela lebar (≥720 px), Beranda dibagi dua kolom: garis hari di kiri, hitung mundur + status di kanan.
  - Tombol foto diganti "Saya sudah sholat".
  - Ada efek saat kursor di atas tombol, dan cincin fokus untuk keyboard.

## 8. Gerak

- **Sifat:** singkat dan tenang; tidak ada yang memantul.
  - Respons tekan tombol: 80 ms masuk / 160 ms keluar.
  - Pindah layar: crossfade 150 ms.
  - Layar kunci muncul **tanpa animasi**, supaya terasa tegas dan cepat.
  - Angka hitung mundur tidak dianimasikan.
- **Pilihan C saja:** warna latar berganti pelan (±600 ms) saat waktu sholat berganti, yaitu 5 kali sehari.
- **Kurangi gerak:** di Android, Slint otomatis mematikan animasi bila "Hapus animasi" aktif di HP. Untuk desktop, disiapkan saklar `reduce-motion` di token.

## 9. Hal khusus platform

- **Android:**
  - Inset sudah ditangani (`safe-area-insets`) dan tetap dipakai.
  - Area ketuk minimal 48 dp.
  - Ukuran huruf sistem diteruskan dari Kotlin. Android 14 memperbesar huruf secara tidak linear, sedangkan Slint hanya menerima satu angka skala. Hasilnya mendekati perilaku sistem, tapi tidak identik, dan perlu dicek di HP pada 200%.
  - Back tetap seperti sekarang.
- **Batasan Slint 1.19.1:**
  - (a) Di luar `ScrollView`, teks panjang yang membungkus diukur sebagai satu baris. Karena itu semua layar diletakkan di dalam `ScrollView`, dan layar kunci mempertahankan trik `vertical-stretch` yang sudah teruji.
  - (b) Tidak ada angka tabular (lihat bagian 6).
  - (c) Warna widget bawaan tidak bisa diubah, jadi komponen dibuat sendiri.
  - (d) Dukungan TalkBack di Slint Android belum terdokumentasi. Setiap komponen diberi label aksesibilitas, tapi statusnya "belum terverifikasi" sampai dicoba dengan TalkBack.
- **Aksesibilitas:** target WCAG 2.2 AA. Status tidak hanya dibedakan dengan warna, kontras sudah dicek, dan huruf harus tetap terbaca sampai 200%.
- **Ketergantungan baru:** tidak ada library baru; hanya file font.

## 10. Lokasi catatan desain

Saya usulkan menyimpan catatan desain (analisis, riset, persetujuan ini, brief, token, QA) di **`docs/design/`** dalam repo. Folder ini belum dibuat; **mohon konfirmasi**. Sampai Anda setuju, semua draf ada di folder scratchpad.

## Setelah disetujui

1. Brief desain + file token + spesifikasi gerak (dokumen, belum kode). Saya tunjukkan dulu.
2. Implementasi bertahap: token → komponen → Layar kunci → Beranda → Pengaturan → Riwayat → Izin.
3. QA visual di emulator: terang/gelap, huruf 200%, kurangi gerak, Indonesia/English, 12/24 jam. Uji di HP asli hanya bila Anda mengizinkan.

## Keputusan yang diminta

Silakan pilih:

1. **Setujui** — sebutkan pilihannya: **A** (rekomendasi), **B**, atau **C**.
2. **Minta perubahan** — sebutkan apa yang diubah; saya revisi dan tanyakan lagi.
3. **Tolak dan minta referensi lain** — saya kembali ke riset. Aplikasi yang Anda sukai tampilannya sangat membantu.

Mohon juga jawab:

- (a) Setuju tombol "Izin aplikasi" dipindah ke Pengaturan (dengan spanduk di Beranda bila belum lengkap)?
- (b) Setuju dengan kalimat baru di layar kunci?
- (c) Setuju dengan lokasi `docs/design/`?
- (d) Ikon launcher (sekarang bulan sabit krem) ikut didesain ulang, atau dibiarkan?

**Belum ada kode UI yang ditulis, dan tidak akan ditulis sebelum Anda menyetujui.**

---

## Catatan persetujuan

<!-- Diisi setelah pengguna menjawab. Jangan diisi atas nama pengguna. -->

- **Keputusan:** disetujui
- **Tanggal:** 2026-12-01
- **Kata-kata pengguna:** "A Waktu Tenang (Recommended)"; "Setuju pindah (Recommended)"; "Setuju (Recommended)"; "Ikut didesain ulang (Recommended)" (jawaban pilihan di dialog persetujuan)
- **Yang disetujui:** Pilihan A "Waktu Tenang"; (a) tombol Izin aplikasi pindah ke Pengaturan + spanduk di Beranda; (b) kalimat baru layar kunci; (c) lokasi docs/design/; (d) ikon launcher didesain ulang
- **Syarat / perubahan:** tidak ada

### Riwayat revisi

| Versi | Tanggal | Perubahan | Keputusan |
|---|---|---|---|
| 1 | 2026-12-01 | Usulan awal (3 pilihan, rekomendasi A) | disetujui: A + (a)(b)(c)(d) |
