/** Small per-viewer conveniences only (server address, slot name). Never stores spoiler data. */
const safe = <T>(f: () => T, fallback: T): T => { try { return f(); } catch { return fallback; } };
export const store = {
  get: (k: string): string | null => safe(() => localStorage.getItem(k), null),
  set: (k: string, v: string): void => safe(() => localStorage.setItem(k, v), undefined),
};
