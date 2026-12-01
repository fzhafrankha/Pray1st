# Spesifikasi gerak — Pengingat Sholat ("Waktu Tenang")

- **Proyek:** Pengingat Sholat (Slint 1.19.1, Android; desktop menyusul)
- **Tanggal:** 2026-12-01
- **Sifat gerak (dari arah yang disetujui):** singkat dan tenang; tidak ada yang memantul. Respons tekan 80 ms masuk / 160 ms keluar. Pindah layar: pudar 150 ms. Layar kunci muncul **tanpa animasi**. Angka hitung mundur **tidak** dianimasikan.

Animasi yang tidak ada di dokumen ini tidak dibuat. Tidak ada kategori gerak baru di luar persetujuan (umpan balik tekan, pindah layar).

## 1. Token

Di `theme.slint` → `global Motion` (lihat `design-tokens.md` §8.2).

### Durasi

| Token | Nilai | Dipakai |
|---|---|---|
| `instant` | 80 ms | masuk ke keadaan tekan |
| `fast` | 160 ms | keluar dari keadaan tekan; saklar; segmen; centang |
| `fade` | 150 ms | layar baru muncul |

- **Aturan keluar:** keluar dari tekan lebih panjang (160) daripada masuk (80) agar sentuhan terasa langsung dan pelepasan terasa tenang. Ini kebalikan aturan "keluar ⅔ masuk" untuk elemen yang meninggalkan layar; di sini tidak ada elemen yang keluar dari layar.

### Easing

| Token | Kurva | Dipakai |
|---|---|---|
| `decelerate` | `ease-out` (Slint) = `cubic-bezier(0, 0, 0.58, 1)` | lepas tekan, kenop saklar bergerak |
| `linear` | `linear` | opasitas dan warna: masuk tekan, pudar layar |

`standard` dan `accelerate` tidak dipakai (tidak ada elemen yang bergerak melintasi atau meninggalkan layar).

### Pegas

| Token | Maksud | Slint |
|---|---|---|
| `spring-snappy` | tidak dipakai | — |
| `spring-smooth` | tidak dipakai | — |
| `spring-bouncy` | **tidak dipakai di produk ini** (arah: tidak ada yang memantul) | — |

### Jeda dan stagger

Tidak ada. Daftar (garis hari, Riwayat, aplikasi) muncul sekaligus.

## 2. Animasi

### 2.1 Interaksi

| ID | Elemen dan pemicu | Tujuan | Properti | Durasi | Easing | Interupsi | Kurangi gerak | Haptik |
|---|---|---|---|---|---|---|---|---|
| I-01 | `Button` (primary/secondary), `Segmented`, tombol `Stepper`, `ListRow` yang bisa diketuk, `Banner` yang bisa diketuk, `CheckRow` — tekan | umpan balik | `background` ke token `*-pressed` | `instant` masuk | `linear` | `states` Slint: keluar dari keadaan kapan saja; animasi `out` mulai dari warna saat itu | Android: Slint mematikan `animate` → warna berganti seketika (umpan balik tetap ada) | tidak |
| I-02 | sama — lepas | umpan balik | `background` kembali | `fast` keluar | `decelerate` | sama | seketika | tidak |
| I-03 | `Switch` — ketuk | perubahan keadaan | posisi `x` kenop, ukuran kenop (16 ↔ 24 px), warna jalur, opasitas centang | `fast` | `decelerate` (posisi/ukuran), `linear` (warna) | blok `animate` properti: ketukan cepat dua kali berbalik dari posisi saat itu | posisi dan warna berganti seketika; keadaan akhir jelas tanpa animasi | tidak |
| I-04 | `Segmented`, `CheckRow` — pilihan berubah | perubahan keadaan | warna isi, opasitas centang 0 ↔ 1 | `fast` | `linear` | berbalik dari nilai saat itu | seketika | tidak |
| I-05 | Hover (desktop nanti) | umpan balik | `background` ke `*-hover` | `instant` | `linear` | sama | seketika | — |

Aksi selalu terjadi saat **dilepas** (`TouchArea.clicked`); I-01 hanya umpan balik visual saat ditekan.

### 2.2 Navigasi

| ID | Transisi | Tujuan | Deskripsi | Durasi | Interupsi (Back) | Kurangi gerak |
|---|---|---|---|---|---|---|
| N-01 | Beranda ↔ Riwayat / Pengaturan / Izin (dua arah) | orientasi | Layar yang baru dibuat memudar masuk: `opacity` 0 → 1. Layar lama hilang seketika karena dibangun dengan `if` (lihat catatan). Kedua layar berlatar `background` yang sama, jadi terlihat seperti pudar silang singkat. Tanpa geser. | `fade`, `linear` | Back saat pudar: layar tujuan langsung dibuat dan memudar dari 0; tidak ada antrean | Android: seketika |
| N-02 | Layar apa pun → **layar kunci** | hierarki | **Tanpa animasi.** Muncul seketika, tegas, sama setiap kali. | 0 | — | sama |
| N-03 | Layar kunci → Beranda (setelah bukti diterima) | — | Seketika (kunci selesai adalah peristiwa, bukan navigasi pengguna). | 0 | — | sama |

