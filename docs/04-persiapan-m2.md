# Persiapan M2 (tampilan Minggu dan Bulan)

Catatan dari tinjauan akhir M1. **Kelima butir pertama sudah dikerjakan di v0.2.0**: `edit` dan `move_to` terpisah, data v0.1 menjadi berkas uji (`tests/data/v0.1`), daftar kartu menerima modelnya sendiri, `AppState` memegang halaman dan periodenya, dan popup yang terbuka tercatat di `App.popup-open`.

1. **`AppState::edit` selalu menyimpan `Period::Day`.** Menandai penting atau mengubah catatan target pekan atau bulan akan mengubahnya menjadi tugas harian. Pisahkan "ubah isi" dari "pindah ke `Period`".
2. **Belum ada jalur migrasi data.** Skema lama terbaca sebagai `Corrupt`, dan impor hanya menerima skema sekarang. Kolom baru di `Task` perlu `#[serde(default)]`. Simpan basis data dan cadangan v0.1 sebagai berkas uji.
3. **`TaskList` membaca `App.tasks` dan `App.current`**, jadi tidak bisa tampil tujuh kali. Jadikan model, baris aktif, dan periode sebagai properti.
4. **`AppState` dan `Undo` hanya memegang satu tanggal.** Ganti dengan nilai "apa yang tampil": hari, pekan, atau bulan.
5. **Aturan fokus tersebar** di `main.slint`, `day.slint`, dan `tasks.slint`. Beri tiap tampilan satu fungsi pengambil fokus, dan satu keadaan bersama "ada popup terbuka". Yang kedua sekaligus memperbaiki keyboard yang diam bila pesan hilang saat menu, kalender, atau daftar pilihan terbuka.

## Ditunda dari M1

- Satu catatan yang tidak terbaca memblokir pulihkan, impor, ekspor, dan hapus semua (`src/store/transfer.rs`).
- Cadangan `before-*` tidak pernah dipangkas, dan semuanya dibaca saat bagian Data dibuka.
- Simpan otomatis catatan setiap 30 detik dihitung sebagai satu langkah Urungkan. Gabungkan simpanan berurutan pada tugas yang sama.
- Kesalahan baca `detail_task` diabaikan di `refresh`.
- Setelah "Coba lagi", aplikasi menampilkan hari ini, bukan hari yang tadi dibuka.
- Uji tambahan: penomoran ulang dengan tugas tersembunyi, dan Urungkan membandingkan seluruh isi tugas.
- `instance.rs`: jalur exe yang sangat panjang dan jendela tersembunyi, ditinjau bersama ikon tray.
