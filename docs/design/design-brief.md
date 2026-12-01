# Brief desain — Pengingat Sholat ("Waktu Tenang")

- **Proyek:** Pengingat Sholat — Android (Slint 1.19.1 + Rust + Kotlin); desktop Slint menyusul
- **Tanggal:** 2026-12-01
- **Berdasarkan persetujuan:** usulan versi 1, disetujui 2026-12-01 — Pilihan A "Waktu Tenang" + (a) Izin aplikasi pindah ke Pengaturan dengan spanduk di Beranda, (b) kalimat baru di layar kunci, (c) `docs/design/`, (d) ikon launcher didesain ulang (`approval.md`)
- **Dokumen terkait:** `design-tokens.md` + `tokens.json` (nilai), `motion-specification.md` (gerak), `icon/` (draf ikon)
- **Status:** Fase 4–8 (dokumen). Belum ada kode aplikasi yang diubah.

Dokumen ini cukup rinci untuk diimplementasikan tanpa menebak. Nama komponen, properti, dan berkas yang disebut mengikat. Sintaks Slint dicek oleh compiler di Fase 9.

> **Digantikan (2026-12-01):** pengguna meminta aplikasi mengikuti desain Figma "Prayer1st"
> (`axhJO9QcVzuU2BUS3d13oN`). Desain Figma kini target visual yang mengikat dan mengalahkan
> brief ini bila berbeda: navigasi tab bawah (Beranda/Riwayat/Pengaturan), kartu hijau
> "Sholat berikutnya", layar kunci hijau tua dengan judul serif (Lora), huruf Inter, palet baru.
> Pemetaan frame → layar, penyimpangan, dan pertanyaan terbuka: `figma-implementation.md`.
> Bagian brief ini yang tetap berlaku: perilaku (kunci, bukti kamera, pop-up pertama kali, dua
> bahasa, 12/24 jam, inset, tombol Back), aturan aksesibilitas (§10), dan batas Slint (§15).

---

## 1. Pernyataan arah

Utilitas yang tenang dan dipimpin angka. Tanah krem batu dengan tinta hijau-hitam (terang) atau tanah hijau-hitam dengan tinta krem (gelap), mengikuti setelan HP. Satu hijau tua dipakai **hanya** untuk hal yang bisa diketuk, dan satu kuningan **hanya** untuk "berikutnya/sekarang". Satu keluarga huruf, Plus Jakarta Sans, dengan hierarki dari lompatan ukuran: hitung mundur raksasa, nama sholat sedang, keterangan kecil. Rata kiri, garis rambut dan beda nada sebagai pemisah, tanpa bayangan, gradien, kubah, atau bulan sabit. Gerak singkat dan tidak memantul; layar kunci muncul tanpa animasi.

## 2. Kepribadian

| Sumbu | Posisi | Alasan |
|---|---|---|
| Tenang ↔ Energik | sangat tenang | ibadah dan disiplin diri; layar kunci datang saat pengguna mungkin kesal |
| Lapang ↔ Padat | lapang | satu pertanyaan per layar; isi sedikit (5 waktu, 1 angka) |
| Serius ↔ Main-main | serius, hangat | tanpa streak, emoji, atau perayaan; "Alhamdulillah" cukup |
| Dingin ↔ Hangat | hangat | krem batu dan kuningan, bukan putih klinis |
| Pendiam ↔ Ekspresif | pendiam dengan satu suara keras (angka) | angka adalah satu-satunya hal yang "berteriak" |
| Native platform ↔ Dipimpin merek | perilaku native, tampilan merek | Back, inset, ukuran font, tema gelap/terang ikut Android; widget dibuat sendiri karena Slint `fluent` bukan Android |

## 3. Prinsip desain

1. **Angka dulu, label kemudian.** Bila ruang sempit, angka waktu menang; label boleh membungkus atau mengecil. — Pengguna datang untuk "berapa lama lagi".
2. **Hijau berarti "bisa diketuk".** Tidak ada hijau dekoratif; tidak ada hal yang bisa diketuk yang tampil polos tanpa tepi/isi/chevron. — Satu-satunya jalan keluar di layar kunci harus paling jelas.
3. **Satu pertanyaan, satu aksi utama per layar.** Maksimal satu `Button kind: primary` per layar. — Pola layar jeda (one sec, Opal) dan hierarki Beranda.
4. **Bahasa yang mengingatkan, bukan menghakimi.** Kalimat faktual: apa yang terjadi, kapan berakhir, apa yang tetap bisa. Tanpa "Oops", tanpa tanda seru. — Ini alat disiplin diri, bukan pengawas.
5. **Status tidak pernah hanya warna.** Setiap status punya bentuk (centang, silang, huruf, cincin, gembok) dan teks yang bisa dibaca pembaca layar.

## 4. Ciri khas (signature moves)

| Ciri | Di mana | Alasan | Tahan huruf besar, tema gelap, isi nyata? |
|---|---|---|---|
| **Hitung mundur raksasa** — `display` 64 px Medium, tiap digit di kotak lebar tetap | Beranda (tengah atas) | jawaban atas pertanyaan utama; kotak digit mencegah "goyang" tiap detik (Slint tidak bisa menyalakan `tnum`) | Ya: dibatasi `min(64 px × skala, lebar / em-hitungan)`, tetap ≥ 76 px di 200 %; warna `foreground` lolos 14.7:1 / 15.0:1; isi berasal dari `countdown.until_prayer` nyata |
| **Garis hari** — 5 waktu vertikal; yang lewat diredupkan, "berikutnya" kuningan + batang kiri 4 px, garis "sekarang" 2 px kuningan di antara yang lewat dan yang akan datang | Beranda (di bawah hitung mundur); juga ikon launcher | hari sebagai satu garis (riset: Pillars); membedakan aplikasi dari daftar jam polos dan dari kartu bertumpuk | Ya: baris tumbuh dengan teks; status lewat/berikutnya juga dibedakan berat huruf dan batang (bukan hanya warna); kuningan lolos 5.4:1 / 9.5:1 |

Pendukung (bukan ciri, tapi disiplin): satu warna aksi; rata kiri tegas pada margin 16 px.

## 5. Bahasa visual

