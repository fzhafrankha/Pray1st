# Token desain — Pray1st ("Waktu Tenang")

> **Digantikan (2026-12-01):** nilai warna, huruf, dan radius kini dari desain Figma "Pray1st" — lihat `tokens.json` dan `figma-implementation.md`. Isi di bawah adalah catatan "Waktu Tenang".

- **Proyek:** Pray1st (Android sekarang; desktop Slint menyusul)
- **Tanggal:** 2026-12-01
- **Berdasarkan:** Pilihan A "Waktu Tenang", disetujui 2026-12-01 (`approval.md`)
- **Sumber kebenaran:** `docs/design/tokens.json` (warna, dicek skrip kontras) + dokumen ini (huruf, jarak, bentuk, ukuran, gerak)
- **Diimplementasikan di (Fase 9):** `crates/ui/slint/theme.slint` (satu file, beberapa `global`). Cermin kecil di Android: `apps/android/app/src/main/res/values/colors.xml` dan `values-night/colors.xml` (hanya warna aksen dialog dan ikon; lihat §8).

> Aturan: komponen dan layar hanya memakai token di bawah. Literal warna, ukuran huruf, jarak, atau durasi di dalam komponen dianggap cacat. Nilai baru masuk ke sini dulu, dengan peran dan alasan.

## 1. Warna

### 1.1 Alasan

- **Jangkar:** hijau tua yang sudah menjadi ciri aplikasi (`#0F2A22` latar lama, ikon lama) dipertahankan sebagai **warna aksi** `#1D5A45`. Krem/emas lama menjadi **kuningan** (`accent`) untuk penanda "berikutnya". Keduanya bagian dari usulan yang disetujui.
- **Netral:** tanah krem batu `#F3EFE6` dan tinta hijau-hitam `#1A1E1B` (terang); tanah hijau-hitam `#0E1512` dan tinta krem `#ECE7DC` (gelap). Netral diwarnai sedikit ke arah hijau/hangat agar satu keluarga dengan aksi. Bukan putih/hitam murni.
- **Skema harmoni:** analog hangat-hijau (hijau tua + kuningan + netral krem) dengan satu aksen. Skema komplementer dipertimbangkan (hijau ↔ merah-kecokelatan) tetapi ditolak, karena merah dipakai hanya untuk "terlewat". Pilihan ini mengikuti persetujuan, tidak membuka ulang.
- **Proporsi:** ±70 % tanah/permukaan, ±25 % tinta, ±5 % aksi + kuningan. Hijau aksi hanya muncul pada hal yang bisa diketuk; kuningan hanya pada "berikutnya/sekarang".
- **Penyesuaian aksesibilitas:** `disabled-foreground` dinaikkan dari draf palet (`#8E948F` → `#7A807B` terang; `#5E6862` → `#6C7670` gelap) agar label nonaktif tetap terbaca ≥3:1 (WCAG membebaskan elemen nonaktif; ini batas proyek). Peran yang tidak dipakai di draf (`elevated-surface`, `on-accent`, `on-warning`) **dihapus** supaya tidak disalahgunakan.

### 1.2 Ramp primitif

Tidak dibuat. Palet ini kecil dan semua peran dipilih langsung (draf `palettes/option-a.json`). Keadaan tekan/hover diturunkan dengan aturan overlay (§1.4), bukan ramp. Bila nanti butuh warna baru, buat ramp OKLCH dulu.

### 1.3 Token peran

