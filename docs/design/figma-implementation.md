# Implementasi desain Figma "Prayer1st"

- **Sumber:** Figma `axhJO9QcVzuU2BUS3d13oN`, halaman `0:1`, 18 frame 412 × 892 (diambil 2026-12-01 lewat `get_design_context` + screenshot per frame).
- **Status:** target visual yang mengikat; menggantikan "Waktu Tenang" (`design-brief.md`) bila berbeda. Perilaku aplikasi tidak berubah kecuali yang disebut di §4.
- **Kode:** `crates/android-bridge/ui/*.slint`, view model `src/view.rs`, teks `src/i18n.rs` (ID + EN), aset `ui/icons/*.svg` (diunduh dari Figma, dipakai lewat `@image-url` + `colorize`), font `ui/fonts/` (Inter 4.1 Regular/Medium/SemiBold dan Lora Regular, keduanya SIL OFL 1.1, lisensi `OFL-Inter.txt`, `OFL-Lora.txt`; Plus Jakarta Sans dihapus).
- **Token:** `tokens.json` (terang dari Figma, gelap diturunkan; 66 pasangan, 0 gagal AA lewat `color-contrast-check.py`).

## 1. Frame → layar/keadaan

| Frame | Layar / keadaan di aplikasi | Hasil | QA emulator |
|---|---|---|---|
| 01 Selamat datang | — (aplikasi tidak punya layar sambutan; pertama kali langsung Beranda + pop-up sistem) | tidak diimplementasikan, lihat Q1 | — |
| 02 Pengungkapan aksesibilitas | Izin aplikasi, kartu "Izin Aksesibilitas" (teks pengungkapan lengkap + tombol + "Buka Info aplikasi") dan pop-up AlertDialog pertama kali | sebagian: satu layar daftar izin, bukan langkah 1/3 | terverifikasi (dialog, `dialog-kotlin.jpg`) |
| 03 Izin utama | Izin aplikasi (judul "Siapkan pengingatmu", kartu ikon + judul + teks + tombol / "✓ Sudah aktif") | cocok (tanpa "Lanjutkan" dan "2 dari 3") | terverifikasi `03-izin.jpg` |
| 04 Izin tambahan | Izin aplikasi, bagian "DISARANKAN" (lokasi sepanjang waktu, baterai, admin, alarm tepat) | sebagian (satu layar, tanpa tombol "Buka jadwal sholat") | diduga cocok (komponen sama dengan 03) |
| 05 Menunggu lokasi | Beranda tanpa lokasi | cocok; tombol "Izinkan lokasi" hanya bila izin lokasi belum ada | terverifikasi `05-menunggu-lokasi.jpg` (EN) |
| 06 Beranda | Beranda siap | cocok | terverifikasi `06-beranda.jpg` |
| 07 Kunci sebelum waktu | Layar kunci sebelum waktu masuk | cocok; judul tetap "Menjelang Dzuhur" (putusan P8) | terverifikasi `07-kunci-sebelum.jpg` |
| 08 Waktu sholat & jamak | Layar kunci setelah waktu masuk, jamak dicentang | cocok | terverifikasi `08-waktu-jamak.jpg` |
| 09 Foto ditolak | Layar kunci, pesan galat foto | cocok (tata letak); petunjuk "Arahkan kamera…" hanya untuk foto gelap/polos | terverifikasi dengan galat "jamak hanya dari Dzuhur/Maghrib" `09-foto-ditolak.jpg`; teks foto gelap tidak dirender |
| 10 Kamera belum kembali | Layar kunci, batas waktu kamera | cocok | terverifikasi `10-kamera-belum-kembali.jpg` |
| 11 Bukti diterima | Kartu "Sholat tercatat." di Beranda selama `confirm_secs` (6 s) | sebagian, lihat Q2 | terverifikasi `11-bukti-diterima-beranda.jpg` |
| 12 Riwayat sholat | Riwayat (kartu per hari, foto 42 px, ikon centang/jam, label status) | cocok; tanpa baris kedua ("04:10", "Dengan Dzuhur") | terverifikasi `12-riwayat.jpg` |
| 13 Pengaturan | Pengaturan | cocok + kartu "Bahasa / Language" tambahan | terverifikasi `13-pengaturan.jpg` |
| 14 Aturan aplikasi | Layar baru "Aturan aplikasi" (daftar aplikasi dipindah dari Pengaturan) | sebagian: tanpa kotak "Cari aplikasi…" (Q3) | terverifikasi `14-aturan-aplikasi.jpg` |
| 15 Mode uzur | Kartu uzur di Pengaturan saat uzur aktif | sebagian: tanpa kartu "Yang berubah selama uzur" dan tombol "Matikan mode uzur" (saklar sama fungsinya) | terverifikasi `15-mode-uzur.jpg` |
| 16 Jadwal offline | Beranda dengan sumber "Hitungan offline" | cocok | terverifikasi `16-jadwal-offline.jpg` (EN, jaringan dimatikan) |
| 17 Penjaga kunci mati | Beranda saat Aksesibilitas mati | cocok; kartu baterai hanya bila pengecualian baterai belum ada | terverifikasi `17-penjaga-mati.jpg` |
| 18 Notifikasi | Notifikasi sistem (isi sudah sama persis dengan frame) | isi cocok; tampilan tetap notifikasi Android, tanpa tombol "Buka untuk mengambil foto" (Q4) | tidak dirender ulang (teks diuji di `view.rs`) |

