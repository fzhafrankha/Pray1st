# Implementasi desain Figma "Pray1st"

- **Sumber:** Figma `axhJO9QcVzuU2BUS3d13oN`, halaman `0:1`, 18 frame 412 × 892 (diambil 2026-12-01 lewat `get_design_context` + screenshot per frame).
- **Status:** target visual yang mengikat; menggantikan "Waktu Tenang" (`design-brief.md`) bila berbeda. Perilaku aplikasi tidak berubah kecuali yang disebut di §4.
- **Kode:** `crates/android-bridge/ui/*.slint` + token/komponen bersama `crates/ui/slint/`, view model `crates/ui/src/view.rs`, teks `crates/ui/src/i18n.rs` (ID + EN), aset `crates/ui/slint/icons/*.svg` (diunduh dari Figma, dipakai lewat `@image-url` + `colorize`), font `ui/fonts/` (Inter 4.1 Regular/Medium/SemiBold dan Lora Regular, keduanya SIL OFL 1.1, lisensi `OFL-Inter.txt`, `OFL-Lora.txt`; Plus Jakarta Sans dihapus).
- **Token:** `tokens.json` (terang dari Figma, gelap diturunkan; 66 pasangan, 0 gagal AA lewat `color-contrast-check.py`).

## 1. Frame → layar/keadaan

Status QA: **terverifikasi** = dirender di emulator `Pixel_API_35` dan dibandingkan dengan screenshot frame; **diduga** = komponen sama dengan layar yang terverifikasi; **belum** = tidak dirender.

| Frame | Layar / keadaan di aplikasi | Hasil | QA emulator |
|---|---|---|---|
| 01 Selamat datang | Layar `Setup` halaman *welcome*, hanya sampai "Mulai menyiapkan" ditekan sekali | cocok; judul serif terbungkus 3 baris pada lebar 393 dp (Figma 412) | terverifikasi `01-sambutan.jpg` |
| 02 Pengungkapan aksesibilitas | `Setup` halaman 1 — pengungkapan lengkap (3 paragraf = `A11yBody`, diuji) sebelum tombol yang membuka Pengaturan Aksesibilitas, "Buka Info aplikasi", kartu "Khusus layanan Aksesibilitas", tautan "Lewati dulu" | cocok + tautan lewati (Figma tidak punya jalan keluar) | terverifikasi `02-pengungkapan.jpg` |
| 03 Izin utama | `Setup` halaman 2: Aksesibilitas, (Xiaomi), Lokasi, Notifikasi + "Lanjutkan" | cocok | terverifikasi `03-izin-utama-ditolak.jpg` (Aksesibilitas ditolak → tetap ada tombol), `03-izin-utama-en.jpg` |
| 04 Izin tambahan | `Setup` halaman 3: lokasi sepanjang waktu, baterai, (alarm tepat API 31–32), admin perangkat + "Buka jadwal sholat" | cocok; kartu lokasi sepanjang waktu tanpa ikon seperti frame `2:20` (ikon pin dihapus, keputusan pengguna) | terverifikasi `04-izin-tambahan-en.jpg` (build Pray1st, tanpa ikon pin) |
| 05 Menunggu lokasi | Beranda tanpa lokasi | cocok | terverifikasi `05-menunggu-lokasi.jpg` (gelombang sebelumnya) |
| 06 Beranda | Beranda siap | cocok | terverifikasi `06-beranda.jpg`; 200 % `font200-beranda.jpg`, `font200-beranda-en.jpg` |
| 07 Kunci sebelum waktu | Layar kunci | cocok | terverifikasi (gelombang sebelumnya) |
| 08 Waktu sholat & jamak | Layar kunci + jamak | cocok | terverifikasi (gelombang sebelumnya) |
| 09 Foto ditolak | Layar kunci, galat foto | cocok, termasuk "Foto terlalu gelap atau polos" + petunjuk sajadah | terverifikasi `09-foto-gelap.jpg` (perintah debug `jump darkphoto` lewat jalur bukti sungguhan) |
| 10 Kamera belum kembali | Layar kunci, batas waktu kamera | cocok | terverifikasi (gelombang sebelumnya) |
| 11 Bukti diterima | Layar `Proof` setelah foto diterima: foto, "Dzuhur · 11:50 WIB", "✓ Tepat waktu · ✓ Ashar tercatat Jamak", berikutnya + mulai kunci, "Kembali ke beranda" / "Buka riwayat sholat" | cocok | terverifikasi `11-bukti-diterima.jpg` (jamak), `11-bukti-diterima-en.jpg` (dibuka dari tombol notifikasi) |
| 12 Riwayat sholat | Riwayat dengan baris kedua (jam bukti, "Dengan Dzuhur", jam sholat yang belum) dan pasangan digabung di hari sebelumnya | cocok | terverifikasi `12-riwayat-rinci.jpg`; catatan lama tanpa jam `12-riwayat-migrasi-en.jpg` |
| 13 Pengaturan | Pengaturan; saat uzur aktif kartu "✓ Mode uzur aktif" membuka layar 15 | cocok + kartu bahasa | terverifikasi `13-pengaturan.jpg`, `13-pengaturan-uzur-aktif.jpg` |
| 14 Aturan aplikasi | Aturan aplikasi + kotak "Cari aplikasi…" | cocok | terverifikasi `14-cari-aplikasi.jpg` (keyboard muncul, "CHR" → Chrome), `14-cari-tidak-ada.jpg` |
| 15 Mode uzur | Layar `Uzur` tersendiri: kartu aktif + saklar, "Yang berubah selama uzur", "Matikan mode uzur" | cocok + panah kembali (seperti Aturan aplikasi) | terverifikasi `15-mode-uzur.jpg`, `15-mode-uzur-bawah.jpg` |
| 16 Jadwal offline | Beranda sumber offline | cocok | terverifikasi (gelombang sebelumnya) |
| 17 Penjaga kunci mati | Beranda saat penjaga mati atau tak terikat melewati masa tenggang | cocok | terverifikasi `17-penjaga-mati-en.jpg` |
| 18 Notifikasi | Notifikasi sistem dengan isi kustom (judul + hitung mundur hijau, teks) di dalam bingkai sistem, tombol "Buka untuk mengambil foto" | cocok untuk isi; latar kartu "Kunci aktif" tetap latar sistem (lihat §3) | terverifikasi `18-notif-sebelum-kunci.jpg`, `18-notif-waktu-masuk.jpg`, `18-notif-ringkas.jpg`, `18-notif-gelap.jpg` |