| Token | Terang | Gelap | Dipakai untuk |
|---|---|---|---|
| `background` | `#F3EFE6` | `#0E1512` | latar jendela dan layar (juga `Window.background`, lihat §8) |
| `surface` | `#FBF8F2` | `#16201C` | blok baris Pengaturan/Izin, spanduk, sel Riwayat tanpa foto |
| `foreground` | `#1A1E1B` | `#ECE7DC` | teks utama, angka hitung mundur, waktu yang akan datang |
| `muted-foreground` | `#575F59` | `#A3ACA5` | teks kedua, waktu yang sudah lewat, label tombol "menunggu" |
| `primary` | `#1D5A45` | `#86C9AE` | tombol utama, saklar aktif, segmen terpilih, teks aksi ("Atur") |
| `on-primary` | `#FFFFFF` | `#0B1F17` | label di atas `primary`, kenop saklar aktif |
| `accent` (kuningan) | `#85570F` | `#DDB46A` | baris "berikutnya", penanda kiri baris itu, garis "sekarang" |
| `outline` | `#767D77` | `#7B857F` | tepi tombol kedua dan stepper, saklar mati, cincin "belum" |
| `divider` | `#DDD6C8` | `#26322D` | garis rambut antar-baris dan tepi permukaan (dekoratif) |
| `success` / `on-success` | `#22643E` / `#FFFFFF` | `#8AD3A2` / `#0B2114` | penanda "tepat waktu", "Sudah diatur", konfirmasi bukti |
| `warning` | `#855600` | `#E9C46F` | batang spanduk "Izin belum lengkap", titik status "Perlu diatur" |
| `error` / `on-error` | `#A3301D` / `#FFFFFF` | `#F0A493` / `#3A0E06` | penanda "terlewat", pesan foto ditolak, spanduk gagal |
| `info` / `on-info` | `#2D5677` / `#FFFFFF` | `#9CC3E6` / `#0A2136` | penanda "jamak", spanduk "Pengaturan terkunci" |
| `focus-ring` | `#1D5A45` | `#86C9AE` | cincin fokus keyboard/switch (desktop, keyboard Android) |
| `disabled-foreground` | `#7A807B` | `#6C7670` | ikon/teks kontrol nonaktif (stepper, saklar) |
| `disabled-background` | `#E6E1D6` | `#1C2622` | isi tombol nonaktif / menunggu |

Alias: tidak ada `secondary`/`tertiary`. Tombol kedua memakai `surface` + `outline` + `foreground`.

### 1.4 Token keadaan

| Peran | Tekan | Hover (desktop) | Fokus | Terpilih | Nonaktif |
|---|---|---|---|---|---|
| tombol utama | `primary-pressed` `#386E5B` / `#77B59C` | `primary-hover` `#2F6754` / `#7CBBA2` | cincin 2 px `focus-ring`, jarak 2 px | — | isi `disabled-background`, label `muted-foreground` (bila label membawa info) atau `disabled-foreground` |
| tombol kedua, stepper | isi `surface-pressed` `#E9E7E1` / `#27302B` | isi `surface-hover` `#F2EFE9` / `#1F2824` | cincin `focus-ring` | — | tepi `divider`, glyph `disabled-foreground` |
| baris daftar (navigasi) | isi `surface-pressed` | isi `surface-hover` | cincin `focus-ring` di dalam baris | — | teks `disabled-foreground` |
| segmen bahasa | `primary-pressed` (terpilih) / `surface-pressed` (tidak) | `surface-hover` | cincin `focus-ring` | isi `primary`, label `on-primary` **+ tanda centang** | — (tidak pernah nonaktif) |
| saklar | — (perubahan langsung) | — | cincin `focus-ring` | jalur `primary`, kenop `on-primary`, kenop di kanan | jalur `disabled-background`, tepi `divider`, kenop `disabled-foreground` |

- **Aturan turunan:** tekan = warna "on" di atasnya 12 % di atas isi; hover = 8 % (tombol utama) / 4 % (permukaan). Nilai hex sudah dihitung di atas dan masuk `tokens.json`, jadi implementasi tidak memakai `.mix()` saat runtime.
- **Kontainer semantik:** tidak ada isi berwarna penuh untuk pesan. Spanduk = `surface` + batang kiri 4 px berwarna semantik + ikon path + teks `foreground`. Pesan galat di layar kunci = teks `error` + ikon path.

### 1.5 Validasi kontras

File: `docs/design/tokens.json` (58 pasangan per kedua tema). Perintah: `python3 scripts/color-contrast-check.py --tokens docs/design/tokens.json` (skrip dari skill universal-mobile-design).

