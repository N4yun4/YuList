# Hasil M0: Pembuktian

Tanggal: 27 Desember 2026. Prototipe ada di [spikes/m0](../spikes/m0), diukur di Windows 11 dengan 1.000 tugas di redb dan jendela 960 × 640. Kodenya hanya untuk pembuktian, bukan dasar aplikasi.

## Hasil ukur

| Ukuran | Target | Hasil |
|---|---|---|
| Memori saat diam (private working set) | ≤ 40 MB | **5,6 MB** |
| CPU saat diam | < 0,5% satu core | **0,00%** selama 20 detik |
| Waktu buka, median 10 kali | ≤ 500 ms | **63 ms** |
| Ukuran exe | ≤ 20 MB | **14,6 MB** |
| Koneksi jaringan | 0 | **0** |

Catatan:

- Waktu buka dihitung dari proses dibuat sampai baris tugas pertama disusun, tepat sebelum gambar pertama muncul. Pada putaran ukur sebelumnya, satu dari sepuluh kali buka memakan 575 ms.
- Memori total termasuk berkas yang dipakai bersama Windows sekitar 25 MB.
- Aplikasi sungguhan akan lebih besar karena fiturnya lebih banyak. Target tidak diubah.
- Layar yang diuji memakai skala 100%. Skala 125% dan 150% belum diuji.

Ulangi pengukuran dengan `spikes/m0/scripts/measure.ps1`, dan tangkapan layar dengan `shots.ps1`.

## Tampilan

| Hari | Ringkasan mingguan |
|---|---|
| ![Hari, tema terang](images/m0-id-light-day.png) | ![Ringkasan, tema terang](images/m0-id-light-summary.png) |
| ![Hari, tema gelap](images/m0-id-dark-day.png) | ![Ringkasan, tema gelap, Mandarin](images/m0-zh-dark-summary.png) |

Data di layar Ringkasan adalah contoh, bukan hasil hitungan dari tugas.

## Yang ditemukan

1. **Huruf Mandarin sempat hilang.** Pemilihan huruf otomatis jatuh ke huruf Jepang yang tidak punya sebagian karakter sederhana. Perbaikannya, huruf dipilih menurut bahasa aplikasi dan isi judul tugas. Sudah terbukti di tangkapan layar.
2. **Toolchain `gnu` butuh dua penyesuaian**, keduanya tanpa unduhan: shim `dlltool`, dan LLD sebagai linker. Linker GNU bawaan memotong tabel impor bila dua crate memakai DLL yang sama. Lihat `.cargo/config.toml` dan `tools/`.
3. **Rentang tanggal belum wajar** untuk Jepang, Korea, dan Mandarin ("28 12月 2026"). Pola tanggal harus diambil dari Windows per bahasa, tidak ditulis tetap.
4. **Bilah gulir bawaan** terlihat seperti kursor teks. Aplikasi memakai bilah gulir sendiri.

## Kesimpulan

Slint dan redb lolos semua target angka. Ketajaman teks dan gaya tampilan masih menunggu penilaian pemilik proyek.
