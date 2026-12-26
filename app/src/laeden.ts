import { api, fromB64 } from './api';
import { get, set, setPrefs, toast, useStore } from './store';
import { t } from './i18n';

/** Gemeinsames der beiden Läden: geholte Schriften, Erlaubnis fürs Internet, neue Downloads finden. */
export type FontFile = { w: string; it: boolean; embed?: boolean; size?: number; name?: string };
export type LibFont = { family: string; n: string; l: string; von?: string; url?: string; ts: number; files: FontFile[]; k?: string };
/** Gattungen für Schriften und Bücher. */
export const GENRES: [string, string][] = [['krimi', 'Krimi'], ['thriller', 'Thriller'], ['liebe', 'Liebe'], ['historisch', 'Historisch'], ['fantasy', 'Fantasy'], ['scifi', 'Science-Fiction'], ['horror', 'Horror und Schauer'], ['abenteuer', 'Abenteuer'], ['humor', 'Humor'], ['roman', 'Roman, allgemein'], ['kurz', 'Kurze Erzählungen'], ['kinder', 'Kinder und Jugend'], ['lyrik', 'Lyrik'], ['drama', 'Theater'], ['biografie', 'Biografie'], ['sach', 'Sachbuch']];
export const genreName = (g?: string) => { const x = GENRES.find((y) => y[0] === g); return x ? t(x[1]) : ''; };

const faces = new Map<string, Promise<void>>();
/** Schriftdaten im Fenster anmelden, jede nur einmal. */
export function face(name: string, load: () => Promise<{ w: string; it: boolean; data: string }[]>): Promise<void> {
  if (!faces.has(name)) {
    const p = (async () => {
      for (const f of await load()) {
        const x = new FontFace(name, fromB64(f.data) as unknown as ArrayBuffer, { weight: f.w || '400', style: f.it ? 'italic' : 'normal' });
        await x.load();
        document.fonts.add(x);
      }
    })();
    faces.set(name, p);
    p.catch(() => faces.delete(name));
  }
  return faces.get(name)!;
}
export const lib = () => (get().schriften ?? {}) as Record<string, LibFont>;
export const useLib = () => useStore((s) => s.schriften ?? NONE) as Record<string, LibFont>;
const NONE = {};
export async function loadLib() {
  const l = await api('schriften.liste');
  set({ schriften: l });
  return l as Record<string, LibFont>;
}
/** Eine geholte Familie zum Anzeigen bereitmachen. Mitgelieferte brauchen das nicht. */
export async function ensure(family: string) {
  const l = Object.keys(lib()).length ? lib() : await loadLib();
  const e = Object.entries(l).find(([, v]) => v.family === family);
  if (e) await face(family, () => api('schriften.datei', { id: e[0] }));
}
/** Wird eine geholte Schrift im Buch benutzt, reist sie im Projekt mit. */
export async function takeToBook(family: string) {
  if (family && Object.values(lib()).some((v) => v.family === family)) await api('schriften.nehmen', { family });
}
export const allowed = (was: 'schriften' | 'buecher') => get().prefs.netz?.[was] === true;
export const allow = (was: 'schriften' | 'buecher', on = true) => setPrefs({ netz: { ...(get().prefs.netz ?? {}), [was]: on } });

export type NewFile = { path: string; name: string; size: number; ts: number };
/** Solange ein Laden offen ist: alle zwei Sekunden nach neuen, fertigen Dateien im Download-Ordner sehen. */
export function watchDownloads(ext: string[], found: (f: NewFile[]) => void): () => void {
  if (get().prefs.downloadsAus) return () => {};
  const since = Date.now() - 1500;
  const seen = new Set<string>();
  let off = false;
  const go = async () => {
    if (off) return;
    try {
      const l = ((await api('netz.neu', { since, ext })) as NewFile[]).filter((f) => !seen.has(f.path + f.size));
      if (l.length && !off) { l.forEach((f) => seen.add(f.path + f.size)); found(l); }
    } catch { /* Ordner gerade nicht lesbar, beim nächsten Mal wieder */ }
    if (!off) setTimeout(go, 2000);
  };
  void go();
  return () => { off = true; };
}
export const fail = (e: unknown) => toast(String((e as Error)?.message ?? e), 'fehler');
