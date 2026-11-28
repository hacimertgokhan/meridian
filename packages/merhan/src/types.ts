/** Ekran koordinatlarında dikdörtgen. */
export interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Pencereye göre nokta. (0, 0) pencerenin görünen sol üst köşesidir. */
export interface Point {
  x: number;
  y: number;
}

export type BrowserName = 'chrome' | 'msedge' | 'firefox' | 'brave' | 'opera' | 'vivaldi' | 'chromium';

export interface WindowInfo {
  /** Pencere kapanana kadar değişmeyen kimlik. */
  id: number;
  title: string;
  /** Süreç adı, ör. `chrome.exe` */
  process: string;
  pid: number;
  /** Tanınan bir tarayıcı mı? */
  browser: boolean;
  minimized: boolean;
  /** Görünen çerçeve, ekran koordinatları */
  bounds: Bounds;
}

export interface WindowFilter {
  /** Başlıkta geçen metin ya da başlığa uyan desen */
  title?: string | RegExp;
  /** Tarayıcı / süreç adı: `'chrome'`, `'msedge'`, `'firefox.exe'`… */
  process?: BrowserName | (string & {});
  /** Birden çok eşleşme varsa kaçıncısı (0 = en öndeki) */
  index?: number;
  /** Tarayıcı olmayan pencereleri de dahil et */
  all?: boolean;
}

export interface OcrOptions {
  /** OCR dili (BCP-47), ör. `'tr'`, `'en-US'`. Varsayılan: Windows profil dilleri. */
  lang?: string;
  /** OCR öncesi büyütme. Küçük yazılar için 2–3. Varsayılan 2. */
  scale?: number;
}

export interface TextBox extends Point {
  text: string;
  width: number;
  height: number;
}

export interface TextMatch extends TextBox {
  /** 1 = tam eşleşme, daha düşük = kısmi */
  score: number;
}

export interface TextLine {
  text: string;
  words: TextBox[];
}

export interface PageText {
  width: number;
  height: number;
  lines: TextLine[];
}

export type MouseButton = 'left' | 'right' | 'middle';

export interface ClickOptions {
  button?: MouseButton;
  clickCount?: number;
}

export interface TextClickOptions extends ClickOptions, OcrOptions {
  /** Birden çok eşleşme varsa kaçıncısı (0 = en iyi) */
  nth?: number;
  /** Yazının görünmesi için beklenecek süre (ms). Varsayılan 5000. */
  timeout?: number;
}

export interface WaitForTextOptions extends OcrOptions {
  /** ms, varsayılan 10000 */
  timeout?: number;
  /** `'hidden'`: yazının kaybolmasını bekle */
  state?: 'visible' | 'hidden';
}

export interface WaitForIdleOptions {
  /** Ekran bu kadar süre değişmezse durulmuş sayılır (ms). Varsayılan 600. */
  stable?: number;
  /** ms, varsayılan 15000 */
  timeout?: number;
}

/**
 * Pencere işaretinin durumu:
 * `active` camgöbeği · `paused` sarı · `success` yeşil · `error` kırmızı · `pick` lila · ya da `#RRGGBB`
 */
export type HighlightState = 'active' | 'paused' | 'success' | 'error' | 'pick' | `#${string}`;

export interface Screenshot {
  width: number;
  height: number;
  /** `path` verildiyse kaydedilen dosya */
  path?: string;
  /** `path` verilmediyse PNG baytları */
  png?: Buffer;
}

export interface EngineInfo {
  version: string;
  protocol: number;
  platform: string;
  ocrLanguages: string[];
}