Tambahan: tema gelap `gelap-beranda.jpg`, notifikasi gelap `18-notif-gelap.jpg`.

## 2. Pemetaan desain

- **Navigasi:** tab bawah Beranda / Riwayat / Pengaturan (`TabBar`, ikon Figma `home/history/settings.svg`). Tab terlihat di Beranda, Riwayat, Pengaturan, Aturan aplikasi, Mode uzur; tersembunyi di layar kunci, Izin aplikasi, alur izin pertama kali dan Bukti diterima. Back: tab → Beranda → keluar (seperti sebelumnya); Aturan aplikasi dan Mode uzur → Pengaturan; Izin aplikasi → layar asalnya; Bukti diterima → Beranda; alur izin → halaman sebelumnya.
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
8. **Judul header dibatasi 34 px** pada huruf besar ("Assalamu’alaikum" satu kata, tidak bisa dibungkus). Melebar ±10 px pada 200 % **diperbaiki**: penyebabnya baris "Fajr | tomorrow 04:06" di kartu hero (teks terbungkus tetap butuh lebar kata terpanjangnya); pada huruf besar (1rem > 18 px) nama/jam sholat, baris lokasi/penjaga, dan kartu hero Figma 17 kini ditumpuk.
9. **Ikon launcher** tidak berubah (Figma tidak memuatnya). Pop-up AlertDialog pertama kali sudah dihapus (diganti layar 01–04); `R.color.action` (`res/values*/colors.xml`, cermin token `primary`) kini mewarnai hitung mundur dan tombol notifikasi.
10. Aset Figma yang tidak dipakai tidak disimpan: dua SVG saklar, foto contoh sajadah (data pengguna). Jam 72 px (`icons/clock-xl.svg`, frame 01) dan perisai 36 px (`icons/shield-lg.svg`, frame 02) kini dipakai.
11. **Teks pengungkapan Aksesibilitas (02)** memakai kalimat aplikasi, bukan versi Figma yang lebih pendek: "aplikasi dan jendela mana yang sedang tampil di layar (termasuk jendela mengambang dan layar terpisah)" dan "data aksesibilitas tidak dikirim ke mana pun" (Figma: "tidak mengirim apa pun ke internet" — tidak tepat, koordinat kasar dikirim ke layanan jadwal). Tiga paragrafnya digabung = `A11yBody` (diuji).
12. **"Lewati dulu"** di halaman 02: Figma tidak punya jalan keluar; tanpa itu pengguna yang menolak tidak bisa lanjut.
13. **Nomor langkah** dihitung dari halaman sesi itu ("1 dari 2" bila Aksesibilitas sudah aktif), bukan selalu "dari 3".
14. **Notifikasi (18):** latar kartu tonal "Kunci aktif" tidak bisa dibuat (Android hanya mewarnai notifikasi media/layanan latar depan), jadi notifikasi memakai latar sistem (diterima pengguna); header "Pray1st · sekarang" dari sistem; hitung mundur memakai `Chronometer` (format "7:04:29"/"14:00", bukan "00:14:00"; diterima pengguna); tombol aksi digambar sistem (tanpa "›"), berwarna `action`. Bentuk ringkas di grup "Senyap" adalah baris tunggal sistem (`18-notif-ringkas.jpg`).
15. **Layar 15** punya panah kembali seperti Aturan aplikasi; Back → Pengaturan.

