# Tasarım

Durum: 1 Ocak 2027'de onaylandı. Sesi ulaştırma yolu: VB-CABLE (A). Aynı gün, VB-CABLE'ın bizim kurulum dosyamızla gelmesine karar verildi.

## Neden

Ücretsiz ses değiştiricilere güvenilmiyor, iyileri de pahalı. RST-Voice-Changer eğlence için, ücretsiz ve açık kaynak bir ses değiştirici olacak. En önemli hedef insanların programa güvenebilmesi.

## Hedefler

- Discord'da ve oyunlarda konuşurken sesi canlı değiştirmek.
- Kurması, güncellemesi ve kaldırması EasyPeek kadar kolay ve temiz olmak.
- Güvenlikle ilgili her sözün koddan ya da GitHub'dan kontrol edilebilmesi.
- Önce Windows 10 ve 11 (64 bit), sonra Linux, sonra macOS.

## Kapsam dışı

- Yapay zekâ, ses kopyalama, başka bir kişinin sesine dönüştürme.
- Hesap, reklam, telemetri, ücretli bölüm.
- Başkasının yazdığı eklentileri (VST gibi) çalıştırmak. Eklenti, programın içinde yabancı kod demektir.

## Ne olursa başarısız sayarız

- Ses çalışıyor ama insanlar kurmaya çekiniyor.
- Kaldırınca geride dosya, kayıt ya da bozulmuş bir mikrofon ayarı kalıyor.

## Sesi uygulamalara ulaştırma: değerlendirilen yollar

Zor kısım sesi değiştirmek değil, değişen sesi Discord'a mikrofon olarak vermek. Windows bunun için hazır bir kapı sunmuyor.

| | A. Hazır sanal kablo (seçildi) | B. Windows ses motoruna efekt (APO) | C. Kendi sürücümüz |
| --- | --- | --- | --- |
| Bizim programın yetkisi | Normal kullanıcı | Yönetici | Yönetici ve çekirdek |
| Sisteme kurulan | VB-Audio'nun kendi sürücüsü | Ses hizmetine imzasız DLL ve kayıt defteri | Windows çekirdeğine sürücü |
| Kullanıcının işi | Bizim kurulum, Discord'da mikrofon seçimi | Yalnızca bizim kurulum | Yalnızca bizim kurulum |
| Hatamızın etkisi | Yalnızca bizim program kapanır | Bütün bilgisayarın sesi etkilenebilir | Mavi ekran |
| Maliyet | Ücretsiz; adı ve bağış yolu gösterilmeli | Yok | EV sertifikası ve Microsoft onayı |
| Zayıf yanı | VB-CABLE kapalı kaynak; program kapalıyken karşı taraf seni duymaz | İmzasız yüklenip yüklenmediği belirsiz, antivirüs uyarısı olasılığı yüksek | Tek kişilik proje için ağır |

**Seçilen: A.** Amacımız güven. "Yönetici izni ver, ses sistemine imzasız dosya koyayım" diyen bir program, kaçındığımız programlara benzer. A'da bizim program sıradan bir program olarak kalır. Linux'ta PipeWire sanal mikrofonu sürücüsüz verir, macOS'ta da hazır bir kablo kullanılır; yani aynı yapı üç sistemde de çalışır.

B tamamen kapanmıyor: ses motoru çıkıştan bağımsız yazılır. İleride dosyalarımız imzalanırsa isteğe bağlı bir seçenek olarak denenebilir.

### VB-CABLE bizim kurulumla gelir

Kullanıcı tek dosya indirir, başka program aramaz. VB-Audio'nun [koşulları](https://vb-audio.com/Services/licensing.htm) temel VB-CABLE paketinin değiştirilmeden başka programların kurulumuna konmasına izin veriyor. Şartı, kullanıcının bunun VB-Audio'nun bağış usulü programı olduğunu görmesi ve destek olabilmesi.

Paketin içindeki `readme.txt` başka bir kurulumun içine koymak için yazarın onayını ister ve koşullar için bu sayfaya yönlendirir; sayfadaki izin o onaydır.

