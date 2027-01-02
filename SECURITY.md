# Güvenlik

## Resmi indirme yeri

Sürümler yalnızca bu deponun [Releases](https://github.com/Osman-Yavuz/RST-Voice-Changer/releases) sayfasında yayınlanır. Programın sitesi [rstvoicechanger.app](https://rstvoicechanger.app/); oradaki indirme düğmesi de bu sayfadaki dosyayı indirir. Programı başka bir sitede görürsen dosya bizden değildir, çalıştırma.

## Dosyayı doğrulama

Program şimdilik imzasızdır; Windows "bilinmeyen yayıncı" diyebilir. Dosyanın bu depodaki koddan üretildiğini şöyle denetlersin ([GitHub CLI](https://cli.github.com) gerekir):

```powershell
gh attestation verify RST-Voice-Changer-Kurulum-x64.exe -R Osman-Yavuz/RST-Voice-Changer
```

Doğrulama geçmezse dosyayı çalıştırma, sil ve bildir. Antivirüsünü kapatma.

## Programın yapabildikleri

- Seçtiğin mikrofonu dinler, sesi bilgisayarında değiştirir ve seçtiğin çıkışa verir. Sesi kaydetmez, hiçbir yere göndermez. Susturunca mikrofonu bırakır.
- Yalnızca senin belirlediğin iki kısayolu Windows'a kaydettirir; öteki tuşları görmez.
- Hoparlör ayarlarını açarsan Windows'un ses çıkışını geçici olarak boş bir çıkışa alır ve bilgisayarın çaldığı sesi oradan işleyip hoparlörüne verir. Kapatınca ya da program kapanınca, zorla kapatılsa da, eski çıkışı geri getirir. Bu sesi de kaydetmez ve göndermez. Kapalı gelir.
- Ayarlarını `%APPDATA%\RST-Voice-Changer` klasörüne yazar (programın yanında `rst-voice-changer.toml` varsa oraya). İstersen Windows başlangıcına kendini ekler.
- Açılışta GitHub'a son sürümü sorar; ayarlardan kapatılır. Güncellemeyi kendisi indirmez.
- Yönetici yetkisi istemez. Yönetici iznini yalnızca kurulumdaki VB-CABLE adımı, VB-Audio'nun kendi kurulumu için ister.

Kurulum dosyasındaki VB-CABLE paketi üreticisinin sitesinden alınır, SHA-256 özeti ve imzası denetlenir ([betik](installer/derle.ps1)). Kaynak kodu kapalı olduğu için içini biz denetleyemeyiz.

## Açık bildirme

Güvenlik açığını herkese açık issue olarak yazma. [Buradan özel olarak bildir](https://github.com/Osman-Yavuz/RST-Voice-Changer/security/advisories/new).

Açığı, düzeltme yayınlanana kadar gizli tut. Düzeltmeden sonra ayrıntılar bir güvenlik duyurusuyla açıklanır. Yalnızca en son sürüm desteklenir.

*In English: releases appear only on this repository's Releases page; a download offered anywhere else is not ours. Please report vulnerabilities privately through [this form](https://github.com/Osman-Yavuz/RST-Voice-Changer/security/advisories/new), not as a public issue, and keep them private until a fix is released.*