## 4. Perubahan perilaku kecil (ditemukan saat QA)

- Pesan foto (galat/batas waktu kamera/batal) dan centang jamak **tidak lagi terbawa** ke kunci sholat berikutnya bila jendela kunci berakhir langsung masuk kunci berikutnya (Dzuhur → Ashar). Sebelumnya pesan lama tetap tampil dan centang jamak tersembunyi tetap terkirim, sehingga foto Ashar ditolak "Jamak hanya bisa dari Dzuhur atau Maghrib" (`App::enter_lock`, tes `next_lock_drops_the_last_message`).

- **Alur izin pertama kali** (Q1) kini layar penuh, bukan pop-up. Aturan lama tetap (`onboarding::FirstRun`): diputuskan sekali per sesi di Beranda, tidak pernah di atas layar kunci (kunci yang mulai di tengah alur menutupinya; alur kembali setelah kunci selesai); langkah wajib (Aksesibilitas, lokasi, notifikasi, pop-up Xiaomi yang ditolak) ditanya tiap buka; opsional (lokasi sepanjang waktu, baterai, alarm tepat, pop-up Xiaomi yang tak terbaca) sampai ditolak dua kali; Xiaomi hanya di MIUI/HyperOS; alarm tepat hanya saat ditolak (API 31–32); jalur Info aplikasi untuk setelan terbatas tetap (tombol di halaman 02 dan kartu Aksesibilitas). Hanya halaman yang berisi langkah yang diinginkan yang tampil; sambutan hanya sampai pernah dilewati (`first_run` kolom ketiga; berkas lama tanpa kolom itu: sudah selesai = sudah disambut, jadi pengguna lama tidak melihat sambutan).
- **Izin ditolak di tengah alur (keputusan):** kembali dari layar sistem tanpa izin, atau menekan tombol halaman saat izin di halaman itu masih kurang, dihitung **satu** penolakan per sesi dan alur **lanjut** ke halaman berikutnya (dari halaman pengungkapan langsung lanjut, diizinkan atau tidak). Izin itu tetap tampil sebagai kartu dengan tombol di halaman berikutnya yang memuatnya, lalu sebagai "Izin belum lengkap — Atur" di Beranda / "! Izin belum lengkap" di Pengaturan dan di daftar Izin aplikasi (jalur manual tetap). Back di halaman alur = halaman sebelumnya; di halaman pertama = keluar seperti di Beranda.
- **Bukti diterima** (Q2): `App::take_receipt` sekali; foto dikecilkan ke `ui.receipt_px` (1080) di thread bukti yang sudah mendekode foto (satu dekode), disimpan di memori hanya selama layar itu; mati proses = layar tidak muncul (catatan tetap tersimpan). `ui.confirm_secs` dihapus.
- **Jam bukti** (Q5): kolom `records.proof_at` (skema v3, `ALTER TABLE`); baris lama NULL = tanpa jam. Jamak menyimpan jam bukti sholat sumbernya.
- **Tombol notifikasi** (Q4): hanya saat terkunci dan waktu sholat sudah masuk. Ketukan → `CaptureActivity` (trampolin, `Native.requestProof`) → layar kunci; tanpa pilihan jamak kamera langsung dibuka, dengan pilihan jamak (Dzuhur/Maghrib) layar kunci menunggu pilihan pengguna. Terverifikasi: Isya dari notifikasi → kamera → layar Bukti diterima.
- **Penjaga** (Q7): "✓ Penjaga aktif" hanya saat `LockService` terikat (`Shell.guardRunning`, tiap tik). Saklar mati → peringatan 17 (izin dibaca ulang begitu status ikatan berubah); saklar hidup tetapi tidak terikat → tanpa label dan tanpa peringatan selama `guard.unbound_grace_secs` (10 s, `config/android.toml`), lalu peringatan 17; tombolnya membuka Pengaturan Aksesibilitas langsung bila saklar hidup. Terverifikasi: buka aplikasi 1,5 s dan 13 s setelah `install -r` tanpa peringatan palsu; saklar dimatikan → peringatan. Keadaan "hidup tapi tidak terikat > 10 s" hanya diuji di tes Rust (emulator tidak bisa memutus ikatan tanpa root).
- **Baris kunci Beranda:** "Kunci mulai 11:35 · 1 jam lagi" tepat di jam penuh, "… 4 jam 53 menit lagi" di atasnya (tes 59/60/61/293 menit). Laporan "293 menit lagi" tidak terulang di emulator (build ini menampilkan "in 7 h 3 min"); diduga dari build lama.
- **Back setelah kolom cari:** fokus kembali ke `FocusScope` jendela tiap ganti layar; sebelumnya Back dari layar berikutnya menutup aplikasi.
- **Isi gulir** kini terpotong di batas area aman (sebelumnya tampil di bawah status bar saat digulir).