- Kurulumda ayrı ve görünür bir adımdır: "VB-CABLE, VB-Audio'nun ücretsiz sanal ses kablosu. Kaynak kodu kapalıdır." Yanında üreticinin sitesi ve bağış bağlantısı durur. Aynı bilgi programın "Hakkında" bölümünde ve README'de de vardır.
- Kablo zaten kuruluysa adım atlanır. Kullanıcı kutuyu kaldırıp kablosuz da kurabilir; program o zaman kablonun eksik olduğunu söyler ve kurulumu yeniden açmasını ister.
- Yönetici izni yalnızca bu adımda, VB-Audio'nun kendi kurulumu için istenir.
- Paket depoda durmaz. Yayın sırasında üreticinin sitesinden alınır; SHA-256 özeti ve dijital imzası beklenenle aynı değilse yayın durur.

## Kullanıcı ne görür

Pencere üç sekmedir: **Efektler**, **Mikrofon** ve **Hoparlör**. Efektler bir karakter seçme
ekranıdır: her sesin bir yüzü ve bir rengi vardır.

```
 (Efektler)  Mikrofon  Hoparlör                                    [ ] Kendimi duy  [çark]

 [ Dev                 v ]                      ^         ^
 Sesin değişiyor                              (  o     o   )
 Genel                                        (   \_____/   )   konuştukça ağzı açılır
 Perde 9 kalın      Karakter 5 iri            (             )
 ──●─────┼───────   ●───────┼───────
 Bu sese özel
 Gümbürtü %45   Homurtu %20   Salon %20
 ────●─────     ──●───────    ──●───────
 [ Sustur ]  [ Efekti kapat ]
 Discord'da mikrofon olarak CABLE Output'u seç.
```

Mikrofon ve Hoparlör aynı düzeni paylaşır: solda durum, aygıtlar ve hazır ayarlar; sağda on
bantlı ekolayzır; altta öbek öbek sürgüler. Ekolayzırın arkasından o sekmenin karakteri bakar.

- **Mikrofon** karşı tarafa giden sesi düzeltir ve efektten bağımsız çalışır; "Kendi sesin" seçiliyken
  ya da efekt kapalıyken de. Sıra: temizlik, ekolayzır ve ton, düzey, ardından ses efekti. Ayarlar:
  `src/dsp/microphone.rs`.
- **Hoparlör** bilgisayarın çaldığı bütün sese uygulanır, mikrofona dokunmaz. Kapalı gelir. Ayarlar:
  `src/dsp/speaker.rs`.

### Hoparlör ayarları nasıl çalışır

Sürücü ve yönetici izni olmadan bütün sesi işlemenin yolu, sesi önce kimsenin dinlemediği bir
çıkışa göndermektir. Program Windows'un varsayılan çıkışını geçici olarak boş bir çıkışa
(genellikle monitörün ses çıkışı) alır, oradaki sesi Windows'un kendi yoluyla (WASAPI loopback)
yakalar, işler ve asıl hoparlöre verir.

- Varsayılan çıkışı değiştirmek için belgelenmiş bir Windows arayüzü yoktur; ses çıkışı değiştiren
  öteki programların da kullandığı `IPolicyConfig` çağrılır (`src/endpoint.rs`).
- Değiştirmeden **önce** eski çıkış ve ses düzeyi diske yazılır. Kapatınca, program kapanınca, zorla
  kapatılınca (bekleyen ikinci kopya) ve elektrik kesilince (sonraki oturum açılışı) geri alınır.
  Kayıt yazılamıyorsa çıkış hiç değiştirilmez.
- Görüşmeler için seçilmiş çıkışa dokunulmaz. Kullanıcı kendisi başka bir hoparlör seçerse program
  çekilir.
- Boş çıkış yalnızca monitör ya da dijital çıkışsa kendiliğinden seçilir. Yoksa kullanıcıya söylenir;
  VB-CABLE bu iş için kullanılmaz, çünkü oradaki ses karşı tarafa gider.
- Bedeli, bilgisayarın sesinin yaklaşık 50 ms gecikmesidir. Pencere bunu açmadan önce yazar.

Görünüşün kuralları:

- **Ses, adına tıklanınca açılan menüden seçilir.** Her ses kendi renginde bir satırdır: yüzü, adı
  ve kısa tarifi. Ok tuşları, Enter ve Esc ile de kullanılır; sığmazsa kayar.
- **Seviye göstergesi karakterin ağzıdır:** ses geldikçe açılır. Gözleri fareyi izler. Perde ve
  Karakter sürgüleri başını uzatır, büyütür ya da küçültür.
