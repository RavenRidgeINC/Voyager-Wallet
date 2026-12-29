# Berkontribusi ke Voyager Wallet

Gunakan Node.js 24 atau 26 dan jalankan `node --test` dari root repo. Pengujian memakai data buatan dan tidak memerlukan paket tambahan, koneksi blockchain, atau kredensial.

1. Pilih satu perubahan yang bisa direview secara terpisah. Jelaskan masalah dan hasil yang diharapkan.
2. Buat branch atau fork. Sertakan tes untuk jalur normal dan kegagalan. Untuk perubahan tampilan, periksa hasil di ponsel dan desktop.
3. Buka pull request dengan langkah verifikasi, hasil tes, dan perubahan pada data yang keluar dari perangkat. Sebutkan sumber dan lisensi jika menyertakan materi pihak ketiga.

## Fokus review

- Pastikan saldo, biaya, dan hasil simulasi terikat pada akun dan jaringan yang dipilih. Uji token bersimbol sama di dua jaringan.
- Gunakan satuan terkecil dengan bilangan bulat. Uji batas desimal, saldo tepat habis, biaya yang kurang satu unit, dan input ambigu.
- Pertahankan demo browser agar bisa dijalankan offline. Gunakan respons tiruan untuk uji jaringan. Kegagalan mengambil data harus terlihat sebagai kegagalan.
- Gunakan data sintetis. Jangan mengunggah seed, private key, alamat pribadi, log mentah, atau token akses.

Kirim temuan sensitif lewat [laporan privat](SECURITY.md). Issue publik cocok untuk pertanyaan desain, perilaku antarmuka, dan hasil tes non-sensitif.
