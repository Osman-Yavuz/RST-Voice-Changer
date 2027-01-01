# Güvenlik

## Şu anki durum

RST-Voice-Changer henüz hiçbir sürüm yayınlamadı. Programı bu adla indirmeye sunan bir site görürsen dosya bizden değildir, çalıştırma.

Sürümler yalnızca bu deponun [Releases](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases) sayfasında yayınlanacak.

## İndirdiğin dosyayı doğrulama

İlk sürümlerde kod imzası olmayacak; Windows "bilinmeyen yayıncı" diyebilir. Dosyanın bu depodaki koddan üretildiğini şöyle denetlersin:

```powershell
gh attestation verify RST-Voice-Changer-Kurulum-x64.exe -R Osman-Yavuz/RST-Voice-Changer
```

Doğrulama geçmezse dosyayı çalıştırma, sil ve bildir. Antivirüsünü kapatma.

## Programın yapabildikleri

- Seçtiğin mikrofonu dinler, sesi bilgisayarında değiştirir ve seçtiğin çıkışa verir. Sesi kaydetmez, hiçbir yere göndermez. Susturunca mikrofonu bırakır.
- Yalnızca senin belirlediğin iki kısayolu Windows'a kaydettirir; öteki tuşları görmez.
- Ayarlarını `%APPDATA%\RST-Voice-Changer` klasörüne yazar (programın yanında `rst-voice-changer.toml` varsa oraya). İstersen Windows başlangıcına kendini ekler.
- Açılışta GitHub'a son sürümü sorar; ayarlardan kapatılır. Güncellemeyi kendisi indirmez.
- Yönetici yetkisi istemez. Yönetici iznini yalnızca kurulumdaki VB-CABLE adımı, VB-Audio'nun kendi kurulumu için ister.

Kurulum dosyasındaki VB-CABLE paketi üreticisinin sitesinden alınır, SHA-256 özeti ve imzası denetlenir ([betik](installer/derle.ps1)). Kaynak kodu kapalı olduğu için içini biz denetleyemeyiz.

## Açık bildirme

Güvenlik açığını herkese açık issue olarak yazma. [Buradan özel olarak bildir](https://github.com/Osman-Yavuz/RST-Voice-Changer/security/advisories/new).

Açığı, düzeltme yayınlanana kadar gizli tut. Düzeltmeden sonra ayrıntılar bir güvenlik duyurusuyla açıklanır. İlk sürümden sonra yalnızca en son sürüm desteklenecek.

*In English: there is no release yet, so any download offered under this name is not ours. Releases will appear only on this repository's Releases page. Please report vulnerabilities privately through [this form](https://github.com/Osman-Yavuz/RST-Voice-Changer/security/advisories/new), not as a public issue, and keep them private until a fix is released.*
