# PRD: YuList, To-Do Harian hingga Bulanan

| | |
|---|---|
| Status | **Disetujui 27 Desember 2026**, diperbarui dengan F11 sampai F15 dan gaya visual baru untuk v0.2.0 |
| Tanggal | 27 Desember 2026 |
| Platform | Windows 11 (64-bit) |
| Repo | https://github.com/N4yun4/YuList |
| Dasar | [Riset dan analisa](01-riset-dan-analisa.md) |

Nama aplikasi mengikuti nama repo. Bagian bertanda **[usulan]** adalah rincian yang diisi saat menulis PRD, bukan permintaan langsung.

## 1. Latar dan tujuan

Kamu meminta aplikasi to-do desktop berbasis Rust yang ringan, modern, dan minimalis, untuk mengatur tugas dari harian sampai bulanan.

**Masalah yang diselesaikan [usulan]:** rencana bulanan dan daftar harian biasanya terpisah. Target bulan ini terlupakan karena tidak pernah turun menjadi tugas hari ini.

**Tujuan:**

1. Melihat dan mengatur tugas per hari, minggu, dan bulan di satu aplikasi.
2. Menurunkan target bulan ke minggu, lalu ke hari, dengan satu gerakan.
3. Terbuka seketika dan hampir tidak terasa di memori.
4. Menunjukkan ringkasan hari, minggu, dan bulan dalam sekali lihat.
5. Bisa dipakai siapa pun yang mengunduhnya dari GitHub, dalam bahasa mereka.

**Aplikasi ini gagal jika:** terasa berat, butuh lebih dari beberapa detik untuk mencatat satu tugas, atau membuat pengguna merasa dihukum oleh tugas yang terlewat.

## 2. Pengguna [usulan]

Satu orang di satu laptop Windows, misalnya mahasiswa dengan kuliah, tugas, dan proyek pribadi. Tanpa akun dan tanpa internet.

Pengguna kedua adalah orang dari negara mana pun yang mengunduh exe dari GitHub. Mereka tidak punya Rust, dan mungkin tidak bisa berbahasa Indonesia atau Inggris.

## 3. Konsep inti

Setiap tugas menempel ke satu **periode**:

| Periode | Contoh | Muncul di |
|---|---|---|
| Hari | "Kumpulkan laporan", 28 Desember | Hari, Minggu, Bulan |
| Minggu | "Baca 2 jurnal", minggu ini | Kartu "Minggu ini" di Minggu |
| Bulan | "Selesaikan bab 3", Januari | Panel samping Bulan |

Tugas bulan bisa **diturunkan** ke minggu atau hari dengan drag atau menu. Tugas itu berpindah, bukan disalin, sehingga tidak ada data ganda. Tugas juga bisa dinaikkan kembali lewat menu. Asal periodenya tetap tersimpan dan tampil sebagai keterangan kecil, misalnya "dari target Januari".

## 4. Fitur

### Wajib ada di versi 1.0

**F1. Kelola tugas**
- Tambah, ubah, tandai selesai, hapus, dan urutkan dengan drag.
- Isi tugas: judul (wajib, maksimal 200 karakter), catatan (opsional), tanda penting, periode.
- Kolom di atas setiap halaman menambah tugas hanya dari judulnya. Tombol + membuka formulir lengkap: Hari ini, Besok, Minggu ini, Bulan ini, atau tanggal lain, tanda penting, dan catatan. Tugas yang masuk ke halaman lain dikonfirmasi dengan "Ditambahkan ke …" dan tombol Urungkan.
- Tugas selesai tetap di tempatnya dengan teks redup dan bisa dibatalkan.
- Hapus menampilkan "Tugas dihapus · Urungkan" selama 6 detik.
- Urungkan berlaku untuk satu aksi terakhir, termasuk "Pindahkan semua" yang dihitung sebagai satu aksi.

**F2. Tampilan Hari**
- Daftar tugas satu tanggal, dengan jumlah selesai, misalnya "3 dari 5".
- Pindah hari dengan panah. Tombol "Hari ini" muncul saat melihat tanggal lain.

