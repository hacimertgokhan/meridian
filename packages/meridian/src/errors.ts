export type ErrorCode =
  | 'WINDOW_GONE'
  | 'TARGET_OCCLUDED'
  | 'OUT_OF_BOUNDS'
  | 'FOCUS_FAILED'
  | 'TIMEOUT'
  | 'NOT_FOUND'
  | 'CANCELLED'
  | 'INVALID_PARAMS'
  | 'ENGINE_ERROR'
  | 'ENGINE_EXITED';

/** Motorun ya da SDK'nın ürettiği, koda göre ayırt edilebilen hata. */
export class MeridianError extends Error {
  override readonly name = 'MeridianError';
  constructor(
    readonly code: ErrorCode,
    message: string,
    readonly method?: string,
  ) {
    super(message);
  }
}

export const isMeridianError = (e: unknown, code?: ErrorCode): e is MeridianError =>
  e instanceof MeridianError && (code === undefined || e.code === code);