Catatan baca: skrip menggabungkan pasangan fg/bg yang sama dan hanya menampilkan satu "use". Pasangan yang di `tokens.json` dipakai sebagai teks dan juga UI (mis. `primary` di atas `surface`, `info` di atas `surface`) semuanya ≥ 6.6:1, jadi lolos syarat teks 4.5:1 walau baris yang tercetak berlabel `ui`.

```text
WCAG contrast check, level AA

Theme: light
  PASS  14.69:1  need 4.5     text        foreground on background                    #1A1E1B on #F3EFE6   # body text, day-line names on ground
  PASS  15.91:1  need 4.5     text        foreground on surface                       #1A1E1B on #FBF8F2   # list rows, banners
  PASS   5.74:1  need 4.5     text        muted-foreground on background              #575F59 on #F3EFE6   # captions on ground, passed prayers
  PASS   6.22:1  need 3.0     ui          muted-foreground on surface                 #575F59 on #FBF8F2   # uzur badge ring
  PASS   8.07:1  need 3.0     ui          on-primary on primary                       #FFFFFF on #1D5A45   # switch thumb on track
  PASS   7.09:1  need 4.5     text        on-success on success                       #FFFFFF on #22643E   # check glyph in on-time badge
  PASS   7.01:1  need 4.5     text        on-error on error                           #FFFFFF on #A3301D   # cross in missed badge
  PASS   7.75:1  need 4.5     text        on-info on info                             #FFFFFF on #2D5677   # 'J' in jamak badge
  PASS   7.04:1  need 3.0     ui          primary on background                       #1D5A45 on #F3EFE6   # primary button fill against ground
  PASS   7.62:1  need 3.0     ui          primary on surface                          #1D5A45 on #FBF8F2   # switch track on, selected segment on surface
  PASS   5.43:1  need 3.0     ui          accent on background                        #85570F on #F3EFE6   # next-row marker bar and 'now' line
  PASS   3.68:1  need 3.0     ui          outline on background                       #767D77 on #F3EFE6   # secondary button border on ground
  PASS   3.99:1  need 3.0     ui          outline on surface                          #767D77 on #FBF8F2   # switch track off, stepper and secondary button border, not-yet ring
  PASS   7.04:1  need 3.0     ui          focus-ring on background                    #1D5A45 on #F3EFE6   # keyboard focus ring
  PASS   7.62:1  need 3.0     ui          focus-ring on surface                       #1D5A45 on #FBF8F2   # keyboard focus ring on rows
  PASS   6.18:1  need 4.5     text        success on background                       #22643E on #F3EFE6   # 'tercatat tepat waktu' confirmation
  PASS   5.50:1  need 3.0     ui          warning on background                       #855600 on #F3EFE6
  PASS   6.10:1  need 4.5     text        error on background                         #A3301D on #F3EFE6   # photo error message on lock screen
  PASS   6.76:1  need 3.0     ui          info on background                          #2D5677 on #F3EFE6
  INFO   1.26:1  need exempt  decorative  divider on background                       #DDD6C8 on #F3EFE6
  PASS   3.10:1  need 3.0     large-text  disabled-foreground on disabled-background  #7A807B on #E6E1D6   # disabled label: project bar 3:1 (WCAG exempts inactive)
  INFO   3.52:1  need exempt  inactive    disabled-foreground on background           #7A807B on #F3EFE6
  PASS  13.64:1  need 4.5     text        foreground on surface-pressed               #1A1E1B on #E9E7E1   # pressed row / secondary button
  PASS   5.88:1  need 4.5     text        accent on surface                           #85570F on #FBF8F2   # next prayer on a surface
  PASS   5.92:1  need 4.5     text        on-primary on primary-pressed               #FFFFFF on #386E5B   # primary button pressed
  PASS   6.59:1  need 4.5     text        on-primary on primary-hover                 #FFFFFF on #2F6754   # primary button hover (desktop)
  PASS   6.61:1  need 3.0     ui          error on surface                            #A3301D on #FBF8F2   # missed badge fill
  PASS   6.69:1  need 3.0     ui          success on surface                          #22643E on #FBF8F2   # on-time badge fill
  PASS   7.31:1  need 3.0     ui          info on surface                             #2D5677 on #FBF8F2   # jamak badge fill, info banner bar
  PASS   5.95:1  need 3.0     ui          warning on surface                          #855600 on #FBF8F2   # permissions banner bar
  PASS   5.05:1  need 4.5     text        muted-foreground on disabled-background     #575F59 on #E6E1D6   # waiting button label on lock screen ('Bisa difoto mulai 11.18')

Theme: dark
  PASS  15.01:1  need 4.5     text        foreground on background                    #ECE7DC on #0E1512   # body text, day-line names on ground
  PASS  13.54:1  need 4.5     text        foreground on surface                       #ECE7DC on #16201C   # list rows, banners
  PASS   7.93:1  need 4.5     text        muted-foreground on background              #A3ACA5 on #0E1512   # captions on ground, passed prayers
  PASS   7.16:1  need 3.0     ui          muted-foreground on surface                 #A3ACA5 on #16201C   # uzur badge ring
  PASS   8.98:1  need 3.0     ui          on-primary on primary                       #0B1F17 on #86C9AE   # switch thumb on track
  PASS   9.60:1  need 4.5     text        on-success on success                       #0B2114 on #8AD3A2   # check glyph in on-time badge
  PASS   8.38:1  need 4.5     text        on-error on error                           #3A0E06 on #F0A493   # cross in missed badge
  PASS   8.85:1  need 4.5     text        on-info on info                             #0A2136 on #9CC3E6   # 'J' in jamak badge
  PASS   9.68:1  need 3.0     ui          primary on background                       #86C9AE on #0E1512   # primary button fill against ground
  PASS   8.73:1  need 3.0     ui          primary on surface                          #86C9AE on #16201C   # switch track on, selected segment on surface
  PASS   9.53:1  need 3.0     ui          accent on background                        #DDB46A on #0E1512   # next-row marker bar and 'now' line
  PASS   4.85:1  need 3.0     ui          outline on background                       #7B857F on #0E1512   # secondary button border on ground
  PASS   4.38:1  need 3.0     ui          outline on surface                          #7B857F on #16201C   # switch track off, stepper and secondary button border, not-yet ring
  PASS   9.68:1  need 3.0     ui          focus-ring on background                    #86C9AE on #0E1512   # keyboard focus ring
  PASS   8.73:1  need 3.0     ui          focus-ring on surface                       #86C9AE on #16201C   # keyboard focus ring on rows
  PASS  10.51:1  need 4.5     text        success on background                       #8AD3A2 on #0E1512   # 'tercatat tepat waktu' confirmation
  PASS  11.10:1  need 3.0     ui          warning on background                       #E9C46F on #0E1512
  PASS   9.20:1  need 4.5     text        error on background                         #F0A493 on #0E1512   # photo error message on lock screen
  PASS  10.01:1  need 3.0     ui          info on background                          #9CC3E6 on #0E1512
  INFO   1.39:1  need exempt  decorative  divider on background                       #26322D on #0E1512
  PASS   3.31:1  need 3.0     large-text  disabled-foreground on disabled-background  #6C7670 on #1C2622   # disabled label: project bar 3:1 (WCAG exempts inactive)
  INFO   3.93:1  need exempt  inactive    disabled-foreground on background           #6C7670 on #0E1512
  PASS  11.03:1  need 4.5     text        foreground on surface-pressed               #ECE7DC on #27302B   # pressed row / secondary button
  PASS   8.60:1  need 4.5     text        accent on surface                           #DDB46A on #16201C   # next prayer on a surface
  PASS   7.26:1  need 4.5     text        on-primary on primary-pressed               #0B1F17 on #77B59C   # primary button pressed
  PASS   7.76:1  need 4.5     text        on-primary on primary-hover                 #0B1F17 on #7CBBA2   # primary button hover (desktop)
  PASS   8.30:1  need 3.0     ui          error on surface                            #F0A493 on #16201C   # missed badge fill
  PASS   9.48:1  need 3.0     ui          success on surface                          #8AD3A2 on #16201C   # on-time badge fill
  PASS   9.04:1  need 3.0     ui          info on surface                             #9CC3E6 on #16201C   # jamak badge fill, info banner bar
  PASS  10.01:1  need 3.0     ui          warning on surface                          #E9C46F on #16201C   # permissions banner bar
  PASS   6.67:1  need 4.5     text        muted-foreground on disabled-background     #A3ACA5 on #1C2622   # waiting button label on lock screen ('Bisa difoto mulai 11.18')

58 pair(s) checked, 0 failed.
Measured contrast only. Text over images, gradients or translucent materials needs a check on a real render.
```

