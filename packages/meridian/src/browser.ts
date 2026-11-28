import { spawn, type ChildProcess } from 'node:child_process';
import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Cdp, type CdpCookie } from './cdp.js';
import { MeridianError } from './errors.js';

export type BrowserKind = 'edge' | 'chrome';

/** CDP'deki pencere konumu (OS penceresiyle eşleştirmek için). */
export interface WindowBounds {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface LaunchBrowserOptions {
  /** `'edge'` (varsayılan) ya da `'chrome'`. */
  browser?: BrowserKind;
  /** Açılışta gidilecek URL. Varsayılan `about:blank`. */
  url?: string;
  /**
   * Kullanıcı veri klasörü. Varsayılan: geçici, boş bir profil.
   * ÖNEMLİ: Modern Edge/Chrome, normal (varsayılan) profilde uzaktan hata ayıklamayı
   * engeller; bu yüzden kontrollü örnek her zaman ayrı bir profil kullanır.
   */
  userDataDir?: string;
  /** Tarayıcı ikilisinin tam yolu (otomatik bulunamazsa). */
  executablePath?: string;
  /** Pencere gizli mi (varsayılan görünür — ekran otomasyonu için görünür olmalı). */
  headless?: boolean;
}

/**
 * Bizim başlattığımız, CDP ile konuşulabilen tarayıcı örneği.
 * Ekran otomasyonu için {@link windowBounds} ile OS penceresine bağlanılır,
 * çerezler için {@link getCookies} / {@link setCookies} kullanılır.
 */
export class ControlledBrowser {
  private constructor(
    readonly kind: BrowserKind,
    private readonly proc: ChildProcess,
    readonly cdp: Cdp,
  ) {}

  static async launch(options: LaunchBrowserOptions = {}): Promise<ControlledBrowser> {
    const kind = options.browser ?? 'edge';
    const exe = options.executablePath ?? findBrowser(kind);
    const userDataDir = options.userDataDir ?? mkdtempSync(join(tmpdir(), `meridian-${kind}-`));

    const args = [
      '--remote-debugging-port=0',
      `--user-data-dir=${userDataDir}`,
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-sync',
      ...(options.headless ? ['--headless=new'] : ['--new-window']),
      options.url ?? 'about:blank',
    ];

    const proc = spawn(exe, args, { stdio: ['ignore', 'ignore', 'pipe'], windowsHide: false });
    const wsUrl = await readDevtoolsUrl(proc);
    const cdp = await Cdp.connect(wsUrl);
    return new ControlledBrowser(kind, proc, cdp);
  }

  /** İlk sayfa hedefine bağlanır (yoksa oluşturur) ve oturum kimliğini döndürür. */
  async firstPage(): Promise<string> {
    const { targetInfos } = await this.cdp.send<{ targetInfos: { targetId: string; type: string }[] }>(
      'Target.getTargets',
    );
    const page = targetInfos.find((t) => t.type === 'page');
    const targetId = page
      ? page.targetId
      : (await this.cdp.send<{ targetId: string }>('Target.createTarget', { url: 'about:blank' })).targetId;
    const { sessionId } = await this.cdp.send<{ sessionId: string }>('Target.attachToTarget', {
      targetId,
      flatten: true,
    });
    return sessionId;
  }

  /** İlk sayfayı URL'ye götürür ve o pencerenin ekrandaki konumunu döndürür. */
  async gotoAndLocate(url: string): Promise<WindowBounds> {
    const session = await this.firstPage();
    if (url && url !== 'about:blank') {
      await this.cdp.send('Page.navigate', { url }, session);
    }
    const { windowId } = await this.cdp.send<{ windowId: number }>('Browser.getWindowForTarget', {}, session);
    const { bounds } = await this.cdp.send<{ bounds: WindowBounds }>('Browser.getWindowBounds', { windowId });
    return bounds;
  }

