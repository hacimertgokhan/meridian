import { MeridianError } from './errors.js';

/**
 * Minimal Chrome DevTools Protocol istemcisi.
 * Node 22'nin yerleşik global `WebSocket`'ini kullanır; harici bağımlılık yok.
 */
export class Cdp {
  private nextId = 1;
  private readonly pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();
  private closed = false;

  private constructor(private readonly ws: WebSocket) {
    ws.addEventListener('message', (ev) => this.onMessage(String(ev.data)));
    ws.addEventListener('close', () => this.onClose());
    ws.addEventListener('error', () => this.onClose());
  }

  static connect(wsUrl: string, timeout = 10_000): Promise<Cdp> {
    return new Promise((resolve, reject) => {
      const ws = new WebSocket(wsUrl);
      const timer = setTimeout(() => {
        ws.close();
        reject(new MeridianError('ENGINE_ERROR', `CDP bağlantısı zaman aşımına uğradı: ${wsUrl}`));
      }, timeout);
      ws.addEventListener('open', () => {
        clearTimeout(timer);
        resolve(new Cdp(ws));
      });
      ws.addEventListener('error', () => {
        clearTimeout(timer);
        reject(new MeridianError('ENGINE_ERROR', `CDP bağlantısı kurulamadı: ${wsUrl}`));
      });
    });
  }

  /** Bir CDP komutu gönderir. `sessionId` verilirse o hedefe (sayfaya) yönlendirilir. */
  send<T = any>(method: string, params: Record<string, unknown> = {}, sessionId?: string): Promise<T> {
    if (this.closed) return Promise.reject(new MeridianError('ENGINE_ERROR', 'CDP bağlantısı kapalı'));
    const id = this.nextId++;
    const msg = JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) });
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(msg);
    });
  }

  close(): void {
    if (!this.closed) this.ws.close();
  }

  private onMessage(data: string) {
    let msg: any;
    try {
      msg = JSON.parse(data);
    } catch {
      return;
    }
    if (typeof msg.id !== 'number') return; // olay; bu istemci olayları dinlemez
    const p = this.pending.get(msg.id);
    if (!p) return;
    this.pending.delete(msg.id);
    if (msg.error) p.reject(new MeridianError('ENGINE_ERROR', `CDP hatası (${msg.error.code}): ${msg.error.message}`));
    else p.resolve(msg.result);
  }

  private onClose() {
    this.closed = true;
    for (const p of this.pending.values()) p.reject(new MeridianError('ENGINE_ERROR', 'CDP bağlantısı kapandı'));
    this.pending.clear();
  }
}

/** CDP çerez biçimi (Storage.getCookies / Network.Cookie). */
export interface CdpCookie {
  name: string;
  value: string;
  domain: string;
  path: string;
  expires: number;
  size: number;
  httpOnly: boolean;
  secure: boolean;
  session: boolean;
  sameSite?: 'Strict' | 'Lax' | 'None';
  priority?: 'Low' | 'Medium' | 'High';
  sourceScheme?: 'Unset' | 'NonSecure' | 'Secure';
  sourcePort?: number;
  partitionKey?: unknown;
}