**F3. Tampilan Minggu**
- Tujuh kartu hari, dimulai dari hari pertama pekan (lihat F12), ditambah kartu "Minggu ini" untuk target tanpa hari. Dua baris berisi empat kartu, atau satu baris berisi delapan bila jendela cukup lebar.
- Drag tugas antar kartu untuk mengganti hari. Tombol `+` pada kartu mengarahkan kolom tambah tugas ke hari itu.

**F4. Tampilan Bulan**
- Kisi kalender, ditambah panel "Bulan ini" untuk target bulanan.
- Setiap sel menampilkan maksimal 3 tugas, lalu "+n lagi". Klik tanggal membuka tampilan Hari.
- Drag target ke tanggal untuk menurunkannya.
- Urutan di dalam sel: tugas penting, tugas biasa, lalu tugas berulang.

**F16. Target di Hari dan Minggu**
- Target minggu dan bulan juga tampil di tampilan Hari, dan target bulan di kartu "Minggu ini". Semuanya bisa dicentang di sana.
- Target biasa dicentang sekali. Setelah selesai, ia hanya tampil di hari ia diselesaikan. Ia tidak ikut dihitung di angka hari.
- Target dengan sakelar "Setiap hari" punya centang sendiri per tanggal, ikut dihitung di angka hari, dan menampilkan jumlah hari yang sudah dijalankan, misalnya "5/31". Di Minggu ia tampil di setiap kartu hari.
- Target "Setiap hari" bisa dibatasi ke tanggal tertentu, misalnya 1–19. Tanggal dipilih di kalender yang sama dengan kalender untuk memindah tugas: seret untuk beberapa tanggal, klik untuk menambah atau mengeluarkan satu. Tugas satu hari yang diseret ke beberapa tanggal menjadi target bulan (atau minggu) itu. Ia hanya tampil dan dihitung di tanggal itu, misalnya "5/19". Tanpa pilihan, ia berlaku untuk semua hari.
- Di hari, target tidak bisa diurutkan. Urutannya mengikuti halaman asalnya.
- Sel kalender di tampilan Bulan hanya memuat tugas hari itu, tanpa target.

**F5. Tugas berulang**
- Pola: setiap hari, hari tertentu dalam seminggu, atau tanggal tertentu setiap bulan. Tanggal akhir opsional.
- Tanggal 29 sampai 31 jatuh ke hari terakhir pada bulan yang lebih pendek.
- Mengubah atau menghapus menawarkan "Hanya ini" atau "Ini dan seterusnya".
- Kejadian yang terlewat tidak menumpuk ke hari berikutnya.
- Satu kejadian boleh dipindah ke hari lain, tetapi tidak ke minggu atau bulan.

**F6. Tugas belum selesai**
- Tugas biasa yang periodenya sudah lewat tampil di bagian "Belum selesai" pada tampilan yang sesuai: Hari, panel Minggu, atau panel Bulan.
- Bagian ini hanya tampil pada periode yang sedang berjalan.
- Aksi per tugas: ke periode ini, ke periode berikutnya, pilih tanggal, atau hapus. Ada satu tombol "Pindahkan semua ke sini".
- Aplikasi tidak pernah mengubah tanggal sendiri. Warna yang dipakai kuning redup, bukan merah.

**F7. Penyimpanan**
- Setiap perubahan langsung tersimpan. Tidak ada tombol "Simpan".
- Cadangan otomatis sekali sehari, disimpan 7 terakhir.
- Ekspor dan impor JSON. Impor mengganti semua data setelah konfirmasi dan membuat cadangan dulu.

**F8. Tampilan aplikasi**
- Tema terang, gelap, atau ikut sistem.
- Jendela tanpa bingkai Windows. Tombol kecilkan, besarkan, dan tutup digambar sendiri. Jendela digeser lewat bagian atasnya, dan klik dua kali di sana membesarkannya.
- Posisi dan ukuran jendela diingat. Hanya satu jendela yang bisa berjalan.
- Layar "Tentang" memuat versi dan widget `AboutSlint` (syarat lisensi).

