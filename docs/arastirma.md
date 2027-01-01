# Araştırma: Rust ile canlı ses değiştirici

Tarih: 1 Ocak 2027. Burada yazan gecikme değerleri projelerin kendi beyanıdır; hiçbirini bu bilgisayarda ölçmedik.

**Karar (1 Ocak 2027):** Yapay zekâ ile ses değiştirme yapılmayacak. Aşağıdaki yapay zekâ satırları yalnızca araştırma kaydıdır. Seçilen yol [tasarım belgesinde](tasarim.md). VB-CABLE bizim kurulum dosyamızla gelecek.

## Özet

1. En zor kısım sesi değiştirmek değil, değişmiş sesi Windows'ta Discord'a ve oyunlara mikrofon olarak ulaştırmak.
2. Kendi sanal mikrofon sürücümüzü yazmak, Microsoft'un sürücü imzalama sürecini ve EV sertifikası gerektiriyor. Sürücüsüz bir yol var: sesi Windows'un ses motoru içinde, kullanıcının kendi mikrofonunda işlemek (APO).
3. Efektli sesler (kalın, ince, robot) işlemcide düşük gecikmeyle yapılabilir. Yapay zekâ sesleri daha gecikmeli, daha ağır ve model lisansları daha karışık.

## 1. Sesi uygulamalara ulaştırma

### Windows

| Yol | Artısı | Eksisi |
|---|---|---|
| **APO**: gerçek mikrofona eklenen efekt | Sürücü yok, Secure Boot açık kalıyor, kullanıcı Discord'da mikrofon değiştirmiyor | Kurulum yönetici izni istiyor. Mikrofonun "Ses geliştirmeleri" ayarı açık olmalı. Ham ses isteyen uygulamalar efekti atlıyor. Hata, Windows ses hizmetini etkileyebilir |
| **VB-CABLE** | Hazır, imzalı, yaygın | Kullanıcı ayrı bir kablo kurup Discord'da mikrofon seçiyor. Kurulumumuza gömmek için donationware koşullarına uymak gerekiyor |
| **Kendi sürücümüz** | En temiz deneyim: "RST Mikrofon" diye ayrı aygıt | Partner Center hesabı ve EV sertifikası gerekiyor, çekirdek kodu yazılıyor |
| **Virtual Audio Driver** (MIT) | Açık kaynak, SignPath imzalı sürümü var | README hâlâ beta olduğunu ve test imzası gerektiğini söylüyor; imzalı sürümün Secure Boot ile yüklendiği doğrulanmadı |

