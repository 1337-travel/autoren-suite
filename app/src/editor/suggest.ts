import type { Node as PM, Mark } from 'prosemirror-model';
import { TextSelection, type EditorState, type Transaction } from 'prosemirror-state';
import { AddMarkStep, RemoveMarkStep, ReplaceStep, Mapping } from 'prosemirror-transform';
import { schema } from './schema';
import { get, project, toast } from '../store';
import { t } from '../i18n';

/** Schlägt dieses Gerät gerade vor, statt zu ändern? Im Lektorat immer. */
export const suggesting = () => get().suggest || get().role === 'lektorat';
let told = 0;
/** Darf diese Bearbeitung in der eigenen Rolle sein? */
export function allowed(tr: Transaction): boolean {
  const r = get().role;
  if (r !== 'lektorat' && r !== 'kommentar') return true;
  const mark = (s: unknown) => (s instanceof AddMarkStep || s instanceof RemoveMarkStep) && (r === 'lektorat' || s.mark.type === schema.marks.comment);
  const ok = tr.steps.every((s) => mark(s) || (r === 'lektorat' && s instanceof ReplaceStep));
  if (!ok && Date.now() - told > 4000) {
    told = Date.now();
    toast(r === 'kommentar' ? t('Du kannst hier lesen und kommentieren. Markiere dazu eine Stelle und drücke Strg+Alt+K.') : t('Absatzarten und Listen ändert nur die Autorin oder der Autor. Schreib dazu einen Kommentar.'));
  }
  return ok;
}
/** Auszeichnungen vorschlagen: merkt sich, wie die Stelle vorher aussah. */
function suggestMarks(state: EditorState, tr: Transaction): Transaction {
  const id = newId();
  for (const s of tr.steps) {
    const { from, to, mark } = s as AddMarkStep;
    if (['comment', 'ins', 'del', 'fmt', 'revision'].includes(mark.type.name)) continue;
    tr.doc.nodesBetween(from, to, (n, p) => {
      if (!n.isInline || n.marks.some((m) => m.type === schema.marks.fmt || (m.type === schema.marks.ins && m.attrs.author === author()))) return;
      const [a, e] = [Math.max(p, from), Math.min(p + n.nodeSize, to)];
      const old = (state.doc.nodeAt(a)?.marks ?? []).filter((m) => !['ins', 'del', 'fmt', 'comment', 'link', 'revision', 'lang'].includes(m.type.name)).map((m) => ({ type: m.type.name, ...(Object.keys(m.attrs).length ? { attrs: m.attrs } : {}) }));
      tr.addMark(a, e, schema.marks.fmt.create({ id, author: author(), date: stamp(), old }));
    });
  }
  return tr;
}
export const author = () => get().person || get().prefs.author || project().author || 'Autor';
const stamp = () => new Date().toISOString().slice(0, 19) + 'Z';
export const newId = () => crypto.randomUUID();