Tambahan: tema gelap `gelap-beranda.jpg`, huruf 200 % `font200-beranda.jpg`.

## 2. Pemetaan desain

- **Navigasi:** tab bawah Beranda / Riwayat / Pengaturan (`TabBar`, ikon Figma `home/history/settings.svg`). Tab terlihat di Beranda, Riwayat, Pengaturan, Aturan aplikasi; tersembunyi di layar kunci dan Izin aplikasi. Back: tab → Beranda → keluar (seperti sebelumnya); Aturan aplikasi → Pengaturan; Izin aplikasi → layar asalnya.
- **Header aplikasi:** overline huruf kapital + judul 27 px (`AppHeader`); layar turunan (Izin, Aturan) punya panah kembali 48 px di atasnya (Figma tidak menggambar panah; tetap ada agar jalan keluar terlihat).
- **Layar kunci:** hijau tua di kedua mode (warna `lock-*`), judul serif Lora 33 px, hitung mundur besar 50 px, kartu penjelasan, kartu jamak (kotak centang sungguhan), tombol foto disematkan di bawah; isi bergulir (batas Slint teks terbungkus di luar ScrollView).
- **Hitung mundur:** HH:MM:SS dua digit jam seperti Figma; tetap `DigitBox` lebar tetap (Slint 1.19.1 tanpa angka tabular; lebar digit Inter 0,666 em).
- **Baris jadwal Beranda:** status dari catatan hari ini (`records_between`, satu kueri kecil per detik): "Berikutnya", "✓ Tepat waktu", "✓ Jamak", "Uzur", "Terlewat"; baris lewat tanpa catatan kosong. Frame 16 menulis "✓ Selesai" — tidak dipakai karena tidak ada data "selesai" yang bukan catatan.
- **Baris kunci:** "Kunci mulai 11:35 · 14 menit lagi" per menit (dibulatkan ke atas), "… · 2 jam 35 menit lagi" di atas 60 menit. Hitung mundur detik kecil di Beranda (commit 85716c5) diganti teks ini.

## 3. Penyimpangan dari Figma

