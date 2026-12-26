import { api } from './api';
let n = 0;
/** Writes an error of the interface to the local protocol. Only message and location in the program, never text from the book. */
export function logError(e: unknown) {
  if (n++ > 20) return;
  const x = e as Error;
  const where = String(x?.stack ?? '').split('\n').slice(1, 5).map((l) => l.trim().replace(/https?:\/\/[^/]+\/|tauri:\/\/[^/]+\//g, '')).join(' < ');
  void api('report.add', { what: `${x?.name ?? 'Fehler'}: ${x?.message ?? e}`, where }).catch(() => {});
}
