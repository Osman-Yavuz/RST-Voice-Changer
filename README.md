# RST-Voice-Changer

Discord'da ve oyunlarda sesini canlı olarak değiştiren, ücretsiz ve açık kaynaklı masaüstü programı. Şimdilik Windows için; Linux ve macOS sürümleri planlanıyor.

<p align="center">
  <a href="https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe"><img src="docs/indir.svg" alt="Windows için indir (kurulum programı)" width="420"></a>
</p>

![RST-Voice-Changer penceresi: ses menüsü açık, sağda konuştukça ağzı açılan Kız](docs/ekran.png)

## Neler yapar

- On yedi hazır ses: Kız, Çocuk, Kalın, İnce, Dev, Sincap, Robot, Telsiz, Mağara, Canavar, Uzaylı, Hayalet, Koro, Su altı, Megafon, Dağ ve Dede.
- Kız ve Çocuk sesleri konuşanın perdesini dinler ve ona göre ayarlanır; kalın sesli de ince sesli de aynı yere gelir.
- Her seste perde ve karakteri, ayrıca yalnızca o sese özel üç ayarı değiştirirsin: Megafon'da yankılanma, yankı arası ve bozulma gibi.
- Arka plan gürültüsünü azaltır.
- "Kendimi duy" ile sesini kulaklığında dinlersin.
- Susturma ve efekti kapatma için kısayol belirlersin; oyun öndeyken de çalışır.
- Türkçe ve İngilizce.

Başka bir kişinin sesini taklit etmez, ses kopyalamaz. Sesi sabit hesaplarla değiştirir; yalnızca gürültü azaltmada küçük bir hazır sinir ağı kullanılır.

## Kurulum

1. Yukarıdaki düğmeyle [kurulum programını](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe) indir ve aç.
2. Windows "Kişisel bilgisayarınızı korudu" derse nedeni programın imzasız olmasıdır. Dosyayı bu sayfadan indirdiysen "Ek bilgi", sonra "Yine de çalıştır" de. Emin değilsen önce [dosyayı doğrula](SECURITY.md#dosyayı-doğrulama).
3. "VB-CABLE'ı da kur" kutusunu işaretli bırak. Kurulumun sonunda VB-CABLE'ın penceresi açılır, Windows yönetici izni ister. "Install Driver" düğmesine bas, bitince pencereyi kapat.

VB-CABLE, sesini Discord'a ve oyunlara taşıyan sanal ses kablosudur. Bizim programımız değildir: [VB-Audio](https://www.vb-cable.com) yapar, kaynak kodu kapalıdır ve bağışla desteklenir. Beğenirsen sitesinden destek olabilirsin.

Kurulumsuz kullanmak istersen [zip dosyasını](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-windows-x64.zip) indir, bir klasöre çıkar ve `RST-Voice-Changer.exe` dosyasını aç. VB-CABLE'ı o zaman [sitesinden](https://www.vb-cable.com) kendin kurarsın.

## Nasıl kullanılır

1. Programda mikrofonunu seç. Çıkış kendiliğinden "CABLE Input" olur.
2. Discord'da ya da oyunda mikrofon olarak "CABLE Output" aygıtını seç. Listede yoksa Discord'u kapatıp aç; yine görünmezse ya da ses gitmezse bilgisayarı yeniden başlat.
3. Sesini seç ve konuş.

Program kapalıyken karşı taraf seni duymaz; kapatınca Discord'da kendi mikrofonunu yeniden seç.

VB-CABLE kurulunca bilgisayarın sesi kesilirse Windows çıkışı kabloya çevirmiştir. Saatin yanındaki hoparlör simgesinden kendi hoparlörünü ya da kulaklığını yeniden seç.

## Güncelleme ve kaldırma

Yeni sürüm çıkınca program haber verir; kendisi hiçbir şey indirmez. Yeni kurulum dosyasını indirip aç, ayarların kalır.

Kaldırmak için Windows Ayarlar > Uygulamalar bölümünü kullan. Ayarlarının ve VB-CABLE'ın da silinip silinmeyeceği ayrıca sorulur.

## Neden güvenebilirsin

- **Ses bilgisayarından çıkmaz:** Kaydedilmez, hiçbir yere gönderilmez.
- **Tek ağ bağlantısı:** Açılışta GitHub'a yeni sürüm olup olmadığı sorulur, ayarlardan kapatabilirsin. Bu kısmın tamamı [`src/update.rs`](src/update.rs).
- **Hesap, reklam ve telemetri yok.**
- **Kaynak kodu açık:** Yayın dosyalarını GitHub, bu depodaki koddan derler ve kökenini kanıtlayan bir belge ekler.

## In English

RST-Voice-Changer is a free, open source, real-time voice changer for Windows 10 and 11, written in Rust. The interface is in English and Turkish.

[Download the setup](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe), leave "Install VB-CABLE too" ticked, press "Install Driver" in the VB-CABLE window and close it. Then choose "CABLE Output" as your microphone in Discord or your game. If it is not listed, restart the computer.

The program is not code signed yet, so Windows may warn about an unknown publisher. Your voice is never recorded or sent anywhere. Your changed voice reaches other apps through [VB-CABLE](https://www.vb-cable.com) by VB-Audio. VB-CABLE is a donationware, all participations are welcome.

## Güvenlik

Açık bildirme yolu ve resmi indirme yeri: [SECURITY.md](SECURITY.md)

## Lisans

[MIT](LICENSE). Kullanılan kütüphaneler: [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md)