  /** İlk sayfayı CDP ile URL'ye götürür (ekran yazımından daha güvenilir). */
  async navigate(url: string): Promise<void> {
    const session = await this.firstPage();
    await this.cdp.send('Page.navigate', { url }, session);
  }

  /** Belirtilen alan adlarına ait çerezleri verir (boşsa tümü). */
  async getCookies(domains: string[] = []): Promise<CdpCookie[]> {
    const { cookies } = await this.cdp.send<{ cookies: CdpCookie[] }>('Storage.getCookies');
    if (domains.length === 0) return cookies;
    return cookies.filter((c) => domains.some((d) => cookieMatchesDomain(c.domain, d)));
  }

  /** Çerezleri bu tarayıcıya yükler. */
  async setCookies(cookies: CdpCookie[]): Promise<void> {
    await this.cdp.send('Storage.setCookies', { cookies: cookies.map(toCookieParam) });
  }

  /** Tarayıcıyı kapatır. */
  async close(): Promise<void> {
    try {
      await this.cdp.send('Browser.close');
    } catch {
      this.proc.kill();
    }
    this.cdp.close();
  }
}

function cookieMatchesDomain(cookieDomain: string, want: string): boolean {
  const c = cookieDomain.replace(/^\./, '').toLowerCase();
  const w = want.replace(/^\./, '').toLowerCase();
  return c === w || c.endsWith(`.${w}`);
}

/** Storage.setCookies'in beklediği biçime indirger (fazla/okunur alanları atar). */
function toCookieParam(c: CdpCookie) {
  return {
    name: c.name,
    value: c.value,
    domain: c.domain,
    path: c.path,
    secure: c.secure,
    httpOnly: c.httpOnly,
    sameSite: c.sameSite,
    expires: c.session ? undefined : c.expires,
    sourceScheme: c.sourceScheme,
    ...(c.sourcePort && c.sourcePort > 0 ? { sourcePort: c.sourcePort } : {}),
  };
}

/** Edge/Chrome'un "DevTools listening on ws://…" satırını stderr'den okur. */
function readDevtoolsUrl(proc: ChildProcess, timeout = 15_000): Promise<string> {
  return new Promise((resolve, reject) => {
    let buf = '';
    const timer = setTimeout(() => {
      cleanup();
      reject(new MeridianError('ENGINE_ERROR', 'tarayıcı DevTools adresini bildirmedi (uzaktan hata ayıklama açılamadı)'));
    }, timeout);
    const onData = (d: Buffer) => {
      buf += d.toString();
      const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) {
        cleanup();
        resolve(m[1]!);
      }
    };
    const onExit = (code: number | null) => {
      cleanup();
      reject(new MeridianError('ENGINE_ERROR', `tarayıcı başlarken kapandı (kod ${code})`));
    };
    const cleanup = () => {
      clearTimeout(timer);
      proc.stderr?.off('data', onData);
      proc.off('exit', onExit);
    };
    proc.stderr?.on('data', onData);
    proc.once('exit', onExit);
  });
}

/** Yaygın kurulum yollarından tarayıcı ikilisini bulur. */
export function findBrowser(kind: BrowserKind): string {
  const pf = process.env['ProgramFiles'] ?? 'C:\\Program Files';
  const pf86 = process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)';
  const local = process.env['LOCALAPPDATA'] ?? '';
  const candidates =
    kind === 'edge'
      ? [
          join(pf86, 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
          join(pf, 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
        ]
      : [
          join(pf, 'Google', 'Chrome', 'Application', 'chrome.exe'),
          join(pf86, 'Google', 'Chrome', 'Application', 'chrome.exe'),
          join(local, 'Google', 'Chrome', 'Application', 'chrome.exe'),
        ];
  const found = candidates.find((p) => existsSync(p));
  if (!found) {
    throw new MeridianError(
      'NOT_FOUND',
      `${kind} bulunamadı. executablePath ile tam yolu verin. Bakılan yerler:\n  ${candidates.join('\n  ')}`,
    );
  }
  return found;
}
