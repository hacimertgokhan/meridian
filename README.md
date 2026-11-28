# Seyir

Gerçek tarayıcıları **ekrandan** yöneten otomasyon motoru. Playwright, WebDriver ya da DevTools yok; DOM'a hiç dokunmaz.
Açık olan Chrome / Edge / Firefox pencerelerini bulur, görüntüsünü alır, OCR ile yazıları ve koordinatlarını çıkarır,
gerçek fare/klavye olaylarıyla işlem yapar. Rust ile yazıldı, şu an Windows'a özel.

## Nasıl çalışır

| Katman | Dosya | Teknik |
|---|---|---|
| Pencere bulma | `src/window.rs` | `EnumWindows` + süreç adı (chrome.exe, msedge.exe…) |
| Görüntü | `src/capture.rs` | `PrintWindow(PW_RENDERFULLCONTENT)` — pencere arkada kalsa da okunur |
| Okuma | `src/ocr.rs` | Windows'un yerleşik OCR'ı (`Windows.Media.Ocr`), Türkçe destekli |
| Arama | `src/find.rs` | Kelime/ifade eşleme, Türkçe karakter ve büyük-küçük harf toleransı |
| Girdi | `src/input.rs` | `SendInput` — yumuşak fare hareketi, Unicode yazma, kısayollar |
| İşaret | `src/highlight.rs` | Çalışılan pencerenin çevresinde parlayan çerçeve + hafif renk tonu |
| Stepper | `src/stepper.rs` | `.seyir` senaryolarını adım adım çalıştırır |

Parlama renkleri: **camgöbeği** çalışıyor · **sarı** adım bekliyor (`--step`) · **yeşil** bitti · **kırmızı** hata.

## Kurulum

```powershell
cargo build --release
```

## Komutlar

```powershell
seyir list                         # açık tarayıcı pencereleri
seyir -w 1 highlight               # 1 numaralı pencereyi işaretle
seyir -w chrome shot -o ekran.png  # ekran görüntüsü
seyir -w chrome ocr --words        # tüm yazılar + koordinatlar
seyir -w chrome find "Giriş"       # yazıyı bul
seyir -w chrome click-text "Giriş" # bul ve tıkla
seyir -w chrome goto https://example.com
seyir run ornekler/google-arama.seyir --step
```

`-w`: boş bırakılırsa en üstteki tarayıcı, sayı verilirse `list` sırası, metin verilirse başlıkta geçen ilk pencere.
Numaralar pencere öne geldikçe değişir, kalıcı senaryolarda başlıkla seçmek daha güvenli.

## Senaryo dili (.seyir)

```text
use chrome                 # pencere seç
goto https://site.com
wait_idle                  # ekran durulana kadar bekle
click "Giriş Yap"          # yazıya tıkla
click 640 400              # pencereye göre koordinata tıkla
dclick "Dosya" / rclick "Menü" 1
type "merhaba"
key ctrl+l / key enter
scroll -3
wait 500                   # ms
wait_text "Hoş geldin" 10  # yazı görünene kadar bekle (sn)
shot sonuc.png
```

## Yol haritası

- Görsel şablon eşleme (ikon / buton görüntüsüyle bulma)
- Bölge kısıtı: "şu yazının sağındaki kutu", "üst menüde"
- Değişkenler, koşullar, döngüler
- Senaryo kaydedici (kullanıcının tıklamalarını adıma dönüştürme)
- Görsel stepper arayüzü
- macOS / Linux desteği
