# Laporan riset desain — Pengingat Sholat

> **Catatan arsip (docs/design):** disalin dari draf Fase 1–2 (2026-12-01). Gambar dan tangkapan layar yang disebut (`refs/`, `i1.png`, `i3.png`, `i4.png`, `s9.png`) ada di folder kerja sesi di luar repo; screenshot toko pihak ketiga sengaja **tidak** disimpan di repo.

- **Proyek:** Pengingat Sholat (Android, Slint 1.19.1; desktop menyusul)
- **Tanggal akses semua sumber:** 2026-12-01
- **Folder bukti:** folder kerja sesi `scratchpad/design/refs/` (di luar repo) (gambar toko aplikasi diunduh untuk dianalisis saja; **jangan dimasukkan ke repo** — hak cipta milik pemiliknya).

## 1. Kemampuan sesi ini

| Kemampuan | Ada | Cara dipakai / yang kurang |
|---|---|---|
| Web search | ya (`WebSearch`) | menemukan halaman toko, artikel, dokumentasi |
| Ambil halaman | ya (`WebFetch`, `curl`) | dokumentasi Android, blog one sec, README font, API iTunes, HTML Google Play |
| Browser interaktif | ya (Obscura headless; Chrome-extension & DevTools juga terdaftar) | Obscura dipakai membuka halaman App Store Pillars; galeri screenshot tidak termuat di browser headless (hanya placeholder) → screenshot diambil lewat API publik iTunes (`screenshotUrls`) dan atribut `<img alt="Screenshot …">` di HTML Google Play |
| Melihat gambar | ya | semua lembar screenshot dilihat langsung |
| Integrasi desain (Figma dll.) | tidak | — |
| Referensi dari pengguna | ya | 4 tangkapan layar HP asli (i3 Home, i4 Settings, i1 pop-up Aksesibilitas, s9 layar kunci) |
| Emulator | `Pixel_API_35` | lihat bagian 8 |

**Keterbatasan:** semua referensi produk diamati dari **screenshot toko aplikasi** (gambar pemasaran yang dikurasi, kadang dikomposit) — bukan dengan memasang aplikasinya. Gerak/animasi tidak teramati. Situs m3.material.io tidak bisa dibaca (halaman JavaScript, hanya judul yang terambil) → panduan Material diambil dari developer.android.com. Mobbin/Dribbble tidak dipakai (perlu login / karya konsep).

## 2. Pertanyaan riset

1. Bagaimana aplikasi sholat yang sudah rilis menyusun layar jadwal: apa yang paling menonjol, bagaimana "sekarang/berikutnya" ditandai?
2. Bagaimana aplikasi pemblokir/kesejahteraan digital merancang **layar intervensi** agar terasa jeda, bukan hukuman?
3. Visual apa yang jadi klise kategori (dan sebaiknya dihindari supaya tidak tampak generik)?
4. Apa kewajiban platform Android untuk inset layar, ukuran huruf, target sentuh, kontras?
5. Font OFL apa yang cocok untuk Indonesia + English + angka besar?

## 3. Referensi

### R1 — Pillars: Prayer Times & Qibla (produk rilis)

