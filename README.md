# Voyager Wallet

[![Offline tests](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml/badge.svg)](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml)

**Prototipe untuk tinjauan publik.** Belum diaudit untuk penggunaan dengan dana nyata. [Panduan kontribusi](CONTRIBUTING.md) · [Pelaporan privat](SECURITY.md)

Satu tampilan untuk beberapa akun dan jaringan. Tahap ini menguji apakah pengguna bisa memilih jaringan yang tepat dan melihat dampak biaya sebelum mengirim aset.

**Demo browser** memakai akun, kontrak, saldo, dan biaya sintetis. Demo tidak terhubung ke blockchain. **CLI opsional** membaca saldo publik ETH dan USDC dari satu jaringan yang dipilih per perintah. Keduanya tidak mengimpor seed, menyimpan kunci, menandatangani transaksi, atau mengirim dana.

## Coba demo offline

Buka [index.html](index.html) secara lokal di browser dengan JavaScript aktif. Simpan keempat berkas aplikasi di folder yang sama. Tidak perlu instalasi atau server.

1. Pilih USDC di Ethereum dan isi `10,25`. Sisa saldo simulasi 1230,5 USDC. Biaya 0,00126 ETH diambil dari akun Ethereum.
2. Pilih USDC di Base dan masukkan jumlah yang sama. Saldo USDC cukup, tetapi hanya ada 0,00004 ETH untuk biaya 0,00008 ETH. ETH di Ethereum tidak dipakai untuk menutup selisih.
3. Coba Bitcoin, Solana, NEAR, dan Monero dari filter jaringan. Untuk aset asli jaringan, biaya mengurangi saldo aset tersebut. Input menerima koma atau titik desimal tanpa pemisah ribuan.

Jalankan `node --test` untuk menguji perhitungan bilangan bulat, ketelitian desimal, pemisahan jaringan, penolakan input, dan pemuatan API demo. Diuji dengan Node.js 26.13.1.

## Baca saldo publik dengan Node.js

Jalankan `node balances.mjs --help` untuk melihat petunjuk tanpa membuat koneksi. Perintah di bawah memakai alamat publik contoh yang berakhiran `dEaD`. Jangan kirim dana ke alamat ini. Jangan masukkan kunci privat atau frasa pemulihan.

**Privasi** — Perintah yang menyertakan alamat mengirimkannya ke penyedia RPC pilihan dan mengungkap IP koneksi. Argumen juga bisa terlihat di riwayat terminal dan daftar proses. Gunakan hanya alamat yang memang boleh diketahui publik.

```sh
node balances.mjs ethereum 0x000000000000000000000000000000000000dEaD
node balances.mjs base 0x000000000000000000000000000000000000dEaD
```

[balances.mjs](balances.mjs) memakai [PublicNode](https://ethereum.publicnode.com/) untuk Ethereum dan [RPC publik Base](https://docs.base.org/get-started/connect-to-base) untuk Base. Alamat kontrak USDC mengikuti [daftar Circle](https://developers.circle.com/stablecoins/usdc-contract-addresses).

1. Periksa format alamat, kemudian cocokkan `eth_chainId` dengan jaringan pilihan sebelum mengirim alamat. Pemeriksaan format tidak memvalidasi checksum atau kepemilikan.
2. Ambil nomor blok dengan `eth_blockNumber`. Gunakan nomor yang sama untuk `eth_getBalance` dan `eth_call` pada kontrak USDC.
3. Cetak JSON berisi `network`, `block`, `ETH`, dan `USDC` sebagai string agar angka tetap presisi. Jika salah satu pembacaan gagal, proses keluar dengan kode 1 tanpa mencetak saldo parsial.

Hasil bergantung pada penyedia RPC. Blok terbaru bisa berubah sebelum final dan layanan publik bisa membatasi permintaan. Pembacaan ini belum terhubung ke tampilan demo. [Tes CLI](balances.test.mjs) memakai respons tiruan dan tidak memanggil layanan eksternal.

## Batas implementasi

- [core.js](core.js) memuat delapan posisi di enam jaringan, satu akun sintetis per jaringan. Dua fungsi publik menyediakan daftar saldo dan simulasi aritmetika tanpa mengubah saldo.
- [app.js](app.js) menghubungkan pilihan posisi ke pratinjau. [app.css](app.css) mengatur tampilan responsif.
- [Analisis arsitektur dan sumber](RESEARCH.md) menjelaskan acuan Rabby, Cake Wallet, dan Meteor, batas lisensi, keputusan yang masih berupa usulan, dan pengujian menuju dukungan jaringan nyata.