## 5. Pertanyaan untuk pengguna

Q1–Q7 sudah diputuskan pengguna dan dibangun (lihat §1 dan §4). Keputusan terakhir dari tinjauan Figma:

- **Notifikasi kunci aktif:** tetap memakai latar sistem pada API yang tidak mengizinkan latar tonal (lihat §3 no. 14). Diterima.
- **Hitung mundur notifikasi:** format `Chronometer` Android ("7:04:29"/"14:00"), bukan "00:14:00". Diterima.
- **Lokasi sepanjang waktu** di halaman 04: ikon pin dihapus, sama dengan frame Figma `2:20` (`ui/onboarding.slint`).

## Ikon aplikasi dan notifikasi (2026-12-01)

Pengguna: "ganti icon sama yang ada di figma". Figma tidak punya aset ikon aplikasi; tanda identitasnya adalah jam (`clock`, 72 px di frame 01, "◷" di kepala notifikasi frame 18). Ikon launcher adaptif = path jam Figma (stroke 5.1, `#135C4B`) di atas tonal `#E8EFE6`, plus versi monokrom; ikon status bar = path `icons/clock.svg` (stroke 1.7) putih. Menggantikan ikon "Garis hari" (draf di `docs/design/icon/` tinggal sebagai arsip). Dicek di emulator API 35: laci aplikasi dan notifikasi.

### Diganti: logo aplikasi resmi (node 12:20)

Pengguna menunjuk node 12:20 "Pengingat Sholat · App logo" (mihrab, bulan sabit, dan jarum jam, krem `#F8F7F2` di atas `#135C4B`). SVG asli disimpan di `docs/design/icon/figma-app-logo-glyph.svg`; ikon launcher adaptif, monokrom, dan ikon status bar memakai path itu apa adanya (skala 0.19 agar seluruh tanda masuk lingkaran aman 66 dp). Menggantikan ikon jam di atas. Dicek di emulator API 35: laci aplikasi dan notifikasi.