- **Bentuk:** `radius-control` 12 px untuk tombol, segmen, sel Riwayat; `radius-group` 16 px untuk blok baris; `radius-full` hanya untuk saklar, penanda status, titik. Garis hari dan spanduk bersudut lurus. Tidak ada pil di mana-mana.
- **Permukaan:** utama = beda nada (`background` ↔ `surface`); kedua = garis rambut 1 px `divider` (antar-baris dalam blok; tepi blok hanya di tema terang). Tanpa bayangan, tanpa blur.
- **Elevasi:** 2 tingkat (0 tanah, 1 permukaan). Dialog = sistem Android.
- **Kepadatan:** nyaman. Baris ≥ 56 px; antar-baris garis hari 12 px; antar-bagian 32 px.
- **Ikon:** **tidak ada keluarga ikon pihak ketiga.** Hanya 8 bentuk geometris yang digambar sendiri dengan `Path` (garis 2 px, ujung bulat, kotak 24): chevron-kanan, panah-kembali, centang, silang, gembok-tertutup, gembok-terbuka, tanda-seru-dalam-lingkaran, jam (untuk tombol menunggu). Glyph ✓/✕ **tidak ada** di Plus Jakarta Sans (diperiksa dari `cmap`), jadi tidak boleh ditulis sebagai teks. Path tersimpan di `components.slint` sebagai konstanta `Icons`.
- **Gambar:** hanya foto bukti pengguna (mini di Riwayat), `image-fit: cover`, sudut `radius-control`. Foto hilang → sel `surface` polos + penanda status (tidak ada gambar pengganti).
- **Perilaku komponen bersama:** tekan = isi berubah ke token `*-pressed` dalam 80 ms (lepas 160 ms); fokus = cincin 2 px `focus-ring` berjarak 2 px; terpilih = isi `primary` + tanda centang; nonaktif = isi `disabled-background`, tanpa tepi hijau. Aksi terjadi saat **dilepas** (`TouchArea.clicked`), umpan balik saat ditekan.

## 6. Tata letak

- **Jarak:** skala 4 · 8 · 12 · 16 · 24 · 32 dengan peran di `design-tokens.md` §3.
- **Grid dan margin:** satu kolom. Margin `margin-screen` 16 px (lebar < 600) / 24 px (≥ 600), **ditambah** `safe-area-insets` tiap sisi. Isi dibatasi `content-max-width` 560 px dan diletakkan di tengah pada jendela lebar.
- **Inset:** latar `Theme.background` diisi penuh di `Window` (di belakang status bar dan nav bar); isi dan kontrol di dalam inset (`FocusScope` yang sekarang dipertahankan). Tombol utama layar kunci berjarak `space-4` di atas inset bawah.
- **Keyboard:** tidak ada isian teks di aplikasi ini. Tidak perlu aturan keyboard.
- **Gulir:** **setiap layar kecuali layar kunci** berada di dalam satu `ScrollView` (di dalamnya teks ber-`wrap` diukur benar; sudah dicek di perangkat). Layar kunci tetap tanpa gulir dengan trik `vertical-stretch` yang ada (Slint 1.19.1 mengukur teks ber-`wrap` sebagai satu baris di luar `ScrollView`).
- **Navigasi:** tumpukan sederhana, tanpa tab bar. `Screen { home, lock, settings, history, onboarding }` tetap. Beranda → Riwayat / Pengaturan; Pengaturan → Izin aplikasi; spanduk Beranda → Izin aplikasi. **Back Android** tetap lewat `FocusScope` → `back-pressed()`. Perubahan yang disetujui (a): tombol "Izin aplikasi" hilang dari Beranda, menjadi baris terakhir di Pengaturan. Kembali dari Izin menuju layar yang membukanya (Pengaturan atau Beranda): Rust menyimpan layar asal (lihat §7.6).
- **Bar atas (layar selain Beranda/kunci):** `TopBar` = tombol kembali 48 × 48 (panah, label aksesibilitas `Tr.back`) + judul `title`. Tidak menempel (ikut bergulir) agar tidak menutupi isi.
- **Adaptif:** compact (< 600): seperti di atas. ≥ 600: margin 24, kolom ≤ 560 di tengah. ≥ 720 (desktop nanti): Beranda dua kolom (garis hari kiri, hitung mundur + status kanan); tombol foto diganti "Saya sudah sholat" (di luar cakupan Android).
- **Kapan wadah boleh:** hanya untuk (1) blok baris interaktif di Pengaturan/Izin (satu `surface` `radius-group` per bagian, baris dipisah `divider`), (2) spanduk, (3) sel Riwayat. Garis hari, hitung mundur, layar kunci, legenda: **tanpa** wadah.

## 7. Layar

Lebar acuan 360 dp. "Tr." = label statis dari `i18n.rs` lewat global `Tr`; teks dinamis tetap dibentuk Rust (aturan R1 proyek: semua teks dari katalog Rust).

### 7.1 Beranda (`home.slint`)

- **Satu hal:** berapa lama lagi sampai sholat berikutnya, dan kapan kunci mulai.
- **Aksi utama:** tidak ada tombol utama (Beranda adalah papan baca). Aksi sekunder: baris Riwayat, baris Pengaturan, spanduk izin bila muncul.
- **Urutan isi:**

```
┌──────────────────────────────────┐  ← safe-area top + 16
│ Kota Jakarta Pusat · Kemenag      │  caption, muted (wrap)
│ ┃! Izin belum lengkap — Atur  ›  │  Banner warning (hanya bila needs-setup)
│                                   │  24
│ Berikutnya · Maghrib 17.33        │  title 600, accent
│ 1:33:04                           │  Countdown display 500, foreground
│ 🔓 Bebas · Kunci mulai 17.23 ·     │  StatusBadge 16 + label muted;
│   dalam 1:23:04                   │  caption muted (wrap; detik dalam DigitBox caption)
│ ✓ Alhamdulillah, tercatat …       │  caption success (hanya bila ada konfirmasi)
│                                   │  24
│   Subuh                    04.31  │  body-lg 400, muted (lewat)
│   Dzuhur                   11.52  │
│   Ashar                    15.14  │
│ ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━  │  garis "sekarang" 2 px accent
│ ▌ Maghrib                  17.33  │  body-lg 600, accent + batang 4 px
│   Isya                     18.45  │  body-lg 400, foreground
│                                   │  32
│ Riwayat                         › │  ListRow (surface, group)
│ Pengaturan                      › │
└──────────────────────────────────┘
```

- **Keadaan:**

| Keadaan | Kapan (data) | Tampilan |
|---|---|---|
| Lokasi belum ada | `snap.region == None` | Baris kota diganti `headline` "Menunggu lokasi…" + `body` "Izinkan lokasi agar jadwal muncul." (kunci yang sudah ada). Hitung mundur, baris kunci, garis hari **disembunyikan**. Spanduk izin muncul (lokasi termasuk syarat `needs_attention`). Tanpa spinner: menunggu tanpa batas waktu bukan progres. |
| Memuat jadwal | region ada, `snap.today == None` | Baris kota tampil; di bawahnya `body` muted "Memuat jadwal…" (kunci baru `LoadingSchedule`). Tanpa kerangka (skeleton): jarang dan singkat. |
| Bebas | `Free`, `until_lock` ada | Seperti diagram. Penanda: gembok terbuka + "Bebas". Baris kunci muted. |
| Menjelang kunci | `Free` dan `until_lock ≤ lock-soon` (default 10 mnt; nilai `config.rs`, bisa disetel) | Sama, tetapi baris kunci berwarna `accent` dan berat 600. Penanda tetap "Bebas". Tanpa animasi atau kedip. |
| Tanpa kunci | `Free`, `until_lock == None` (jamak / sudah dibuktikan) | Penanda gembok terbuka + "Bebas"; baris kunci = `NoLock` muted. |
| Uzur | mode uzur aktif | Penanda "U" (cincin muted) + "Uzur"; baris kunci = `NoLock`. |
| Terkunci / menunggu | `Locked` | Biasanya tidak terlihat (layar kunci dipaksa). Bila terlihat: penanda gembok tertutup + "Terkunci", baris kunci kosong. |
| Setelah Isya | `countdown.next.date != today` | Semua baris garis hari muted (lewat); garis "sekarang" di bawah Isya; label "Berikutnya · Subuh besok 04.29" (kunci baru `Tomorrow`); hitung mundur tetap. |
| Bukti diterima | `home_confirmation` tidak kosong | Satu baris `caption` `success` dengan ikon centang di bawah baris status. |
| Izin belum lengkap | `needs-setup` | `Banner tone: warning` di bawah baris kota; seluruh spanduk bisa diketuk → Izin. |