- **Tidak dicakup skrip:** foto mini di Riwayat (gambar kamera pengguna). Penanda status **tidak** ditaruh di atas foto; ia duduk di pojok sel dengan cincin `surface` 2 px di sekelilingnya, jadi kontrasnya selalu terhadap `surface` (dicek di atas), bukan terhadap foto. Garis `divider` dekoratif (bebas syarat); setiap batas kontrol yang bermakna memakai `outline` (≥3.68:1).

## 2. Tipografi

- **Huruf:** **Plus Jakarta Sans** v2.071 — Tokotype (Gumpita Rahayu) — SIL Open Font License 1.1. Tiga file statis (Regular 400, Medium 500, SemiBold 600). Rencana file, lisensi, dan pemberitahuan OFL: `design-brief.md` §11.
- **Cadangan:** aksara di luar font (mis. ✓, ✕ — keduanya **tidak ada** di Plus Jakarta Sans) tidak dipakai sebagai teks; tanda status digambar dengan `Path` (lihat komponen `StatusBadge`). Huruf lain jatuh ke font sistem lewat fallback Slint (tidak dibutuhkan untuk ID/EN).
- **Tuas hierarki (3):** (1) **lompatan ukuran** ekstrem untuk angka hitung mundur; (2) **berat** 400 ↔ 600; (3) **warna tinta** `foreground` ↔ `muted-foreground` ↔ `accent`. Tanpa huruf kapital semua, tanpa serif kedua.
- **Unit:** di Android, Slint 1.19.1 mengisi `default-font-size` = `14 px × Configuration.fontScale` (backend `i-slint-backend-android-activity`, `font_scale_to_logical_length`) dan memperbaruinya saat setelan berubah. Karena itu **1rem = 14 px pada 100 %**. Slint menolak `rem` di dalam `global` ("Cannot convert between rem and logical length in a global component"), jadi token huruf disimpan sebagai **pengali tanpa satuan** dan dipakai `font-size: Type.body * 1rem;`.