## Notifikasi terbuka (node 6:54, 2026-12-01)

Pengguna: "notifnya aku mau jadi gini" → node `6:54` "Pengingat Sholat · Expanded notification"; teks per keadaan dari frame `2:104` "18 · Notifikasi". Dibangun di `layout/notification_expanded.xml` (tampilan terbuka), `layout/notification_status.xml` (ringkas), `Tick.kt`, `view.rs::notification_view` (teks, diuji tepat dalam dua bahasa).

### Pemetaan keadaan

| Keadaan | Ringkas (2:104) | Terbuka (6:54) |
|---|---|---|
| (a) sebelum kunci | "Subuh 04:06" + hitung mundur ke mulai kunci, "Kunci mulai 03:56 (10 mnt sebelum)" | nama, "Masuk 04:06 WIB", hitung mundur + "menuju mulai kunci", baris gembok "Kunci mulai 03:56 (10 mnt sebelum)"; tanpa progres, isi, tombol |
| (b) kunci aktif, sebelum waktu | "Kunci aktif — Subuh 04:06" + hitung mundur ke waktu sholat, "Foto bukti bisa diambil saat waktu masuk" (tanpa titik, 2:716) | persis 6:54: nama, "Masuk …", hitung mundur + "menuju waktu sholat", "Kunci aktif", progres mulai kunci → waktu sholat dengan "03:56 · Mulai kunci" / "04:06 · Waktu sholat", isi, tombol "Buka pengingat" (membuka aplikasi) |
| (c) waktu masuk | "Waktunya Subuh", "Ketuk untuk foto bukti sholat", tautan "Buka untuk mengambil foto  ›" (kamera; tidak saat penjaga mati) | "Waktunya Subuh", "Masuk …", "Kunci aktif", isi, tombol "Buka untuk mengambil foto" (aksi bukti lama: `CaptureActivity` → layar kunci → kamera); tanpa hitung mundur/progres |
| (d) uzur / tanpa kunci | nama + jam, "Tidak dikunci (…)" | nama, "Masuk …", hitung mundur + "menuju waktu sholat", isi = teks tanpa kunci |
| (d) menunggu lokasi / tanpa data | teks lama | judul sebagai nama, isi = teks lama |
| penjaga mati (semua keadaan) | teks = "Penjaga kunci mati — …" | baris gembok disembunyikan, isi = peringatan; tombol tetap |

Progres = permil waktu berlalu mulai kunci → waktu sholat, dihitung Rust saat notifikasi diposting. Hanya di (b) notifikasi diposting ulang tiap `notification.progress_refresh_secs` (60, `crates/android-bridge/config/android.toml`) lewat `Handler` utama selama proses hidup — tanpa alarm; alarm tepat yang sudah ada di waktu sholat mengakhiri rentang itu.

### Hasil QA emulator (Pixel_API_35, API 35)

Semua keadaan dicek terang dan gelap, ringkas dan terbuka: `qa-figma/6-54-sebelum-kunci.jpg`, `6-54-sebelum-kunci-gelap.jpg`, `6-54-sebelum-kunci-en.jpg` (EN, 12 jam), `6-54-kunci-aktif-ringkas.jpg`, `6-54-kunci-aktif.jpg`, `6-54-kunci-aktif-gelap.jpg`, `6-54-waktu-masuk.jpg`, `6-54-waktu-masuk-gelap.jpg`, `6-54-waktu-masuk-ringkas-gelap.jpg`, `6-54-penjaga-mati.jpg`.

- Progres maju setelah posting ulang: ±5 % → ±15 % dalam 60 detik (`6-54-kunci-aktif-60-detik.jpg`); notifikasi tetap terbuka setelah diposting ulang.
- "Buka pengingat" membuka aplikasi; "Buka untuk mengambil foto" membuka kamera (log "proof requested from the notification").
- Digeser hapus → satu tick (`AlarmReceiver`) → notifikasi muncul lagi.
- Uzur (d) tidak dicoba di emulator; teksnya diuji di `view.rs`.

### Penyimpangan dari Figma

