import { useEffect } from 'react';
import { api } from './api';
import { paint, views } from './editor/SceneEditor';
import { flushAll, get, buchszenen, project, put, set, useStore, type BNode } from './store';
import { komma, num, t } from './i18n';

/** Buchgrößen, die Druckereien anbieten: Kennung, Name, Breite und Höhe in mm. */
/** Überschlag, solange es noch keinen Text zum Auszählen gibt: ein Roman hat im üblichen Format rund 270 Wörter je Seite. */
export const seitenEtwa = (w: number) => t('Gedruckt sind das rund {0} Seiten im üblichen Romanformat.', num(Math.max(10, Math.round(w / 2700) * 10)));
export const SIZES: [string, string, number, number][] = [['120x190', '12 × 19 cm', 120, 190], ['125x190', '12,5 × 19 cm', 125, 190], ['127x203', '12,7 × 20,3 cm (5 × 8 Zoll)', 127, 203.2], ['135x215', '13,5 × 21,5 cm', 135, 215], ['140x216', '14 × 21,6 cm (5,5 × 8,5 Zoll)', 139.7, 215.9], ['148x210', 'A5', 148, 210], ['152x229', '15,2 × 22,9 cm (6 × 9 Zoll)', 152.4, 228.6], ['155x220', '15,5 × 22 cm', 155, 220], ['155x230', '15,5 × 23 cm', 155, 230], ['170x240', '17 × 24 cm', 170, 240], ['210x297', 'A4', 210, 297], ['216x279', 'US Letter', 215.9, 279.4]];
export const sizeOf = (l: any) => SIZES.find((s) => Math.abs(s[2] - l.width) < 0.6 && Math.abs(s[3] - l.height) < 0.6);
export type Tpl = { id: string; name: string; layout: any };
export type Vorlagen = { templates: Tpl[]; fonts: string[]; date: string; printers: Record<string, { checked: string; source: string }>; styles: [string, string][] };
let cache: Vorlagen | null = null;
export const vorlagen = async () => (cache ??= await api<Vorlagen>('layout.templates'));
export const vorlagenDa = () => cache;
export const layoutOf = (saved: any, tpl: Tpl[]) => ({ ...(tpl.find((x) => x.id === saved?.vorlage) ?? tpl[project().archetype === 'drehbuch' ? tpl.findIndex((x) => x.id === 'drehbuch') : 0]).layout, ...(saved?.eigene ?? {}) });
/** So groß wird das Buch. Fremde Größen mit einem Komma, wie man es sagt. */
export const groesseVon = (l: { width: number; height: number }) => (sizeOf(l) ? t(sizeOf(l)![1]).replace(/(\d),(\d)/g, `$1${komma()}$2`) : `${cm(l.width)} × ${cm(l.height)} cm`);
const cm = (mm: number) => String(Math.round(mm) / 10).replace('.', komma());

/** Der gesetzte Stand: Seiten des ganzen Buchs und je Szene, wo eine Buchseite beginnt ([Absatz, Zeichen, Seite]). */
export type Stand = { zeile: number; seiten: number; woerter: number; zeichen: number; norm: number; breite: number; hoehe: number; max: number; ms: number; text: number; starts: Record<string, [number, number, number][]>; von: Record<string, [number, number]>; key: string; chars: number };
const sum = (l: BNode[]) => l.reduce((a, n) => a + n.chars, 0);
export async function setzen(l: any): Promise<Stand> {
  const list = buchszenen(get().binder);
  const r = await api('layout.stand', { layout: l, stellen: true });
  const von: Stand['von'] = {};
  let cur = 0;
  let first = 0;
  for (const n of list) {
    const s: [number, number, number][] = r.starts[n.id] ?? [];
    if (!s.length && !cur) continue;
    const from = s[0] && s[0][0] === 0 && s[0][1] === 0 ? s[0][2] : cur || s[0]?.[2] || 0;
    cur = s.at(-1)?.[2] ?? cur;
    first ||= from;
    von[n.id] = [from, Math.max(from, cur)];
  }
  return { ...r, von, text: Math.max(1, r.letzte - first + 1), key: '', chars: sum(list) };
}
/** Marken am Rand: Hier beginnt im gedruckten Buch eine neue Seite. */
export function marken(ids: string[] = [...views.keys()]) {
  const st = get().stand;
  const on = get().prefs.buchseiten !== false && st;
  for (const id of ids) paint(id, 'buchseite', on ? ((st as Stand).starts[id] ?? []).map(([block, from, page]) => ({ block, from, to: from, cls: 'buchseite', marke: String(page) })) : []);
}
addEventListener('bereit', (e) => setTimeout(() => marken([(e as CustomEvent).detail]), 80));

/** Setzt das Buch im Hintergrund, sobald kurz nichts getippt wurde. */
export function useBuchseiten() {
  const path = useStore((s) => s.path);
  const chars = useStore((s) => sum(buchszenen(s.binder)));
  const saved = useStore((s) => s.settings.layout);
  const show = useStore((s) => s.prefs.buchseiten);
  const st = useStore((s) => s.stand);
  useEffect(() => { set({ stand: undefined }); }, [path]);
  const key = JSON.stringify([path, saved?.vorlage, saved?.eigene, project().archetype]);
  useEffect(() => {
    if (!path || !chars) return;
    const old = get().stand;
    if (old && old.key === key && old.chars === chars) return;
    // Lange Bücher brauchen ein paar Sekunden: Dann seltener, damit das Schreiben nie darunter leidet
    const wait = !old ? 1200 : old.key !== key ? 300 : Math.min(60_000, 4000 + old.ms * 6);
    let off = false;
    const h = setTimeout(() => void (async () => {
      const v = await vorlagen();
      await flushAll();
      if (off || get().path !== path) return;
      const x = await setzen(layoutOf(get().settings.layout, v.templates));
      if (off || get().path !== path) return;
      set({ stand: { ...x, key } });
      marken();
      const l = get().settings.layout ?? {};
      if (!get().readOnly && !get().role && (l.seiten !== x.seiten || l.woerter !== x.woerter)) await put('settings', 'layout', { seiten: x.seiten, woerter: x.woerter, ...(x.max ? { max: x.max } : {}) });
    })().catch((e) => console.warn('Buchseiten:', e)), wait);
    return () => { off = true; clearTimeout(h); };
  }, [key, chars, path]); // eslint-disable-line
  useEffect(() => marken(), [show, st]);
}
/** Seiten für ein Stück Text, aus dem gesetzten Buch abgeleitet. */
export const anteil = (st: Stand, chars: number) => (chars / Math.max(1, st.chars)) * st.text;
