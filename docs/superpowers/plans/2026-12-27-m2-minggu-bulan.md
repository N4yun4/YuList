# M2: Minggu, Bulan, dan gaya baru (v0.2.0)

Catatan rencana dan keputusan. Dikerjakan langsung dalam satu cabang (`m2-minggu-bulan`), dengan satu tinjauan di akhir. Berkas ini dilengkapi setelah pekerjaannya selesai, jadi isinya sesuai dengan kode yang ada.

**Tujuan:** YuList v0.2.0 punya Beranda, tampilan Minggu dan Bulan, target mingguan dan bulanan yang bisa diturunkan ke hari, dan gaya visual mengikuti dashboard Zephium.

**Spec:** [PRD](../../02-PRD.md), fitur F3, F4, F8, F15, dan bagian 5. Dasar teknisnya di [persiapan M2](../../04-persiapan-m2.md).

## Keputusan

| Keputusan | Alasan |
|---|---|
| `AppState` memegang halaman dan periodenya. `group`, `week_days`, dan `month_days` membaca datanya. | Satu sumber untuk semua tampilan, bisa diuji tanpa UI. |
| Memindah tugas (`move_to`) terpisah dari mengubah isinya (`edit`). | Mengubah catatan target tidak boleh menjadikannya tugas harian. |
| Tugas yang turun dari target menyimpan asalnya. | Baris tugas bisa menunjukkan "Target Desember 2026". |
| Target minggu dan bulan dihitung terpisah dari tugas harian. | Angka "1 dari 7 selesai" tetap berarti satu hari. |
| Minggu berupa kartu, dua baris atau satu baris menurut lebar jendela. | Tujuh kolom terlalu sempit di jendela kecil. |
| Jendela tanpa bingkai, sudut bulat dan bayangan dari DWM. | Sesuai acuan gaya. Mengecilkan jendela lewat `WM_SYSCOMMAND`, karena Slint membatalkannya selama animasi berjalan. |
| Gradasi polos, tanpa awan. | Permintaan pemilik. |
| Biru menjadi aksen bawaan. Pilihan yang sudah tersimpan tidak diubah. | Cocok dengan kaca biru. |

## Batasan

- Data v0.1.0 tetap terbaca (berkas uji di `tests/data/v0.1`).
- Nama, logo, dan gambar Zephium tidak dipakai.
- Target PRD bagian 6 tetap berlaku, termasuk pindah halaman paling lama 50 ms dengan 10.000 tugas.
- Rilis dengan tag hanya atas izin pemilik.

## Pemeriksaan

| Yang diperiksa | Cara |
|---|---|
| Data pekan, bulan, dan pemindahan | `tests/state.rs`, `tests/store.rs` |
| Beranda, Minggu, Bulan, mouse dan keyboard | `tests/ui_views.rs` |
| Hari dan Setelan | `tests/ui_day.rs`, `tests/ui_settings.rs` |
| Kecepatan, memori, CPU, jaringan | `tools/measure.ps1` |
| Tampilan di dua tema, dua ukuran, teks besar | `tools/shots.ps1` |
| Menggeser jendela dengan mouse sungguhan | Dicoba langsung oleh pemilik |
