# RST-Voice-Changer

[English](README.md) | **Türkçe** | [Site](https://osman-yavuz.github.io/RST-Voice-Changer/tr/)

Discord'da ve oyunlarda sesini canlı olarak değiştiren, ücretsiz ve açık kaynaklı ses değiştirici. Şimdilik Windows için; Linux ve macOS sürümleri planlanıyor.

<p align="center">
  <a href="https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest/download/RST-Voice-Changer-Kurulum-x64.exe"><img src="docs/indir.svg" alt="Windows için indir (kurulum programı)" width="420"></a>
</p>

![RST-Voice-Changer penceresi: ses menüsü açık, sağda konuştukça ağzı açılan Kız](docs/ekran.png)

## Neler yapar

- On yedi hazır ses: Kız, Çocuk, Kalın, İnce, Dev, Sincap, Robot, Telsiz, Mağara, Canavar, Uzaylı, Hayalet, Koro, Su altı, Megafon, Dağ ve Dede.
- Kız ve Çocuk sesleri konuşanın perdesini dinler ve ona göre ayarlanır; kalın sesli de ince sesli de aynı yere gelir.
- Her seste perde ve karakteri, ayrıca yalnızca o sese özel üç ayarı değiştirirsin: Megafon'da yankılanma, yankı arası ve bozulma gibi.
- **Mikrofon sekmesi (0.3.0 ile):** gürültü ve oda yankısı azaltma, 30 dB'e kadar yükseltme, sesi aynı düzeyde tutma, on bantlı ekolayzır ve sekiz hazır ayar. Efektsiz de çalışır.
- **Hoparlör sekmesi (0.3.0 ile):** bilgisayarın çaldığı bütün ses için ekolayzır, 22 hazır ayar, 23 ortam, bas, net konuşma, gece modu, çevresel ses ve karaoke.
- "Kendimi duy" ile sesini kulaklığında dinlersin.
- Susturma ve efekti kapatma için kısayol belirlersin; oyun öndeyken de çalışır.
- Türkçe ve İngilizce.

| Mikrofon | Hoparlör |
| --- | --- |
| ![Mikrofon sekmesi: on bantlı ekolayzır ve ses temizleme sürgüleri](docs/mikrofon.png) | ![Hoparlör sekmesi: ekolayzır, hazır ayarlar, ortamlar ve karaoke](docs/hoparlor.png) |

Hoparlör sekmesi sen açana kadar kapalıdır. Açıkken Windows'un varsayılan çıkışı geçici olarak kullanmadığın bir çıkışa, örneğin monitörüne geçer; kapatınca geri döner. Böyle bir çıkış yoksa çalışmaz. Sesi yaklaşık 50 ms geciktirir.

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

## Güvenlik

Açık bildirme yolu ve resmi indirme yeri: [SECURITY.md](SECURITY.md)

## Lisans

[MIT](LICENSE). Kullanılan kütüphaneler: [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md)