1. **Header** (ikon jam, "Pengingat Sholat · sekarang", chevron) dan **latar kartu** `#EDF3E9` radius 28 digambar SystemUI (gaya `DecoratedCustomViewStyle`, wajib di targetSdk 35; latar berwarna hanya untuk notifikasi media/layanan latar depan). Header tampil "Pray1st · now" dengan ikon logo aplikasi; jadi SVG jam dan chevron Figma tidak dipakai (tidak disimpan sebagai drawable). Isi tidak menggambar kartu kedua; padding 20 dari sistem.
2. **Huruf:** RemoteViews tidak bisa memakai Inter bawaan aplikasi → `sans-serif` sistem; SemiBold → `textFontWeight` 600 (API 28+; `sans-serif-medium` di API 26–27), Medium → `sans-serif-medium`. Ukuran sama dalam sp (22/25/12/10/13); tinggi baris 1.4 tidak dipaksakan.
3. **Hitung mundur:** `Chronometer` dengan format pengisi nol → "00:05:00", "04:19:39" seperti Figma (lihat "Device fidelity pass" di bawah).
4. **Tombol aksi** ada di dalam isi kustom (pil tonal `#DDE9D9` radius 16, min 44 dp, efek tekan ripple), bukan tombol aksi sistem; tombol sistem dihapus agar tidak ganda.
5. **Gelap** diturunkan dari token gelap: teks `#E4ECE7`, redup `#A2B2AA`, aksen `#8FD0B8`, jalur `#45524C`, pil `#23332D` (semua teks ≥ 4,5:1 di permukaan notifikasi gelap; isian vs jalur ≥ 3:1). Jalur terang `#C7D6C8` sesuai Figma (dekoratif; isian `#135C4B` vs jalur 5,2:1).
6. **"Masuk 11:45 WIB"** memakai zona jadwal (`%Z`, mis. WIB/WITA/WIT); EN "Begins 11:45 AM WIB".
7. **Keadaan selain 6:54** tidak ada di Figma terbuka; disusun dari 2:104 (tabel di atas).

## Device fidelity pass (Infinix X6882)

Pengguna, setelah memasang build rilis di HP sendiri: "yang tidak sesuai itu notifnya, untuk yang lainnya sudah". Jadi pass ini hanya notifikasi; layar lain tidak diubah. Perangkat: Infinix X6882, Android 14, XOS 14.5, 360 × 820 dp, bahasa sistem en-US (12 jam), bahasa aplikasi Bahasa Indonesia untuk perbandingan teks. Keadaan dicapai dengan build debug (`jump lock|proof|reset`); screenshot hanya di scratchpad (tidak di-commit).

### Yang ditampilkan XOS sebelum perbaikan

- Notifikasi ada di grup "Silent" (IMPORTANCE_LOW, tanpa heads-up). Bentuk ringkas XOS: ikon aplikasi di kolom kiri, tanpa baris kepala; bentuk terbuka: kepala "Pray1st • now" + chevron, isi digeser ±46 dp dari tepi kartu (sejajar teks kepala, bukan ikon seperti Figma), latar kartu putih/abu tembus pandang sistem.
- Hitung mundur "4:57:41" / "09:08" (Figma "00:05:00").
- Huruf SemiBold Figma tampil Medium (lebih tipis) pada nama sholat, hitung mundur, "Kunci aktif", tombol.
- Ringkas (b) "Kunci aktif — Subuh 3:38 A…" terpotong di samping hitung mundur (lebar isi ±258 dp).
- Ringkas: judul 16 sp (Figma 15), teks warna redup (Figma tinta `#183D33`), teks (b) dengan titik (Figma 2:716 tanpa titik).
- Ringkas (c) tanpa tautan "Buka untuk mengambil foto ›" (Figma 2:724).
- Ringkas penjaga mati: "Penjaga kunci mati — buka aplikasi untuk …" terpotong satu baris.

### Perbaikan