/** Kennung der vorigen Einfügung weiterführen, solange zusammenhängend getippt wird. */
function insMark(doc: PM, pos: number): Mark {
  const b = doc.resolve(pos).nodeBefore?.marks.find((m) => m.type === schema.marks.ins && m.attrs.author === author());
  return b ?? schema.marks.ins.create({ id: newId(), author: author(), date: stamp() });
}
/** Aus einer normalen Bearbeitung eine vorgeschlagene machen. */
export function suggest(state: EditorState, tr: Transaction): Transaction {
  if (tr.docChanged && tr.steps.every((s) => s instanceof AddMarkStep || s instanceof RemoveMarkStep)) return suggestMarks(state, tr);
  if (!tr.docChanged || !tr.steps.every((s) => s instanceof ReplaceStep)) return tr;
  const out = state.tr;
  const back = new Mapping();
  let sel: number | null = null;
  tr.steps.forEach((s, i) => {
    const st = s as ReplaceStep;
    // Position im Ausgangsdokument, dann im neuen
    const inv = new Mapping(tr.mapping.maps.slice(0, i)).invert();
    let from = out.mapping.map(inv.map(st.from, 1), 1);
    let to = out.mapping.map(inv.map(st.to, -1), -1);
    if (to < from) to = from;
    const backspace = state.selection.empty && tr.before.eq(state.doc) && (tr.selectionSet || state.selection.from >= inv.map(st.to, -1)) && !(state.selection.from <= inv.map(st.from, 1));
    if (to > from) {
      const id = newId();
      const own: [number, number][] = [];
      const attrs: [number, any][] = [];
      const leafs: [number, any][] = [];
      out.doc.nodesBetween(from, to, (n, p) => {
        if (n.isLeaf && !n.isText) {
          if (n.attrs.m_ins?.author === author()) own.push([p, p + n.nodeSize]);
          else if (!n.attrs.m_del && 'm_del' in n.attrs) leafs.push([p, { m_del: { id, author: author(), date: stamp() } }]);
          return false;
        }
        if (n.isInline) {
          const a = Math.max(p, from);
          const e = Math.min(p + n.nodeSize, to);
          if (n.marks.some((m) => m.type === schema.marks.ins && m.attrs.author === author())) own.push([a, e]);
          else if (!n.marks.some((m) => m.type === schema.marks.del)) out.addMark(a, e, schema.marks.del.create({ id, author: author(), date: stamp() }));
          return false;
        }
        const end = p + n.nodeSize;
        if (n.isTextblock && end <= to && end > from && 'mark_del' in n.attrs) attrs.push([p, { ...n.attrs, mark_del: { id, author: author(), date: stamp() } }]);
        return true;
      });
      for (const [p, a] of attrs) out.setNodeMarkup(p, undefined, a);
      for (const [p, a] of leafs) for (const [k, v] of Object.entries(a)) out.setNodeAttribute(p, k, v);
      const at0 = out.steps.length;
      for (const [a, e] of own.reverse()) out.delete(a, e);
      to = new Mapping(out.mapping.maps.slice(at0)).map(to);
      from = Math.min(from, to);
      sel = backspace || st.slice.size ? from : to;
    }
    if (st.slice.size) {
      const n = out.steps.length;
      const m = insMark(out.doc, to);
      const tail = out.doc.resolve(to).parent;
      out.replace(to, to, st.slice);
      const end = new Mapping(out.mapping.maps.slice(n)).map(to, 1);
      const blocks: [number, any][] = [];
      const fresh: number[] = [];
      out.doc.nodesBetween(to, end, (x, p) => {
        if (x.isLeaf && !x.isText) { if ('m_ins' in x.attrs) fresh.push(p); }
        else if (x.isInline) out.addMark(Math.max(p, to), Math.min(p + x.nodeSize, end), m).removeMark(Math.max(p, to), Math.min(p + x.nodeSize, end), schema.marks.del);
        else if (x.isTextblock && p + x.nodeSize <= end && 'mark_ins' in x.attrs) blocks.push([p, { ...x.attrs, mark_ins: { ...m.attrs }, mark_del: null, fmt_change: null }]);
        return true;
      });
      for (const [p, a] of blocks) out.setNodeMarkup(p, undefined, a);
      for (const p of fresh) { out.setNodeAttribute(p, 'm_ins', { ...m.attrs }); out.setNodeAttribute(p, 'm_del', null); }
      // Der letzte Teil behält die ursprüngliche Absatzmarke, auch wenn das Eingefügte eigene Absätze mitbringt
      const $e = out.doc.resolve(end);
      if (blocks.length && tail.isTextblock && $e.parent.isTextblock) out.setNodeMarkup($e.before(), tail.type, tail.attrs);
      sel = end;
    }
    back.appendMap(s.getMap());
  });
  if (sel !== null) out.setSelection(TextSelection.near(out.doc.resolve(Math.min(sel, out.doc.content.size)), -1));
  out.setStoredMarks(tr.storedMarks);
  return out.scrollIntoView();
}
/** Beginn des laufenden Durchgangs. Alles daraus trägt dieselbe Zeit, damit der Text nicht in Schnipsel zerfällt. */
const begun = new Map<number, number>();
export const beginPass = (level: number) => void begun.set(level, Date.now());
/** Überarbeitungsdurchgang: Neues bekommt die Farbe des Durchgangs. */
export function markPass(tr: Transaction, level: number): Transaction {
  const R: [number, number][] = [];
  tr.steps.forEach((s, i) => {
    if (!(s instanceof ReplaceStep) || !s.slice.size) return;
    const m = new Mapping(tr.mapping.maps.slice(i + 1));
    s.getMap().forEach((_a, _b, x, y) => R.push([m.map(x), m.map(y)]));
  });
  if (!begun.has(level)) beginPass(level);
  for (const [a, b] of R) if (b > a) tr.addMark(a, b, schema.marks.revision.create({ level, at: begun.get(level) }));
  return tr;
}
