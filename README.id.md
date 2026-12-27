# YuList

[English](README.md)

Aplikasi daftar tugas yang kecil untuk Windows, dibuat dengan Rust dan
[Slint](https://slint.dev/). Tidak perlu akun dan tidak pernah tersambung ke internet. Tugasmu
disimpan dalam berkas di komputermu sendiri.

![Beranda dengan tema terang](docs/images/home-id.png)

| Minggu | Bulan |
|---|---|
| ![Tampilan Minggu](docs/images/week-id.png) | ![Tampilan Bulan](docs/images/month-id.png) |
| **Hari, tema gelap** | **Setelan** |
| ![Tampilan Hari dengan tema gelap](docs/images/day-id.png) | ![Setelan tampilan](docs/images/settings-id.png) |

Enam warna, masing-masing untuk seluruh jendela, dengan tema terang dan gelap:

![Beranda dalam enam warna](docs/images/colours.png)

Tombol + membuka formulir tugas baru:

![Formulir tugas baru](docs/images/form-id.png)

## Yang bisa dilakukan

- **Beranda.** Jam, tugas berikutnya hari ini, grafik minggu ini, serta kemajuan hari, minggu, dan
  bulan.
- **Minggu dan Bulan.** Tugas setiap hari dalam sekali lihat, ditambah target untuk satu minggu atau
  satu bulan. Seret target ke sebuah tanggal saat mulai dikerjakan.
- **Target di setiap hari.** Target minggu dan bulan juga tampil di hari-harinya dan bisa dicentang
  di sana. Nyalakan "Setiap hari" untuk target seperti "Push up 10x": target itu dicentang ulang
  setiap hari, dan terlihat sudah berapa hari dijalankan. Di kalender pada baris tanggalnya,
  seret hari-hari yang kamu mau, misalnya hanya tanggal 1 sampai 19.
- **Tampilan Hari.** Daftar tugas satu tanggal beserta jumlah yang sudah selesai. Tugas bisa
  ditambah, diubah, ditandai selesai, ditandai penting, dihapus, diurutkan, diberi catatan, atau
  dipindah ke tanggal lain.
- **Tugas baru.** Ketik judul di kolom atas lalu tekan `Enter`. Tombol + di sampingnya, atau
  `Ctrl+Shift+N`, membuka formulir untuk memilih tanggal, minggu, atau bulan, menulis catatan, dan
  menandai tugas penting.
- **Ruang.** Sembunyikan bilah sisi lewat tombolnya atau `Ctrl+B`.
- **Urungkan.** Perubahan terakhir bisa dibatalkan dengan `Ctrl+Z`. Setelah menghapus tugas,
  tombol "Urungkan" juga muncul selama 6 detik.
- **Setelan.** Tema, enam pilihan warna untuk seluruh jendela, ukuran teks, kerapatan daftar, animasi, hari pertama pekan, jam
  mulainya hari baru, buka saat Windows menyala, selalu di atas jendela lain, dan cara
  menampilkan tugas yang sudah selesai.
- **Cadangan.** Dibuat sekali sehari (7 yang terakhir disimpan) dan sebelum semua tugas diganti
  atau dihapus. Masing-masing bisa dipulihkan dari Setelan. Kalau berkas tugas rusak atau hilang,
  aplikasi menawarkan cadangan terbaru. Berkas yang rusak tidak pernah dihapus.
- **Ekspor dan impor** lewat berkas JSON.
- **Keyboard.** Semua aksi pada tugas bisa dilakukan tanpa mouse. Daftar pintasannya ada di
  Setelan > Pintasan.
- **Bahasa:** Indonesia dan Inggris. Saat pertama dibuka, YuList mengikuti bahasa Windows, dan
  memakai bahasa Inggris kalau bahasa itu belum tersedia. Bahasanya bisa diganti di Setelan.

## Rencana

Tugas berulang dan tugas yang belum selesai, ringkasan, pencarian,
tambah cepat, dan bahasa lain. Semuanya belum ada. Rencana lengkapnya ada di
[docs/02-PRD.md](docs/02-PRD.md).

## Unduh

YuList berjalan di Windows 11 64-bit, berupa satu berkas exe tanpa pemasang.

Ambil di [halaman Releases](https://github.com/N4yun4/YuList/releases): unduh
`YuList-<versi>-windows-x64.exe` dari versi terbaru, taruh di folder mana saja, lalu jalankan.
Kalau di halaman itu belum ada versi apa pun, berarti belum ada yang dirilis; kamu bisa
[membangunnya sendiri](#membangun-dari-kode-sumber).

### Peringatan SmartScreen

Berkas exe ini tidak ditandatangani dengan sertifikat penandatanganan kode, jadi saat pertama
dijalankan Windows bisa menampilkan "Windows melindungi PC Anda". Artinya Windows tidak tahu siapa
pembuat berkas itu. Peringatan itu bukan hasil pemindaian virus, baik yang menyatakan aman maupun
berbahaya. Kalau berkasnya kamu unduh dari halaman Releases di atas dan checksum-nya cocok, pilih
**Info selengkapnya**, lalu **Tetap jalankan**. Kalau ragu, bangun saja dari kode sumber.

### Periksa unduhan

Setiap rilis menyertakan `SHA256SUMS.txt`. Di PowerShell, dari folder tempat unduhan:

```powershell
Get-FileHash .\YuList-*-windows-x64.exe | Format-List
```

Hash yang tampil untuk versimu harus sama dengan yang ada di `SHA256SUMS.txt`. Huruf besar atau
kecil tidak berpengaruh.

## Lokasi data

Semuanya ada di `%APPDATA%\YuList\`: tugas dan setelan di `yulist.redb`, cadangan di `backups\`.
Di Setelan > Data ada tombol untuk membuka folder itu. Untuk memperbarui, cukup ganti berkas
exe-nya; data tidak ikut berubah.

Untuk menghapus YuList, matikan dulu "Buka saat Windows menyala" kalau dipakai, lalu hapus berkas
exe-nya dan, kalau tugasmu sudah tidak diperlukan, folder tadi.

## Ukuran dan kecepatan

Diukur dengan `tools/measure.ps1` pada 28 Desember 2026: AMD Ryzen 5 8645HS, Windows
11 (build 26300), skala layar 100%, 1.000 tugas pada satu tanggal, jendela 1120 x 720, dibangun
dengan toolchain GNU. Exe rilis dibangun dengan MSVC, jadi angkanya bisa sedikit berbeda.

| | Hasil ukur | Target |
|---|---|---|
| Ukuran exe | 17,5 MB | paling besar 20 MB |
| Dari dibuka sampai gambar pertama, median 8 kali | 124 ms | paling lama 500 ms |
| Buka pertama kali setelah dibangun | 603 ms | paling lama 500 ms |
| Memori pribadi, 25 detik setelah dibuka | 8,0 MB | paling besar 40 MB |
| Pindah halaman, dengan 10.000 tugas | 16 sampai 20 ms | paling lama 50 ms |
| CPU saat diam | 0,00% satu core | di bawah 0,5% |
| Koneksi jaringan | 0 | 0 |

Exe yang baru lebih lambat saat pertama dibuka, kemungkinan besar karena dipindai dulu oleh
antivirus Windows.

## Membangun dari kode sumber

Kamu perlu [Rust](https://rustup.rs/) stable versi baru.

Dengan toolchain MSVC (bawaan di Windows; perlu Visual Studio C++ Build Tools):

```powershell
cargo build --release
```

Dengan toolchain GNU, pakai skrip ini, yang sekaligus menyiapkan satu alat tambahan yang
dibutuhkan:

```powershell
powershell -ExecutionPolicy Bypass -File tools/build.ps1 build --release
```

Hasilnya ada di `target\release\yulist.exe`. Hanya hasil build MSVC yang memuat ikon dan info
versi di berkas exe-nya; ikon di jendela tampil di keduanya.

Cara menguji dan menambah bahasa ada di [CONTRIBUTING.md](CONTRIBUTING.md) (bahasa Inggris), dan
daftar perubahan ada di [CHANGELOG.md](CHANGELOG.md).

## Lisensi

Lisensi YuList belum dipilih.

Antarmukanya dibuat dengan [Slint](https://slint.dev/), dipakai dengan Slint Royalty-free License.
Lisensi itu mewajibkan atribusi yang ditampilkan di Setelan > Tentang.