- **Pop-up izin** adalah `AlertDialog` Android: animasinya milik sistem.
- **Implementasi N-01:** pembungkus layar `opacity: 0` lalu di `init` diset ke 1 dengan `animate opacity { duration: Motion.fade; easing: linear; }`. **Harus dicek di Fase 9** bahwa Slint menganimasikan perubahan di `init` (bila tidak: properti `shown` diset dari timer 0 ms). Tidak berlaku untuk `LockScreen`.

### 2.3 Isi

| ID | Elemen dan pemicu | Tujuan | Keputusan |
|---|---|---|---|
| C-01 | Angka hitung mundur berganti tiap detik | perubahan keadaan | **Tidak dianimasikan** (disetujui). `DigitBox` mencegah goyang; angka cukup berganti. |
| C-02 | Garis hari: baris "berikutnya" berpindah setelah waktu sholat lewat | perubahan keadaan | **Tidak dianimasikan.** Terjadi 5 kali sehari, saat pengguna biasanya tidak melihat. |
| C-03 | Pesan foto di layar kunci muncul | perubahan keadaan | Tidak dianimasikan; teks dan ikon muncul seketika di bawah tombol. |
| C-04 | Spanduk izin muncul/hilang | perubahan keadaan | Tidak dianimasikan (berubah setelah kembali dari Pengaturan sistem, bukan di depan mata). |
| C-05 | Indikator memuat | progres | Tidak ada indikator berputar ("Memuat jadwal…" berupa teks statis). |

### 2.4 Lanjutan

Tidak ada (tanpa paralaks, morph, elemen bersama, pegas).

## 3. Kurangi gerak

- **Android:** backend Slint 1.19.1 membaca `ValueAnimator.areAnimatorsEnabled()` saat mulai dan saat jendela mendapat fokus, lalu menyetel `MotionPreference::Reduced`; semua blok `animate` lalu berlaku seperti `enabled: false`. Tidak perlu kode aplikasi.
- **Desktop nanti / iOS:** `Motion.reduce-motion` diisi Rust dari setelan OS; setiap `animate` menulis `enabled: !Motion.reduce-motion;` (aman juga di Android).
- **Aturan global:** semua gerak di sini hanya warna/opasitas/posisi kecil; di bawah "kurangi gerak" semuanya menjadi perubahan seketika, dan keadaan akhir tetap terlihat jelas (warna tekan, posisi kenop, centang).
- **Gerak otomatis atau berulang:** tidak ada. Satu-satunya hal yang berubah sendiri adalah angka hitung mundur (berganti per detik, bukan animasi, tidak berkedip; WCAG 2.2.2 tidak berlaku untuk informasi waktu nyata yang esensial). Tidak ada yang berkedip > 3 kali per detik.

## 4. Haptik

Tidak ada. Slint tidak menyediakan haptik, dan arah tidak memintanya. Bila nanti diinginkan (mis. saat saklar berubah), itu kategori baru dan perlu persetujuan.

## 5. Anggaran performa

- **Target:** 60 fps di HP Android murah–menengah (contoh nyata pengguna: Xiaomi/HyperOS), build release; emulator `Pixel_API_35` hanya bukti parsial.
- **Properti yang dianimasikan:** warna latar, opasitas, posisi `x` dan lebar/tinggi kenop saklar (elemen 24 px; murah). Tidak ada blur, bayangan, lapisan tembus pandang besar.
- **Risiko:** pudar layar (N-01) menganimasikan opasitas seluruh pohon layar; pada renderer GPU (Skia/FemtoVG) ini murah, dicek di Fase 10.

## 6. Catatan implementasi

- **Lokasi token:** `crates/android-bridge/ui/theme.slint` → `global Motion { instant, fast, fade, reduce-motion }`.
- **Pustaka:** tidak ada yang baru; hanya `animate` dan `states` bawaan Slint.
- **Pola Slint (keadaan tekan):**

  ```slint
  states [
      pressed when touch.pressed && root.enabled: {
          background: root.kind == ButtonKind.primary ? Theme.primary-pressed : Theme.surface-pressed;
          in  { animate background { duration: Motion.instant; easing: linear; enabled: !Motion.reduce-motion; } }
          out { animate background { duration: Motion.fast; easing: ease-out; enabled: !Motion.reduce-motion; } }
      }
  ]
  ```

  Properti yang sudah punya blok `animate` sendiri tidak boleh juga muncul di transisi (aturan Slint).
- **Penyimpangan dari transisi bawaan platform:** Android memakai geser/predictive back untuk Activity; aplikasi ini satu jendela Slint, jadi tidak ada transisi sistem antar-layar. Pudar 150 ms dipilih (disetujui) karena tidak menyiratkan arah hierarki yang dalam.

## 7. Verifikasi

Diisi di Fase 10 (2026-12-01, emulator `Pixel_API_35`; rincian di `design-qa.md`).

| ID | Diverifikasi di | Hasil | Kelas bukti |
|---|---|---|---|
| I-01–I-05 | — | dibangun; tidak dilihat dengan animasi menyala | belum diverifikasi |
| N-01 | — | dibangun (`init` + `animate opacity`); apakah beranimasi belum dilihat | belum diverifikasi |
| N-02, N-03 | emulator | layar kunci dan kembali ke Beranda muncul seketika | render |
| Kurangi gerak (Android "Hapus animasi") | emulator, semua layar | keadaan akhir (warna tekan, posisi kenop, centang) jelas tanpa animasi | render |
