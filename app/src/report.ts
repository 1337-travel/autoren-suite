import { api } from './api';
let n = 0;
/** Schreibt einen Fehler der Oberfläche ins örtliche Protokoll. Nur Meldung und Stelle im Programm, nie Text aus dem Buch. */
export function logError(e: unknown) {
  if (n++ > 20) return;
  const x = e as Error;
  const where = String(x?.stack ?? '').split('\n').slice(1, 5).map((l) => l.trim().replace(/https?:\/\/[^/]+\/|tauri:\/\/[^/]+\//g, '')).join(' < ');
  void api('report.add', { what: `${x?.name ?? 'Fehler'}: ${x?.message ?? e}`, where }).catch(() => {});
}