**F11. Ringkasan harian, mingguan, dan bulanan**
- Halaman tersendiri di sidebar, dengan pilihan Hari / Minggu / Bulan dan panah periode.
- **Hari:** jumlah selesai dari total, bilah kemajuan, daftar selesai, dan daftar yang masih terbuka.
- **Minggu:** jumlah selesai dari total, satu batang per hari, target minggu, dan hari paling produktif.
- **Bulan:** jumlah selesai dari total, kisi kalender dengan warna makin pekat sesuai jumlah selesai, target bulan, dan perbandingan dengan bulan lalu.
- **Cara menghitung:** tugas dihitung pada periode tempat ia menempel, bukan pada waktu dicentang. Kejadian berulang ikut dihitung, tugas terhapus tidak. Angkanya selalu sama dengan "3 dari 5" di tampilan Hari.
- Target minggu dan target bulan dihitung terpisah dari tugas harian.
- Tidak ada streak, skor, atau kalimat yang menyalahkan. Periode kosong menampilkan "Belum ada tugas di periode ini".
- Klik batang atau tanggal membuka tampilan Hari tersebut.

**F12. Banyak bahasa**
- Bahasa di 1.0: Indonesia, Inggris, Spanyol, Portugis (Brasil), Prancis, Jerman, Rusia, Jepang, Korea, dan Mandarin (sederhana).
- Saat pertama dibuka mengikuti bahasa Windows. Jika tidak tersedia, memakai Inggris. Bisa diganti di Setelan tanpa membuka ulang aplikasi.
- Nama hari, nama bulan, dan format tanggal mengikuti bahasa yang dipilih.
- Hari pertama pekan mengikuti wilayah Windows dan bisa diubah ke Senin, Minggu, atau Sabtu.
- Teks tidak boleh terpotong pada bahasa yang kalimatnya panjang, seperti Jerman dan Rusia.
- Terjemahan disimpan sebagai berkas `.po`, sehingga orang lain bisa memperbaiki atau menambah bahasa lewat pull request.
- Selain Indonesia dan Inggris, terjemahan awal dibuat oleh AI dan ditandai "perlu ditinjau penutur asli" di README.
- Arab, Ibrani, dan bahasa kanan-ke-kiri lain ditunda karena seluruh tata letak harus dicerminkan.

**F13. Distribusi lewat GitHub**
- Setiap versi dirilis di GitHub Releases sebagai satu exe portabel, dengan checksum SHA-256 dan catatan perubahan.
- Nomor versi mengikuti SemVer dan ditandai dengan tag, misalnya `v0.1.0`.
- README berbahasa Inggris dan Indonesia, dengan tangkapan layar dan cara memasang.
- Aplikasi tidak memeriksa pembaruan sendiri, sesuai janji tanpa koneksi jaringan. Layar "Tentang" menyediakan tautan ke halaman rilis.

**F14. Setelan**
- Dibuka dari sidebar atau `Ctrl+,`. Sidebar berganti menjadi daftar bagian, dengan tombol kembali di atasnya.
- Setiap perubahan langsung berlaku dan tersimpan. Tidak ada tombol "Simpan" dan tidak perlu membuka ulang aplikasi.
- Hanya pilihan yang sudah berfungsi yang ditampilkan.

