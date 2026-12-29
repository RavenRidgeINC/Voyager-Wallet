# Voyager Wallet

[![Offline tests](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml/badge.svg)](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml)

**Prototipe untuk tinjauan publik.** Belum diaudit untuk penggunaan dengan dana nyata. [Panduan kontribusi](CONTRIBUTING.md) · [Pelaporan privat](SECURITY.md)

Satu tampilan untuk beberapa akun dan jaringan. Tahap ini menguji apakah pengguna bisa memilih jaringan yang tepat dan melihat dampak biaya sebelum mengirim aset.

**Demo offline.** Seluruh akun, kontrak, saldo, dan biaya di aplikasi adalah data sintetis. Tidak ada koneksi blockchain, impor seed, alamat penerimaan, tanda tangan, atau pengiriman dana. Jangan gunakan untuk menyimpan aset.

## Coba langsung

Buka [index.html](index.html) secara lokal di browser dengan JavaScript aktif. Simpan keempat berkas aplikasi di folder yang sama. Tidak perlu instalasi atau server.

1. Pilih USDC di Ethereum dan isi `10,25`. Sisa saldo simulasi 1230,5 USDC. Biaya 0,00126 ETH diambil dari akun Ethereum.
2. Pilih USDC di Base dan masukkan jumlah yang sama. Saldo USDC cukup, tetapi hanya ada 0,00004 ETH untuk biaya 0,00008 ETH. ETH di Ethereum tidak dipakai untuk menutup selisih.
3. Coba Bitcoin, Solana, NEAR, dan Monero dari filter jaringan. Untuk aset asli jaringan, biaya mengurangi saldo aset tersebut. Input menerima koma atau titik desimal tanpa pemisah ribuan.

Jalankan `node --test` untuk menguji perhitungan bilangan bulat, ketelitian desimal, pemisahan jaringan, penolakan input, dan pemuatan API demo. Diuji dengan Node.js 26.13.1.

## Batas implementasi

- [core.js](core.js) memuat delapan posisi di enam jaringan, satu akun sintetis per jaringan. Dua fungsi publik menyediakan daftar saldo dan simulasi aritmetika tanpa mengubah saldo.
- [app.js](app.js) menghubungkan pilihan posisi ke pratinjau. [app.css](app.css) mengatur tampilan responsif.
- [Analisis arsitektur dan sumber](RESEARCH.md) menjelaskan acuan Rabby, Cake Wallet, dan Meteor, batas lisensi, keputusan yang masih berupa usulan, dan pengujian menuju dukungan jaringan nyata.

Pemeriksaan pertama untuk versi online adalah pembacaan saldo pada alamat publik uji di Ethereum dan Base. Akses ke layanan eksternal bisa mengungkap hubungan antaralamat. Tampilkan penyedia dan jaringan yang akan dihubungi sebelum pengguna mengaktifkannya.