- **URL:** https://apps.apple.com/us/app/pillars-prayer-times-qibla/id1559086853 (halaman dibuka via Obscura; deskripsi dibaca); screenshot via `https://itunes.apple.com/lookup?id=1559086853`
- **Tipe:** shipped product (iOS; di halaman toko tidak ada versi Android)
- **Cara diamati:** 6 screenshot toko dilihat (`refs/sheet_1559086853.jpg`); teks deskripsi dibaca.
- **Visual:** latar navy gelap rata, sudut membulat besar pada kartu daftar, sedikit garis; widget bertema "kurva matahari" (busur posisi matahari sepanjang hari dengan titik "sekarang").
- **Tipografi:** sans geometris tebal untuk judul; angka waktu besar ("Asr 4:40", "12:46") — waktu adalah bintang layar.
- **Warna:** navy + satu aksen jingga/salmon (bulan sabit, tanggal Hijriah); baris sholat aktif disorot putih penuh dengan teks hitam (pembalikan warna).
- **Tata letak:** daftar 5 sholat vertikal (+ Sunrise), baris aktif diperbesar; tracker centang per sholat; strip tujuh hari berbentuk cincin progres.
- **Interaksi:** tidak teramati (gambar diam). Deskripsi: "No Ads", "Privacy-Focussed", tombol "Menstruation (pause)" agar streak tidak putus.
- **Yang dipelajari:** (a) satu baris "sekarang" yang jelas beda berat (inversi), sisanya tenang; (b) **posisi hari** divisualkan sebagai satu garis waktu — satu ide grafis yang punya arti; (c) fitur jeda haid diberi nama lugas → sejajar dengan "Mode uzur" kita.
- **Jangan ditiru:** bulan sabit + navy (klise kategori, dan identitas Pillars); kurva matahari persis mereka; streak/gamifikasi (bertentangan dengan nada "jujur pada diri sendiri", dan spec tidak memintanya).

### R2 — Muslim Pro (produk rilis, ±131 jt unduhan Android menurut katalog pihak ketiga)

- **URL:** https://apps.apple.com/us/app/muslim-pro-quran-athan/id388389451; screenshot via iTunes lookup `id=388389451`
- **Tipe:** shipped product (Android & iOS)
- **Cara diamati:** 6 screenshot toko dilihat (`refs/sheet_388389451.jpg`); keluhan iklan dari hasil pencarian (ulasan App Store, dikutip ringkasan pencarian — bukan dibaca langsung).
- **Visual:** latar hijau-teal pekat, kartu bulat bertumpuk, ikon cuaca/matahari kecil per sholat, banyak dekorasi (gelembung pink, foto).
- **Tipografi:** sans netral; angka jam besar di kartu "Now Ashar 15.17"; cincin "2/5 prayed".
- **Warna:** hijau Islami + putih; status "sudah sholat" = centang hijau terisi; jadwal dan riwayat bercampur di satu daftar.
- **Tata letak:** dashboard: kartu "sekarang" + cincin progres → daftar 5 sholat dengan ikon notifikasi per baris → tab bar 5 menu (Today, Prayers, Quran, Videos, Ummah).
- **Yang dipelajari:** di Indonesia pengguna sudah terbiasa: **"Subuh/Dzuhur/Ashar/Maghrib/Isya" + jam dengan titik ("15.17")**, centang per sholat, "Maghrib in 2h 26m". Konvensi ini layak dihormati (nama & urutan).
- **Jangan ditiru:** kepadatan fitur dan dekorasi; hijau+putih ala "aplikasi Islami generik"; tab bar 5 menu (aplikasi kita hanya punya 4 layar dan satu tugas utama). Iklan — tidak relevan, tapi jadi pengingat: ketenangan adalah nilai jual.

### R3 — Athan by IslamicFinder (produk rilis, Android)

- **URL:** https://play.google.com/store/apps/details?id=com.athan
- **Tipe:** shipped product (Android)
- **Cara diamati:** HTML halaman Google Play diambil dengan `curl`; 6 screenshot dari `<img alt="Screenshot …">` dilihat (`refs/sheet_com.athan.jpg`).
- **Visual:** latar krem/abu terang dengan siluet kubah masjid; kartu putih; label "Now"/"Next" berupa pil kuning; daftar sholat dengan ikon speaker per baris.
- **Tipografi:** serif tebal untuk nama sholat ("Fajr", "Sunrise") + angka jam; sans untuk sisanya — kombinasi serif+sans membuat jadwal terasa "dokumen".
- **Warna:** terang, aksen hijau + kuning.
- **Yang dipelajari:** **pasangan "Sekarang / Berikutnya"** berdampingan menjawab dua pertanyaan sekaligus; tema terang untuk siang hari juga lazim di kategori ini (tidak semua gelap).
- **Jangan ditiru:** siluet masjid/kubah (klise kategori), video/fitur sosial, kartu bertumpuk.

