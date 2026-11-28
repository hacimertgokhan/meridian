import { ControlledBrowser, type LaunchBrowserOptions, type WindowBounds } from './browser.js';
import { EngineConnection, resolveEnginePath } from './engine.js';
import { MeridianError } from './errors.js';
import type { EngineInfo, WindowFilter, WindowInfo } from './types.js';
import { Window } from './window.js';

/** Hem ekrandan (Meridian) hem CDP'den (çerez) kontrol edilen kendi tarayıcı örneğimiz. */
export interface LaunchedBrowser {
  /** Ekran otomasyonu için pencere tutamağı. */
  window: Window;
  /** Çerez / CDP işlemleri için tarayıcı. */
  browser: ControlledBrowser;
}

export interface LaunchOptions {
  /** Motor ikilisinin yolu. Varsayılan: MERIDIAN_ENGINE ya da paketle gelen motor. */
  enginePath?: string;
  /** Motorun tanı çıktısını stderr'e yaz. */
  debug?: boolean;
}

export interface PickOptions {
  /** Tarayıcı olmayan pencereler de seçilebilsin */
  all?: boolean;
  /** ms; verilmezse süresiz bekler */
  timeout?: number;
}

/**
 * Meridian: gerçek tarayıcıları ekrandan yöneten otomasyon.
 *
 * ```ts
 * await using meridian = await Meridian.launch();
 * const win = await meridian.pickWindow();
 * await win.click('Giriş Yap');
 * ```
 */
export class Meridian {
  private constructor(private readonly engine: EngineConnection) {}

  /** Motoru başlatır. */
  static async launch(options: LaunchOptions = {}): Promise<Meridian> {
    const engine = await EngineConnection.start(resolveEnginePath(options.enginePath), options.debug);
    return new Meridian(engine);
  }

  info(): Promise<EngineInfo> {
    return this.engine.request('engine.info');
  }

  /** Açık pencereler (varsayılan yalnızca tarayıcılar), en öndeki önce. */
  windows(options: { all?: boolean } = {}): Promise<WindowInfo[]> {
    return this.engine.request('windows.list', { all: options.all });
  }

  /**
   * Belirli bir pencereye bağlanır. Bağlandıktan sonra tutamak hep o pencereyi
   * gösterir; başka pencereler açılıp kapansa da değişmez.
   *
   * ```ts
   * await meridian.window({ process: 'chrome', title: /RabbitMQ/ })
   * await meridian.window(394026) // kimlikle
   * ```
   */
  async window(filter: WindowFilter | number): Promise<Window> {
    if (typeof filter === 'number') {
      return new Window(this.engine, await this.engine.request<WindowInfo>('window.info', { window: filter }));
    }
    const list = await this.windows({ all: filter.all });
    const matches = list.filter((w) => matchesFilter(w, filter));
    const hit = matches[filter.index ?? 0];
    if (!hit) {
      const seen = list.map((w) => `  ${w.id}  ${w.process}  ${w.title}`).join('\n') || '  (pencere yok)';
      throw new MeridianError('NOT_FOUND', `filtreye uyan pencere yok: ${describe(filter)}\nAçık pencereler:\n${seen}`);
    }
    return new Window(this.engine, hit);
  }

  /**
   * Kullanıcının fareyle pencere seçmesini bekler: üzerine gelinen pencere
   * parlar, tıklanınca seçilir (tıklama sayfaya ulaşmaz). Esc / sağ tık iptal eder.
   */
  async pickWindow(options: PickOptions = {}): Promise<Window> {
    const info = await this.engine.request<WindowInfo>('windows.pick', {
      all: options.all,
      timeoutMs: options.timeout,
    });
    return new Window(this.engine, info);
  }

  /**
   * Kendi başlattığımız, debug portlu bir tarayıcı açar ve verilen URL'ye gider.
   * Dönen `window` ile ekrandan (tıkla/yaz), `browser` ile çerezlerden (CDP) çalışılır.
   * Giriş akışını bu pencerede yapıp sonra `browser.getCookies()` ile oturumu dışa aktarın.
   */
  async launchBrowser(options: LaunchBrowserOptions & { url?: string } = {}): Promise<LaunchedBrowser> {
    const browser = await ControlledBrowser.launch(options);
    try {
      const bounds = await browser.gotoAndLocate(options.url ?? 'about:blank');
      const proc = options.browser === 'chrome' ? 'chrome.exe' : 'msedge.exe';
      const info = await this.matchWindow(bounds, proc);
      return { window: new Window(this.engine, info), browser };
    } catch (e) {
      await browser.close().catch(() => {});
      throw e;
    }
  }

  /** CDP pencere konumuna denk gelen OS penceresini bulur (açılması için kısa süre bekler). */
  private async matchWindow(b: WindowBounds, process: string): Promise<WindowInfo> {
    const cx = b.left + b.width / 2;
    const cy = b.top + b.height / 2;
    const deadline = Date.now() + 5000;
    for (;;) {
      const list = await this.windows();
      const hit = list.find(
        (w) =>
          w.process === process &&
          cx >= w.bounds.x &&
          cx <= w.bounds.x + w.bounds.width &&
          cy >= w.bounds.y &&
          cy <= w.bounds.y + w.bounds.height,
      );
      if (hit) return hit;
      if (Date.now() > deadline) {
        throw new MeridianError('NOT_FOUND', 'başlatılan tarayıcının penceresi bulunamadı');
      }
      await new Promise((r) => setTimeout(r, 150));
    }
  }

  /** Motoru kapatır; pencere işaretleri kalkar. */
  close(): Promise<void> {
    return this.engine.close();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }
}

function matchesFilter(w: WindowInfo, f: WindowFilter): boolean {
  if (f.process) {
    const want = f.process.toLowerCase();
    if (w.process !== want && w.process !== `${want}.exe`) return false;
  }
  if (f.title !== undefined) {
    if (typeof f.title === 'string' ? !w.title.toLowerCase().includes(f.title.toLowerCase()) : !f.title.test(w.title)) {
      return false;
    }
  }
  return true;
}

function describe(f: WindowFilter): string {
  return JSON.stringify({ ...f, title: f.title instanceof RegExp ? String(f.title) : f.title });
}

export { Window, TextLocator } from './window.js';
export { ControlledBrowser, findBrowser } from './browser.js';
export type { BrowserKind, LaunchBrowserOptions, WindowBounds } from './browser.js';
export { Cdp } from './cdp.js';
export type { CdpCookie } from './cdp.js';
export { flow, step, consoleReporter, FlowError } from './flow.js';
export type { Step, StepResult, StepStatus, FlowResult, FlowOptions, FlowReporter } from './flow.js';
export { MeridianError, isMeridianError } from './errors.js';
export type { ErrorCode } from './errors.js';
export type * from './types.js';
