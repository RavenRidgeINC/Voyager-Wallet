# Pelaporan keamanan

Voyager Wallet masih berupa prototipe. Belum ada rilis yang disetujui untuk menyimpan, menerima, atau mengirim dana. Jangan memasukkan seed, private key, atau kredensial apa pun.

Gunakan [laporan privat GitHub](https://github.com/RavenRidgeINC/Voyager-Wallet/security/advisories/new) untuk masalah yang berpotensi membahayakan pengguna. Cantumkan revisi Git, komponen terdampak, perilaku yang diharapkan, dan hasil pengamatan dengan data sintetis. Hindari detail sensitif di issue atau pull request publik.

Tinjauan publik terhadap kode ini tidak menjamin keamanan dana. Gunakan lingkungan lokal dan data uji. Layanan eksternal serta akun orang lain berada di luar cakupan tinjauan ini.

## Kontrol yang tersedia

- Demo browser tetap offline. Dashboard live memakai proses Node di loopback IPv4 dan hanya menyediakan pembacaan saldo. Buka tautan sesi di perangkat tepercaya. Jangan merekam terminal, menyalin tautan ke chat, atau membuka sesi di browser yang tidak tepercaya.
- Token sesi berasal dari 32 byte acak sistem melalui `node:crypto`. Kegagalan sumber atau panjang yang salah menghentikan pembuatan server. Tes ini memeriksa jalur kegagalan. Tes tidak mengukur entropy dan aplikasi tidak membuat seed wallet.
- Login Monero hanya dibaca oleh proses lokal bila operator memilih berkas secara eksplisit. Gunakan RPC khusus yang dibatasi untuk membaca. Aplikasi mempercayai mesin lokal, OS, Node, curl, browser, wallet RPC dan penyedia data. Identitas jaringan, waktu pembacaan dan angka dari satu penyedia bukan bukti konsensus independen.
- [CI](.github/workflows/test.yml) menjalankan tes tanpa instalasi npm, memeriksa manifes paket yang umum, menggunakan izin baca konten dan menyematkan versi Actions ke SHA penuh. Pemeriksaan manifes tidak mendeteksi semua kode pihak ketiga. CI dapat diubah oleh orang yang berhak mengubah workflow.

## Rekomendasi sebelum rilis dengan kustodi

Bagian ini adalah usulan. Belum ada proses rilis biner atau penanda tangan di Voyager.

1. **Perubahan sumber.** Lindungi branch utama dan tag rilis. Wajibkan pemeriksaan CI dan peninjauan dari orang selain penulis. Untuk penanda tangan, pembaruan, dependensi dan workflow rilis, minta dua peninjau independen jika jumlah pengelola memungkinkan. Batalkan persetujuan lama setelah perubahan material. Hindari kredensial rilis di job pull request.
2. **Dependensi.** Tinjau sumber, lisensi, perubahan pemilik, dependensi transitif, skrip build dan kode native. Untuk Rust, simpan Cargo.lock, gunakan [build terkunci](https://doc.rust-lang.org/cargo/commands/cargo-build.html#option-cargo-build---locked), pisahkan pengambilan dependensi dari build offline dan tinjau perubahan fitur, proc macro, serta build.rs. Buat daftar komponen (SBOM) per rilis. Jangan aktifkan pembaruan otomatis tanpa tinjauan.
3. **Otorisasi dan entropy.** Utamakan penanda tangan eksternal dengan layar konfirmasi tepercaya. Pisahkan data jaringan dari proses penanda tangan dan batasi akses jaringan proses tersebut. Jika pembuatan wallet lokal dibutuhkan, gunakan pustaka terpelihara dengan sumber acak kriptografis OS seperti [getrandom](https://docs.rs/getrandom/latest/getrandom/). Hentikan operasi bila sumber belum siap atau gagal. Jangan gunakan fallback buatan, waktu, ID perangkat, atau data uji. Verifikasi pemulihan dengan vektor publik dan build rilis terisolasi. Lakukan tinjauan kriptografi independen sebelum dana nyata.
4. **Build dan distribusi.** Build dari revisi yang disetujui pada runner bersih. Bandingkan hasil dua build independen sebelum penandatanganan. Pisahkan izin build dan rilis, tanda tangani manifest, terbitkan hash, SBOM serta [bukti asal build](https://docs.github.com/en/actions/concepts/security/artifact-attestations). Verifikasi asal, commit, workflow dan hash sebelum instalasi atau pembaruan. Ikuti [SLSA](https://slsa.dev/spec/v1.2/build-track-basics). Bukti asal tidak menjamin kebenaran kode sumber.
5. **Respons.** Sediakan prosedur penghentian distribusi, pencabutan kredensial rilis, pemberitahuan pengguna, dan pemulihan ke build tepercaya yang masih didukung. Jangan menerbitkan rilis dengan temuan kritis yang belum ditangani.
