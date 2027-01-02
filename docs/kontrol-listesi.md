# Kontrol listesi

Tarih: 2 Ocak 2027. Dışarıdan gelen bir gereksinim raporu, kod ve testlerle karşılaştırıldı. "Var" yalnızca kodda görülen ve testi olan şeyler için yazıldı; gerçek aygıtta denenmeyenler ayrıca belirtildi.

## Var

| Gereksinim | Nerede |
| --- | --- |
| Mikrofon ve çıkış seçimi; seçilen aygıt yoksa yerine gizlice başkası geçmez | `src/audio/devices.rs` |
| Aygıt kopunca doğru durum ve yeniden bağlanma (sahte aygıtla denendi) | `src/audio/live.rs` |
| Susturma: mikrofon gerçekten kapanır (sahte aygıtla denendi) | `src/audio/live.rs` |
| On sekiz ses (biri kendi sesin), yükseklikleri birbirine yakın; perde ve karakter ayrı; canlı motor ve dinleme aracı aynı tanımı kullanır | `src/presets.rs`, `src/dsp/` |
| Kız ve Çocuk sesleri 90-215 Hz arası konuşanı aynı perdeye getirir | `src/dsp/psola.rs` |
| Her sesin kendine özel üç ayarı var; hiçbiri boşuna durmaz, çekilirken çıtlamaz | `src/dsp/effects.rs`, `engine.rs` |
| Bozuk örnek, yüksek ses, sessizlik ve ses değiştirirken çıt sesi testleri | `src/dsp/engine.rs` |
| 8-192 kHz arası mikrofon hızı, iki aygıtın saat farkı (3 saatlik benzetim) | `src/audio/resample.rs`, `bridge.rs` |
| Sesi 30 ms'lik paketlerle veren mikrofon; kopma tekrarlanırsa bekletme 15 ms'den en çok 45 ms'ye uzar (benzetimle) | `src/audio/bridge.rs` |
| Donan "kendimi duy" çıkışı yeniden açılır, asıl ses kesilmez (sahte aygıtla denendi) | `src/audio/live.rs` |
| Adı değiştirilmiş VB-CABLE tanınır | `src/audio/devices.rs` |
| Gecikmenin olağan, p95 ve en yüksek değeri; deneme aracı çıkışta yazar | `src/audio/shared.rs`, `examples/canli.rs` |
| Ses yolunda bellek ayrılmaz | `tests/ayirma.rs` |
| Mikrofon ayarları: kesme, kapı, yankı ve vızıltı azaltma, ekolayzır, ton, düzey; efektten bağımsız çalışır | `src/dsp/microphone.rs`, `engine.rs` |
| Hoparlör ayarları: ekolayzır, bas, konuşma, gece, genişlik, ortam, özel efekt, karaoke | `src/dsp/speaker.rs` |
| Windows'un ses çıkışı değişmeden önce geri alma kaydı yazılır; 2 Ocak 2027'de gerçek bilgisayarda açma, kapatma ve zorla kapatmayla denendi, çıkış her seferinde geri döndü. Programın hesabıyla 44 ms gecikme | `src/audio/route.rs`, `examples/hoparlor.rs` |
| `unsafe` üç dosyada, yalnızca Windows çağrılarında | `src/win.rs`, `src/endpoint.rs`, `src/update.rs` |
| Ses diske yazılmaz. Tek ağ bağlantısı GitHub'a son sürüm sorusudur, kapatılabilir | `src/update.rs`; dosyaya yalnızca `src/config.rs` yazar |
| Ayarların saklanması; dosya sınırlı boyutta ve denetlenerek okunur, 500 rastgele bozulmuş dosya programı düşürmez | `src/config.rs` |
| Mikrofonun seviyesi, kırpılma ve "duyulmuyor" uyarıları | `src/ui/ear.rs` |
| İlk açılış yardımı, kapatma sorusu | `src/ui/help.rs` |
| Türkçe ve İngilizce arayüz | `src/lang.rs` |
| Üçüncü taraf lisans metinleri; eksik kütüphane testte yakalanır | `THIRD-PARTY-LICENSES.md`, `tests/lisanslar.rs` |
| Dosyanın simgesi ve sürüm bilgisi | `build.rs` |
| Programın yanına konan sahte DLL yüklenmez | `build.rs`, `tests/dll.rs` |
| Kurulum, güncelleme ve kaldırma; gerçek kurulumla denendi | `installer/`, `tests/kurulum.rs` |
| Yayın hattı, SBOM ve köken belgesi; 0.1.0 sürümünde çalıştı, inen dosyalar doğrulandı | `.github/workflows/release.yml` |
| Genel kısayollar; başka programda olan kısayol yazılır, bırakılınca geri verilir | `src/hotkey.rs`, `src/win.rs` |
| Ayarlar, saatin yanındaki simge, tek kopya, Windows ile başlama, yeni sürüm bildirimi, Hakkında | `src/ui/settings.rs`, `src/ui/app.rs`, `src/win.rs` |
| Kilitli bağımlılıklar, açık ve lisans denetimi, CodeQL, Scorecard, sır taraması, tam SHA'ya sabitlenmiş eylemler | `.github/workflows/`, `deny.toml` |
| Yeniden boyutlanan pencere, klavye odağı, kontrast | `src/ui/`, testleri |