| Bagian | Pilihan | Bawaan |
|---|---|---|
| Umum | Bahasa | Ikut Windows |
| | Hari pertama pekan: ikut Windows, Senin, Minggu, Sabtu | Ikut Windows |
| | Hari baru dimulai pukul 00.00 sampai 06.00, untuk yang sering begadang | 00.00 |
| | Tampilan pertama: Beranda, Hari, Minggu, Bulan | Beranda |
| | Buka saat Windows menyala | Mati |
| | Selalu di atas jendela lain | Mati |
| Tampilan | Tema: ikut Windows, terang, gelap | Ikut Windows |
| | Warna seluruh jendela: biru, hijau, ungu, oranye, merah muda, abu | Biru |
| | Ukuran teks: kecil, normal, besar | Normal |
| | Kerapatan daftar: nyaman, rapat | Nyaman |
| | Animasi: ikut Windows, nyala, mati | Ikut Windows |
| Tugas | Tugas baru masuk ke: bawah, atas | Bawah |
| | Tugas selesai turun ke bawah | Mati |
| | Sembunyikan tugas selesai | Mati |
| Data | Lokasi data, dengan tombol buka folder | |
| | Ekspor dan impor JSON | |
| | Daftar cadangan otomatis, masing-masing bisa dipulihkan | |
| | Hapus semua tugas, dengan konfirmasi dan cadangan lebih dulu | |
| Pintasan | Daftar semua pintasan keyboard | |
| Tentang | Versi, tautan kode sumber dan halaman rilis, `AboutSlint` | |
| | Kembalikan semua setelan ke bawaan, tanpa menyentuh tugas | |

Pilihan lain menyusul bersama fiturnya: bagian "Belum selesai" (M3), serta pengingat dan ikon tray (1.1).

**F15. Beranda**
- Halaman pertama: jam, tanggal, tiga tugas terbuka berikutnya hari ini, dan kemajuan hari, target minggu, dan target bulan.
- Tugas bisa dicentang di sana. Klik tugas membukanya di tampilan Hari, dan klik angka kemajuan membuka tampilannya.
- Tugas baru dari Beranda masuk ke hari ini.
- Grafik minggu ini: satu batang per hari, tinggi untuk jumlah tugas dan bagian berwarna untuk yang selesai. Klik batang membuka hari itu.
- Sidebar bisa disembunyikan. Tombol untuk membukanya lagi ada di kiri atas halaman, dan pilihannya diingat.

### Sebaiknya ada, dikerjakan setelah fitur wajib

**F9. Tambah cepat dengan bahasa sehari-hari.** Tersedia untuk bahasa Indonesia dan Inggris di 1.0. Bahasa lain memakai pemilih tanggal. Mengetik "bayar kos tiap tanggal 5" mengenali jadwalnya. Hasilnya tampil sebagai chip sebelum disimpan dan bisa dilepas.
- Dikenali: hari ini, besok, lusa, nama hari, "tgl 15", "15 jan", minggu ini/depan, bulan ini/depan, "tiap hari", "tiap senin", "tiap tgl 5".
- Kata "minggu" sendirian berarti hari Minggu. "Minggu ini" dan "minggu depan" berarti pekan.

**F10. Pencarian** judul dan catatan dengan `Ctrl+F`.

### Tidak termasuk versi 1.0

Sinkronisasi cloud, akun, kolaborasi, aplikasi ponsel, integrasi kalender, lampiran, AI, pelacakan waktu, macOS, dan Linux.

Kandidat versi 1.1: pengingat notifikasi, ikon tray, kategori berwarna, dan subtugas.

## 5. Rancangan antarmuka

**Acuan gaya:** dashboard Zephium, atas permintaan pemilik: jendela kaca berwarna, lembar halaman bersudut bulat, dan kolom di takik atas. Latar Beranda berupa gradasi siang atau malam tanpa awan. Nama, logo, dan gambar Zephium tidak dipakai.

**Prinsip:** satu fokus per layar, teks sebagai elemen utama, dan kontrol sekunder muncul saat hover atau fokus keyboard.

### Beranda

```
┌──────────────┬──────────╮                      ╭──────────┐
│ YuList   ‹ › │          │ + Tambah tugas       │   ─ □ ✕  │
│ Hari Min Bul │          ╰──────────────────────╯          │
│  ⌂ Beranda   │                Y U L I S T                 │
│              │     21.50 · Minggu, 27 Desember 2026       │
│ Minggu ini   │   ┌────────────────────────────────────┐   │
│ 21 Senin     │   │ ○  Kumpulkan laporan            •  │   │
│ 22 Selasa    │   │ ○  Balas email dosen               │   │
│ ...          │   │ ○  Draf bab 3                      │   │
│ 27 Minggu  4 │   └────────────────────────────────────┘   │
│              │                                            │
│ ⚙ ☾          │ (Hari ini 1/5) (Target minggu 1/3) (Bulan) │
└──────────────┴────────────────────────────────────────────┘
```