| Token | Berat | Ukuran pada 100 % | Pengali (`× 1rem`) | `line-height-factor`* | Spasi huruf | Dipakai untuk |
|---|---|---|---|---|---|---|
| `display` | 500 | 64 | `64 / 14` | 1.0 | 0 (tiap digit di kotak sendiri) | angka hitung mundur Beranda |
| `headline` | 600 | 28 | `28 / 14` | 1.0 | −0.01em (`-0.28px` pada 100 %, hanya estetika) | judul layar kunci, judul keadaan kosong |
| `title` | 600 | 20 | `20 / 14` | 1.0 | 0 | judul layar (Pengaturan, Riwayat, Izin), baris "Berikutnya" |
| `body-lg` | 400 / 600 | 18 | `18 / 14` | 1.05 | 0 | baris garis hari (nama + jam), teks utama baris daftar |
| `body` | 400 | 16 | `16 / 14` | 1.19 | 0 | penjelasan, teks izin lengkap, kalimat pilihan-sendiri |
| `label` | 600 | 15 | `15 / 14` | 1.0 | +0.01em | label tombol, judul bagian, segmen |
| `caption` | 400 | 13 | `13 / 14` | 1.1 | +0.01em | baris kedua, keterangan simbol, sumber jadwal, tanggal Riwayat |

\* Slint `line-height-factor` relatif terhadap **tinggi baris alami** font (Plus Jakarta Sans: ascender 1038 + descender 222 = 1.26 em), bukan terhadap ukuran huruf. Target tinggi baris: body 1.5 em → 1.5 / 1.26 ≈ 1.19; judul ≈ 1.26 em (faktor 1.0).