## Eksik

| Eksik | Ne zaman |
| --- | --- |
| Gecikmenin kabloyla ölçülmüş p50, p95 ve en yüksek değeri | Kabloyla ölçümde |
| `zvariant`, `zvariant_derive` ve `zbus_names` artık bakım görmüyor (RUSTSEC-2026-0370, 0371, 0372). Yalnızca Linux'ta, `eframe` üzerinden gelirler; Windows programında yoklar. Scorecard bu yüzden uyarır | Linux sürümünden önce |

## VB-CABLE denemesi

1 Ocak 2027'de GitHub'ın boş Windows Server 2025 makinesinde, kurulum penceresinin düğmelerine basılarak denendi. VB-CABLE bizim kurulumdan kuruldu, program kabloyu tanıdı, ikisi de kaldırıldı. Gerçek bir Windows 11 bilgisayarda da yayınlanan kurulumla, yeniden başlatmadan kuruldu. Kalıcı bir test değildir; kurulumun kablo adımı değişirse elle yinelenmeli. O makinede OpenGL 2 olmadığı için programın penceresi açılmadı, yalnızca uyarısı görüldü. Kablodan ses geçirilmedi.

## Gerçek aygıtta denenmedi

Susturma, bilgisayarı yeniden başlatınca kendiliğinden açılma, Windows 10 görünümü, sesin VB-CABLE'dan geçmesi, Discord, OBS, oyun, öteki yedi sesin canlı hâli, mikrofonu çıkarıp takma, Bluetooth, uyku ve uyanma, hoparlör ayarları açıkken kulaklık takma ve elektrik kesilmesi, saatler süren kullanım. Tek gerçek ölçüm 0.1.0 ile, bir mikrofonla bir dakikadan uzun süren denemedir: programın kendi hesabıyla 112 ms. Motorun payı o zamandan beri 50 ms'den 30 ms'ye indi; aynı aygıtlarda 92 ms beklenir, yeniden ölçülmedi. 80 ms hedefi tutmuyor.

## Rapordan ayrıldığımız yerler

- **İmzalı güncelleme bildirimi:** gerekmez. Program kendisi dosya indirmez ve kurmaz; yeni sürümü söyler, kullanıcı GitHub'dan indirir.
- **5-10 ms'lik bloklar gecikmeyi çözer:** tek başına çözmez. Blok zaten 10 ms. Motorun payı 30 ms'dir: 10 ms gürültü azaltma, 20 ms perde. Daha azı kalın sesi bozar. Çıkış yaklaşık 32 ms, bekletme 15 ms tutar.
- **Beş ayrı pakete bölmek:** gerekmez. Ses işleme, aygıt ve pencere zaten ayrı klasörlerdedir.
- **Ayrı gürültü kapısı:** var ama kapalı gelir ("Sessizken kapat"), çünkü hece yutabilir. Sözün başı yutuluyorsa azaltılması gerektiği yanında yazar.
- **"RST sanal mikrofonu":** böyle bir aygıt olmayacak. Discord'da görünen ad "CABLE Output"tur ve program bunu yazar.
- **GitHub'ın iş akışı kilit dosyası:** şimdilik gerekmez. SHA sabitlemeye göre kazancı, eylemlerin içeriden çağırdığı eylemleri de kilitlemesi. Kullandığımız eylemlerin hiçbiri başka eylem çağırmıyor (1 Ocak 2027'de bakıldı). Eylem eklenirse yeniden bakılmalı.
- **`cargo audit`:** ayrıca gerekmez, `cargo-deny` aynı açık listesine bakar.

## Kaynağından doğrulananlar

- VB-CABLE kurulumumuza konabilir. Paketteki `readme.txt` (46. paket) bunun için yazarın onayını ister ve koşullar için üreticinin lisans sayfasına yönlendirir. O sayfa, temel paketin değiştirilmeden başka bir kurulumun içine konmasına izin verir. `www.vb-cable.com` ve bağış usulü olduğu yazılmalıdır. Şirket ve kurumlara dağıtan, lisans satın almalıdır. A+B ve C+D pakete konamaz ([koşullar](https://vb-audio.com/Services/licensing.htm), 1 Ocak 2027'de okundu).
- Windows 10 1607'den beri yeni çekirdek sürücülerini Microsoft'un imzalaması gerekir ([kural](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-)).
- BlackHole'un kaynağı GPL-3.0'dır, ama hazır kurulum dosyası, adı ve logosu için bütün haklar saklıdır ([lisans](https://github.com/ExistentialAudio/BlackHole/blob/master/LICENSE)). macOS sürümünde izinsiz pakete konamaz.