### Minggu

```
┌──────────────┬────────────────────────────────────────────┐
│ YuList   ‹ › │  21 Desember – 27 Desember        ─ □ ✕   │
│ Hari Min Bul │ ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐ │
│  ⌂ Beranda   │ │Sen 21 +│ │Sel 22 +│ │Rab 23 +│ │Kam 24 +│ │
│              │ │○ Kuis  │ │        │ │        │ │        │ │
│ Minggu ini   │ └────────┘ └────────┘ └────────┘ └────────┘ │
│ 21 Senin     │ ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐ │
│ ...          │ │Jum 25 +│ │Sab 26 +│ │Min 27 +│ │Minggu  │ │
│              │ │        │ │        │ │        │ │ini 1/3 │ │
│ ⚙ ☾          │ └────────┘ └────────┘ └────────┘ └────────┘ │
└──────────────┴────────────────────────────────────────────┘
```

Tampilan Hari berisi satu daftar dengan judul tanggal. Tampilan Bulan berisi kisi kalender dengan kartu "Bulan ini" di kanan. Sketsa di bawah menunjukkan isi halamannya; sidebar mengikuti gambar di atas.

### Ringkasan (Minggu)

```
┌──────────┬────────────────────────────────────────────────┐
│          │  Ringkasan      Hari  [Minggu]  Bulan    ‹  ›  │
│  Hari    │  28 Des 2026 sampai 3 Jan 2027                 │
│  Minggu  │                                                │
│  Bulan   │  18 dari 24 selesai                            │
│▌Ringkasan│  ████████████████████░░░░░░░                   │
│          │                                                │
│          │   4    5    2    3    3    1    0              │
│          │   █    █         █    █                        │
│          │   █    █    █    █    █                        │
│          │   █    █    █    █    █    █                   │
│          │  Sen  Sel  Rab  Kam  Jum  Sab  Min             │
│          │                                                │
│          │  Target minggu       Paling produktif          │
│ Setelan  │  2 dari 3            Selasa, 5 tugas           │
└──────────┴────────────────────────────────────────────────┘
```

Setiap batang punya bagian terisi (selesai) dan garis samar (total). Warna tidak pernah menjadi satu-satunya penanda: angka selalu tertulis, termasuk di sel kalender ringkasan bulan.

Pada tampilan Bulan, judul tugas tampil di dalam sel jika lebarnya cukup. Pada jendela sempit, sel menampilkan titik.

### Setelan

```
┌──────────┬────────────────────────────────────────────────┐
│ ‹ Kembali│  Tampilan                                      │
│          │                                                │
│  Umum    │  Tema              [Windows] Terang  Gelap     │
│ ▌Tampilan│  ────────────────────────────────────────────  │
│  Tugas   │  Warna             [✓] ▇  ▇  ▇  ▇  ▇           │
│  Data    │  ────────────────────────────────────────────  │
│  Pintasan│  Ukuran teks        Kecil  [Normal]  Besar     │
│  Tentang │  ────────────────────────────────────────────  │
│          │  Kerapatan daftar  [Nyaman]  Rapat             │
│          │  ────────────────────────────────────────────  │
│          │  Animasi           [Windows]  Nyala  Mati      │
└──────────┴────────────────────────────────────────────────┘
```

### Gaya visual

Jendela adalah satu lembar kaca berwarna. Halaman, kartu, dan tombol ada di atasnya dengan putih tembus pandang. Warna yang dipilih pengguna mengubah seluruh jendela: kaca, halaman, langit Beranda, garis, teks, dan tombol. Setiap warna memakai tingkat terang yang sama (OKLCH), jadi teks sama mudahnya dibaca di semua warna. Rumusnya ada di `ui/theme.slint`, dan sebuah uji di `tests/ui_settings.rs` memeriksa kontras keenam warna di kedua tema.