### R4 — one sec | screen time + focus (produk rilis, iOS/Android/desktop)

- **URL:** https://apps.apple.com/us/app/one-sec-screen-time-focus/id1532875441; blog: https://one-sec.app/blog/friction-will-change-your-behavior/
- **Tipe:** shipped product + tulisan pengembang
- **Cara diamati:** 6 screenshot toko dilihat (`refs/sheet_1532875441.jpg`); blog diambil (WebFetch).
- **Visual layar intervensi:** layar penuh, satu pertanyaan besar di tengah ("Do you still need Instagram?"), satu ilustrasi kecil (jam pasir), satu tombol pil "Close", tautan teks sekunder di bawah. Varian: angka besar "17 — Attempts to open Instagram"; tombol bawah "I don't want to open Instagram".
- **Prinsip dari blog (dikutip):** *"The goal is to introduce just enough resistance to pause — and maybe change direction if you want to."* Gesekan kecil yang membuat keputusan jadi sadar, bukan dinding.
- **Yang dipelajari:** layar intervensi = **satu kalimat, satu aksi utama, satu jalan alternatif**; nada bertanya/mengajak, bukan menghukum; jumlah/fakta pribadi sebagai cermin.
- **Jangan ditiru:** gradien merah-ungu dan emoji-ikon mereka; ungu/indigo = gaya one sec; "mini game"/latihan napas (aplikasi kita meminta sholat, bukan napas).

### R5 — Opal: Screen Time Control (produk rilis, iOS; Apple Design Award 2025 Social Impact menurut screenshot toko)

- **URL:** https://apps.apple.com/us/app/opal-screen-time-control/id1497465230
- **Tipe:** shipped product
- **Cara diamati:** 6 screenshot toko dilihat (`refs/sheet_1497465230.jpg`).
- **Visual:** gelap, foto/3D batu permata, kaca buram; layar blokir: ikon aplikasi di tengah, "Instagram is Blocked by Opal", kalimat **"You set this rule yesterday. Past you was right."**
- **Tipografi:** sans tipis-tebal kontras; angka besar ("1h 23m", timer "29:59" gaya LCD).
- **Yang dipelajari:** layar blokir yang **mengingatkan bahwa aturan ini pilihan pengguna sendiri** — persis maksud spec (§1 "validator sebenarnya adalah pengguna sendiri"). Angka besar tunggal sebagai pusat layar.
- **Jangan ditiru:** estetika premium kaca/3D (berat untuk Slint, kontras rendah, tidak cocok dengan nada ibadah); skor/insight.

### R6 — ScreenZen (produk rilis)

- **URL:** https://apps.apple.com/us/app/screenzen-screen-time-control/id1541027222
- **Tipe:** shipped product
- **Cara diamati:** 6 screenshot toko dilihat (`refs/sheet_1541027222.jpg`).
- **Visual:** indigo gelap, layar jeda "Why am I checking?" + "Instagram 3/3 left" + tombol "Open (in 30s)" dan "Close".
- **Yang dipelajari:** tombol utama boleh menyebut **akibatnya** ("Open (in 30s)") — status jelas di label tombol. Untuk kita: tombol foto yang belum aktif bisa menyebut kapan aktif ("Foto bisa diambil 11:52").
- **Jangan ditiru:** indigo + pil-pil + timer tunggu buatan (kunci kita bergantung waktu sholat, bukan detik buatan).

### R7 — Digital Wellbeing (Google, produk rilis, Android)

