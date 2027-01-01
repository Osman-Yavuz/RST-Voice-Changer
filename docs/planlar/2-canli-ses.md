# Plan 2: Canlı ses

**Amaç:** Mikrofondan alınan sesi 1. aşamadaki motorla canlı değiştirip VB-CABLE'a vermek ve gerçek gecikmeyi ölçmek. Pencere 3. aşamadadır; burada küçük bir komut satırı aracı kullanılır.

**Yapı:** Mikrofon iş parçacığı sesi kilitsiz bir kuyruğa yazar. Çıkış iş parçacığı kuyruktan alır, 48 kHz'e çevirir, `Engine` ile işler ve kabloya verir. Aygıtları üçüncü bir iş parçacığı açar, izler ve kopunca yeniden kurar.

**Araçlar:** Rust 1.97.1, `cpal` 0.18.2, `rtrb` 0.4.1, `windows-sys` 0.101 (EasyPeek'teki sürüm).

**Tasarım:** [tasarim.md](../tasarim.md)

## Planı belirleyen ölçümler

1 Ocak 2027'de depo sahibinin bilgisayarında ölçüldü. Mikrofon açılmadı, hoparlöre yalnızca sessizlik verildi.

| Bulgu | Plana etkisi |
| --- | --- |
| Realtek mikrofon 192 kHz, Camo 48 kHz çalışıyor. `cpal` çıkışta hızı çevirir, mikrofonda çevirmez. | Kendi hız dönüştürücümüz (Görev 1) |
| Mikrofon ile kablonun saatleri ayrıdır. 300 ppm farkın benzetiminde 5 ms bekletme 10 dakikada yüzlerce kesinti verebildi, 15 ms hiç vermedi. | 15 ms bekletme ve küçük hız ayarı (Görev 2) |
| İşlemci doluyken ses iş parçacığı 6,3 ms saptı; Windows'un "Pro Audio" önceliğiyle 0,7 ms. | Öncelik istenir (Görev 4) |
| Çıkışın kendisi yaklaşık 32 ms bekletiyor (ekranın ses çıkışında; kabloda ölçülmedi). | 80 ms hedefi büyük olasılıkla tutmaz |

**Gecikme tahmini:** mikrofon 10 + bekletme 15 + motor 50 + çıkış 32 = **yaklaşık 105 ms**. Hedef 80 ms idi. Kesin sayı ancak kablo kurulunca çıkar; ne yapılacağı Görev 6'da ölçüme bakılarak depo sahibiyle seçilir.

## Her görev için geçerli kurallar

- Yeni bağımlılıklar yalnızca şunlardır: `cpal = "0.18.2"`, `rtrb = "0.4.1"` ve Windows'ta `windows-sys = "0.101"` (`Win32_Foundation`, `Win32_System_Threading`). `cpal`'ın `realtime` özelliği açılmaz: getirdiği paket MPL-2.0 lisanslıdır ve tek bir Windows çağrısı için gereksizdir.
- `lib.rs` artık `#![deny(unsafe_code)]` der; izin yalnızca `src/win.rs` içindedir. `dsp` ve `audio` modüllerinin başına `#![forbid(unsafe_code)]` konur.
- Ses iş parçacıkları ilk çağrıdan sonra bellek ayırmaz, kilitlemez, yazmaz, panik etmez. `Engine`, çıkış iş parçacığının ilk çağrısında kurulur.
- Ses diske yazılmaz ve ağa çıkmaz.
- GitHub'ın makinesinde ses aygıtı yoktur: kararlar aygıtsız test edilen saf koddadır, `cpal` çağrıları ince kalır.
- Belge ve yorumlar Türkçe, adlar İngilizce. Her görev `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` ve `cargo test --locked` geçince kaydedilir. Kayıtlarda yalnızca depo sahibinin adı bulunur.

## Gözden kaçabilecek durumlar

| Durum | Beklenen | Testi |
| --- | --- | --- |
| VB-CABLE kurulunca Windows onu varsayılan mikrofon ya da hoparlör yaptı | Kablo mikrofon olarak seçilmez, "kendimi duy" kabloya gitmez | Görev 3, `the_cable_is_never_the_microphone`; Görev 5, `monitor_avoids_the_cable` |
| Konuşurken mikrofon ya da kulaklık çekildi | Program kapanmaz, söyler, aygıt gelince sürer | Görev 4, `comes_back_after_unplugging` |
| Aygıt hata vermeden sustu (uyku, sürücü takılması) | 1 saniyede fark edilir, yeniden açılır | Görev 4, `a_frozen_stream_is_reopened` |
| Saatlerce açık kaldı | Gecikme birikmez, ses kopmaz | Görev 2, `hours_of_drift_change_nothing` |
| Windows mikrofon izni kapalı | Nedeni ve nereden açılacağı yazılır | Görev 4, `every_problem_says_what_to_do` |

---

## Görev 1: Hız dönüştürücü

**Dosyalar:** `src/audio/mod.rs`, `src/audio/resample.rs`, `src/lib.rs`

**Sunduğu:**

```rust
impl Resampler { // her hızdan 48 kHz'e
    pub const MAX_INPUT: usize = 2048;
    pub fn new(input_rate: u32) -> Option<Self>;                 // 8_000..=192_000, dışı None
    pub fn set_speed(&mut self, speed: f64);                     // 0.995..=1.005, dışı kırpılır
    pub fn needed(&self) -> usize;                               // sıradaki blok için giriş örneği
    pub fn process(&mut self, input: &[f32], out: &mut Block);   // input.len() == needed()
}
```

- [ ] Başarısız testleri yaz:
  - `keeps_the_tone`: 16, 44,1, 48, 96 ve 192 kHz girişte 1 kHz sinüs; çıkışta perde hatası `< %0.1`, seviye farkı `< 0.5 dB`, sinüs dışında kalan `< -70 dB`
  - `ultrasound_does_not_fold_back`: 192 kHz girişte 30 kHz sinüs; çıkış RMS'i girişten en az 60 dB düşük
  - `speed_changes_do_not_click`: hız her blokta 0,999 ile 1,001 arasında değişirken 1 kHz sinüste en büyük örnek farkı, sabit hızdakinin 1,05 katını aşmaz
  - `never_needs_more_than_the_limit`: 192 kHz ve hız 1,005 iken `needed() <= MAX_INPUT`
- [ ] Başarısız olduklarını gör.
- [ ] Yaz: pencereli sinc, 64 ara konumlu tablo, konumlar arası doğrusal. Yarı genişlik `ceil(16 * max(1, giriş/48000))`, kesim `0.92 * min(1, 48000/giriş)`, Kaiser penceresi beta 8. Her satırın toplamı 1'e bölünür. Bu değerler denendi: bozulma -85 dB'in, 30 kHz sızıntısı -90 dB'in altında.
- [ ] Testlerin geçtiğini gör, kaydet: `Hız dönüştürücüyü ekle`

## Görev 2: Mikrofonla çıkış arasındaki köprü

**Dosyalar:** `src/audio/bridge.rs`, `src/audio/shared.rs`, `tests/ayirma.rs`, `Cargo.toml`

**Kullandığı:** `Resampler`, `Engine`, `Params`

**Sunduğu:**

```rust
pub struct Shared; // arayüz ile ses iş parçacığı arasında, yalnızca atomik sayılar
impl Shared {
    pub fn new(p: Params) -> Self;
    pub fn set(&self, p: Params);
    pub fn params(&self) -> Params;
    pub fn meters(&self) -> Meters;
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meters { pub input_peak: f32, pub output_peak: f32, pub latency_ms: f32, pub dropouts: u32 }

pub fn bridge(rate: u32, shared: Arc<Shared>) -> Option<(Capture, Playback)>;
impl Capture { pub fn push(&mut self, samples: impl Iterator<Item = f32>, captured_ns: u64); } // tek kanal
impl Playback { pub fn pull(&mut self, out: &mut [f32], channels: usize, played_ns: u64); }
```

- [ ] Başarısız testleri yaz. Zamanı test yürütür: mikrofon 10 ms'lik paketler verir, çıkış 480 çerçeve ister.
  - `settings_survive_the_trip`: 8 hazır sesin hepsi, açık/kapalı ve gürültü azaltma seçenekleriyle `set` sonra `params` aynı değeri verir (karakterde 0,01 yarım ses yuvarlama payı)
  - `hours_of_drift_change_nothing`: -300, 0 ve +300 ppm saat farkı, 0-2 ms rastgele gecikme, 3 saatlik ses, motor kapalı; ilk 10 saniyeden sonra `dropouts == 0`, bekleyen ses hep 2-32 ms arasında
  - `a_late_microphone_recovers`: mikrofon 200 ms susar; `dropouts` artar, en geç 100 ms sonra ses döner ve bekletme 2 saniyede 15 ± 6 ms'ye iner
  - `a_late_output_drops_old_sound`: çıkış 500 ms durur; sonraki çağrıda bekleyen ses `< 40 ms`
  - `odd_buffer_sizes_work`: 1122 ile başlayıp 480, 441 ve 1024 çerçeve isteyen çıkışta ses kopmaz; 2 ve 8 kanalda bütün kanallar aynıdır
  - `latency_is_what_it_says`: bilinen zamanda verilen darbe çıkışta aranır; `latency_ms` gerçek farktan en çok 2 ms sapar
  - `tests/ayirma.rs`, `the_bridge_never_allocates`: ilk çağrıdan sonra 1000 `push` ve `pull` çiftinde ayırma ve bırakma 0
- [ ] Başarısız olduklarını gör.
- [ ] Yaz.
  - Ses kuyruğu 500 ms, zaman damgası kuyruğu 64 öğe (`rtrb`). Kuyruk doluysa yeni örnek atılır, beklenmez.
  - Hız ayarı: çekimden sonra kuyrukta kalan süre 1 saniyelik ortalamayla düzlenir, `hız = 1 + 0.1 * (ortalama - 0.015)`, ±%0,5'te kırpılır.
  - Ses yetmezse blok sessiz geçer (motor yine çalışır ki yankı kesilmesin), `dropouts` artar ve kuyrukta 25 ms birikene dek beklenir. Bekleyen 100 ms'yi aşarsa eskisi atılıp 15 ms bırakılır.
  - Başlangıç, çerçeve sayısı 480'in katı olan ilk çağrıda yapılır; yoksa artan parça kalıcı gecikme olur. Aygıt hiç 480'in katını istemiyorsa 10 çağrı sonra yine de başlanır.
  - `Params` tek bir `AtomicU64`'e sığar: perde `f32`, karakter yüzde bir yarım ses olarak `i16`, kalan bitler seçenekler. Böylece ayarların yarısı eski, yarısı yeni okunamaz.
- [ ] Testlerin geçtiğini gör, kaydet: `Mikrofonla çıkış arasındaki köprüyü ekle`

## Görev 3: Aygıt seçimi

**Dosyalar:** `src/audio/devices.rs`

**Sunduğu:**

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Device { pub id: String, pub name: String, pub input: bool, pub default: bool, pub cable: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup { pub microphone: Option<String>, pub output: Option<String>, pub monitor: bool } // None: kendiliğinden
#[derive(Clone, Debug, PartialEq)]
pub enum Problem { NoMicrophone, NoCable, MicrophoneMissing, OutputMissing, MicrophoneBlocked, UnsupportedFormat, Failed(String) }
impl Problem { pub fn text(&self) -> String; } // Türkçe, ne yapılacağını söyler

pub fn list() -> Result<Vec<Device>, Problem>;
pub fn pick<'a>(all: &'a [Device], setup: &Setup) -> Result<(&'a Device, &'a Device), Problem>;
```

- [ ] Başarısız testleri yaz (uydurma listelerle):
  - `finds_the_cable_by_itself`: çıkış `CABLE Input (VB-Audio Virtual Cable)` olur; listede `CABLE In 16ch` de olsa o seçilmez
  - `the_cable_is_never_the_microphone`: varsayılan mikrofon `CABLE Output` iken ilk gerçek mikrofon seçilir; başka mikrofon yoksa `NoMicrophone`. Kullanıcı elle `CABLE Output` seçse de `NoMicrophone`
  - `says_when_the_cable_is_missing`: kablo yoksa `NoCable`; hoparlöre sessizce geçilmez
  - `a_missing_choice_is_not_replaced`: kayıtlı aygıt listede yoksa `MicrophoneMissing` ya da `OutputMissing`, başka aygıta geçilmez
- [ ] Başarısız olduklarını gör.
- [ ] Yaz. `cable`: ad `CABLE` ile başlıyor ve sürücü adı ya da ad `VB-Audio` içeriyorsa. Adlar Görev 6'da gerçek kabloyla doğrulanır. `list`, `cpal` aygıtlarını `description()` ve `id()` ile çevirir.
- [ ] Testlerin geçtiğini gör, kaydet: `Aygıt seçimini ekle`

## Görev 4: Canlı ses ve yeniden bağlanma

**Dosyalar:** `src/audio/live.rs`, `src/audio/stream.rs`, `src/win.rs`, `src/lib.rs`, `src/audio/mod.rs`

**Kullandığı:** `bridge`, `Shared`, `list`, `pick`

**Sunduğu:**

```rust
#[derive(Clone, Debug, PartialEq)]
pub enum State { Starting, Running { microphone: String, output: String }, Waiting(Problem) }
impl Live {
    pub fn start(setup: Setup, params: Params) -> Live; // hemen döner; aygıtlar arka planda açılır
    pub fn set_params(&self, p: Params);
    pub fn set_setup(&self, s: Setup);
    pub fn state(&self) -> State;
    pub fn meters(&self) -> Meters;
} // Drop: akışları kapatır, mikrofonu bırakır
// win.rs
pub fn raise_audio_priority() -> bool; // "Pro Audio"; Windows dışında false
```

- [ ] Başarısız testleri yaz. Döngü, aygıtı açan parçayı dışarıdan alır; testler sahte açıcı ve sahte saat kullanır.
  - `comes_back_after_unplugging`: kopma bildirilir, durum `Waiting` olur, aygıt dönünce bir sonraki denemede `Running`
  - `retries_once_a_second`: aygıt yokken 10 saniyede 9-11 deneme yapılır
  - `a_frozen_stream_is_reopened`: çıkış çağrıları 1 saniye gelmezse oturum yeniden açılır
  - `a_new_default_is_followed`: seçim kendiliğinden ise varsayılan mikrofon değişince ona geçilir; elle seçilmişse geçilmez
  - `settings_survive_reconnecting`: kopma sırasında değişen ses, bağlanınca geçerlidir
  - `closing_releases_the_devices`: `Live` bırakılınca sahte oturum da bırakılmıştır ve iş parçacığı bitmiştir
  - `every_problem_says_what_to_do`: her `Problem` metni boş değildir; `NoCable` VB-CABLE'ı, `MicrophoneBlocked` "Ayarlar > Gizlilik ve güvenlik > Mikrofon" yolunu anar
- [ ] Başarısız olduklarını gör.
- [ ] Yaz.
  - Mikrofon kendi hızında ve kanal sayısıyla, `f32`, `i16` ya da `i32` olarak açılır; başkası `UnsupportedFormat`. İlk iki kanalın ortalaması alınır: çok kanallı kartlarda boş kanallar sesi kısmasın.
  - Çıkış 48 kHz, 2 kanal, `f32`, `BufferSize::Default`; başka hızı Windows çevirir.
  - Zamanlar `cpal`'ın `capture` ve `playback` damgalarından gelir; ikisi de aynı saattir.
  - `cpal` Windows'un "erişim reddedildi" yanıtını `BackendError` yapıyor. Mikrofon açılırken gelen bu hata `MicrophoneBlocked` sayılır ve metne Windows'un kendi yanıtı eklenir.
  - `Xrun` ve `RealtimeDenied` akışı bitirmez; diğer hatalar oturumu kapatıp yeniden açtırır.
  - Her iki ses iş parçacığı ilk çağrıda `raise_audio_priority` ister; alınamazsa ses yine sürer.
- [ ] Testlerin geçtiğini gör, kaydet: `Canlı sesi ve yeniden bağlanmayı ekle`

## Görev 5: Kendimi duy

**Dosyalar:** `src/audio/bridge.rs`, `src/audio/live.rs`, `src/audio/devices.rs`

**Sunduğu:** `pub fn pick_monitor<'a>(all: &'a [Device]) -> Option<&'a Device>`; `Setup::monitor` açıkken ikinci çıkış