| Token | Terang | Gelap |
|---|---|---|
| Kartu | putih 66% | putih 6% |
| Kartu hari ini | warna pilihan, pucat, dengan garis tepi | warna pilihan 16%, dengan garis tepi |
| Menu dan pesan (contoh: biru) | `#FFFFFF` | `#14263D` |
| Teks utama (contoh: biru) | `#142030` | `#E9EFF7` |
| Teks sekunder (contoh: biru) | `#405169` | `#A1B1C6` |
| Belum selesai dan peringatan | `#7F5200` | `#E0B05A` |

| Warna | Tombol, terang | Tombol, gelap | Kaca atas, terang | Kaca atas, gelap |
|---|---|---|---|---|
| Biru | `#0452B4` | `#89BDFF` | `#A1C9FF` | `#193B73` |
| Hijau | `#006D4D` | `#87CCAD` | `#9BD6C0` | `#004A39` |
| Ungu | `#633AAA` | `#C6AAFA` | `#CCBBFF` | `#412F6E` |
| Oranye | `#8F3C00` | `#E8AC7C` | `#EFBB96` | `#5F2E05` |
| Merah muda | `#981E60` | `#F59CBA` | `#F8AECC` | `#632145` |
| Abu | `#515964` | `#B5BBC3` | `#C2C8CF` | `#393E44` |

- **Huruf:** Segoe UI. Jepang, Korea, dan Mandarin memakai huruf bawaan Windows masing-masing. Judul 22 px, isi 14 px, keterangan 12 px.
- **Jarak:** kelipatan 4 px. Tinggi baris tugas 40 px, di dalam kartu 30 px. Sudut kartu dan halaman 12 px, tombol membulat penuh.
- **Animasi:** 120 sampai 160 ms, hanya warna, posisi, dan tinggi. Mengikuti setelan "kurangi gerakan" Windows.
- **Jendela:** tanpa bingkai, sudut bulat dan bayangan dari Windows 11. Ukuran awal 1120 × 720, minimum 760 × 520.
- **Ikon:** vektor `Path`, satu ketebalan garis.

### Pintasan keyboard

| Tombol | Aksi |
|---|---|
| `Ctrl+N` | Tambah tugas |
| `Ctrl+Shift+N` | Tambah tugas dengan detail (formulir) |
| `Ctrl+0` | Beranda |
| `Ctrl+1` / `2` / `3` / `4` | Hari / Minggu / Bulan / Ringkasan (mulai M4) |
| `Ctrl+T` | Kembali ke hari ini |
| `Ctrl+B` | Tampilkan atau sembunyikan sidebar |
| `Ctrl+,` | Setelan |
| `Alt+←` / `→` | Periode sebelumnya / berikutnya |
| `↑` / `↓` | Pilih tugas |
| `←` / `→` | Pindah kartu di Minggu, pindah tanggal di Bulan |
| `Spasi` | Tandai selesai |
| `Enter` | Buka detail tugas |
| `Delete` | Hapus |
| `Ctrl+Z` | Urungkan aksi terakhir |

Setiap aksi drag punya padanan di menu `⋯`, sehingga seluruh aplikasi bisa dipakai tanpa mouse.

## 6. Kebutuhan non-fungsional

| Ukuran | Target | Cara mengukur |
|---|---|---|
| Memori saat diam | ≤ 40 MB private working set | 60 detik setelah dibuka, 1.000 tugas, jendela 1120 × 720 |
| CPU saat diam | < 0,5% satu core | Rata-rata 60 detik |
| Waktu buka | ≤ 500 ms sampai daftar tampil | Median 10 kali, build release |
| Ukuran exe | ≤ 20 MB | Build release dengan LTO |
| Pindah tampilan, termasuk Ringkasan | ≤ 50 ms | 10.000 tugas tersimpan |
| Kelengkapan bahasa | 100% teks punya terjemahan di 10 bahasa | Uji otomatis atas berkas `.po` |
| Keamanan data | Tidak ada tugas tersimpan yang hilang | Proses dimatikan paksa saat menulis, 50 kali |
| Kontras teks | ≥ 4,5 : 1 | Kedua tema |
| Privasi | Tidak ada koneksi jaringan | Periksa koneksi proses |