- **URL:** https://play.google.com/store/apps/details?id=com.google.android.apps.wellbeing; Android Police (2020) https://www.androidpolice.com/2020/07/27/digital-wellbeing-switches-apps-to-grayscale-before-they-time-out/
- **Tipe:** shipped product (bagian dari Android)
- **Cara diamati:** 6 screenshot Play dilihat (`refs/sheet_com.google.android.apps.wellbeing.jpg`); artikel hanya lewat ringkasan pencarian (tidak dibuka penuh).
- **Visual:** dialog sistem "App paused — Your YouTube timer ran out. It'll start again tomorrow." dengan ikon jam pasir; Bedtime mode dengan jam besar "11:00 PM — 7:00 AM".
- **Yang dipelajari:** bahasa **faktual dan singkat**: apa yang terjadi + kapan berakhir. Pengguna Android sudah mengenal pola "aplikasi dijeda" → layar kunci kita boleh terasa seperti bagian sistem yang tenang, bukan alarm.
- **Jangan ditiru:** komponen Material polos tanpa identitas.

## 4. Perbandingan

| | Pillars | Muslim Pro | Athan | one sec | Opal | Digital Wellbeing |
|---|---|---|---|---|---|---|
| Tipe | rilis | rilis | rilis | rilis | rilis | rilis (sistem) |
| Navigasi | tab bawah | tab bawah 5 | tab bawah | layar tunggal intervensi | tab | daftar pengaturan |
| Kepadatan | lapang | padat | sedang | sangat lapang | lapang | sedang |
| Warna | navy + 1 aksen jingga | hijau-teal + putih | krem terang + hijau/kuning | gelap + gradien | gelap + kaca | Material |
| Huruf | sans geometris, angka besar | sans netral | serif nama sholat + sans | sans tebal besar | sans, angka besar | Roboto |
| Ide terkuat | garis waktu matahari, baris aktif dibalik | konvensi nama/jam Indonesia | Sekarang/Berikutnya berdampingan | satu pertanyaan + satu aksi | "aturan ini pilihanmu" | bahasa faktual + kapan berakhir |
| Kelemahan | klise bulan sabit | ramai, iklan | klise kubah, ramai | gaya terlalu khas | berat, kontras rendah | tanpa identitas |

## 5. Panduan platform

| Topik | Sumber | Inti |
|---|---|---|
| Edge-to-edge | https://developer.android.com/develop/ui/views/layout/edge-to-edge | Target SDK 35 di Android 15+: "your app is displayed edge-to-edge"; konten yang bisa diketuk harus diberi padding inset system bar + cutout. Proyek sudah memakai `safe-area-insets` di `app.slint`. |
| Ukuran huruf | https://developer.android.com/about/versions/14/features#non-linear-font-scaling | Android 14: skala huruf sampai **200%**, non-linear (huruf besar naik lebih sedikit). Slint tidak terdokumentasi mengikuti ini → harus diteruskan manual. |
| Target sentuh & kontras | https://developer.android.com/guide/topics/ui/accessibility/apps | "touch target size, of at least 48dp×48dp"; teks <18sp kontras ≥4.5:1, lainnya ≥3:1. |
| Slint | `frameworks/slint-rust.md` (diverifikasi vs dok 1.19) + https://docs.slint.dev/latest/docs/slint/reference/elements/text.md | Properti `Text`: tidak ada fitur OpenType (angka tabular tidak bisa dinyalakan); ada `letter-spacing`, `line-height-factor`, `max-lines`, `stroke`. Font dibundel dengan `import "./x.ttf"`. Reduced motion otomatis di Android. |

## 6. Font (lisensi diperiksa lewat GitHub API)

| Font | Lisensi | Catatan |
|---|---|---|
| Plus Jakarta Sans — https://github.com/tokotype/PlusJakartaSans | OFL-1.1 | Dirancang Gumpita Rahayu (Tokotype, Indonesia) untuk identitas "+Jakarta City of Collaboration" 2020. Geometris, x-height agak tinggi. Latin lengkap → Indonesia & English aman. Angka tabular bawaan: **belum diverifikasi**. |
| Atkinson Hyperlegible Next — https://github.com/googlefonts/atkinson-hyperlegible-next | OFL-1.1 | Dibuat untuk keterbacaan (low vision); huruf mirip (I/l/1, 0/O) dibedakan. |
| Literata — https://github.com/googlefonts/literata | OFL-1.1 | Serif untuk bacaan panjang; angka serif yang tenang. |
| Fraunces — https://github.com/undercasetype/Fraunces | OFL-1.1 | Serif "soft" ekspresif; cocok untuk judul besar saja. |