- **Pencerenin rengi çalan sesin rengidir.** Ses değişmiyorken renk çekilir ve karakter uyur. Renk
  tek başına kullanılmaz; adın altındaki başlık aynı şeyi yazıyla söyler.
- **Her boya uyar.** Pencere 1180x760 açılır, 380x420'ye kadar küçülür. 860 noktadan genişse yazılar
  yüzün yanında, darsa altındadır. Sığmayan pencere kayar.
  Denetimlerin taşmadığı ve üst üste binmediği yedi ayrı boyda testle denetlenir.
- Yüzler resim dosyası değildir, kodla çizilir; her boyda keskindir ve dışarıdan dosya gelmez.
- Yazı tipi Windows ile gelen Segoe UI'dır, adlar onun en kalın hâliyle yazılır.
- **Ayarlar iki öbektir:** "Genel" her seste aynıdır, "Bu sese özel" seçili sesle değişir. Alçak
  pencerede başlıklar kalkar, sürgüler sıklaşır.
- Sürgüler sayıyı sözle yazar ("9 kalın", "5 iri"); sese özel olanlar yüzdedir.
- Renk sesten geldiği için ayrı koyu ve açık görünüm yoktur. Yazıların her renkte okunurluğu (4,5:1)
  ve kutu çizgilerinin seçilmesi (3:1) testle denetlenir.
- Başlık çubuğu pencerenin rengini alır (Windows 11). Simge, seçili sesin renginde bir yüzdür; ses
  gitmiyorken uyur.
- Pencere ilk açıldığında 2,6 saniyelik hafif bir melodi çalar. Ses dosyası yoktur, notalar
  `src/signal.rs` içinde hesaplanır. Simgeyle gizli başlarken çalmaz.
- Kod: `src/ui/` (`mod.rs` pencere, `settings.rs` ayarlar, `help.rs` yardım, `microphone.rs` ve
  `speaker.rs` öteki iki sekme, `board.rs` onların ekolayzırı ve sürgüleri, `ear.rs` mikrofon seviyesi, `faces.rs` karakterler, `theme.rs` renkler, `app.rs` ses, simge ve dosyayla bağ).

Ayarlar çark düğmesiyle açılır ve beş bölümdür:

- **Program:** pencereyi kapatınca saatin yanında çalışmaya devam etme, Windows ile başlama ve
  açılış melodisi. İlk ikisi kapalı gelir, çünkü ikisinde de mikrofon pencere görünmeden açık kalır. Başlangıç kutusu
  Windows'taki gerçek durumu gösterir; Görev Yöneticisi'nde kapatılmışsa işaretsizdir.
- **Kısayollar:** susturma (Ctrl+Alt+F9) ve efekt (Ctrl+Alt+F10). Değiştirilir ya da kaldırılır.
  Kısayol başka bir programdaysa bunu yazar. Basılınca kısa bir ses çalar; susturmanın sesi ancak
  mikrofon gerçekten kapanınca ya da açılınca gelir. Ses varsayılan hoparlörden çıkar, karşı tarafa
  gitmez.
- **Güncelleme:** açılışta GitHub'a sorma (açık gelir) ve "Şimdi bak".
- **Windows:** mikrofon izni ve ses aygıtları sayfalarını açar, bunları değiştirmez. Bilgisayarda
  ne tutulduğunu yazar.
- **Hakkında:** sürüm, kaynak kodu, sorun bildirme, VB-CABLE'ın sahibi ve sitesi.

Ayarlar bir saniye içinde kendiliğinden `%APPDATA%\RST-Voice-Changer` klasörüne yazılır. Programın
yanında ayar dosyası varsa o kullanılır. Susturma kapanıp açılınca da sürer. Yönetici olarak
açılırsa hiçbir ayar yazılmaz.

