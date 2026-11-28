import type { EngineConnection } from './engine.js';
import type {
  ClickOptions,
  HighlightState,
  OcrOptions,
  PageText,
  Point,
  Screenshot,
  TextClickOptions,
  TextMatch,
  WaitForIdleOptions,
  WaitForTextOptions,
  WindowInfo,
} from './types.js';

/**
 * Tek bir pencereye KİLİTLİ tutamak.
 *
 * Bütün koordinatlar pencereye göredir: (0, 0) pencerenin görünen sol üst köşesi,
 * yani `screenshot()` görüntüsündeki pikseller. Motor her girdiden önce hedefin
 * gerçekten bu pencere olduğunu doğrular; başka bir pencereye asla tıklamaz/yazmaz.
 */
export class Window {
  constructor(
    private readonly engine: EngineConnection,
    private snapshot: WindowInfo,
  ) {}

  get id(): number {
    return this.snapshot.id;
  }
  get title(): string {
    return this.snapshot.title;
  }
  get process(): string {
    return this.snapshot.process;
  }
  /** Son bilinen pencere bilgisi. Güncellemek için `refresh()`. */
  get info(): WindowInfo {
    return this.snapshot;
  }

  private call<T>(method: string, params: Record<string, unknown> = {}) {
    return this.engine.request<T>(method, { window: this.id, ...params });
  }

  /** Başlık, konum, boyut gibi bilgileri tazeler. */
  async refresh(): Promise<WindowInfo> {
    this.snapshot = await this.call<WindowInfo>('window.info');
    return this.snapshot;
  }

  /** Pencereyi parlayan çerçeveyle işaretler (ya da rengini değiştirir). */
  highlight(state: HighlightState = 'active'): Promise<void> {
    return this.call('window.highlight', { state });
  }

  unhighlight(): Promise<void> {
    return this.call('window.highlight', { state: 'off' });
  }

  focus(): Promise<void> {
    return this.call('window.focus');
  }

  /** Pencere görüntüsü. Pencere başka pencerelerin arkasında olsa da alınır. */
  async screenshot(options: { path?: string } = {}): Promise<Screenshot> {
    const r = await this.call<{ width: number; height: number; path?: string; png?: string }>(
      'window.screenshot',
      { path: options.path },
    );
    return { ...r, png: r.png ? Buffer.from(r.png, 'base64') : undefined };
  }

  /** Penceredeki tüm yazıları koordinatlarıyla okur. */
  read(options: OcrOptions = {}): Promise<PageText> {
    return this.call('window.read', { ...options });
  }

  /** Penceredeki düz metin. */
  async text(options: OcrOptions = {}): Promise<string> {
    const page = await this.read(options);
    return page.lines.map((l) => l.text).join('\n');
  }

  /** Yazıyı arar; en iyi eşleşme önce. */
  findText(text: string, options: OcrOptions = {}): Promise<TextMatch[]> {
    return this.call('window.findText', { text, ...options });
  }

  /** Ekranda görünen bir yazıya bağlı bulucu. */
  getByText(text: string, options: { nth?: number } & OcrOptions = {}): TextLocator {
    return new TextLocator(this, text, options);
  }

  /** Yazıya ya da pencereye göre koordinata tıklar. */
  async click(target: string | Point, options: TextClickOptions = {}): Promise<TextMatch | void> {
    if (typeof target === 'string') {
      return this.call<TextMatch>('window.clickText', { text: target, ...options });
    }
    await this.call('window.click', { x: target.x, y: target.y, ...pickClick(options) });
  }

  dblclick(target: string | Point, options: TextClickOptions = {}) {
    return this.click(target, { ...options, clickCount: 2 });
  }

  /** Klavyeden yazar (Unicode; Türkçe karakterler dahil). */
  type(text: string, options: { delay?: number } = {}): Promise<void> {
    return this.call('window.type', { text, delayMs: options.delay });
  }

  /** Tuş ya da kombinasyon: `'Enter'`, `'Control+L'`, `'ctrl+shift+t'`, `'F5'`, `'ArrowDown'`. */
  press(keys: string): Promise<void> {
    return this.call('window.press', { keys });
  }

  /** Tekerlek: negatif = aşağı. Nokta verilmezse pencerenin ortası. */
  scroll(ticks: number, at?: Point): Promise<void> {
    return this.call('window.scroll', { ticks, x: at?.x, y: at?.y });
  }

  /** Adres çubuğuna gidip URL açar. */
  goto(url: string): Promise<void> {
    return this.call('window.goto', { url });
  }

  /** Yazının görünmesini (ya da `state: 'hidden'` ile kaybolmasını) bekler. */
  waitForText(text: string, options: WaitForTextOptions = {}): Promise<TextMatch | null> {
    const { timeout, ...rest } = options;
    return this.call('window.waitForText', { text, timeoutMs: timeout, ...rest });
  }

  /** Ekran durulana kadar bekler (sayfa yüklendi, animasyon bitti). */
  waitForIdle(options: WaitForIdleOptions = {}): Promise<void> {
    return this.call('window.waitForIdle', { stableMs: options.stable, timeoutMs: options.timeout });
  }
}

function pickClick(o: ClickOptions): ClickOptions {
  return { button: o.button, clickCount: o.clickCount };
}

/** Ekranda görünen bir yazıyı temsil eder; her işlemde yeniden bulunur. */
export class TextLocator {
  constructor(
    private readonly win: Window,
    readonly text: string,
    private readonly options: { nth?: number } & OcrOptions,
  ) {}

  /** Kaçıncı eşleşme (0 = en iyi). */
  nth(index: number): TextLocator {
    return new TextLocator(this.win, this.text, { ...this.options, nth: index });
  }

  click(options: TextClickOptions = {}) {
    return this.win.click(this.text, { ...this.options, ...options }) as Promise<TextMatch>;
  }

  dblclick(options: TextClickOptions = {}) {
    return this.click({ ...options, clickCount: 2 });
  }

  waitFor(options: WaitForTextOptions = {}) {
    return this.win.waitForText(this.text, { ...this.options, ...options });
  }

  async all(): Promise<TextMatch[]> {
    return this.win.findText(this.text, this.options);
  }

  async isVisible(): Promise<boolean> {
    return (await this.all()).length > (this.options.nth ?? 0);
  }

  async boundingBox(): Promise<TextMatch | null> {
    return (await this.all())[this.options.nth ?? 0] ?? null;
  }
}