1. **Muted `#62736B` → `#5E6F67`** (terang): versi Figma 4,28:1 di atas `#E8EFE6` dan 4,31:1 di atas kartu galat, di bawah AA 4,5:1.
2. **Mode gelap diturunkan** (Figma tidak punya variabel/mode). Layar kunci dan kartu pesannya sama di kedua mode.
3. **Saklar** digambar Slint (46 × 28, kenop 22) dengan warna SVG Figma, bukan gambar SVG `Kunci aktif/nonaktif` — saklar harus interaktif dan terbaca pembaca layar.
4. **Glyph Figma** "✓", "!", "↻" ditulis sebagai teks Inter (ada di font). "□" diganti kotak centang yang bisa ditekan.
5. **Bahasa:** kartu "Bahasa / Language" ditambahkan di Pengaturan (Figma tidak punya; perilaku dua bahasa wajib dipertahankan).
6. **Teks yang dipertahankan dari aplikasi:** judul sebelum waktu "Menjelang …" (P8), keterangan foto sebelum waktu "Bisa dipakai mulai 11:45" sebagai teks di bawah tombol (label tombol tetap "Foto bukti sholat"); kalimat lama "Kunci ini pilihanmu sendiri…" diganti teks Figma.
7. **Tombol "Aktifkan penjaga kunci"** membuka Izin aplikasi (pengungkapan Aksesibilitas tampil sebelum pengaturan sistem), bukan langsung pengaturan sistem.
8. **Judul header dibatasi 34 px** pada huruf besar ("Assalamu’alaikum" satu kata, tidak bisa dibungkus). Pada 200 % Beranda masih melebar ±10 px ke kanan (diduga baris lokasi/penjaga); belum diperbaiki.
9. **Ikon launcher** tidak berubah (Figma tidak memuatnya). AlertDialog Kotlin tetap dialog sistem; warna tombolnya ikut `primary` baru (`res/values*/colors.xml`).
10. Aset Figma yang tidak dipakai tidak disimpan: jam 72 px (frame 01), perisai 36 px (frame 02), dua SVG saklar, foto contoh sajadah (data pengguna).

## 4. Perubahan perilaku kecil (ditemukan saat QA)

- Pesan foto (galat/batas waktu kamera/batal) dan centang jamak **tidak lagi terbawa** ke kunci sholat berikutnya bila jendela kunci berakhir langsung masuk kunci berikutnya (Dzuhur → Ashar). Sebelumnya pesan lama tetap tampil dan centang jamak tersembunyi tetap terkirim, sehingga foto Ashar ditolak "Jamak hanya bisa dari Dzuhur atau Maghrib" (`App::enter_lock`, tes `next_lock_drops_the_last_message`).

## 5. Pertanyaan untuk pengguna

- **Q1 — Layar sambutan (01) dan alur 1/2/3 (02–04):** aplikasi sekarang langsung ke Beranda lalu menanyakan izin lewat pop-up sistem. Mau layar sambutan + alur bertahap? Butuh: penanda "sambutan sudah dilihat", urutan layar penuh yang menggantikan pop-up pertama kali, dan keputusan apa yang terjadi bila pengguna menolak di tengah.
- **Q2 — Layar "Bukti diterima" (11):** sekarang kartu 6 detik di Beranda. Layar penuh butuh: keadaan layar baru setelah foto diterima, foto bukti di layar (path jurnal ada), jam bukti, status jamak, dan tombol "Kembali ke beranda" / "Buka riwayat".
- **Q3 — Cari aplikasi (14):** perlu kotak pencarian yang menyaring daftar? Butuh input teks (keyboard di Slint Android) dan penyaringan.
- **Q4 — Notifikasi (18):** isi sudah sama. Mau tombol aksi "Buka untuk mengambil foto" di notifikasi saat waktu masuk, atau layar pratinjau notifikasi di aplikasi?
- **Q5 — Riwayat (12):** baris kedua (jam bukti "04:10", "Dengan Dzuhur") butuh jam bukti tersimpan per catatan; mau ditambahkan? Pengelompokan "Dzuhur · Ashar" (uzur) juga belum.
- **Q6 — Mode uzur (15):** perlu layar uzur tersendiri dengan "Yang berubah selama uzur" dan tombol "Matikan mode uzur", atau kartu di Pengaturan sudah cukup?
- **Q7 — "Penjaga aktif":** sekarang artinya layanan Aksesibilitas diizinkan (bukan tanda layanan sedang berjalan). Cukup?