Target memori berada di atas angka pembanding 28,9 MiB dari aplikasi Slint yang lebih kompleks, jadi masuk akal tetapi belum terbukti.

## 7. Pendekatan teknis

### Pilihan yang dipertimbangkan

| Pendekatan | Untung | Rugi |
|---|---|---|
| **A. Slint + redb (rekomendasi)** | Bukti memori terbaik, tanpa compiler C | Tanpa efek blur, rotasi, dan skala |
| B. Tauri + HTML/CSS | Tampilan paling bebas | Membawa mesin browser, perlu MSVC Build Tools |
| C. egui | Ringan, cepat dibuat | Sulit dipoles menjadi UI minimalis yang halus |

### Susunan

| Bagian | Pilihan |
|---|---|
| UI | Slint 1.19.1, fitur `backend-winit` dan `renderer-software` saja |
| Data | redb 5.0.1, cache dibatasi 4 MB |
| Tanggal | jiff |
| Format isi dan ekspor | serde + JSON |
| Terjemahan | `@tr` Slint, ditanam ke exe saat build |
| Nama hari dan bulan | API bahasa Windows, tanpa data tambahan |
| Lokasi data | `%APPDATA%\YuList\` |
| Build rilis | GitHub Actions, dipicu oleh tag versi |

Versi dikunci lewat `Cargo.lock`, karena renderer bawaan Slint pernah berubah antarversi.

### Struktur kode

```
src/
  domain/    aturan tugas, periode, pengulangan, ringkasan (tanpa UI dan tanpa disk)
  store/     baca dan tulis redb, cadangan, ekspor dan impor
  app/       menghubungkan domain, store, dan UI
  main.rs
ui/          berkas .slint: tema, komponen, empat tampilan
lang/        terjemahan .po, satu folder per bahasa
tests/
```

`domain` tidak bergantung pada bagian lain, sehingga aturan tanggal bisa diuji tanpa membuka jendela.

### Model data

```
Tugas
  id, judul, catatan, penting, selesai_pada (opsional)
  periode: Hari(tanggal) | Minggu(tanggal Senin) | Bulan(tahun, bulan)
  asal: periode semula (opsional)
  urutan, dibuat_pada

Pengulangan
  id, judul, catatan, penting
  pola: Harian | Mingguan(hari-hari) | Bulanan(tanggal)
  mulai, sampai (opsional)

Kejadian               kunci: (id pengulangan, tanggal asli)
  selesai_pada, urutan, tanggal pindahan, dihapus,
  pengganti untuk judul, catatan, dan penting