- **Catatan:** waktu di garis hari rata kanan (proporsional; tidak berubah di tempat). Pada huruf besar, nama dan jam tetap satu baris (nama `overflow: elide` hanya bila lebar < nama+jam; nama sholat pendek, praktis tidak terjadi). Garis "sekarang" sebelum Subuh: di atas Subuh.

### 7.2 Layar kunci (`lock.slint`)

- **Satu hal:** waktunya sholat; aplikasi ini terkunci atas pilihanmu.
- **Aksi utama:** "Foto bukti sholat" (`Button kind: primary`, lebar penuh, tinggi ≥ 56, di area ibu jari).
- **Urutan isi:**

```
┌──────────────────────────────────┐
│          (ruang meregang)         │  vertical-stretch 1
│         Waktunya Dzuhur           │  headline 600, foreground, tengah
│     masuk 11.18 · 2 mnt lalu      │  body muted, tengah
│          (ruang meregang)         │
│ ☐ Sekalian jamak Ashar            │  CheckRow (hanya Dzuhur/Maghrib)
│ ┌──────────────────────────────┐ │
│ │      Foto bukti sholat       │ │  Button primary, 56
│ └──────────────────────────────┘ │
│ ⓘ Foto terlalu gelap atau polos… │  pesan (error / muted), wrap
│  Kunci ini pilihanmu sendiri.     │  caption muted, tengah
│  WhatsApp, Telepon, dan Kontak    │
│  tetap bisa dibuka.               │
└──────────────────────────────────┘  ← safe-area bottom + 16
```

- **Keadaan:**

| Keadaan | Kapan | Tampilan |
|---|---|---|
| Menjelang (belum masuk) | `now < prayer_start`, `proof_open == false` | Judul `LockBefore` "Menjelang Dzuhur"; sub "masuk 11.18 — dalam 00:04:12". Tombol **menunggu**: isi `disabled-background`, ikon jam, label `muted-foreground` "Bisa difoto mulai 11.18" (kunci baru `ProofOpensAt`; terbaca 5.05:1 / 6.67:1). Tidak bisa diketuk; `accessible-enabled: false`. |
| Terkunci (waktu masuk) | `proof_open == true` | Judul `LockAfter`; sub "masuk 11.18 · 2 mnt lalu"; tombol utama aktif. |
| Foto ditolak / tak terbaca / gagal simpan / kamera tak kembali / dibatalkan | `message` tidak kosong | Pesan di bawah tombol. Rust menandai jenisnya (`message-error`): galat → ikon tanda seru + teks `error`; informasi (dibatalkan) → teks `muted-foreground` tanpa ikon. Tombol tetap aktif untuk mencoba lagi. |
| Jamak tersedia | Dzuhur atau Maghrib | `CheckRow` di atas tombol; nilai terikat ke `jamak`. |

- **Catatan:** muncul **tanpa animasi** (lihat spesifikasi gerak). Trik `vertical-stretch` dipertahankan: judul meregang ke atas, sub dan pesan ke bawah. Kalimat pilihan-sendiri adalah **kalimat yang disetujui** (b); versi Inggris di §9.

### 7.3 Pengaturan (`settings.slint`)

- **Satu hal:** mengubah cara kunci bekerja.
- **Aksi utama:** tidak ada tombol utama; kontrol langsung (segmen, stepper, saklar) menyimpan seketika (perilaku sekarang).
- **Urutan isi:** `TopBar` "Pengaturan" → spanduk (bila `settings-message`) → bagian **Bahasa** (`Segmented` 3 pilihan) → **Menit kunci sebelum sholat** (blok 5 baris: nama + `Stepper`) → **Mode uzur** (blok 1 baris: judul + kalimat penjelas + `Switch`) → **Aplikasi yang dikunci** (blok baris: label + catatan + `Switch`) → **Izin** (blok 1 baris `ListRow` "Izin aplikasi", status di kanan, chevron).
- **Keadaan:**

| Keadaan | Kapan | Tampilan |
|---|---|---|
| Normal | `editable` | semua kontrol aktif |
| Terkunci | `!editable` (fase kunci) | `Banner tone: info` di atas: "Pengaturan tidak bisa diubah selama waktu kunci." (kunci `SettingsLocked`). Segmen bahasa tetap aktif (perilaku sekarang tidak membatasinya). Stepper dan saklar aplikasi nonaktif. Saklar uzur tetap bisa **dimatikan** bila sedang menyala (perilaku sekarang dipertahankan). |
| Gagal muat / simpan, aplikasi tak boleh diubah | `settings-message` + `settings-message-error` | `Banner tone: error` dengan teks pesan. |
| Baris aplikasi tetap | `row.fixed` (Selalu boleh / Selalu dikunci) | saklar nonaktif; catatan muted menjelaskan alasannya (kunci yang ada). |
| Izin belum lengkap | `needs-setup` | status kanan baris Izin: titik `warning` + "Perlu diatur"; lengkap: centang `success` + "Lengkap". |

- **Catatan:** segmen bahasa satu baris bila `1rem ≤ 16px` dan lebar isi ≥ 340 px (label boleh 2 baris); selain itu ditumpuk vertikal. Baris stepper ditumpuk (nama di atas, stepper di bawah, rata kiri) dengan aturan yang sama. Daftar aplikasi bisa panjang: tetap `for` di dalam `ScrollView` (jumlah aplikasi launcher puluhan, bukan ribuan); `ListView` tidak dipakai karena tinggi baris tidak seragam.

### 7.4 Riwayat (`history.slint`)

- **Satu hal:** jurnal 30 hari — sholat mana yang tepat waktu.
- **Aksi utama:** tidak ada (baca saja).
- **Urutan isi:**

```
‹ Riwayat                              TopBar
(✓) Tepat waktu  (J) Jamak  (U) Uzur   Legenda, FlexboxLayout (membungkus)
(✕) Terlewat  (○) Belum                caption muted
Subuh Dzuhur Ashar Maghrib Isya        kepala kolom, caption muted, sekali
Senin, 30 November                     label 600
[foto✓][   ○][foto✕][   J][   U]       5 sel persegi, jarak 8
```