- **Angka:** digit Plus Jakarta Sans **proporsional bawaan** (lebar dari file Medium: 0 = 724, 1 = 382, 7 = 548 per 1000 unit). Fitur `tnum` ada di file, tetapi `Text` Slint 1.19.1 tidak bisa menyalakan fitur OpenType. Maka angka yang berubah tiap detik memakai `DigitBox` (kotak lebar tetap `digit-advance = 0.73em`, cukup untuk 0 = 0.724 em pada berat 500) dan titik dua di kotak `colon-advance = 0.33em`. Angka lain (jam sholat, menit kunci) proporsional; mereka tidak berubah di tempat.
- **Penskalaan:**
  - Semua teks dalam `rem` → ikut "Ukuran font" Android (linear, 14 × skala). Android 14+ memperbesar secara non-linear; Slint menerima satu skala linear, jadi teks besar sedikit lebih besar daripada di aplikasi native. Diterima; dicek di QA pada 200 %.
  - **Satu-satunya batas:** `display` = `min(Type.display * 1rem, lebar-tersedia / jumlah-em-hitung-mundur)`. Pada 200 % angka tetap ≥ 76 px di lebar 360 dp. Alternatif yang tersedia: angka itu juga diumumkan sebagai teks penuh di label aksesibilitas.
  - Baris horizontal yang berisi teks (segmen bahasa, baris stepper) **ditumpuk** saat `1rem > 18px` (skala > ~1.3) atau lebar konten < 340 px.
  - Tidak ada wadah teks bertinggi tetap; tinggi memakai `min-height`.
- **Bahasa dan aksara:** Latin + angka 0–9 (ID, EN). Tanpa RTL, tanpa tulisan Arab. Teks Indonesia rata-rata ±20 % lebih panjang: semua label boleh membungkus kecuali yang dinyatakan `overflow: elide` di brief.

## 3. Jarak

Basis 4. Skala dari persetujuan: 4 · 8 · 12 · 16 · 24 · 32. Satuan `px` Slint = dp. Jarak **tidak** ikut skala huruf (tinggi baris yang tumbuh sudah memberi ruang).

| Token | Nilai | Peran |
|---|---|---|
| `space-1` | 4 px | jarak ikon–teks kecil, antar-garis dalam satu blok |
| `space-2` | 8 px | antar-elemen terkait (nama ↔ jam, sel Riwayat) |
| `space-3` | 12 px | padding vertikal baris, antar-baris garis hari |
| `space-4` | 16 px | padding horizontal baris/tombol, antar-kelompok kecil |
| `space-5` | 24 px | antar-kelompok (hitung mundur ↔ garis hari) |
| `space-6` | 32 px | antar-bagian, ruang atas judul layar kunci |
| `margin-screen` | 16 px (lebar < 600) / 24 px (≥ 600) | tepi layar, ditambah `safe-area-insets` |

## 4. Bentuk

| Token | Nilai | Peran |
|---|---|---|
| `radius-none` | 0 | garis hari, garis "sekarang", spanduk (batang kiri) |
| `radius-small` | 6 px | kotak centang jamak (`CheckRow`) |
| `radius-control` | 12 px | tombol, segmen, tombol stepper, sel Riwayat |
| `radius-group` | 16 px | blok baris di Pengaturan/Izin (satu blok per bagian) |
| `radius-full` | tinggi/2 | **hanya** jalur & kenop saklar, penanda status bulat, titik garis hari |

## 5. Elevasi

| Tingkat | Terang | Gelap | Dipakai untuk |
|---|---|---|---|
| 0 | `background` | `background` | latar layar, garis hari, layar kunci |
| 1 | `surface` + tepi 1 px `divider` | `surface` (tanpa tepi; beda nada cukup) | blok baris, spanduk, sel Riwayat |

Tidak ada bayangan, blur, atau tingkat ke-2. Dialog adalah `AlertDialog` sistem (Kotlin), bukan Slint.

## 6. Ukuran