| Keadaan | Hasil di XOS setelahnya |
|---|---|
| (a) sebelum kunci | ringkas "Subuh 3:38 AM · 04:19:39 / Kunci mulai 3:28 AM (10 mnt sebelum)"; terbuka sesuai 6:54 kecuali bagian sistem — **cocok** |
| (b) kunci aktif | ringkas "Kunci aktif — Subuh 3:38 AM" utuh (judul menyusut otomatis 15 → min 12 sp) + "00:09:20", teks tanpa titik; terbuka "00:09:18", progres, tombol tonal — **cocok** |
| (c) waktu masuk | ringkas tiga baris + tautan "Buka untuk mengambil foto  ›" (membuka kamera lewat `CaptureActivity`, log "proof requested from the notification"); terbuka sesuai — **cocok** |
| penjaga mati | ringkas: peringatan dua baris (tanpa tautan); terbuka: peringatan + tombol — **cocok** |
| gelap | (b) terang/gelap dicek; warna token gelap terbaca — **cocok** |
| EN (ikuti sistem, 12 jam) | (b) "Lock active — Fajr 3:38 AM" + "00:09:21", teks dua baris "The photo proof can be taken once the prayer time begins"; terbuka "Begins 3:38 AM WIB", "until prayer time", "3:28 AM · Lock starts", "Open reminder" — **cocok** |

- **Format hitung mundur:** `Chronometer` hanya mencetak "14:00" (< 1 jam) dan "4:58:37" (< 10 jam). `view::countdown_format` memberi format `00:%s` / `0%s` / `%s` menurut sisa waktu saat diposting, dan `countdown_wakes` (10 jam dan 1 jam sebelum target) ikut menjadi `next_wake` alarm tepat, jadi notifikasi diposting ulang tepat saat panjangnya berubah (diuji: 59:59.999 / 1 j / 9:59:59.999 / 10 j; tick 10:30 → bangun 10:35). Batas: bila alarm terlambat, "059:59" bisa tampil sepanjang keterlambatan itu.
- **Berat huruf:** `textFontWeight="600"` pada nama, hitung mundur, baris kunci, tombol, judul dan hitung mundur ringkas (XOS memakainya; tampak setebal Figma).
- **Ringkas:** judul 15 sp `autoSizeTextType` 12–15 sp (tinggi tetap 20 sp), hitung mundur 16 sp, teks 13 sp tinta, maks. 2 baris; tautan 12 sp SemiBold `action` hanya bila `NotificationView::link` (bukti foto dan penjaga hidup). Tinggi ringkas XOS dibatasi sistem (±56 dp isi): tanpa padding huruf dan jarak 2–3 dp tiga baris muat; jarak 7 dp Figma tidak muat.
- **Teks:** `NotifProofLaterShort` "Foto bukti bisa diambil saat waktu masuk" / "The photo proof can be taken once the prayer time begins" (ringkas, tanpa titik); isi terbuka tetap bertitik (6:78).

Catatan XOS: setelah `install -r` dengan penjaga mati, "Hiber" XOS membekukan proses (`freeze uid … id.pray1st.app`) dan notifikasi hilang sampai aplikasi dibuka (siaran tertahan). Dengan Aksesibilitas aktif proses tidak dibekukan. Tidak diubah di pass ini; apakah pengecualian baterai (halaman 04) mencegahnya belum dicek.

### Sisa penyimpangan (tidak bisa di Android/XOS)

1. Latar kartu tonal `#EDF3E9`/`#E8EFE6`, radius 28, dan kepala "◷ Pengingat Sholat · sekarang" + chevron digambar SystemUI XOS: ikon logo aplikasi dalam lingkaran, "Pray1st • now" (nama aplikasi dan bahasa sistem), latar sistem tembus pandang.
2. Isi terbuka digeser XOS ±46 dp (sejajar teks kepala); Figma 20 dp sejajar ikon. Margin negatif tidak dipakai: bisa terpotong di ROM lain.
3. Ringkas tanpa baris kepala (ikon di kolom kiri) — tata letak sistem Android 12+.
4. Huruf sistem, bukan Inter; tinggi baris 1.4 dan jarak 7 dp ringkas tidak dipaksakan.
5. Pada ukuran huruf sistem besar, baris ketiga ringkas (c) bisa terpotong oleh batas tinggi sistem; bentuk terbuka tetap memuat semuanya.
6. Tidak ada heads-up (saluran IMPORTANCE_LOW, tidak diubah). Tampilan di layar kunci HP tidak dicek: HP pribadi berkunci PIN, mengunci layar berarti tidak bisa melanjutkan QA.