- **Sel:** persegi, lebar `(lebar-isi − 4 × space-2) / 5`, `radius-control`, isi `surface` (+ tepi `divider` di terang) atau foto mini (`cover`). `StatusBadge` 22 px di pojok kanan bawah sel, dengan cincin `surface` 2 px. Sebelum riwayat dimulai (`—`): sel tanpa penanda, hanya garis pendek `divider` di tengah; label aksesibilitas "tidak tercatat".
- **Keadaan:**

| Keadaan | Tampilan |
|---|---|
| Ada riwayat | seperti diagram |
| Kosong (pertama kali) | Tanpa legenda dan kepala kolom. `headline` "Belum ada riwayat" (kunci `NoHistory`) + `body` muted "Riwayat terisi setelah waktu sholat pertama lewat." (kunci baru `HistoryEmptyBody`). Tanpa ilustrasi. |
| Gagal muat | `Banner tone: error` "Gagal memuat riwayat." (kunci `HistoryLoadFailed`) |

- **Catatan:** Rust mengirim **jenis** status (bukan hanya teksnya) agar penanda dipilih tanpa membandingkan string (§7.6). Kepala kolom ikut bergulir; urutan Subuh→Isya tetap sehingga mudah diingat, dan setiap sel punya label aksesibilitas lengkap ("Dzuhur, Senin 30 November: tepat waktu, ada foto").

### 7.5 Izin aplikasi (`onboarding.slint`)

- **Satu hal:** izin mana yang belum diberikan, dan memberikannya.
- **Aksi utama:** tombol langkah wajib pertama yang belum selesai (`kind: primary`); tombol langkah lain `kind: secondary`.
- **Urutan isi:** `TopBar` "Izin aplikasi" → judul bagian **Wajib** (Aksesibilitas, Pop-up Xiaomi bila ada, Lokasi — sama dengan syarat `needs_attention`) → judul bagian **Disarankan** (Notifikasi, Lokasi sepanjang waktu, Baterai, Alarm tepat bila ada, Admin perangkat). Tiap langkah:

```
(✓) Izin Aksesibilitas        Sudah diatur     StatusBadge + title-row + status
    Agar aplikasi yang kamu kunci bisa          caption muted: ringkasan 1 kalimat
    ditutup saat waktu sholat.
  ── bila belum selesai ──
    <teks lengkap, utuh>                        body foreground (wrap)
    [ Saya mengerti, buka Pengaturan … ]        Button primary/secondary
    [ Buka Info aplikasi ]                      Button secondary (Aksesibilitas, Android 13+)
```

- **Keadaan:** semua selesai → setiap langkah ringkas (penanda centang + ringkasan), tanpa tombol; bagian atas menampilkan `caption` success "Semua izin sudah diatur." (kunci baru `AllPermissionsDone`). Langkah wajib kurang → penanda tanda-seru `warning` + "Perlu diatur".
- **Catatan:** teks pengungkapan Aksesibilitas (`A11yBody`) **tetap tampil utuh sebelum tombolnya** (syarat pengungkapan menonjol). Pop-up Kotlin saat pertama dibuka tidak berubah kecuali warna tombolnya.

### 7.6 Kontrak data Rust → Slint (perubahan untuk Fase 9)

Hanya presentasi; logika kunci tidak berubah.

| Layar | Properti / struktur | Asal |
|---|---|---|
| Beranda | `home-state: HomeState { no-location, loading, ready }` | `home_view`: `region`/`today` |
| | `next-name`, `next-at`, `next-tomorrow: bool` | `countdown.next`, `loc.clock` |
| | `countdown-s: int` (detik ke sholat berikutnya; −1 = tidak ada) | `countdown.until_prayer` |
| | `lock-at: string`, `lock-in-s: int` (−1 = tanpa kunci) | `countdown.until_lock` |
| | `phase: Phase { free, soon, locked, uzur, no-lock }`, `phase-label: string` | `snap.phase`, uzur, `lock-soon` |
| | `countdown-a11y: string` ("1 jam 33 menit lagi", berganti per menit) | kunci baru `CountdownA11y` |
| | `PrayerRow { name, time, passed: bool, next: bool }` | waktu hari ini vs `now` |
| Layar kunci | `proof-opens-at: string`, `message-error: bool`; `prayer-at: string` + `until-start-s: int` (sub "masuk 11.18 — dalam 0:04:12" dirangkai di Slint dengan `Countdown` ukuran `body`, agar tidak goyang) | `prayer_start`, jenis pesan bukti |
| Riwayat | `HistoryCellUi { prayer, kind: CellKind { on-time, jamak, uzur, missed, not-yet, before }, label, thumb, has-thumb }` | `history.rs` `Status` |
| Pengaturan | `settings-message-error: bool` | jenis pesan |
| Izin | `StepUi { …, required: bool, summary: string }`, urutan wajib dulu | `onboarding.rs` |
| Navigasi | Izin kembali ke layar asal (`view::back_action` membaca layar asal yang disimpan saat `navigate(onboarding)`) | `view.rs` |

Teks hitung mundur dibentuk **di Slint** dari `countdown-s` (H:MM:SS, jam tanpa nol di depan) supaya tiap digit masuk `DigitBox`. Notifikasi tetap memakai `hms()` Rust.

## 8. Inventaris komponen

Semua di `crates/android-bridge/ui/components.slint`, memakai token saja. `std-widgets` `Button`, `CheckBox`, `Switch` tidak dipakai lagi.

| Komponen | Ada di proyek? | Varian | Keadaan | Catatan |
|---|---|---|---|---|
| `Button` | baru (ganti `std Button`) | `kind: primary \| secondary` | default, tekan, hover, fokus, nonaktif/menunggu | 1 komponen dengan varian, bukan dua boolean |
| `Switch` | baru (ganti `std Switch`) | — | mati, nyala, tekan, fokus, nonaktif (mati/nyala) | kenop + centang saat nyala |
| `Stepper` | baru (ganti dua `Button` −/+) | — | default, tekan per tombol, fokus, nonaktif, batas | peran `spinbox` |
| `ListRow` | baru | `trailing` lewat `@children`; `chevron: bool` | default, tekan, hover, fokus, nonaktif | baris navigasi dan baris pengaturan |
| `StatusBadge` | baru | `kind` (lihat tabel) | statis | bentuk + warna |
| `DigitBox` | baru | — | statis | kotak lebar tetap satu digit |
| Komposit dari yang di atas | baru | — | — | `Countdown` (DigitBox), `DayLine`, `Banner`, `Segmented` (gaya Button), `TopBar`, `CheckRow` (gaya StatusBadge kotak), `SectionGroup` |

### Button