| Token | Nilai | Catatan |
|---|---|---|
| `target-min` | 48 px | setiap area ketuk (Android 48 dp) |
| `control-height` | min 48 px, tumbuh dengan teks | tombol kedua, segmen, tombol stepper |
| `primary-height` | min 56 px, tumbuh dengan teks | tombol utama (layar kunci) |
| `row-min-height` | 56 px | baris daftar; 1 baris teks + 2 × `space-3` |
| `icon-sm` / `icon-md` / `icon-lg` | 16 / 20 / 24 px | ikon path; ikut skala huruf bila di samping label (`× 1rem / 14px`) |
| `badge-size` | 22 px | penanda status di sel Riwayat dan keterangan |
| `marker-width` | 4 px | batang kuningan baris "berikutnya", batang spanduk |
| `now-line` | 2 px | garis "sekarang" di garis hari |
| `focus-ring-width` | 2 px (+2 px jarak) | cincin fokus |
| `content-max-width` | 560 px | kolom isi di jendela lebar (tablet, desktop) |
| `wide-breakpoint` | 720 px | Beranda dua kolom (desktop nanti) |
| `digit-advance` | 0.73 em | lebar kotak satu digit hitung mundur |
| `colon-advance` | 0.33 em | lebar kotak titik dua |

## 7. Gerak

Token durasi dan easing: `motion-specification.md` §1. Ringkas: `instant` 80 ms (respons tekan), `fast` 160 ms (lepas tekan, saklar), `fade` 150 ms (pindah layar), tanpa pegas yang memantul.

## 8. Pemetaan ke Slint (implementasi Fase 9)

### 8.1 Tata letak file

```
crates/ui/slint/            # bersama (pray1st-ui), diimpor sebagai @pray1st/…
  theme.slint        # BARU: global Theme (warna), Space, Radius, Size, Type, Motion + import font
  fonts/             # BARU: PlusJakartaSans-{Regular,Medium,SemiBold}.ttf + OFL.txt
  components.slint   # BARU: PrimaryButton, SecondaryButton, Switch, Stepper, ListRow,
                     #       StatusBadge, DigitBox (+ Countdown, Banner, Segmented, TopBar, DayLine)
  tr.slint
crates/android-bridge/ui/
  app.slint, home.slint, lock.slint, settings.slint, history.slint, onboarding.slint
```

### 8.2 Bentuk `theme.slint`

Sketsa (nama dan struktur mengikat; sintaks dicek compiler di Fase 9):

