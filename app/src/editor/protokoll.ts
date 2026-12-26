import type { Transaction } from 'prosemirror-state';
import { api } from '../api';
import { flushers, get } from '../store';
/** Zählt für das Schreibprotokoll mit, was getippt, eingefügt und gelöscht wird. Nur Zahlen, nie Text. */
let n = { typed: 0, pasted: 0, deleted: 0, dictated: 0, seconds: 0, big: [] as number[] };
let last = 0;
let h: number | undefined;
let from = '';
async function flush() {
  clearTimeout(h);
  h = undefined;
  const x = n;
  if (!x.typed && !x.pasted && !x.deleted && !x.dictated) return;
  n = { typed: 0, pasted: 0, deleted: 0, dictated: 0, seconds: 0, big: [] };
  if (get().path !== from) return;
  await api('log.add', { ...x, seconds: Math.round(x.seconds) }).catch(() => {});
}
flushers.add(flush);
export function count(tr: Transaction) {
  if (get().prefs.protokoll === false || !tr.docChanged) return;
  let add = 0;
  let del = 0;
  tr.steps.forEach((s, i) => {
    const doc = tr.docs[i];
    s.getMap().forEach((a, b, c, d) => { del += doc.textBetween(a, b, '\n').length; add += (tr.docs[i + 1] ?? tr.doc).textBetween(c, d, '\n').length; });
  });
  const how = tr.getMeta('uiEvent');
  // Autokorrektur und Vorschläge ersetzen wenige Zeichen, alles Längere kam nicht über die Tasten
  if (tr.getMeta('diktat')) n.dictated += add;
  else if (how === 'paste' || how === 'drop' || add - del > 60) { n.pasted += add; if (add >= 200) n.big.push(add); } else n.typed += Math.max(0, add - del) || (add && add <= 2 ? add : 0);
  if (del > add) n.deleted += del - add;
  const now = Date.now();
  if (now - last < 60_000) n.seconds += (now - last) / 1000;
  last = now;
  from = get().path ?? '';
  h ??= window.setTimeout(() => void flush(), 20_000);
}