- **Tujuan:** aksi. `primary` = satu per layar (foto bukti; langkah izin wajib pertama). `secondary` = aksi lain (tombol izin lain, Info aplikasi, − / + di Stepper memakai tampilan secondary).
- **Anatomi:** wadah (`radius-control`), ikon opsional kiri (`icon-md`), label (`label` 600, `wrap`, tengah).
- **Ukuran:** `primary` min-height 56, lebar penuh; `secondary` min-height 48, lebar penuh di layar Izin. Padding horizontal 16, vertikal 12. Tinggi tumbuh bila label membungkus.
- **Keadaan:** `primary` isi `primary` / label `on-primary`; tekan `primary-pressed`; hover `primary-hover`. `secondary` isi `surface`, tepi 1 px `outline`, label `foreground`; tekan `surface-pressed`; hover `surface-hover`. Fokus: cincin 2 px `focus-ring` berjarak 2 px (keduanya). Nonaktif: isi `disabled-background`, tanpa tepi, label `disabled-foreground` — **kecuali** properti `waiting: true` (layar kunci) yang memakai label `muted-foreground` + ikon jam karena label membawa informasi.
- **API:** `in property <ButtonKind> kind; in property <string> text; in property <bool> enabled: true; in property <bool> waiting; in property <IconKind> icon: none; callback clicked();` (ikon = path internal dari `Icons`, bukan gambar).
- **Tata letak:** label membungkus, tidak dipotong. Lebar ikut induk.
- **Gerak:** I-01 / I-02 (spesifikasi gerak).
- **Aksesibilitas:** `accessible-role: button; accessible-label: text; accessible-enabled: enabled; accessible-action-default => clicked`. Label aksesibilitas sama dengan teks terlihat (WCAG 2.5.3).

### Switch

- **Tujuan:** pilihan on/off yang langsung berlaku (mode uzur, kunci per aplikasi).
- **Anatomi:** jalur 52 × 32 (`radius-full`) di dalam area ketuk 48 tinggi; kenop. Mati: jalur `surface` + tepi 2 px `outline`, kenop 16 px `outline` di kiri. Nyala: jalur `primary`, kenop 24 px `on-primary` di kanan dengan centang `primary` 12 px di dalamnya. Beda posisi + ukuran + centang = tidak hanya warna.
- **Keadaan:** tekan (kenop membesar ke 28 px), fokus (cincin pada jalur), nonaktif (jalur `disabled-background`, tepi `divider`, kenop `disabled-foreground`).
- **API:** `in-out property <bool> checked; in property <bool> enabled: true; in property <string> label; callback toggled(bool);` Seluruh baris (`ListRow`) yang memuatnya meneruskan ketukan ke saklar.
- **Gerak:** I-03.
- **Aksesibilitas:** `accessible-role: switch; accessible-checkable: true; accessible-checked: checked; accessible-label: label` (nama baris, mis. "Mode uzur").

### Stepper

- **Tujuan:** menit kunci per sholat.
- **Anatomi:** tombol − (48 × 48, gaya secondary, path minus), nilai (`body-lg` 600, `foreground`, tengah, `min-width` 5.5em agar "10 mnt"/"10 min" tak menggeser tombol), tombol + .
- **Keadaan:** tekan per tombol; nonaktif (keduanya) saat `!editable`; pada batas, tombol yang tak berlaku tetap aktif (Rust menahan nilai; perilaku sekarang) — tidak ada keadaan batas visual baru.
- **API:** `in property <string> value-text; in property <bool> enabled; in property <string> label; callback step(int);`
- **Aksesibilitas:** wadah `accessible-role: spinbox; accessible-label: label; accessible-value: value-text; accessible-action-increment => step(1); accessible-action-decrement => step(-1)`; kedua tombol dalam: `button` dengan label "Kurangi"/"Tambah" (+ nama sholat).

### ListRow

- **Tujuan:** baris navigasi (Riwayat, Pengaturan, Izin aplikasi) dan baris pengaturan (aplikasi, uzur, stepper).
- **Anatomi:** judul (`body-lg`, `foreground`, wrap), subjudul opsional (`caption`, muted, wrap), `@children` di kanan (saklar, stepper, status), chevron opsional (`icon-md`, muted). Padding 16 horizontal, 12 vertikal; min-height 56. Pemisah 1 px `divider` di antara baris dalam `SectionGroup`.
- **Keadaan:** tekan/hover hanya bila `clickable` (isi `surface-pressed`/`surface-hover`); fokus cincin di dalam; nonaktif teks `disabled-foreground`.
- **API:** `in property <string> title; in property <string> subtitle; in property <bool> chevron; in property <bool> clickable; in property <bool> enabled: true; callback clicked();` + `@children`.
- **Tata letak:** pada huruf besar, `@children` turun ke bawah judul bila lebar judul < 50 % (aturan `stacked` yang sama dengan §7.3).
- **Aksesibilitas:** baris navigasi `accessible-role: button` dengan label judul (+ status); baris dengan saklar menyerahkan peran ke saklar (`accessible-delegate-focus`) dan label gabungan "WhatsApp, selalu boleh".

### StatusBadge

- **Tujuan:** status satu sholat / izin / fase, dengan **bentuk + warna**.
- **Jenis (`kind`):**

| `kind` | Bentuk | Warna | Teks pendamping |
|---|---|---|---|
| `on-time` / `done` | lingkaran penuh + centang | `success` / `on-success` | Tepat waktu / Sudah diatur |
| `jamak` | lingkaran penuh + huruf "J" 600 | `info` / `on-info` | Jamak |
| `uzur` | cincin 2 px + huruf "U" 600 | `muted-foreground` | Uzur |
| `missed` | lingkaran penuh + silang | `error` / `on-error` | Terlewat |
| `not-yet` | cincin 2 px kosong | `outline` | Belum |
| `needed` | cincin 2 px + tanda seru | `warning` | Perlu diatur |
| `unlocked` / `locked` | gembok terbuka / tertutup (path) | `muted-foreground` / `foreground` | Bebas / Terkunci |

- **Ukuran:** `badge` 22 px (Riwayat, legenda, Izin), 16 px (fase di Beranda). Huruf "J"/"U" = 0.55 × ukuran.
- **Aksesibilitas:** dekoratif bila teks pendamping terlihat di sebelahnya (`accessible-role: none`); di sel Riwayat, labelnya masuk label sel.

### DigitBox (+ Countdown)

- **Tujuan:** angka yang berubah di tempat tanpa goyang.
- **Anatomi:** `Rectangle` lebar `Size.digit-advance × font-size`, berisi `Text` satu digit rata tengah. `ColonBox` lebar `colon-advance × font-size`.
- **Countdown:** `in property <int> seconds; in property <length> size; in property <color> color; in property <string> a11y;` Membentuk `H:MM:SS` (jam tanpa nol depan, 1–2 digit) dari `seconds` dengan `Math.floor`/`Math.mod`. Ukuran di Beranda: `min(Type.display * 1rem, lebar-isi / (n-digit × 0.73 + 2 × 0.33))`. Juga dipakai berukuran `caption` di baris kunci.
- **Aksesibilitas:** `accessible-role: text; accessible-label: a11y` (berganti per menit, bukan per detik, agar pembaca layar tidak berceloteh). Slint 1.19.1 **tidak punya** `accessible-live-region` (tidak ada di daftar properti builtin), jadi tidak ada pengumuman otomatis.