- [ ] Başarısız testleri yaz:
  - `monitor_avoids_the_cable`: varsayılan hoparlör `CABLE Input` iken başka bir çıkış seçilir; yoksa `None`
  - `monitor_cannot_disturb_the_cable`: dinleme çıkışı hiç çekmese de kabloya giden ses bit bit aynıdır
  - `monitor_follows_its_own_clock`: dinleme çıkışı 300 ppm farklıyken 10 dakikada kesinti 0
  - `monitor_is_off_by_default`: `Setup::default().monitor == false`
- [ ] Başarısız olduklarını gör.
- [ ] Yaz: motorun çıkışı ikinci bir köprü kuyruğuna da kopyalanır; kuyruk doluysa kopya atılır. Dinleme tarafı aynı hız ayarını kullanır ama motoru yeniden çalıştırmaz. Dinleme çıkışı koparsa yalnızca o kapanır.
- [ ] Testlerin geçtiğini gör, kaydet: `Kendimi duy özelliğini ekle`

## Görev 6: Deneme aracı ve gerçek ölçüm

**Dosyalar:** `examples/canli.rs`, `src/audio/measure.rs`; değişir: `docs/tasarim.md`

**Sunduğu:** `pub fn delay_between(direct: &[f32], processed: &[f32]) -> Option<usize>` (48 kHz örneği, en çok 400 ms; benzerlik 0,5'in altındaysa `None`)

- [ ] Başarısız testi yaz: `finds_the_delay`: gürültü eklenmiş ve 0, 2400 ve 9600 örnek geciktirilmiş yapay seste hata en çok 48 örnek; ilgisiz iki gürültüde `None`. Başarısız olduğunu gör, yaz, geçtiğini gör.
- [ ] Aracı yaz: `cargo run --release --example canli`. Aygıtları ve durumu yazar. `0`-`7` sesi, `a` açma-kapamayı, `g` gürültü azaltmayı, `d` kendimi duymayı değiştirir, `q` çıkar; her harften sonra Enter. Saniyede bir ses seviyesi, gecikme ve kesinti sayısını gösterir.
- [ ] `o` komutu gerçek gecikmeyi ölçer: 10 saniye boyunca mikrofonu ve `CABLE Output`'u birlikte dinler, aradaki farkı `delay_between` ile bulur. Bu, Discord'un sesi ne kadar geç aldığıdır. Ses yalnızca bellekte tutulur ve ölçüm bitince silinir.
- [ ] **Depo sahibi:** VB-CABLE'ı [üreticisinin sitesinden](https://vb-audio.com/Cable/) kurar, bilgisayarı yeniden başlatır ve Windows'un varsayılan ses aygıtlarını değiştirip değiştirmediğine bakar.
- [ ] Gerçek kabloyla denenir; her satırın sonucu yazılır:
  - aygıt adları Görev 3'teki kurala uyuyor
  - 10 dakika konuşmada kesinti 0, gecikme ±5 ms içinde sabit
  - mikrofon çekilip takılınca ses döner
  - Discord'da "CABLE Output" seçilince karşı taraf sekiz sesi de duyar
  - oyun açıkken kesinti sayısı
- [ ] Ölçülen gecikmeyi `tasarim.md`'deki hedefin yanına yaz. 80 ms'nin üstündeyse seçim depo sahibinindir:
  - **Olduğu gibi bırak:** en az iş.
  - **Perde alt sınırını 70'ten 100 Hz'e çıkar:** hesapla yaklaşık 12 ms kazanır; çok kalın seslerde değişim kaybolur.
  - **`cpal` yerine Windows'un düşük gecikmeli yolu (IAudioClient3):** kazancı aygıta bağlıdır, ölçülmedi; Linux ve macOS için ayrı kod gerekir.
- [ ] Kaydet: `Canlı deneme aracını ve gecikme ölçümünü ekle`

## Bittiğinde

Terminalden başlatılan, sekiz sesle Discord'da konuşulabilen, aygıt kopunca toparlanan ve gecikmesi ölçülmüş bir canlı ses değiştirici olur. Sonraki plan: pencere, simge, kısayol ve ayarlar.
