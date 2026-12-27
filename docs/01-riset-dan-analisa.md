# Riset dan Analisa: Aplikasi To-Do Desktop Berbasis Rust

Tanggal: 27 Desember 2026. Dokumen ini adalah dasar keputusan di [PRD](02-PRD.md).

## Ringkasan

1. **Framework UI: Slint 1.19 dengan software renderer.** Ini pilihan dengan bukti memori terbaik di Windows, dan bisa dibangun di laptop ini tanpa memasang compiler C.
2. **Penyimpanan: redb 5.** Database satu berkas, murni Rust, tahan crash. SQLite butuh compiler C yang belum terpasang.
3. **Pembeda produk: tugas bisa menempel ke hari, minggu, atau bulan.** Aplikasi yang saya tinjau umumnya memakai tanggal sebagai satu-satunya acuan waktu.
4. **Risiko utama: tugas menumpuk membuat orang berhenti memakai aplikasi.** Jadi tugas yang terlewat harus mudah dibereskan dan tidak terasa menghukum.

Angka memori di bawah berasal dari aplikasi orang lain. Angka untuk aplikasi ini baru akan ada setelah prototipe diukur (M0 di PRD).

## 1. Kondisi laptop pengembangan

Diperiksa langsung pada 27 Desember 2026.

| Hal | Kondisi | Dampak |
|---|---|---|
| Rust | 1.100.1, default `x86_64-pc-windows-gnu` | Siap dipakai |
| Compiler C (`cl`, `gcc`, `clang`) | Tidak ada di PATH | Crate yang mengompilasi kode C akan gagal dibangun |
| MSVC Build Tools | Hanya folder Installer | Tauri tidak bisa dipakai tanpa instalasi tambahan |
| WebView2 | Terpasang, versi 159 | Tauri bisa berjalan, tetapi belum bisa dibangun |

## 2. Framework UI

### Data memori dan ukuran di Windows