### Komposit

- **DayLine:** `for row in times` → baris `HorizontalLayout` (batang 4 px `accent` bila `next`, nama kiri, jam kanan). Garis "sekarang" 2 px `accent` disisipkan sebelum baris pertama yang `!passed` (atau setelah Isya bila semua lewat). Warna: lewat `muted-foreground` 400; berikutnya `accent` 600; nanti `foreground` 400. Label aksesibilitas baris: "Maghrib 17.33, berikutnya" / "Subuh 04.31, sudah lewat".
- **Banner:** `in property <BannerTone> tone (warning|info|error); in property <string> text; in property <bool> clickable; callback clicked();` `surface` + batang kiri 4 px warna nada + ikon path + teks `foreground` + chevron bila bisa diketuk. Peran `button` bila bisa diketuk, `text` bila tidak.
- **Segmented:** baris `Button`-gaya: terpilih isi `primary` + centang `on-primary` 16 px + label `on-primary`; lain `surface` + tepi `outline`. Peran per opsi `radio-button`, `accessible-checked`.
- **CheckRow (jamak):** kotak 22 px `radius-small` (tepi 2 px `outline`; tercentang: isi `primary` + centang `on-primary`) + label `body`; seluruh baris 48 px bisa diketuk. Peran `checkbox`.
- **TopBar:** tombol kembali 48 × 48 (panah, `accessible-label: Tr.back`) + judul `title` (peran `text`; Slint 1.19.1 tidak punya peran heading).
- **SectionGroup:** judul bagian (`label` 600 muted, di luar blok) + blok `surface` `radius-group`.

## 9. Isi dan suara

- **Nada:** tenang, faktual, orang kedua akrab ("kamu"), seperti sekarang. Tanpa tanda seru, tanpa "Oops", tanpa emoji.
- **Aturan:** sentence case; tombol = kata kerja + objek ("Foto bukti sholat", "Izinkan lokasi"); galat = apa yang terjadi + apa yang bisa dilakukan (kunci yang ada sudah begitu); jam selalu lewat `Loc::clock` (12/24 jam sistem).
- **Kalimat layar kunci yang disetujui (b):**
  - ID (disetujui apa adanya): "Kunci ini pilihanmu sendiri. WhatsApp, Telepon, dan Kontak tetap bisa dibuka."
  - EN (terjemahan, persetujuan mencakup "+ English"): "You chose this lock yourself. WhatsApp, Phone and Contacts can still be opened."
  - Fakta dicek: WhatsApp ada di daftar selalu-boleh core (`settings_view.rs` uji `app_rows_states_and_order`); telepon dan kontak di `RuntimeAllow.phonePkgs`.
- **Kunci katalog baru (`i18n.rs`, ID / EN), semuanya teks fungsional dari tata letak yang disetujui:**

| Kunci | ID | EN |
|---|---|---|
| `SelfChoice` | Kunci ini pilihanmu sendiri. WhatsApp, Telepon, dan Kontak tetap bisa dibuka. | You chose this lock yourself. WhatsApp, Phone and Contacts can still be opened. |
| `ProofOpensAt` | Bisa difoto mulai {} | Photo opens at {} |
| `NextLabel` | Berikutnya | Next |
| `Tomorrow` | besok | tomorrow |
| `LockStartsAt` | Kunci mulai {} · dalam | Lock starts {} · in |
| `PhaseFreeShort` | Bebas | Free |
| `PhaseLockedShort` | Terkunci | Locked |
| `LoadingSchedule` | Memuat jadwal… | Loading the schedule… |
| `CountdownA11y` | {} jam {} menit lagi | {} h {} min left |
| `UzurHelp` | Saat aktif, tidak ada aplikasi yang dikunci. | While on, no app is locked. |
| `PermsComplete` | Lengkap | Complete |
| `PermsNeeded` | Perlu diatur | Needs setup |
| `PermsRequired` / `PermsRecommended` | Wajib / Disarankan | Required / Recommended |
| `AllPermissionsDone` | Semua izin sudah diatur. | All permissions are set. |
| `HistoryEmptyBody` | Riwayat terisi setelah waktu sholat pertama lewat. | History fills in once the first prayer time has passed. |
| `A11ySummary` | Agar aplikasi yang kamu kunci bisa ditutup saat waktu sholat. | So the apps you lock can be closed at prayer time. |
| `PopupSummary` | Agar layar kunci bisa muncul di HP Xiaomi. | So the lock screen can appear on Xiaomi phones. |
| `LocSummary` | Agar jadwal sesuai kota/kabupatenmu. | So the schedule matches your city. |
| `BgSummary` | Agar jadwal ikut berganti saat bepergian. | So the schedule follows you when you travel. |
| `BatterySummary` | Agar kunci tidak berhenti diam-diam. | So the lock does not quietly stop. |
| `ExactSummary` | Agar notifikasi berganti tepat waktu. | So the notification changes on time. |
| `AdminSummary` | Opsional: mempersulit uninstall. | Optional: makes uninstalling harder. |
| `Decrease` / `Increase` | Kurangi / Tambah | Decrease / Increase |

  Notifikasi memakai `NotifBody` yang sudah satu kalimat sebagai ringkasan. Kunci yang diubah teksnya: `LockSubAfter` "masuk {} · {} mnt lalu" / "started {} · {} min ago" (tanda kurung → titik tengah, sesuai tata letak usulan). Semua kunci baru wajib lolos uji `every_key_has_both_languages`.
- **Isi nyata:** tidak ada data contoh di aplikasi. QA memakai emulator + `DebugReceiver` (`jump`) yang sudah ada.

## 10. Rencana aksesibilitas

- **Target:** WCAG 2.2 AA + panduan Android (48 dp, kontras, font 200 %).
- **Ketegangan dan penyelesaian:** (1) label tombol menunggu membawa informasi tetapi tombolnya nonaktif → label `muted-foreground` (5.05:1 / 6.67:1), bukan warna nonaktif. (2) ✓/✕ tidak ada di font → path. (3) Hitung mundur berubah tiap detik → label aksesibilitas per menit. (4) Kuningan untuk "berikutnya" → juga berat 600 + batang + label "berikutnya".
- **Skala teks:** otomatis dari Slint (`14 px × fontScale`, diperbarui saat setelan berubah); semua ukuran `Type.x * 1rem`; satu batas (`display`); tata letak menumpuk pada skala besar; setiap layar bergulir kecuali layar kunci.
- **Kurangi gerak:** Android — Slint sendiri mematikan `animate` saat "Hapus animasi" (`animators_enabled`); tidak ada gerak yang membawa makna, jadi tidak ada yang hilang.
- **Pembaca layar:** setiap komponen buatan sendiri memberi `accessible-role` + label + aksi default. Dukungan TalkBack Slint di Android **belum terverifikasi** (tidak terdokumentasi); diuji di Fase 10 dan dilaporkan apa adanya. Slint 1.19.1 tidak punya peran `heading` dan `live-region`; judul layar memakai peran `text`.
- **Fokus keyboard (desktop, keyboard Android):** cincin `focus-ring` pada semua kontrol; urutan fokus = urutan visual.