```slint
import { Palette } from "std-widgets.slint";
import "./fonts/PlusJakartaSans-Regular.ttf";
import "./fonts/PlusJakartaSans-Medium.ttf";
import "./fonts/PlusJakartaSans-SemiBold.ttf";

// Source of truth: docs/design/tokens.json + design-tokens.md. Change values there first.
export global Theme {
    // Android backend sets Palette.color-scheme from Configuration.uiMode and updates it live.
    // `unknown` (desktop without a reported scheme) falls back to light.
    out property <bool> dark: Palette.color-scheme == ColorScheme.dark;
    out property <color> background: dark ? #0E1512 : #F3EFE6;
    out property <color> surface: dark ? #16201C : #FBF8F2;
    out property <color> foreground: dark ? #ECE7DC : #1A1E1B;
    out property <color> muted-foreground: dark ? #A3ACA5 : #575F59;
    out property <color> primary: dark ? #86C9AE : #1D5A45;
    out property <color> on-primary: dark ? #0B1F17 : #FFFFFF;
    out property <color> primary-pressed: dark ? #77B59C : #386E5B;
    out property <color> primary-hover: dark ? #7CBBA2 : #2F6754;
    out property <color> surface-pressed: dark ? #27302B : #E9E7E1;
    out property <color> surface-hover: dark ? #1F2824 : #F2EFE9;
    out property <color> accent: dark ? #DDB46A : #85570F;
    out property <color> outline: dark ? #7B857F : #767D77;
    out property <color> divider: dark ? #26322D : #DDD6C8;
    out property <color> success: dark ? #8AD3A2 : #22643E;
    out property <color> on-success: dark ? #0B2114 : #FFFFFF;
    out property <color> warning: dark ? #E9C46F : #855600;
    out property <color> error: dark ? #F0A493 : #A3301D;
    out property <color> on-error: dark ? #3A0E06 : #FFFFFF;
    out property <color> info: dark ? #9CC3E6 : #2D5677;
    out property <color> on-info: dark ? #0A2136 : #FFFFFF;
    out property <color> focus-ring: primary;
    out property <color> disabled-foreground: dark ? #6C7670 : #7A807B;
    out property <color> disabled-background: dark ? #1C2622 : #E6E1D6;
}

export global Space {
    out property <length> s1: 4px;  out property <length> s2: 8px;  out property <length> s3: 12px;
    out property <length> s4: 16px; out property <length> s5: 24px; out property <length> s6: 32px;
}

export global Radius {
    out property <length> small: 6px;
    out property <length> control: 12px;
    out property <length> group: 16px;
}

export global Size {
    out property <length> target-min: 48px;
    out property <length> primary-height: 56px;
    out property <length> row-min-height: 56px;
    out property <length> icon-sm: 16px; out property <length> icon-md: 20px; out property <length> icon-lg: 24px;
    out property <length> badge: 22px;
    out property <length> marker: 4px;
    out property <length> now-line: 2px;
    out property <length> focus-ring: 2px;
    out property <length> content-max-width: 560px;
    out property <length> wide-breakpoint: 720px;
    out property <length> compact-breakpoint: 600px;
    out property <float> digit-advance: 0.73;  // em; widest digit "0" is 0.724 em at weight 500
    out property <float> colon-advance: 0.33;  // em
}

// Multipliers of 1rem. On Android 1rem = 14px x fontScale (Slint platform default);
// `rem` is not allowed inside a global, so components write `Type.body * 1rem`.
export global Type {
    out property <string> family: "Plus Jakarta Sans";
    out property <float> display: 64 / 14;
    out property <float> headline: 28 / 14;
    out property <float> title: 20 / 14;
    out property <float> body-lg: 18 / 14;
    out property <float> body: 16 / 14;
    out property <float> label: 15 / 14;
    out property <float> caption: 13 / 14;
    out property <int> regular: 400;
    out property <int> medium: 500;
    out property <int> semibold: 600;
    out property <float> lh-tight: 1.0;
    out property <float> lh-body: 1.19;
}

export global Motion {
    // Android: Slint itself disables `animate` when "Remove animations" is on.
    // Desktop/iOS later: set from Rust (see motion-specification.md section 3).
    in property <bool> reduce-motion: false;
    out property <duration> instant: 80ms;
    out property <duration> fast: 160ms;
    out property <duration> fade: 150ms;
}
```

- `AppWindow`: `background: Theme.background;` (wajib di **Window**, bukan hanya di layar: backend Android memilih warna ikon status bar/nav bar dari luma `Window.background`). `default-font-family: Type.family;`. **Jangan** set `default-font-size` (akan mematikan skala huruf sistem). Hapus `init => { Palette.color-scheme = ColorScheme.dark; }`.
- Tidak ada `SLINT_STYLE`: `std-widgets` hanya dipakai untuk `ScrollView` (dan `Palette` untuk membaca skema). `Button`, `CheckBox`, `Switch` std dihapus dari layar.
- **Android (Kotlin):** dua nilai dicerminkan sebagai resource karena dialog dan ikon tidak membaca Slint: `res/values/colors.xml` `action` = `#1D5A45`, `res/values-night/colors.xml` `action` = `#86C9AE`; dipakai untuk warna tombol `AlertDialog` (`getButton(...).setTextColor`). Komentar di file menunjuk ke `tokens.json`. Ikon memakai `#1D5A45`, `#F3EFE6`, `#DDB46A`, `#7D9D8D` (lihat brief §12).

## 9. Riwayat perubahan

| Tanggal | Perubahan | Disetujui oleh |
|---|---|---|
| 2026-12-01 | Set token awal dari Pilihan A; tambah token keadaan (tekan/hover); `disabled-foreground` dinaikkan; peran tak terpakai dihapus | turunan dari persetujuan 2026-12-01 (tidak mengubah keluarga warna) |
