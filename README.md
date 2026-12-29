# Voyager Wallet

[![Offline tests](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml/badge.svg)](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml)

**Prototipe untuk tinjauan publik.** Belum diaudit untuk penggunaan dengan dana nyata. [Panduan kontribusi](CONTRIBUTING.md) · [Pelaporan privat](SECURITY.md)

Voyager menampilkan saldo beberapa jaringan dalam satu dashboard. Aplikasi hanya membaca saldo. Demo simulasi terpisah memakai angka sintetis. Tidak ada pembuatan seed, impor private key wallet, penandatanganan, atau pengiriman dana.

## Jalankan dashboard lokal

Gunakan Node.js 24 atau 26. Tidak ada instalasi npm. Jalankan dari root repo di komputer tepercaya.

```sh
node dashboard.mjs
```

1. Buka tautan sesi dari terminal **di komputer yang sama**. Server hanya mendengarkan di 127.0.0.1 port 8787. Jangan bagikan tautan, keluaran terminal, atau tangkapan layar yang menampilkan token.
2. Pilih jaringan dan tekan **Isi contoh**, atau masukkan satu alamat publik. Untuk Monero lihat bagian khusus di bawah. Jangan menempelkan seed, private key, atau kredensial. Validasi bentuk tidak dapat membedakan semua rahasia dari alamat publik.
3. Baca tujuan pengiriman data dan setujui satu pembacaan. Klik **Periksa saldo**. Penyedia eksternal akan melihat alamat atau nama akun serta IP koneksi. Tidak ada permintaan otomatis ke blockchain. Membaca beberapa alamat dari koneksi yang sama bisa mengaitkan identitasnya.
4. Pilih jaringan berikutnya untuk menambah hasil. Halaman menampilkan satu hasil terakhir per jaringan, termasuk waktu pemeriksaan. Pembacaan yang gagal menggantikan hasil sebelumnya dengan pesan kegagalan. Nominal bukan jaminan saldo yang bisa dibelanjakan.
5. **Hapus semua** membersihkan hasil dan input di halaman. Tindakan itu tidak menarik kembali permintaan yang sudah dikirim. Browser menyimpan token sesi di sessionStorage agar muat ulang berfungsi. Hentikan server dengan Ctrl+C untuk mengakhiri sesi dan tutup tab.

| Jaringan | Yang ditampilkan | Sumber dan batas |
| --- | --- | --- |
| Ethereum dan Base | ETH dan USDC per alamat | [PublicNode](https://ethereum.publicnode.com/) dan [Base](https://docs.base.org/get-started/connect-to-base), masing-masing pada satu nomor blok |
| Bitcoin | BTC terkonfirmasi pada satu alamat mainnet | [Blockstream Esplora](https://github.com/Blockstream/esplora/blob/master/API.md), tidak termasuk mempool dan alamat kembalian lain |
| Solana | SOL asli dalam satu akun | [Solana getBalance](https://solana.com/docs/rpc/http/getbalance) dengan komitmen finalized. Token SPL belum disertakan |
| NEAR | Saldo akun bernama dan nominal terkunci jika ada | [FASTNEAR](https://docs.near.org/api/rpc/providers), [view_account](https://docs.near.org/api/rpc/contracts) pada finality final. Belum mengurangi cadangan penyimpanan atau menghitung token |
| Monero | XMR total dan bagian yang sudah terbuka, seluruh akun wallet lokal | [Wallet RPC](https://www.getmonero.org/resources/developer-guides/wallet-rpc.html#get_balance). Dua angka ini tidak dijumlahkan |

### Monero opsional pada Linux

Alamat publik XMR saja tidak cukup. Gunakan layanan `monero-wallet-rpc` milik sendiri yang sudah membuka wallet uji dan sinkron dengan jaringan yang benar. Jalankan khusus di loopback dengan `--restricted-rpc`, `--rpc-bind-ip 127.0.0.1`, dan `--rpc-bind-port 18082`. Pertahankan autentikasi bawaan agar RPC membuat berkas login. Jangan mengekspos port ke jaringan.

Pilih berkas login otomatis milik pengguna yang menjalankan dashboard, tanpa izin grup atau pengguna lain (0400 atau 0600). Masukkan **lokasi berkas**, tanpa menyalin isinya. Dibutuhkan curl sistem yang mendukung HTTP Digest.

```sh
VOYAGER_MONERO_LOGIN_FILE=/path/to/monero-wallet-rpc.18082.login node dashboard.mjs
```

[Adaptor lokal](monero.mjs) hanya meminta `get_height` dan `get_balance`. Login dibaca oleh proses lokal saat diminta dan diteruskan ke curl melalui stdin. Dashboard tidak membuka wallet, mengimpor view key, atau memverifikasi status sinkronisasi terhadap daemon. Pastikan tinggi wallet benar dan periksa jaringan di wallet asal. Wallet view-only yang belum mengimpor key image dapat melebihkan saldo. Uji integrasi memakai wallet testnet kosong yang offline. Belum ada pengujian saldo XMR mainnet.

## Coba demo offline

Buka [index.html](index.html) secara lokal di browser dengan JavaScript aktif. Simpan keempat berkas aplikasi di folder yang sama. Tidak perlu instalasi atau server.

1. Pilih USDC di Ethereum dan isi `10,25`. Sisa saldo simulasi 1230,5 USDC. Biaya 0,00126 ETH diambil dari akun Ethereum.
2. Pilih USDC di Base dan masukkan jumlah yang sama. Saldo USDC cukup, tetapi hanya ada 0,00004 ETH untuk biaya 0,00008 ETH. ETH di Ethereum tidak dipakai untuk menutup selisih.
3. Coba Bitcoin, Solana, NEAR, dan Monero dari filter jaringan. Untuk aset asli jaringan, biaya mengurangi saldo aset tersebut. Input menerima koma atau titik desimal tanpa pemisah ribuan.

Jalankan `node --test` untuk menguji perhitungan bilangan bulat, ketelitian desimal, pemisahan jaringan, penolakan input, dan pemuatan API demo. Diuji dengan Node.js 26.13.1.

## Alternatif CLI untuk Ethereum dan Base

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