## 11. Rencana font (Plus Jakarta Sans)

- **Sumber yang diperiksa (2026-12-01):**
  - Google Fonts `google/fonts` `ofl/plusjakartasans/`: hanya file **variable** `PlusJakartaSans[wght].ttf` (wght 200–800) + `OFL.txt`; `METADATA.pb` menyebut lisensi `OFL`, desainer Tokotype, sumber `tokotype/PlusJakartaSans`.
  - Upstream `tokotype/PlusJakartaSans` (`master`, commit `18d1cd2f7ea10481919d2f05c1f7064b7307fc26`): file statis di `fonts/ttf/`.
- **Pilihan:** **tiga file statis** dari upstream, bukan variable. Alasan: dukungan sumbu variable di jalur teks Slint 1.19.1 (fontique 0.12) tidak terdokumentasi; file statis pasti jalan. Total ±387 KB (variable 176 KB) — selisih ±210 KB diterima demi kepastian.

| Berkas (ke `crates/android-bridge/ui/fonts/`) | Berat | Ukuran | SHA-256 |
|---|---|---|---|
| `PlusJakartaSans-Regular.ttf` | 400 | 128 972 B | `bd6276d4060e3b1ebc45047469e0bb86b08f301ba681cdf1ceb6245ea10478d2` |
| `PlusJakartaSans-Medium.ttf` | 500 | 129 180 B | `c77bab757d7402ec6d9341d5f7ddaafb2474e17026792697ba4624c7dc89caf7` |
| `PlusJakartaSans-SemiBold.ttf` | 600 | 129 288 B | `65dbcedb6596a41c30869729eb31cb57d1f5edfe365684314bba8a1994eaa4cb` |
| `OFL.txt` | — | 4 402 B | sama persis dengan `OFL.txt` di google/fonts (dicek `diff`) |

  URL unduh: `https://raw.githubusercontent.com/tokotype/PlusJakartaSans/18d1cd2f7ea10481919d2f05c1f7064b7307fc26/fonts/ttf/PlusJakartaSans-<Berat>.ttf` dan `…/OFL.txt`.
- **Lisensi (diverifikasi):** `OFL.txt` = SIL Open Font License 1.1, "Copyright 2020 The Plus Jakarta Sans Project Authors (https://github.com/tokotype/PlusJakartaSans)". **Tidak ada Reserved Font Name.** Tabel `name` font juga memuat copyright (ID 0) dan deskripsi lisensi (ID 13). OFL mengizinkan membundel/menanam di perangkat lunak; font tidak boleh dijual sendirian.
- **Kewajiban pemberitahuan OFL:** setiap salinan yang didistribusikan harus membawa pemberitahuan copyright + teks lisensi (berkas teks terpisah, atau metadata yang mudah dilihat pengguna). Rencana: (1) `crates/android-bridge/ui/fonts/OFL.txt` di repo di samping font; (2) salinan yang ikut APK: `apps/android/app/src/main/assets/licenses/PlusJakartaSans-OFL.txt`; (3) font tidak di-subset atau diubah (bila nanti di-subset, itu "Modified Version" — tetap OFL, nama boleh dipakai karena tanpa RFN). Bila kelak ada layar "Tentang", tampilkan atribusinya di sana.
- **Angka:** digit **proporsional bawaan** (Regular: 0 = 732, 1 = 371 per 1000 unit; Medium dan SemiBold serupa). `tnum` ada di GSUB tetapi tidak bisa dinyalakan dari Slint → `DigitBox`.
- **Glyph:** tersedia `·`, `—`, `…`, `−`, `“ ”`, `›`, `○`; **tidak ada** `✓` dan `✕` → path.
- **Nama keluarga:** Regular ID 1 "Plus Jakarta Sans"; Medium/SemiBold ID 1 "Plus Jakarta Sans Medium/SemiBold" dengan ID 16 "Plus Jakarta Sans". fontique 0.12.0 (versi di `Cargo.lock`) memakai ID 16 lebih dulu, jadi ketiganya terdaftar sebagai keluarga "Plus Jakarta Sans" dengan berat 400/500/600. **Cek di Fase 9:** layar uji yang menampilkan ketiga berat berdampingan; bila tidak, cadangan = keluarga ID 1 per berat di token `Type`.
- **Impor:** `import "./fonts/PlusJakartaSans-<Berat>.ttf";` di `theme.slint`; `AppWindow.default-font-family: Type.family`.

## 12. Ikon launcher (disetujui untuk didesain ulang, d)

- **Konsep "Garis hari":** lima titik di satu garis vertikal = lima waktu sholat, persis ciri garis hari di Beranda. Dua titik atas redup (sudah lewat), titik ketiga besar berwarna kuningan dengan batang ke kanan (sholat berikutnya, seperti jarum yang menunjuk waktunya), dua titik bawah krem (nanti). Tanpa bulan sabit atau kubah (sesuai arah: lepas dari klise kategori).
- **Adaptive icon (minSdk 26 → tanpa PNG cadangan):** `res/mipmap-anydpi-v26/ic_launcher.xml` dengan `<background>` hijau `#1D5A45` (token `primary` terang), `<foreground>` vektor 108 dp (semua bentuk di dalam lingkaran aman 66 dp), `<monochrome>` (Android 13+ themed icon) dengan geometri sama satu warna — "berikutnya" dibedakan **bentuk** (titik besar + batang), yang lewat dengan alfa. Manifest: `android:icon="@mipmap/ic_launcher"`; `res/drawable/ic_launcher.xml` lama dihapus. Ikon notifikasi `ic_stat.xml` tidak berubah.
- **Draf vektor (sudah dibuat, belum dipasang):** `docs/design/icon/ic_launcher.xml`, `ic_launcher_background.xml`, `ic_launcher_foreground.xml`, `ic_launcher_monochrome.xml` (lolos `xmllint`). Pratinjau SVG dirender di folder kerja (bukan repo). Draf pertama (lima batang) ditolak sendiri karena terbaca sebagai ikon menu "hamburger".
- **Belum terverifikasi:** keterbacaan di ukuran launcher nyata (48 dp) dan dalam mask bulat/squircle beberapa launcher; cek di emulator Fase 10.

## 13. Plumbing platform (Kotlin → Rust → Slint)