| Pilihan | Memori saat diam | Ukuran exe | Sumber |
|---|---|---|---|
| **Slint, software renderer** | **28,9 MiB** private working set, 31,3 MiB commit | tidak dilaporkan | [Tunebirch #221][tune] |
| Slint, FemtoVG (OpenGL) | 77,6 MiB private working set, 131,8 MiB commit | tidak dilaporkan | [Tunebirch #221][tune] |
| Slint, Skia (Direct3D) | sekitar 155 MB | tidak dilaporkan | [Slint #13470][skia] |
| egui, glow | 31 MB di Task Manager, 137 MB private bytes | 5,6 MB (LTO) | [egui #7761][egui] |
| egui, wgpu DX12 | 142 MB di Task Manager, 400 MB private bytes | 11,3 MB (LTO) | [egui #7761][egui] |
| Tauri 2 | Tidak ada pengukuran yang bisa saya percaya | tidak diperiksa | lihat catatan |
| iced 0.14 | Tidak ditemukan | tidak diperiksa | - |

Cara membaca tabel ini:

- **Baris antar-aplikasi tidak setara.** Tunebirch adalah pemutar musik lengkap dengan 51 ribu lagu, sedangkan angka egui berasal dari contoh sederhana. Perbandingan yang adil hanya Slint software lawan Slint FemtoVG, karena aplikasinya sama.
- **Sebagian besar memori berasal dari driver GPU.** Software renderer tidak memuat driver itu. Pengujian Tunebirch dilakukan di Windows 11 dengan GPU NVIDIA, mirip laptop ini. CPU saat diam sama saja, yaitu 0,18% dari satu core.
- **Tauri:** Microsoft menyatakan setiap kontrol WebView2 [menjalankan beberapa proses browser][wv2] yang menambah memori dan waktu mulai. Uji tahun 2022 mencatat [memori Tauri di Windows setara Electron][tauri] untuk aplikasi web berat. Klaim "15 sampai 46 MB" di blog tidak menjelaskan apakah proses WebView2 ikut dihitung.

### Perbandingan pendekatan

| Kriteria | A. Slint + software renderer | B. Tauri 2 + HTML/CSS | C. egui |
|---|---|---|---|
| Ringan | Paling kuat buktinya | Membawa mesin browser | Baik dengan glow |
| Tampilan modern | Baik; tanpa blur, rotasi, dan skala | Paling bebas | Butuh banyak kustomisasi |
| Bisa dibangun di sini | Ya, dengan shim `dlltool` (lihat bagian 3) | Perlu MSVC Build Tools | Belum diperiksa |
| Fitur desktop | Tray, drag and drop, tooltip sejak [1.17][s117] | Lengkap | Perlu crate tambahan |
| Bahasa | Rust + `.slint` | Rust + JS/CSS | Rust saja |
| Lisensi | Gratis, wajib atribusi | MIT/Apache | MIT/Apache |

**Pilihan: A.** Permintaanmu menaruh "ringan" dan "modern minimalis" bersamaan. B unggul di tampilan tetapi lemah di ringan. C ringan, tetapi modelnya lebih cocok untuk alat internal daripada UI yang dipoles.

iced tidak masuk tiga besar karena saya tidak menemukan data memorinya di Windows.

### Batasan software renderer Slint

Dari [dokumentasi Slint][render] dan [catatan Tunebirch][tune]:

- Tidak ada rotasi, skala, dan `backdrop-blur`. Animasi dibatasi ke warna, posisi, dan ukuran.
- Tidak ada opasitas per lapisan, jadi transisi antarhalaman dibuat instan.
- Gambar yang diubah ukurannya terlihat kasar. Ikon digambar sebagai `Path`, bukan bitmap.
- Sudut jendela kustom kurang halus. Solusinya memakai bingkai jendela asli Windows.
- Renderer bawaan [pernah berubah di versi 1.18][skia] sehingga memori melonjak. Versi dan renderer harus dikunci.

### Lisensi Slint

Lisensi [royalty-free][lic] mengizinkan aplikasi desktop gratis maupun berbayar. Syaratnya salah satu dari: menampilkan widget `AboutSlint` di layar "Tentang", atau memasang badge di halaman web publik. PRD memakai cara pertama.

## 3. Penyimpanan

| Pilihan | Kelebihan | Kekurangan |
|---|---|---|
| **redb 5.0.1** | Murni Rust, [ACID dan tahan crash][redb], format berkas stabil | Indeks ditulis sendiri |
| SQLite (`rusqlite`, `bundled`) | Matang, query SQL | [Mengompilasi SQLite dari kode C][rusq], compiler belum ada |
| SQLite bawaan Windows | Tanpa kompilasi C | Fitur `winsqlite3` tidak tersedia di rusqlite terbaru |
| Satu berkas JSON | Paling sederhana | Seluruh berkas ditulis ulang setiap perubahan |

**Pilihan: redb.** Query aplikasi ini sederhana, hanya "tugas dalam rentang tanggal", jadi SQL belum memberi manfaat berarti.

Catatan penting: cache bawaan redb [sampai 1 GiB][cache], jadi harus dibatasi, misalnya 4 MB.

### Pemeriksaan dependensi

Saya membuat lockfile untuk Slint (winit + software) + redb + jiff + serde, tanpa mengunduh paket atau build. Compiler C (`cc`) hanya ditarik oleh jalur Android, Haiku, Wayland, dan Skia. Tidak satu pun dipakai di Windows dengan konfigurasi ini.

**Koreksi setelah M0:** compiler C memang tidak dibutuhkan, tetapi kesimpulan awal bahwa build berjalan tanpa alat tambahan ternyata salah. Crate Windows memakai `raw-dylib`, yang di toolchain `gnu` membutuhkan `dlltool`. Versi bawaan rustup gagal karena memerlukan `as.exe`, yang tidak ikut dipaketkan.

Solusinya ada di `tools/dlltool-shim`: program kecil yang memakai `lld-link` bawaan Rust, tanpa unduhan. Pengguna toolchain MSVC tidak memerlukannya.

## 4. Aplikasi sejenis

| Aplikasi | Yang layak ditiru | Yang perlu dihindari |
|---|---|---|
| [Microsoft To Do][msday] | "My Day": hari dimulai dari daftar kosong yang disusun sadar | Tugas yang belum selesai keluar dari My Day dan hanya muncul sebagai saran |
| [Things 3][things] | Today dan Upcoming yang tenang; 7 hari ke depan terlihat; ubah hari dengan drag | Dokumentasinya hanya menyebut perangkat Apple |
| [TickTick][tick] | Tampilan bulan, minggu, dan hari | Sumber berbeda soal tampilan kalender di versi gratis |
| [Any.do][anydo] | Tugas terlewat dibereskan satu per satu: besok, minggu depan, atau nanti | Alur itu hanya ada di ponsel |
| [Finalist][final] | Tugas pindah hari tanpa label merah; ulasan pengguna memujinya | Hanya untuk Apple |

Zapier menilai aplikasi Windows native [berkinerja lebih baik dan menyatu dengan sistem][zap], tetapi banyak aplikasi populer kini berjalan di browser.

## 5. Temuan perilaku pengguna

- **Membuat rencana spesifik meringankan pikiran.** Penelitian [Masicampo dan Baumeister (2011)][mb] menemukan bahwa rencana spesifik menghilangkan gangguan pikiran dari tujuan yang belum selesai. Implikasinya, memindahkan tugas bulanan ke hari tertentu harus sangat mudah.
- **Tumpukan tugas mendorong orang pindah aplikasi.** Temuan ini berasal dari studi kasus UX dan tulisan para pembuat aplikasi, jadi sifatnya anekdot, tetapi polanya berulang.
- **Pengguna berat butuh aksi massal.** Todoist [membuat penjadwalan ulang otomatis][todo] karena banyak penggunanya memindahkan puluhan tugas setiap hari.

## 6. Yang belum terbukti

1. Memori dan waktu mulai aplikasi ini sendiri.
2. Ketajaman teks software renderer pada skala layar laptop ini.
3. Build penuh dengan toolchain `gnu`, termasuk menanam ikon ke exe tanpa `windres`.

Ketiganya diuji di M0. Hasilnya ada di [Hasil M0](03-hasil-m0.md); ikon exe dipindahkan ke build GitHub Actions.

[tune]: https://github.com/KenanSalar/Tunebirch/issues/221
[skia]: https://github.com/slint-ui/slint/issues/13470
[egui]: https://github.com/emilk/egui/issues/7761
[wv2]: https://learn.microsoft.com/microsoft-edge/webview2/concepts/performance
[tauri]: https://github.com/tauri-apps/tauri/issues/5889
[s117]: https://slint.dev/blog/slint-1.17-released
[render]: https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/
[lic]: https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md
[redb]: https://docs.rs/crate/redb/latest
[cache]: https://docs.rs/redb/latest/redb/struct.Builder.html
[rusq]: https://github.com/rusqlite/rusqlite
[msday]: https://support.microsoft.com/en-us/ToDo/my-day-and-suggestions
[things]: https://culturedcode.com/things/support/articles/4001304/
[tick]: https://blog.ticktick.com/2020/10/30/ticktick-premium-101/
[anydo]: https://support.any.do/overdue-tasks/
[final]: https://apps.apple.com/us/app/finalist/id6447014685
[zap]: https://zapier.com/blog/best-windows-to-do-list-apps/
[mb]: https://pubmed.ncbi.nlm.nih.gov/21688924/
[todo]: https://www.macstories.net/news/todoist-launches-smart-schedule-an-ai-based-feature-to-reschedule-overdue-tasks/
