# RST-Voice-Changer

Rust ile yazılan, sesini canlı olarak değiştiren masaüstü uygulaması. Öncelik Windows'ta; Linux ve macOS sürümleri de planlanıyor.

**Durum:** Program çalışıyor, ilk sürüm hazırlanıyor. Henüz indirilebilir bir sürüm yok.

![RST-Voice-Changer penceresi: Dev sesi seçili, sağda konuştukça ağzı açılan karakter](docs/ekran.png)

## Neler yapar

- Sekiz hazır ses: kendi sesin, Kalın, İnce, Dev, Sincap, Robot, Telsiz, Mağara. Perde ve karakteri kendin de ayarlarsın.
- Arka plan gürültüsünü azaltır.
- "Kendimi duy" ile sesini kulaklığında dinlersin.
- Susturma ve efekti kapatma için kısayol belirlersin; oyun öndeyken de çalışır.
- Türkçe ve İngilizce.

Başka bir kişinin sesini taklit etmez, ses kopyalamaz. Sesi sabit hesaplarla değiştirir; yalnızca gürültü azaltmada küçük bir hazır sinir ağı kullanılır.

## Nasıl kullanılır

1. Programda mikrofonunu seç. Çıkış kendiliğinden "CABLE Input" olur.
2. Discord'da ya da oyunda mikrofon olarak "CABLE Output" aygıtını seç.
3. Sesini seç ve konuş.

Program kapalıyken karşı taraf seni duymaz; kapatınca Discord'da kendi mikrofonunu yeniden seç.

VB-CABLE kurulunca bilgisayarın sesi kesilirse Windows çıkışı kabloya çevirmiştir. Saatin yanındaki hoparlör simgesinden kendi hoparlörünü ya da kulaklığını yeniden seç.

Değişen sesin Discord'a ve oyunlara ulaşması için VB-Audio'nun sanal ses kablosu [VB-CABLE](https://www.vb-cable.com) gerekir. Bizim programımız değildir, kaynak kodu kapalıdır ve bağışla desteklenir. Kurulum dosyamız onu da sorarak kurar.

## Neden güvenebilirsin

- **Ses bilgisayarından çıkmaz:** Kaydedilmez, hiçbir yere gönderilmez.
- **Tek ağ bağlantısı:** Açılışta GitHub'a yeni sürüm olup olmadığı sorulur, ayarlardan kapatabilirsin. Bu kısmın tamamı [`src/update.rs`](src/update.rs).
- **Hesap, reklam ve telemetri yok.**
- **Kaynak kodu açık:** Yayın dosyalarını GitHub, bu depodaki koddan derleyecek ve kökenini kanıtlayan bir belge ekleyecek.

*In English: RST-Voice-Changer is a real-time voice changer for the desktop, written in Rust. Windows comes first; Linux and macOS versions are planned. There is no release yet. Your changed voice reaches other apps through [VB-CABLE](https://www.vb-cable.com) by VB-Audio. VB-CABLE is a donationware, all participations are welcome.*

## Güvenlik

Açık bildirme yolu ve resmi indirme yeri: [SECURITY.md](SECURITY.md)

## Lisans

[MIT](LICENSE). Kullanılan kütüphaneler: [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md)