- İlk açılışta üç adımlı yardım: mikrofonunu seç, kablonun hazır olduğunu gör, Discord'da "CABLE Output" seç. Üçü tek ekrandadır; ilk ikisini program kendisi işaretler. Ayarlar'daki Hakkında bölümünden yeniden açılır.
- Mikrofonun seviyesi, seçim kutusunun altındaki çubuktur. Ses kırpılıyorsa ya da mikrofon açıldığından beri hiç konuşma gelmediyse yazıyla söylenir. Yalnızca susan kullanıcı uyarılmaz.
- "Sustur" mikrofonu ve çıkışı gerçekten kapatır. Pencere "Mikrofon kapalı" sözünü ancak aygıtlar bırakıldıktan sonra yazar. "Sesi aç" denene kadar hiçbir şey mikrofonu yeniden açmaz.
- "Efekti kapat" sesi kesmez: sesin değişmeden geçer, başlık "Kendi sesin gidiyor" yazar. Program kapatılırken, karşı tarafın artık seni duymayacağı söylenir ve sorulur; soru kapatılabilir. Ses kabloya gitmiyorsa sorulmaz.
- Genel kısayollar oyundayken de susturur ve efekti kapatır. `RegisterHotKey` ile alınır, klavye dinlenmez. Ctrl+C, Alt+F4 ve AltGr ile yazılan işaretler gibi her programda gereken tuşlar kabul edilmez.
- "Kendimi duy" her açılışta kapalıdır; hoparlörle açılırsa ses çınlar.
- Mikrofon ya da çıkış çekilirse program bunu yazar ve aygıt geri gelince devam eder.
- Arayüz Türkçe ve İngilizcedir. Windows Türkçeyse Türkçe, değilse İngilizce açılır; yardımdan ve Ayarlar'dan değiştirilir. İki dilin yazıları kodda yan yanadır (`src/lang.rs`).

## Güvenlik kararları

| Karar | Kullanıcı nasıl kontrol eder |
| --- | --- |
| Ses diske yazılmaz, hiçbir yere gönderilmez. Kayıt özelliği yoktur. | Kod ve ağ ölçümü |
| Tek ağ bağlantısı: GitHub'a son sürüm sorusu, açılışta ve "Şimdi bak" denince. Açılıştaki kapatılabilir. | Tek dosya, `src/update.rs` |
| Programımız yönetici yetkisi istemez; hizmeti ve zamanlanmış görevi yoktur. Kurulan tek sürücü VB-CABLE'dır, kurulumda sorulur. | Manifest ve kurulum testi |
| Mikrofon yalnızca program açıkken ve susturulmamışken kullanılır. Saatin yanındaki simgede ve pencerede görünür, ikisinden de susturulur. | Windows'un mikrofon göstergesi |
| Windows'un ses çıkışı yalnızca Hoparlör ayarları açıkken değişir ve her kapanışta geri döner. | `src/audio/route.rs` testleri |
| DLL yalnızca System32'den yüklenir. | `tests/dll.rs` |
| Ayar dosyası sınırlı boyutta okunur, bağlantı izlenmeden yazılır. | Testler |
| Ses işleme yalnızca Rust; C/C++ ses kütüphanesi yok. | `Cargo.lock` |
| Yeni kütüphane ancak gerekçesiyle eklenir; açık, lisans ve kaynak her itişte denetlenir. | `deny.toml` |
| Yayın yalnızca GitHub'da derlenir, sahibin onayıyla çıkar, köken belgesi ve SHA-256 taşır. | `gh attestation verify` |
| Paketleyici ve gizleme yok. Antivirüs uyarısı çıkarsa gizlenmez, yazılır. | Sürüm notu |

İlk sürümler kod imzası taşımayacak ve SmartScreen "bilinmeyen yayıncı" diyebilecek. Bu belgelerde açıkça yazılır.