APO yolunun çalışan örneği [Hush](https://github.com/exelaguilar/hush) (Rust, MIT). Sanal mikrofon sürücüsü olarak başlamış, imza şartı yüzünden APO'ya geçmiş. Kaynak kodunda `DisableProtectedAudioDG` (Windows'un ses korumasını kapatan ayar) geçmiyor.

**Açık risk:** Bir geliştirici forumunda, bu ayar olmadan imzasız APO'nun yüklenmediğini söyleyen bir kayıt var. Hush tersini gösteriyor, ama yalnızca Windows 11'de denenmiş. Asıl işe başlamadan küçük bir denemeyle doğrulanmalı.

### Linux

PipeWire sanal mikrofonu sürücüsüz destekliyor. [ZeroDay-Labz/voice-changer](https://github.com/ZeroDay-Labz/voice-changer) Rust ile tam olarak bunu yapıyor.

### macOS

Sanal mikrofon için AudioServerPlugIn gerekiyor. BlackHole hazır bir seçenek, ancak GPL-3.0; GPL olmayan projeye gömmek için ayrı lisans istiyor. Kullanıcının kendisinin kurması ya da kendi eklentimizi yazmamız gerekir.

## 2. Ses değiştirme yöntemleri

| Yöntem | Bildirilen gecikme | Donanım | Not |
|---|---|---|---|
| TD-PSOLA (perde ve formant ayrı) | yaklaşık 45 ms + blok | İşlemci | Doğal insan sesi; rakibin varsayılan motoru |
| Diğer perde kaydırma kipleri | 20–60 ms | İşlemci | Rakibin hızlı, dengeli ve yumuşak kipleri |
| Beatrice 2 (yapay zekâ) | yaklaşık 50 ms, dış kayıtla ölçülmüş | İşlemci | Eğitim aracı ve modeli MIT. Çalıştırma kütüphanesinin lisansı ayrıca kontrol edilmeli |
| MeanVC2 (yapay zekâ) | 110 ms | Tek çekirdek, RTF 0,633 | Kısa ses örneğiyle yeni ses. README Apache-2.0 diyor, GitHub lisans dosyası algılamıyor |
| RVC (yapay zekâ) | 170 ms, ASIO ile 90 ms | Genelde ekran kartı | En çok hazır ses burada. vc-rs destek modellerini GPL-3.0 kaynaktan indiriyor |
| Seed-VC | doğrulanmadı | Ekran kartı | GPL-3.0, deposu arşivlenmiş |

Kişinin kendi sesini 50 ms ve üstü gecikmeyle duyması konuşmayı bozuyor ([araştırma](https://pmc.ncbi.nlm.nih.gov/articles/PMC7872729)). Bu sınır "kendimi duy" özelliği için geçerli; karşı taraf bu gecikmeyi aynı şekilde yaşamaz.

AMD ekran kartlarında TensorRT ve CUDA çalışmaz. Yapay zekâ aşamasında DirectML ya da işlemci hedeflenmeli.

## 3. Rust parçaları

| İş | Aday | Sürüm | Not |
|---|---|---|---|
| Ses giriş/çıkış | `cpal` | 0.18.2 | WASAPI, CoreAudio, PipeWire, ALSA. Kodunda IAudioClient3 yok |
| Windows düşük gecikme | `wasapi` | 0.29.0 | IAudioClient3 destekliyor |
| İş parçacıkları arası ses | `rtrb` | 0.4.1 | Kilitsiz halka tampon |
| Örnekleme hızı | `rubato` | 5.2.0 | |
| Gürültü temizleme | `nnnoiseless` | 0.5.2 | RNNoise'un Rust sürümü |
| Yapay zekâ | `ort` | 2.0.0-rc.15 | Kararlı 2.0 henüz yok |
| Arayüz | `eframe` / `egui` | 0.38.1 | EasyPeek ile aynı |

Değişmez kural: ses iş parçacığında bellek ayırma, kilit, dosya ve log yok.

## 4. Benzer projeler

| Proje | Güçlü yanı | Bıraktığı boşluk |
|---|---|---|
| [vc-rs](https://github.com/shirohata/vc-rs) (Rust, MIT) | RVC, VST3, DirectML ve TensorRT | Yapay zekâ odaklı; 741 MB destek modeli, kullanıcı ses modelini kendi buluyor |
| [ZeroDay-Labz/voice-changer](https://github.com/ZeroDay-Labz/voice-changer) (Rust, MIT) | Linux'ta çok olgun, hazır sesler | Windows sürümü deneme aşamasında, mikrofon olarak görünmüyor |
| [w-okada/voice-changer](https://github.com/w-okada/voice-changer) (MIT) | En bilinen açık kaynak seçenek | Birden çok modeli destekliyor, kurulumu teknik |

İncelediğimiz projeler arasında Windows'ta ek kablo ya da sürücü istemeden, tek kurulumla çalışan açık kaynaklı bir ses değiştirici yok.

## 5. Doğrulanmayanlar

- APO'nun bu projede imzasız yüklenmesi
- Oyunların hile korumalarının APO'ya tepkisi
- Beatrice 2 çalıştırma kütüphanesinin lisansı
- MeanVC2 model dosyalarının lisansı

## Kaynaklar

- [VB-Audio lisans sayfası](https://vb-audio.com/Services/licensing.htm)
- [Microsoft sürücü imzalama şartları](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs)
- [İmzasız APO forum kaydı](https://community.osr.com/discussion/comment/293792)
- [Virtual Audio Driver](https://github.com/VirtualDrivers/Virtual-Audio-Driver)
- [BlackHole](https://github.com/ExistentialAudio/BlackHole)
- [PipeWire loopback modülü](https://docs.pipewire.org/page_module_loopback.html)
- [MeanVC2](https://github.com/ASLP-lab/MeanVC2), [makalesi](https://arxiv.org/abs/2606.09050)
- [Beatrice eğitim aracı](https://huggingface.co/fierce-cats/beatrice-trainer)
- [RVC](https://github.com/RVC-Project/Retrieval-based-Voice-Conversion-WebUI)
- [Microsoft düşük gecikmeli ses](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)
