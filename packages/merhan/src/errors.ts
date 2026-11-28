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
export class MerhanError extends Error {
  override readonly name = 'MerhanError';
  constructor(
    readonly code: ErrorCode,
    message: string,
    readonly method?: string,
  ) {
    super(message);
  }
}

export const isMerhanError = (e: unknown, code?: ErrorCode): e is MerhanError =>
  e instanceof MerhanError && (code === undefined || e.code === code);
