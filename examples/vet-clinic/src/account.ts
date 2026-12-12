export const CODE_LENGTH = 6;
export const CODE_TTL_MINUTES = 10;

export function isCodeExpired(sentAtMs: number, nowMs: number): boolean {
  return nowMs - sentAtMs > CODE_TTL_MINUTES * 60_000;
}
