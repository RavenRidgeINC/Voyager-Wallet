# Satu wallet untuk banyak jaringan

Analisis statis sumber publik · 29 Desember 2026

**Rekomendasi** — Gunakan satu profil dengan beberapa akun. Setiap akun menyebut jaringan, sumber otorisasi, dan kemampuan yang telah diuji. Pengguna bisa melihat posisi bersama, lalu memilih jaringan saat bertransaksi. Satu profil tidak otomatis berarti satu alamat, satu saldo yang bisa dibelanjakan di mana saja, atau satu frasa pemulihan.

## Temuan dari empat repositori

### Rabby · persetujuan transaksi EVM

[Arsitektur ekstensi](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/README.md#L57-L100) memisahkan permintaan halaman, perantara ekstensi, proses latar, dan antarmuka. [Pengendali provider](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/background/controller/provider/controller.ts#L579-L639) membatasi akun yang terlihat sesuai izin situs dan status kunci. Permintaan pengiriman memeriksa akun asal dan kecocokan jaringan bila chain ID diberikan.

[SignTx](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/ui/views/Approval/components/SignTx.tsx#L1330-L1415) memanggil layanan pre-execution dan membaca perubahan saldo. Menyalin layar persetujuan saja tidak menyediakan layanan simulasi. Jika estimasi gagal atau transaksi berubah, versi online perlu membatalkan pratinjau lama dan menandai hasil sebagai belum diketahui. Demo hanya menghitung pengurangan saldo dengan biaya tetap.

### Cake Wallet · akun, modul jaringan, dan pemulihan

[Situs resmi](https://cakewallet.com/) merujuk ke cake-tech/cake_wallet. [WalletGroup](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/lib/entities/wallet_group.dart#L3-L21) mengelompokkan beberapa wallet. [WalletBase](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_core/lib/wallet_base.dart#L19-L108) menyediakan antarmuka umum untuk saldo, sinkronisasi, alamat, riwayat, dan transaksi. [Daftar tipe](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_core/lib/wallet_type.dart#L9-L47) membedakan keluarga Electrum dan EVM. Daftar tipe saja belum membuktikan semua fitur tersedia di setiap rilis.

[Bitcoin](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_bitcoin/lib/bitcoin_wallet_service.dart#L41-L61) menyimpan informasi jalur dan jenis skrip serta membedakan Electrum dan BIP39. [Monero](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_monero/lib/monero_wallet_service.dart#L344-L427) mempunyai jalur Polyseed, BIP39 dan legacy, serta memperhitungkan tinggi blok pemulihan. Untuk akun lama, pertahankan backup asal. Membuat profil baru tidak memindahkan aset maupun mengubah cara akun lama dipulihkan. Untuk akun baru dengan satu backup, uji pemulihan dari instalasi bersih dengan vektor uji setiap format sebelum menjanjikan cakupannya.

### Meteor · koneksi NEAR

[Organisasi Meteor](https://github.com/Meteor-Wallet) memuat banyak proyek. [meteor-public](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/readme.md#L5-L14) berfungsi untuk komunikasi dan integrasi. [Dokumen keamanan](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/meteor-v2/SECURITY-PUBLIC.md#L1-L17) membatasi uraian pada penyimpanan akun lokal. [SDK](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/readme.md) menghubungkan aplikasi ke Meteor. [Permintaan tanda tangan](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L444-L472) menyertakan jaringan. [Alur eksekusi](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L814-L833) dapat mengembalikan hasil transaksi yang sudah terkirim atau meminta persetujuan Meteor. Voyager harus membedakan status tersebut untuk mencegah pengiriman ulang. Kode lengkap aplikasi Meteor belum terverifikasi dalam kedua repo ini.

## Pilihan implementasi

**Usulan awal** — Pertahankan antarmuka independen. Tambahkan pembaca saldo per keluarga jaringan sebelum menyambungkan penanda tangan eksternal. Pendekatan ini bisa melayani pengguna yang ingin mempertahankan akun lama. Kekurangannya, persetujuan bisa berpindah aplikasi. Alternatif terkuat untuk aplikasi native dengan kustodi mandiri adalah mengevaluasi basis Flutter Cake. Uji biaya integrasi satu akun NEAR dan satu simulasi EVM di Linux sebelum memilih basis produksi. Belum ada keputusan platform produksi.

[Lisensi Rabby](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/LICENSE) bertuliskan MIT dengan reservasi nama dan logo. [Cake](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/LICENSE.md) mencantumkan MIT. [Repo SDK Meteor](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/LICENSE) memuat GPL versi 3. Demo ditulis terpisah tanpa menyertakan kode, logo, atau dependensi ketiganya. Periksa lisensi paket yang benar-benar akan didistribusikan beserta dependensinya sebelum menggunakan ulang kode.

## Tahap pembuktian

| Lingkup | Yang teruji di Voyager | Bukti yang masih diperlukan |
| --- | --- | --- |
| Ethereum dan Base | Simulasi biaya terpisah dan pembacaan CLI untuk ETH serta USDC pada satu alamat publik | Uji keterlambatan penyedia, pergantian blok sebelum final, dan tampilan saldo nyata yang terpisah dari simulasi |
| Bitcoin | Pembacaan BTC terkonfirmasi satu alamat dan perhitungan hingga satu satoshi | Verifikasi kepemilikan output, alamat kembalian, jenis skrip dan estimasi biaya pada jaringan uji |
| Solana dan NEAR | Pembacaan SOL serta akun NEAR bernama dengan angka presisi penuh | Uji identitas akun, biaya, hasil eksekusi dan kompatibilitas penanda tangan tiap jaringan |
| Monero | RPC lokal terbatas dengan wallet testnet kosong dalam mode offline | Uji sinkronisasi lokal, pemulihan, saldo terkunci dan saldo yang bisa dibelanjakan dengan data uji |
| Token lain, NFT, staking, swap dan bridge | Belum diterapkan | Tentukan standar aset, hak akses dan uji per operasi sebelum menampilkan fungsi |

[Circle](https://developers.circle.com/stablecoins/usdc-contract-addresses) mencantumkan kontrak USDC berbeda untuk Ethereum dan Base. Demo sengaja menggunakan ID kontrak sintetis. Untuk beberapa akun, kunci posisi harus mencakup jaringan, akun, jenis aset dan kontrak atau mint bila ada. Jika sumber tidak sinkron, tampilkan waktu pembacaan dan status tidak tersedia. Jangan ubah kegagalan menjadi saldo nol.

## Verifikasi saldo publik

Pada 29 Desember 2026, CLI membaca ETH dan USDC di alamat contoh berakhiran `dEaD` pada [README](README.md). Hasil dari [PublicNode](https://ethereum.publicnode.com/) di blok Ethereum 26735413 dan [Base](https://docs.base.org/get-started/connect-to-base) di blok Base 76750923 dicocokkan dengan permintaan JSON-RPC terpisah ke `eth.drpc.org` dan `base.drpc.org` pada nomor blok yang sama. Keempat hasil cocok hingga satuan terkecil. Ini memverifikasi dua pembacaan sesaat. CLI tidak melakukan pengecekan lintas penyedia secara otomatis. Menjalankan ulang CLI akan memilih blok terbaru.

## Metode dan batas

Analisis ini menggunakan situs resmi, dokumentasi Circle, serta berkas dari empat revisi Git yang ditautkan di atas. Kami membaca kode sumber tanpa menjalankan aplikasi atau skrip instalasi proyek asal. Kajian ini tidak mencakup pengujian layanan mereka, pemulihan akun nyata, atau audit penyimpanan kunci.