```

- Kunci minggu selalu tanggal Senin yang ada di dalam pekan itu. Setiap rentang 7 hari memuat tepat satu Senin, jadi data tetap benar walau pengguna mengganti hari pertama pekan.
- Ringkasan dihitung dari tugas saat dibuka dan tidak disimpan, sehingga tidak bisa berbeda dari datanya.
- Kejadian berulang dihitung saat ditampilkan. Yang disimpan hanya kejadian yang disentuh pengguna, sehingga data tetap kecil.
- "Ini dan seterusnya" mengakhiri pengulangan lama sehari sebelumnya dan membuat yang baru.
- Indeks periode dipakai agar tampilan hanya membaca rentang yang terlihat.
- Berkas menyimpan nomor versi skema untuk migrasi.

### Penanganan masalah

| Kejadian | Perilaku |
|---|---|
| Berkas data rusak | Berkas asli tidak dihapus. Tawarkan pulihkan dari cadangan atau mulai kosong |
| Gagal menulis | Tampilkan pesan, buka ulang berkas data, dan kembalikan daftar ke keadaan yang tersimpan. Teks yang sedang diketik tidak dihapus |
| Tanggal berganti saat aplikasi terbuka | "Hari ini" diperbarui otomatis, juga setelah laptop bangun dari tidur |
| Berkas impor tidak valid | Ditolak seluruhnya, data lama tidak berubah |

## 8. Tahapan

| Tahap | Isi | Selesai jika |
|---|---|---|
| **M0. Pembuktian** | Jendela berisi 1.000 baris, animasi, data redb, huruf Latin, Sirilik, Jepang, Korea, dan Mandarin | Build berhasil; memori, waktu buka, dan ukuran sesuai target; teks tajam menurutmu |
| **M1. Inti**, v0.1.0 | F1, F2, F7, F8, F14, fondasi bahasa (Indonesia dan Inggris), build otomatis di GitHub | Bisa dipakai harian; uji mati paksa lulus |
| **M2. Minggu dan Bulan**, v0.2.0 | F3, F4, F15, menurunkan target, gaya visual baru | Drag dan padanan keyboard berfungsi |
| **M3. Berulang dan terlewat**, v0.3.0 | F5, F6 | Uji aturan tanggal lulus, termasuk Februari dan pergantian tahun |
| **M4. Ringkasan**, v0.4.0 | F11 | Angka ringkasan sama dengan tampilan Hari pada data uji |
| **M5. Bahasa dan pemolesan**, v0.5.0 | F9, F10, F12 lengkap, aksesibilitas | 10 bahasa lengkap tanpa teks terpotong; semua target bagian 6 terukur |
| **M6. Rilis**, v1.0.0 | F13 | Exe dari GitHub Releases berjalan di Windows 11 tanpa Rust terpasang |

**Jika M0 gagal:** saya berhenti dan melapor dengan hasil ukurnya, lalu kita memilih ulang pendekatan sebelum membangun fitur.

## 9. Risiko

| Risiko | Dampak | Penanganan |
|---|---|---|
| Teks software renderer kurang tajam | Tampilan terasa murah | Dinilai olehmu di M0; cadangan: FemtoVG dengan memori lebih besar |
| Ikon exe butuh `windres` atau `rc` | Exe tanpa ikon | Ikon ditanam saat build rilis di GitHub Actions, yang sudah punya alatnya. Build lokal boleh tanpa ikon exe |
| Terjemahan AI kurang alami | Kesan buruk bagi penutur asli | Ditandai di README, mudah diperbaiki lewat `.po` |
| Repo masih privat | Orang lain tidak bisa mengunduh | Kamu mengubahnya ke publik sebelum rilis pertama |
| Repo publik tanpa lisensi | Orang lain tidak punya izin jelas untuk memakai atau mengubah kode | Pilih lisensi sebelum publik; rekomendasi MIT |
| Drag and drop Slint masih baru (sejak 1.17) | Pengalaman kurang mulus | Menu `⋯` selalu tersedia |
| Exe tanpa tanda tangan digital | Peringatan SmartScreen di laptop lain | Dijelaskan di README |
| Fitur melebar | Aplikasi tidak lagi ringan | Daftar "Tidak termasuk" menjadi batas |

## 10. Ukuran keberhasilan

- Semua target di bagian 6 tercapai dan terukur.
- Menambah tugas untuk hari ini selesai dalam 5 detik dari menekan `Ctrl+N`.
- Kamu masih memakainya setiap hari setelah dua minggu.

## 11. Catatan keputusan

| Keputusan | Status |
|---|---|
| Tampilan hari, minggu, bulan, plus target yang bisa diturunkan | Disetujui |
| Slint + redb | Disetujui; lolos semua target angka di [M0](03-hasil-m0.md) |
| Pengingat notifikasi ditunda ke 1.1 | Disetujui |
| Banyak bahasa, ringkasan, repo YuList | Diminta 27 Desember 2026 |
| Setelan lengkap | Diminta 27 Desember 2026; rincian F14 [usulan] |
| Daftar 10 bahasa di F12 | [usulan] |
| Lisensi kode sumber | **Belum dipilih** |
| Kapan repo dijadikan publik | **Belum dipilih** |
