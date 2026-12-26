import { api } from '../api';
import { t } from '../i18n';
import { get, project, put, run, setPrefs, toast } from '../store';
import { menu } from '../ui/kit';
import { at, blocks, blockText } from './pos';
import { paint, views } from './SceneEditor';

/** Rechtschreibung mit eigenem Wörterbuch: prüft nur geänderte Absätze, das Wort unter der Schreibmarke bleibt in Ruhe. */
const known = new Map<string, Map<string, [number, number][]>>();
const timers = new Map<string, number>();
export const spelling = () => get().prefs.woerterbuch === true && get().prefs.spell !== false;
const lang = () => String(project().lang ?? 'de');
const NO = ['code_block'];

async function check(id: string) {
  const v = views.get(id);
  if (!v || !get().path) return;
  if (!spelling()) return paint(id, 'schreibung', []);
  const b = blocks(v.state.doc);
  const texts = b.map((x) => (NO.includes(x.node.type.name) ? '' : blockText(x.node)));
  const old = known.get(id) ?? new Map();
  const need = [...new Set(texts.filter((x) => x && !old.has(x)))];
  const now = new Map<string, [number, number][]>();
  if (need.length) {
    let r: any;
    try { r = await api('spell.check', { lang: lang(), blocks: need }); } catch { return; }
    if (r.missing) return;
    need.forEach((x, i) => now.set(x, r.hits[i]));
  }
  if (views.get(id) !== v) return;
  for (const x of texts) if (old.has(x)) now.set(x, old.get(x)!);
  known.set(id, now);
  const cur = blocks(v.state.doc);
  // Wurde währenddessen weitergetippt, bleiben die alten Markierungen stehen, bis die nächste Prüfung durch ist
  if (cur.some((x) => !NO.includes(x.node.type.name) && blockText(x.node) && !now.has(blockText(x.node)))) return later(id, 300);
  const caret = v.hasFocus() && v.state.selection.empty ? v.state.selection.from : -1;
  const hits = cur.flatMap((x, block) => (now.get(blockText(x.node)) ?? []).filter(([, to]) => at(x, to, true) !== caret).map(([from, to]) => ({ block, from, to, cls: 'schreibfehler' })));
  paint(id, 'schreibung', hits);
}
const later = (id: string, ms: number) => {
  clearTimeout(timers.get(id));
  timers.set(id, window.setTimeout(() => { timers.delete(id); void check(id); }, ms));
};
addEventListener('bereit', (e) => later((e as CustomEvent).detail, 120));
addEventListener('getippt', (e) => later((e as CustomEvent).detail, 600));
/** Wörterbuch bei Bedarf laden und die Prüfung einschalten. */
export async function spellOn(): Promise<boolean> {
  const l = lang();
  const st = await run(() => api('spell.status', { lang: l }));
  if (!st || (!st.ready && !(await run(() => api('spell.load', { lang: l }))))) return false;
  await setPrefs({ spell: true, woerterbuch: true });
  views.forEach((v) => v.dom.setAttribute('spellcheck', 'false'));
  respell();
  return true;
}
export const respell = () => { known.clear(); views.forEach((_v, id) => later(id, 0)); };

addEventListener('contextmenu', async (e) => {
  const el = (e.target as HTMLElement).closest?.<HTMLElement>('.schreibfehler');
  const id = el?.closest<HTMLElement>('[data-scene-editor]')?.dataset.sceneEditor;
  const v = id && views.get(id);
  if (!el || !v) return;
  e.preventDefault();
  const from = v.posAtDOM(el, 0);
  const word = el.textContent ?? '';
  const to = from + word.length;
  const l = (await run(() => api<string[]>('spell.suggest', { word, lang: lang() }))) ?? [];
  const r = el.getBoundingClientRect();
  menu({ clientX: r.left, clientY: r.bottom + 4 }, [
    ...(l.length ? l.map((w) => ({ label: w, run: () => { if (v.state.doc.textBetween(from, to) === word) { v.dispatch(v.state.tr.insertText(w, from, to)); v.focus(); } } })) : [{ label: t('Kein Vorschlag'), off: true, run: () => {} }]), null,
    { label: t('„{0}“ immer kennen', word), run: () => run(async () => { await api('spell.learn', { word }); respell(); toast(t('Ins eigene Wörterbuch aufgenommen')); }) },
    { label: t('„{0}“ nur in diesem Buch kennen', word), run: () => run(async () => { const w = get().settings.woerter?.list ?? []; await put('settings', 'woerter', { list: [...new Set([...w, word])] }); respell(); }) },
  ]);
});