Aksara Arab **tidak dipakai** di usulan mana pun (nama sholat ditulis Latin, sesuai aplikasi sekarang). Bila nanti ingin tulisan Arab, perlu font tambahan (mis. keluarga Noto Naskh Arabic, OFL) dan uji shaping di Slint.

## 7. Sintesis

- **Konvensi yang dihormati:** urutan & ejaan Subuh–Dzuhur–Ashar–Maghrib–Isya; satu baris "berikutnya" yang beda berat; jam besar; hitung mundur "dalam …"; Back Android; dialog sistem untuk izin.
- **Peluang:** kategori aplikasi sholat ramai (iklan, video, kubah, bulan sabit, hijau-putih). Aplikasi ini satu tugas → bisa **paling tenang dan paling jujur** di kategorinya. Kategori pemblokir punya layar intervensi yang bagus tapi bergaya startup Barat (gradien ungu, kaca) — belum ada yang terasa seperti ibadah.
- **Prinsip yang diambil:**
  1. *Satu pertanyaan, satu jawaban per layar* — Home menjawab "berapa lama lagi", layar kunci menjawab "apa yang harus saya lakukan sekarang" (R4, R7).
  2. *Waktu adalah isi utama* — angka besar, sisanya tunduk (R1, R2, R5).
  3. *Aturan ini milikmu* — bahasa layar kunci mengingatkan pilihan sendiri, faktual, tanpa menghakimi (R5, R7, spec §1).
  4. *Status tidak hanya warna* — riwayat memakai label/ikon + warna (R2 centang; pedoman aksesibilitas).
  5. *Hari sebagai garis* — posisi "sekarang" di antara 5 waktu sebagai satu elemen grafis bermakna (R1, tanpa meniru kurva mereka).
- **Dihindari:** bulan sabit, kubah, siluet masjid, gradien ungu/indigo, kaca buram, streak/skor, tab bar, kartu bertumpuk di semua tempat, emoji sebagai ikon (spec memakai 🕌/📷 di sketsa — usul diganti ikon garis atau tanpa ikon).

## 8. Bukti kondisi sekarang

- HP asli (dari pengguna): `scratchpad/i3.png` (Home, EN), `i4.png` (Settings, EN), `i1.png` (pop-up Aksesibilitas, EN), `s9.png` (layar kunci, ID).
- Emulator `Pixel_API_35` (Android 15, 1080×2280), APK debug `app-arm64-v8a-debug.apk` yang sudah ada (layout `.slint` sama dengan HEAD), data aplikasi lama di emulator: `refs/current-02.png` (Home, EN, lokasi emulator US), `refs/current-03-history.png`, `refs/current-04-permissions.png`, `refs/current-05-afterjump.png` (layar kunci lewat `DebugReceiver --es jump proof`, lalu `jump reset`). Ringkasan: `refs/sheet_current.jpg`. Emulator dimatikan setelahnya. Booting pertama macet (adb "offline" ±15 menit) → cold boot ulang dengan `-no-snapshot`, berhasil.
- Temuan tambahan dari emulator: **Riwayat** = kotak abu kosong 5×N tanpa ikon status; status hanya teks kecil ("Not yet", "On time", "—"); Dzuhur "On time" tanpa gambar mini (kotak kosong) — tak bisa dibedakan dari "Not yet" sekilas. **Izin** = dinding teks; status "Done" hijau kecil di kanan; tiap langkah sama berat. **Ikon launcher** sekarang bulan sabit krem di kotak hijau tua (dilihat di layar utama emulator, `refs/current-01.png`).

## 9. Pertanyaan terbuka

1. Ada aplikasi (sholat atau bukan) yang Anda sukai tampilannya? Itu referensi terbaik.
2. Hijau tua yang sekarang: pertahankan, atau bebas?