Ücretsiz imza veren SignPath Foundation, içinde kapalı kaynak parça bulunan projeleri kabul etmiyor ([koşulları](https://signpath.org/terms.html)). VB-CABLE pakette olduğu sürece bu yol büyük olasılıkla kapalıdır. Seçim 4. adımda yapılır:

- **İmzasız kalmak:** ücretsiz, SmartScreen uyarısı sürer.
- **Ücretli imza almak:** fiyatı ve Türkiye'den alınabilirliği araştırılmadı.
- **Kabloyu pakete koymak yerine kurulum sırasında üreticiden indirmek:** kullanıcı yine tek dosya indirir, ama kurulum internet ister. SignPath'in bunu kabul edip etmeyeceği sorulmalı.

## Kurulum, kaldırma, güncelleme

EasyPeek'in denenmiş yapısı alınır (Inno Setup, sabit sürüm ve özetle):

- **Kurulum:** VB-CABLE adımı dışında yönetici istemez. Dil, masaüstü ve Başlat kısayolu, Windows'la başlama seçenekleri vardır; kutular bilgisayarın o anki durumunu gösterir. Aynı klasördeki eski kurulum dosyalarını silmeyi önerir.
- **Kaldırma:** programı, kısayolları ve başlangıç kaydını siler, ayarları silmeden önce sorar. VB-CABLE'ı da kaldırmak isteyip istemediğini ayrıca sorar; başka programlar da kullanabileceği için kutu boş gelir.
- **Güncelleme:** program yeni sürümü haber verir, "İndir" kurulum dosyasını tarayıcıda GitHub'dan indirir. Hiçbir şey kendiliğinden inmez ve kurulmaz. Ayarlar kalır.
- **Fark:** EasyPeek'teki zorunlu sözleşme ekranı ban riski içindi. Burada öyle bir risk bilinmiyor, bu yüzden sözleşme ekranı konmaz; MIT lisansı yeterlidir.
- Gerçek kurulum, güncelleme ve kaldırma her itişte GitHub'ın boş Windows makinesinde denenir.

## Yapı

Mikrofon → kesme ve temizlik → gürültü azaltma → ekolayzır, ton ve düzey → perde ve karakter → efekt → sınırlayıcı → kablo

Boş çıkış → yakalama → hoparlör ayarları → sınırlayıcı → asıl hoparlör

| Dosya | Görevi |
| --- | --- |
| `src/dsp/` | Ses işleme. İşletim sistemini bilmez, dosyayla test edilir. |
| `src/audio.rs` | Aygıtlar ve ses akışı |
| `src/audio/route.rs`, `src/endpoint.rs` | Hoparlör yolu, Windows'un ses çıkışı ve geri alma kaydı |
| `src/presets.rs` | Hazır sesler ve sese özel ayarların adları, yalnızca sayılar |
| `src/config.rs`, `src/update.rs`, `src/win.rs`, `src/icon.rs`, `src/ui/` | EasyPeek'teki görevler |

- Kütüphaneler: `cpal` (ses aygıtı), `rtrb` (iş parçacıkları arası ses), `nnnoiseless` (gürültü), `eframe` (arayüz), `tray-icon` (saatin yanındaki simge), `serde` ve `toml` (ayar dosyası). `nnnoiseless` küçük bir hazır sinir ağı içerir; yalnızca gürültüyü azaltır, sesi kimseye benzetmez.
- Perde kaydırma kendi kodumuzdur (TD-PSOLA). Perde ve formant ayrı ayarlanır.
- Kız ve Çocuk sesleri sabit bir kaydırma değil, hedef perdedir (215 ve 290 Hz). Motor konuşanın olağan perdesini ölçer, farkı kapatır, iniş çıkışları korur. Kişi tanımaz; yalnızca tek bir ortalama tutar, o da program kapanınca silinir.
- Titreme, hırıltı ve canlılık sonradan eklenen bir efekt değildir; perde motorunda, ses tellerinin her turunda uygulanır.
- Ses iş parçacığında bellek ayırma, kilit, dosya ve kayıt yoktur. Bunu bir test denetler.
- Son adımdaki sınırlayıcı ani yüksek sesi keser.
- Gecikme hedefi, mikrofondan kabloya 80 ms'nin altı. Ölçülmüş değer değil, hedeftir.

## Sıra

1. Ses motoru: dosyadan dosyaya, testlerle. Sesler kulakla dinlenip seçilir.
2. Canlı ses: mikrofondan kabloya, gecikme ölçümü.
3. Arayüz, simge, kısayol, ayarlar.
4. Kurulum, kaldırma, güncelleme ve yayın hattı. İlk Windows sürümü.
5. Linux, sonra macOS. Her birinin tasarımı ayrıca yazılır.

Cargo'ya bağlı denetimler (testler, `cargo-deny`, Rust için CodeQL, yayın) 1. adımda ilk kodla birlikte eklenir.

## Doğrulanmayanlar

- 80 ms hedefinin tutup tutmayacağı.
- Hile korumalarının sanal kabloya tepkisi. Program oyunlara dokunmaz, ama denenmedi.
- VB-CABLE'ın güvenliği üreticisine bağlıdır; kaynak kodu kapalıdır, biz denetleyemeyiz.
- VB-CABLE kurulumunun sessiz çalışması, yeniden başlatmanın her zaman gerekip gerekmediği ve Windows'un varsayılan ses aygıtını değiştirip değiştirmediği.
