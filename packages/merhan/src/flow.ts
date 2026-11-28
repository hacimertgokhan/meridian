import { createInterface } from 'node:readline/promises';

import type { Window } from './window.js';

/** Akıştaki tek bir adım. */
export interface Step {
  title: string;
  run: (win: Window) => unknown | Promise<unknown>;
}

/** Bir adım tanımlar. */
export const step = (title: string, run: Step['run']): Step => ({ title, run });

export type StepStatus = 'passed' | 'failed' | 'skipped';

export interface StepResult {
  index: number;
  title: string;
  status: StepStatus;
  /** ms */
  duration: number;
  error?: unknown;
}

export interface FlowResult {
  name: string;
  ok: boolean;
  /** ms */
  duration: number;
  steps: StepResult[];
}

export interface FlowReporter {
  flowStart?(name: string, win: Window, total: number): void;
  stepStart?(index: number, total: number, title: string): void;
  stepEnd?(result: StepResult, total: number): void;
  flowEnd?(result: FlowResult): void;
}

export interface FlowOptions {
  /** Her adımdan önce Enter bekle (adım adım hata ayıklama). */
  interactive?: boolean;
  /** Adımlar arası bekleme (ms). */
  delay?: number;
  /** Pencereyi parlayan çerçeveyle işaretle. Varsayılan `true`. */
  highlight?: boolean;
  /** İlerlemeyi raporlayan nesne; `false` = sessiz. Varsayılan renkli konsol çıktısı. */
  reporter?: FlowReporter | false;
}

/** Akış bir adımda başarısız olduğunda fırlatılır. */
export class FlowError extends Error {
  override readonly name = 'FlowError';
  constructor(
    readonly result: FlowResult,
    readonly failedStep: StepResult,
  ) {
    super(
      `"${result.name}" ${failedStep.index + 1}. adımda durdu (${failedStep.title}): ${errorMessage(failedStep.error)}`,
      { cause: failedStep.error },
    );
  }
}

/**
 * Adımları sırayla çalıştırır. Pencere çalışırken camgöbeği, beklerken sarı,
 * bitince yeşil, hata olursa kırmızı parlar.
 */
export async function flow(win: Window, name: string, steps: Step[], options: FlowOptions = {}): Promise<FlowResult> {
  const { interactive = false, delay = 0, highlight = true } = options;
  const reporter = options.reporter === false ? {} : (options.reporter ?? consoleReporter());
  const glow = async (state: Parameters<Window['highlight']>[0]) => {
    if (highlight) await win.highlight(state).catch(() => {});
  };

  const total = steps.length;
  const results: StepResult[] = [];
  const started = performance.now();
  const rl = interactive ? createInterface({ input: process.stdin, output: process.stdout }) : undefined;

  reporter.flowStart?.(name, win, total);
  await glow('active');

  let failed: StepResult | undefined;
  try {
    for (const [index, s] of steps.entries()) {
      if (failed) {
        results.push({ index, title: s.title, status: 'skipped', duration: 0 });
        continue;
      }
      if (rl) {
        await glow('paused');
        await rl.question(`  ${dim(`[${index + 1}/${total}]`)} ${s.title} ${dim('— Enter ile çalıştır')} `);
        await glow('active');
      }
      reporter.stepStart?.(index, total, s.title);
      const t = performance.now();
      try {
        await s.run(win);
        const r: StepResult = { index, title: s.title, status: 'passed', duration: performance.now() - t };
        results.push(r);
        reporter.stepEnd?.(r, total);
      } catch (error) {
        failed = { index, title: s.title, status: 'failed', duration: performance.now() - t, error };
        results.push(failed);
        reporter.stepEnd?.(failed, total);
        await glow('error');
      }
      if (!failed && delay > 0 && index < total - 1) await sleep(delay);
    }
  } finally {
    rl?.close();
  }

  const result: FlowResult = { name, ok: !failed, duration: performance.now() - started, steps: results };
  reporter.flowEnd?.(result);
  if (!failed) await glow('success');
  if (failed) throw new FlowError(result, failed);
  return result;
}

// ---------------------------------------------------------------- konsol raporu

const useColor = process.stdout.isTTY && !process.env.NO_COLOR;
const paint = (code: number) => (s: string) => (useColor ? `\x1b[${code}m${s}\x1b[0m` : s);
const dim = paint(90);
const green = paint(32);
const red = paint(31);
const cyan = paint(36);
const bold = paint(1);

const ms = (n: number) => (n < 1000 ? `${Math.round(n)}ms` : `${(n / 1000).toFixed(1)}s`);

export function consoleReporter(): FlowReporter {
  return {
    flowStart(name, win, total) {
      console.log(`\n${bold(name)} ${dim(`· ${total} adım · ${win.title}`)}`);
    },
    stepEnd(r, total) {
      const n = dim(`[${String(r.index + 1).padStart(String(total).length)}/${total}]`);
      if (r.status === 'passed') console.log(`  ${green('✓')} ${n} ${r.title} ${dim(ms(r.duration))}`);
      else console.log(`  ${red('✗')} ${n} ${r.title} ${dim(ms(r.duration))}\n      ${red(errorMessage(r.error))}`);
    },
    flowEnd(r) {
      const passed = r.steps.filter((s) => s.status === 'passed').length;
      const summary = `${passed}/${r.steps.length} adım · ${ms(r.duration)}`;
      console.log(r.ok ? `  ${cyan('tamamlandı')} ${dim(summary)}\n` : `  ${red('başarısız')} ${dim(summary)}\n`);
    },
  };
}

function errorMessage(e: unknown): string {
  if (e instanceof Error) return 'code' in e ? `${(e as { code: string }).code}: ${e.message}` : e.message;
  return String(e);
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