- **Ukuran font sistem:** **sudah ditangani Slint 1.19.1.** Backend Android membaca `Configuration.fontScale` saat mulai (`bind_context`) dan saat berubah (`SlintAndroidJavaHelper.onConfigurationChanged` → `setFontScale`), lalu mengisi ukuran huruf bawaan platform = 14 px × skala. Syaratnya `AppWindow` **tidak** mengisi `default-font-size`. Jadi tidak perlu `Native.setDevice` baru. Usulan menyebut "Kotlin membaca … lalu mengirimkannya"; hasilnya sama untuk pengguna dengan kode lebih sedikit (lihat §15).
- **Tema terang/gelap:** backend membaca `uiMode` (night mask) dan mengisi `Palette.color-scheme`, juga saat berubah. Cukup hapus paksaan gelap di `app.slint`; `Theme.dark` membaca `Palette.color-scheme`.
- **Warna ikon status bar / nav bar:** backend memilih ikon gelap/terang dari luma `Window.background`. Maka `AppWindow.background: Theme.background` (wajib).
- **Kurangi gerak:** backend membaca `ValueAnimator.areAnimatorsEnabled()` dan menonaktifkan `animate`.
- **Pop-up izin Kotlin:** `Shell.prompt` setelah `show()`: `getButton(BUTTON_POSITIVE/NEGATIVE/NEUTRAL).setTextColor(ctx.getColor(R.color.action))`; `R.color.action` dari `values/colors.xml` (`#1D5A45`) dan `values-night/colors.xml` (`#86C9AE`). Dialog tetap tema sistem.
- **Desktop nanti:** platform default font size di winit tidak dijamin; Rust mengisi `default-font-size` = 14 px × skala OS di build desktop saja, dan `Motion.reduce-motion` dari setelan OS.

## 14. Kritik pra-implementasi (references/anti-ai-slop.md §5)

| Cek | Hasil | Catatan |
|---|---|---|
| Arah dinyatakan konkret | ya | §1: dua kalimat inti (tanah krem/hijau-hitam, satu hijau aksi, satu kuningan "berikutnya", satu font, angka raksasa, tanpa bayangan/gradien/simbol). |
| Ciri khas punya alasan | ya | Hitung mundur raksasa (jawaban utama; kotak digit karena batas Slint) dan garis hari (hari sebagai satu garis; riset Pillars). Masing-masing dicek di huruf besar, gelap, isi nyata (§4). |
| Uji tukar (swap test) | lulus, dengan catatan | Ganti logo dengan aplikasi bank: hitung mundur + garis 5 waktu + kuningan "berikutnya" + layar kunci pola jeda + kalimat "pilihanmu sendiri" tidak cocok untuk bank. Catatan: Pengaturan dan Riwayat sendiri lebih generik (daftar baris); identitasnya dibawa oleh Beranda, layar kunci, ikon. Diterima karena layar itu jarang dibuka. |
| Beda dari setiap referensi | ya | Pillars: tanpa navy/bulan sabit/kurva matahari/streak; Muslim Pro/Athan: tanpa dasbor, tab, kubah, kartu; one sec/Opal: pola layar jeda diambil, gradien ungu/kaca tidak; Digital Wellbeing: bahasa faktual diambil, Material polos tidak. Ikon tanpa bulan sabit. |
| Set token dengan peran | ya | warna (19 peran + 4 token keadaan), huruf (7), jarak (6 + margin), radius (5), elevasi (2), ukuran, gerak (3). |
| Kontras lolos di kedua tema | ya | `color-contrast-check.py --tokens docs/design/tokens.json`: 58 pasangan, 0 gagal. |
| Hierarki tahan huruf terbesar | ya, perlu cek render | display dibatasi lebar; baris menumpuk; semua layar bergulir kecuali layar kunci. Layar kunci pada 200 % + teks Indonesia panjang = risiko terbesar → cek pertama di QA. |
| Aturan wadah ditetapkan | ya | §6: hanya blok baris interaktif, spanduk, sel Riwayat. |
| Satu hal + satu aksi utama per layar | ya | §7: Beranda tanpa tombol utama (papan baca), layar kunci 1, Izin 1, lainnya kontrol langsung. Uji picing: Beranda → angka; layar kunci → judul lalu tombol hijau. |
| Keadaan loading, kosong, galat | ya | Beranda (lokasi, memuat, setelah Isya), layar kunci (menunggu, galat foto), Pengaturan (terkunci, galat), Riwayat (kosong, galat), Izin (semua selesai). |
| Konvensi navigasi platform | ya | tumpukan + Back sistem; tanpa gestur sendiri; inset dipakai. |
| Setiap animasi bertujuan + alternatif kurangi gerak | ya | 6 animasi di spesifikasi gerak (I-01–I-05, N-01), semuanya umpan balik, perubahan keadaan, atau orientasi; masing-masing menjadi perubahan seketika di bawah "kurangi gerak"; layar kunci dan angka tanpa animasi. |
| Pola bawaan yang ada sudah dibenarkan | ya | Kartu: hanya blok baris (kelompok kontrol nyata), bukan kartu di mana-mana. Pil: hanya saklar/penanda. Teks di tengah: hanya layar kunci (pernyataan pendek terisolasi). Bayangan, gradien, kaca, emoji, bentuk dekoratif, tombol mengambang: tidak ada. Gaya pustaka bawaan (`fluent`): dihapus. |

**Vonis:** **lulus — siap implementasi**, dengan dua risiko yang harus dibuktikan di render: (1) layar kunci pada huruf 200 % dengan teks Indonesia (trik `vertical-stretch` di luar `ScrollView`), (2) keterbacaan ikon "Garis hari" pada 48 dp. Kelemahan yang diakui: Pengaturan/Riwayat "cukup" tetapi tidak khas; itu disengaja.

## 15. Penyimpangan dari arah yang disetujui

Tidak ada penyimpangan arah (keluarga warna, kepribadian huruf, model navigasi, kategori gerak sama). Penyesuaian implementasi yang hasilnya sama bagi pengguna:

1. **Skala huruf:** tidak lewat Kotlin, karena Slint 1.19.1 sudah membacanya sendiri (§13). Perilaku sama: "Ukuran font" HP berlaku, linear, perlu dicek pada 200 %.
2. **Crossfade layar 150 ms** diimplementasikan sebagai **fade-in layar baru** saja: layar Slint dibuat dengan `if`, sehingga layar lama tidak bisa memudar keluar. Kedua layar berlatar `background` yang sama, jadi tampilannya setara (spesifikasi gerak N-01).
3. **Riwayat:** teks status per sel diganti penanda + legenda sekali di atas (sesuai usulan §7 "keterangan simbol ditaruh sekali di atas").
4. **`disabled-foreground`** dinaikkan untuk keterbacaan (dalam keluarga warna yang sama).
5. **Keadaan "menjelang kunci"** dinyatakan dengan warna/berat baris kunci, tanpa penanda keempat; ambang 10 menit dapat disetel di `config.rs`.
