import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

import { MeridianError, type ErrorCode } from './errors.js';

export const PROTOCOL_VERSION = 1;

interface Pending {
  method: string;
  resolve: (value: unknown) => void;
  reject: (reason: MeridianError) => void;
}

/** Motor ikilisinin yerini bulur. */
export function resolveEnginePath(explicit?: string): string {
  const here = dirname(fileURLToPath(import.meta.url));
  const candidates = [
    explicit,
    process.env.MERIDIAN_ENGINE,
    join(here, '..', 'bin', 'meridian.exe'),
    // monorepo içinde geliştirme: packages/meridian/{src,dist} -> engine/target/release
    resolve(here, '..', '..', '..', 'engine', 'target', 'release', 'meridian.exe'),
  ].filter((p): p is string => !!p);

  const found = candidates.find((p) => existsSync(p));
  if (!found) {
    throw new MeridianError(
      'ENGINE_EXITED',
      `Meridian motoru bulunamadı. 'npm run build:engine' çalıştırın ya da MERIDIAN_ENGINE ortam değişkenini ayarlayın.\nBakılan yerler:\n  ${candidates.join('\n  ')}`,
    );
  }
  return found;
}

/** Motorla satır tabanlı JSON-RPC bağlantısı. */
export class EngineConnection {
  private readonly pending = new Map<number, Pending>();
  private nextId = 1;
  private exited = false;

  private constructor(
    private readonly proc: ChildProcessWithoutNullStreams,
    readonly version: string,
  ) {}

  static async start(enginePath: string, debug = false): Promise<EngineConnection> {
    const proc = spawn(enginePath, ['serve'], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    const lines = createInterface({ input: proc.stdout });

    if (debug) proc.stderr.on('data', (d: Buffer) => process.stderr.write(`[meridian] ${d}`));
    else proc.stderr.resume();

    const ready = await new Promise<{ version: string; protocol: number }>((res, rej) => {
      const onLine = (line: string) => {
        const msg = safeParse(line);
        if (msg?.event === 'ready') {
          lines.off('line', onLine);
          res(msg as { version: string; protocol: number });
        }
      };
      lines.on('line', onLine);
      proc.once('error', (e) => rej(new MeridianError('ENGINE_EXITED', `motor başlatılamadı: ${e.message}`)));
      proc.once('exit', (code) => rej(new MeridianError('ENGINE_EXITED', `motor başlarken kapandı (kod ${code})`)));
    });

    if (ready.protocol !== PROTOCOL_VERSION) {
      proc.kill();
      throw new MeridianError(
        'ENGINE_ERROR',
        `motor protokolü ${ready.protocol}, SDK ${PROTOCOL_VERSION} bekliyor. Motoru yeniden derleyin.`,
      );
    }

    const conn = new EngineConnection(proc, ready.version);
    lines.on('line', (line) => conn.onLine(line));
    proc.on('exit', (code) => conn.onExit(code));
    return conn;
  }

  /** Motora bir istek gönderir. */
  request<T = unknown>(method: string, params: Record<string, unknown> = {}): Promise<T> {
    if (this.exited) {
      return Promise.reject(new MeridianError('ENGINE_EXITED', 'motor kapalı', method));
    }
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { method, resolve: resolve as (v: unknown) => void, reject });
      this.proc.stdin.write(`${JSON.stringify({ id, method, params: stripUndefined(params) })}\n`);
    });
  }

  /** Motoru kapatır; açık pencere işaretleri de kalkar. */
  async close(): Promise<void> {
    if (this.exited) return;
    const done = new Promise<void>((res) => this.proc.once('exit', () => res()));
    this.proc.stdin.end();
    const timer = setTimeout(() => this.proc.kill(), 2000);
    await done;
    clearTimeout(timer);
  }

  private onLine(line: string) {
    const msg = safeParse(line);
    if (!msg || typeof msg.id !== 'number') return;
    const p = this.pending.get(msg.id);
    if (!p) return;
    this.pending.delete(msg.id);
    if (msg.error) {
      const e = msg.error as { code: ErrorCode; message: string };
      p.reject(new MeridianError(e.code, e.message, p.method));
    } else {
      p.resolve(msg.result);
    }
  }

  private onExit(code: number | null) {
    this.exited = true;
    for (const p of this.pending.values()) {
      p.reject(new MeridianError('ENGINE_EXITED', `motor beklenmedik şekilde kapandı (kod ${code})`, p.method));
    }
    this.pending.clear();
  }
}

function safeParse(line: string): Record<string, unknown> | undefined {
  try {
    return JSON.parse(line) as Record<string, unknown>;
  } catch {
    return undefined;
  }
}

function stripUndefined(o: Record<string, unknown>) {
  return Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
}
