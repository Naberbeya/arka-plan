# Arka Plan (Rust)
<img src="ikon/ikon.png" width="128" alt="Arka Plan ikonu">

İndirilmiş kısa videoları masaüstü ve/veya kilit ekranı yapar.

- Aç: `~/Applications/Arka Plan.app` · Kur: `kur.command` · Kaldır: `./kur.command kaldir` (önceki duvar kağıdı döner)
- Sağ tık (video): Hızlı İşlemler > Arka Plan Olarak Ayarla = masaüstü + kilit
- Komut: `arkaplan masaustu|kilit|ikisi <video>`, `arkaplan kapat masaustu|kilit|ikisi`, `arkaplan durum`
- Masaüstü: LaunchAgent `com.naberbeya.arkaplan`; kapalıyken yok. Görünmezken, kilitliyken ve uykuda durur (Düşük Güç Modu'nda oynar).
- Kilit: macOS Aerial motoru; ek süreç yok. Kopya 60 fps HEVC, 3 zamansal katman (15/30/60) olarak yeniden kodlanır: Apple oynatıcısı kilit açılışındaki yavaşlamayı bu katmanlarla yapar, katmansız videoda donar. 30 sn'den kısa klip tekrarlanır, 120 sn'den uzunu kesilir. Yalnız kilit seçilirse masaüstünde o videonun donuk karesi görünür.
- MP4/MOV/MKV (HEVC, H.264) yeniden kodlanmaz; WebM bir kez HEVC'ye çevrilir. macOS 26.6'da denendi.

## Kurulum
macOS 26 ve [Rust](https://rustup.rs) gerekir; MKV/WebM için ayrıca ffmpeg. `./kur.command` derler ve kurar.
Not: Kilit ekranı, Apple'ın belgelemediği Aerial dosyalarını düzenler; macOS güncellemesiyle bozulabilir.
