import { api } from '../api';
import { t } from '../i18n';
import { te } from '../meldungen';
import { get, project, run, set, setPrefs, toast } from '../store';
import { menu } from '../ui/kit';
import { at, blocks, blockText } from './pos';
import { paint, views } from './SceneEditor';

/** Grammatik und Zeichensetzung beim Schreiben, absatzweise und ohne Internet. Der Absatz, an dem gerade getippt wird, kommt erst nach einer Pause dran. */
export type Fault = [from: number, to: number, msg: string, rep: string[], rule: string];
const known = new Map<string, Map<string, Fault[]>>();
const timers = new Map<string, number>();
const lang = () => String(project().lang ?? 'de');
export const grammarOn = () => get().prefs.grammatik !== false && /^(de|en)/.test(lang());
const off = () => (get().prefs.grammatikAus ?? []) as string[];

/** Absätze prüfen. Leere Liste, wenn es für die Sprache keine Prüfung gibt. */
export const faults = (texts: string[]) => api<{ hits?: Fault[][] }>('grammar.check', { lang: lang(), blocks: texts, off: off() }).then((r) => r.hits ?? []);

async function check(id: string) {
  const v = views.get(id);
  if (!v || !get().path) return;
  if (!grammarOn()) return paint(id, 'grammatik', []);
  const texts = blocks(v.state.doc).map((x) => (x.node.type.name === 'code_block' ? '' : blockText(x.node)));
  const old = known.get(id) ?? new Map<string, Fault[]>();
  const need = [...new Set(texts.filter((x) => x && !old.has(x)))];
  const now = new Map<string, Fault[]>();
  if (need.length) {
    let r: Fault[][];
    try { r = await faults(need); } catch { return; }
    need.forEach((x, i) => now.set(x, r[i] ?? []));
  }
  if (views.get(id) !== v) return;
  for (const x of texts) if (old.has(x)) now.set(x, old.get(x)!);
  known.set(id, now);
  const cur = blocks(v.state.doc);
  if (cur.some((x) => x.node.type.name !== 'code_block' && blockText(x.node) && !now.has(blockText(x.node)))) return later(id, 600);
  const caret = v.hasFocus() && v.state.selection.empty ? v.state.selection.from : -1;
  paint(id, 'grammatik', cur.flatMap((x, block) => (now.get(blockText(x.node)) ?? []).filter(([, to]) => at(x, to, true) !== caret).map(([from, to, msg, rep, rule]) => ({ block, from, to, cls: 'grammatik', attrs: { 'data-fehler': JSON.stringify([msg, rep, rule]) } }))));
}
const later = (id: string, ms: number) => {
  clearTimeout(timers.get(id));
  timers.set(id, window.setTimeout(() => { timers.delete(id); void check(id); }, ms));
};
addEventListener('bereit', (e) => later((e as CustomEvent).detail, 500));
addEventListener('getippt', (e) => later((e as CustomEvent).detail, 1100));
export const regrammar = () => { known.clear(); views.forEach((_v, id) => later(id, 0)); };
export async function ruleOff(rule: string) {
  await setPrefs({ grammatikAus: [...new Set([...off(), rule])] });
  regrammar();
  toast(t('Diese Regel meldet sich nicht mehr'), 'ok', { label: t('Rückgängig'), run: () => void setPrefs({ grammatikAus: off().filter((x) => x !== rule) }).then(regrammar) });
}
/** So liest man den Vorschlag: führendes Komma und Leerraum werden sichtbar. */
export const shown = (rep: string, old: string) => (rep.trim() ? `${/^\s*,/.test(rep) && !/^\s*,/.test(old) ? '…' : ''}${rep.trim()}` : t('„{0}“ streichen', old.trim()));

addEventListener('contextmenu', (e) => {
  const el = (e.target as HTMLElement).closest?.<HTMLElement>('.grammatik');
  const id = el?.closest<HTMLElement>('[data-scene-editor]')?.dataset.sceneEditor;
  const v = id && views.get(id);
  if (!el || !v || (e.target as HTMLElement).closest('.schreibfehler')) return;
  e.preventDefault();
  const [msg, rep, rule] = JSON.parse(el.dataset.fehler!) as [string, string[], string];
  // Die Stelle kann durch andere Auszeichnungen in mehrere Stücke zerfallen
  const all = [...v.dom.querySelectorAll<HTMLElement>('.grammatik')].filter((x) => x.dataset.fehler === el.dataset.fehler && x.parentElement?.closest('p,h1,h2,h3,h4,h5,h6,li,div') === el.parentElement?.closest('p,h1,h2,h3,h4,h5,h6,li,div'));
  const i = all.indexOf(el);
  let a = i;
  let b = i;
  while (a > 0 && v.posAtDOM(all[a - 1], all[a - 1].childNodes.length) === v.posAtDOM(all[a], 0)) a--;
  while (b < all.length - 1 && v.posAtDOM(all[b], all[b].childNodes.length) === v.posAtDOM(all[b + 1], 0)) b++;
  const from = v.posAtDOM(all[a], 0);
  const to = v.posAtDOM(all[b], all[b].childNodes.length);
  const old = v.state.doc.textBetween(from, to);
  const r = el.getBoundingClientRect();
  menu({ clientX: r.left, clientY: r.bottom + 4 }, [
    { label: te(msg), off: true, run: () => {} }, null,
    ...(rep.length ? rep.map((w) => ({ label: shown(w, old), run: () => { if (v.state.doc.textBetween(from, to) === old) { v.dispatch(w ? v.state.tr.insertText(w, from, to) : v.state.tr.delete(from, to)); v.focus(); } } })) : [{ label: t('Kein Vorschlag'), off: true, run: () => {} }]), null,
    { label: t('Diese Regel nicht mehr melden'), run: () => void run(() => ruleOff(rule)) },
    { label: t('Ganzes Buch prüfen'), run: () => set({ view: 'pruefen' }) },
  ]);
});
