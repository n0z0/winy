<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>Daha hafif, daha gizli bir Windows.</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>İndir</b></a> · <a href="https://n0z0.if.co.id/winy/">Web sitesi</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <b>Türkçe</b></p>

Winy görev çubuğunu, dosya aramasını, Dosya Gezgini’ni ve Görev Yöneticisi’ni küçük ve hızlı programlarla değiştirir, Windows’un Microsoft’a gönderdiği verileri kapatır. Ücretsiz, Windows 10 ve 11 (x64) için.

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## İmzalı olmak güvenli demek değildir

Windows imzası programı kimin yaptığını söyler, ne yaptığını değil. Winy bir sertifikaya dayanarak güven istemez. Kendiniz denetleyebilirsiniz:

- **Açık bir imza.** Her sürüm Winy’nin kendi anahtarıyla imzalanır. [Açık anahtar](update-key.pub), kaynak kod ve derleme herkese açıktır, kurulum ve güncellemeler başka her şeyi reddeder ve herkes [bir indirmeyi doğrulayabilir](CODE_SIGNING.md#check-a-download-yourself).
- **Windows da denetlenir.** Winy, Windows ve geçerli imzalı programlar dâhil hangi programın nereye bağlandığını ve ne kadar gönderdiğini gösterir: **Ayarlar → Güvenlik → Programların bağlandığı yerler**. Liste bilgisayarınızda kalır.

## Winy mi, WinRust mı?

Winy, Lemxy ve katkıda bulunanların [WinRust](https://github.com/HuhDept/WinRust) projesi üzerine, aynı açık lisanslarla yapıldı. Görev çubuğu, arama, dosya yöneticisi ve Görev Yöneticisi oradan gelir. İkisi de ücretsizdir, kendi telemetrisini göndermez, güncellemelerini imzalar ve kaldırılabilir. WinRust hız ve görünüme odaklanır. Winy verileriniz üzerinde denetim ekler:

- **Programların nereye bağlandığını görürsünüz**; yalnızca ne kadar gönderdiklerini değil, Windows ve imzalı programlar dahil.
- **Windows daha az veri gönderir.** Telemetri adresleri bilgisayarda engellenir ve Winy, Windows’un yeniden açtıklarını her saat tekrar kapatır.
- **İş belgeleri korunur.** Bilgisayarı ödünç alan kişi bunları açamaz, Firefox da başka sitelere yüklemez.

WinRust’ın daha çok stili, dili ve geliştiricisi vardır; yeni özellikleri Winy’ye kendiliğinden gelmez. Aralık 2026’da WinRust 0.9.0 ile karşılaştırıldı.

## Önce okuyun

- Winy, Windows’un önemli parçalarını değiştirir. Önce bir geri yükleme noktası oluşturun veya yedek bir bilgisayarda deneyin.
- Program henüz kod imzalı değil; SmartScreen veya antivirüs uyarabilir. Yalnızca bu sayfadan indirin.
- **Uygulama kaldırma**, Windows ile gelen uygulamaları kalıcı olarak siler. Geri alınamaz.

## Kurulum

PowerShell’i açın, bu satırı yapıştırıp Enter’a basın. Windows izin istediğinde **Evet**’i seçin.

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

Komut indirmeyi doğrular, Windows’un Microsoft’a gönderdiklerini azaltır ve Winy’yi açar. PowerShell olmadan: [son sürümden](https://github.com/n0z0/winy/releases/latest) `Winy.exe` dosyasını indirip yönetici olarak çalıştırın.

Emin değil misiniz? Kurmadan 15 dakika deneme modunu seçin.

## Ne seçmeli

Hepsini birden seçmeyin. Winy’yi yeniden açarak sonra ekleyebilirsiniz.

| Seçim | Bileşenler |
|---|---|
| **Bunlarla başlayın** | Disk analizi, fotoğraf görüntüleyici, Ayarlar ve Winy Drop. Windows’ta hiçbir şeyin yerini almazlar; yalnızca Win+I Winy Ayarlar’ı açar. Winy Drop, ücretsiz LocalSend uygulaması yüklü telefonunuzla dosya alışverişi yapar. |
| **İsteğe bağlı** | Görev çubuğu, Görev Yöneticisi, dosya araması ve dosya yöneticisi. Kaldırınca Windows’unkiler geri gelir. |
| **Deneyimli kullanıcılar** | Masaüstü olarak Explorer’ın yerini almak. |
| **Kaçının** | Emin değilseniz uygulama kaldırma. |

## Güncelleme

Winy her saat güncelleme arar ve kendisi kurar. Küçük bir pencere güncellemenin sürdüğünü ve bittiğini gösterir. Winy çubuğundaki yeşil ok, bir güncellemenin beklediğini ya da uygulamaların hâlâ eski sürümde çalıştığını gösterir: tek tıklama günceller ve yeniden başlatır. Sürümü görmek için Winy çubuğunun boş bir yerine sağ tıklayın.

## Kaldırma

- Winy’yi açıp **Winy'u kaldır** düğmesini seçin veya **Ayarlar → Uygulamalar → Yüklü uygulamalar → Winy → Kaldır** yolunu izleyin. Eski Windows ayarları geri gelir; silinen uygulamalar gelmez.
- Görev çubuğu veya masaüstü yok mu? Ctrl+Alt+Del → **Görev Yöneticisi** → **Yeni görev çalıştır**, `explorer.exe` yazın, sonra Winy’yi kaldırın.

## Gizlilik

Winy’de telemetri yoktur. Ağı ne zaman kullandığı [gizlilik notlarında](CODE_SIGNING.md#privacy) yazılıdır. Windows Update, Defender ve SmartScreen bilgisayarınızı koruduğu için açık kalır.

**Ayarlar → Güvenlik → Bilinen sızıntılar** gerçek saldırıların kullandığı açıkları kapatır; Winy, tuzak bir komut veya kısayol çalışmadan önce uyarır. Kendiliğinden başlayan bir programın imzası dosyasıyla uyuşmadığında ve Defender'a bütün bir sürücüyü veya PowerShell'i denetlememesi söylendiğinde de haber verir. Bunlar ipucudur, antivirüs değildir.

## Yardım

Bir sorun mu var? [Issue açın](https://github.com/n0z0/winy/issues/new); Windows sürümünüzü ve ne kurduğunuzu yazın.

Geliştiriciler: [DEV.md](DEV.md).

[Kod imzalama ilkesi (Code signing policy)](CODE_SIGNING.md)

## Lisans

[MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE). [Lemxy ve katkıda bulunanların](CONTRIBUTORS.md) çalışmasına dayanır.

Bu projenin Anthropic tarafından yapay zekâ eğitiminde kullanılması reddedilmiştir: [bildiri](ANTHROPIC-AI-TRAINING-REFUSAL.md).
