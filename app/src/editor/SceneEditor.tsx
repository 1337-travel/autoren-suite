import { count } from './protokoll';
import { baseKeymap, chainCommands, createParagraphNear, deleteSelection, exitCode, joinBackward, joinForward, liftEmptyBlock, newlineInCode, selectNodeBackward, selectNodeForward, setBlockType, splitBlock, toggleMark } from 'prosemirror-commands';
import { dropCursor } from 'prosemirror-dropcursor';
import { gapCursor } from 'prosemirror-gapcursor';
import { undoInputRule } from 'prosemirror-inputrules';
import { keymap } from 'prosemirror-keymap';
import type { Node as PM } from 'prosemirror-model';
import { liftListItem, sinkListItem, splitListItem } from 'prosemirror-schema-list';
import { EditorState, Plugin, PluginKey, TextSelection, type Command } from 'prosemirror-state';
import { goToNextCell, tableEditing } from 'prosemirror-tables';
import { Decoration, DecorationSet, EditorView, type NodeView } from 'prosemirror-view';
import { useEffect, useRef, useState } from 'react';
import { initProseMirrorDoc, redo, undo, ySyncPlugin, ySyncPluginKey, yUndoPlugin } from 'y-prosemirror';
import { mediaFile, mediaUrl, openExternal } from '../api';
import { t } from '../i18n';
import { find, get, newScene, run, set, useStore } from '../store';
import { SceneDoc } from './doc';
import { at, blocks } from './pos';
import { schema } from './schema';
import { allowed, markPass, suggest, suggesting } from './suggest';
import { rules } from './typo';

// ---------- Zugriff auf den aktiven Editor ----------
export const views = new Map<string, EditorView>();
const twins = new Set<[string, EditorView]>();
let active: { id: string; view: EditorView } | null = null;
const asubs = new Set<() => void>();
export const activeView = () => active;
const notify = () => asubs.forEach((f) => f());
/** Werkzeugleiste neu zeichnen, wenn sich Auswahl oder Editor ändern. */
export function useActive() {
  const [, f] = useState(0);
  useEffect(() => {
    const g = () => f((x) => x + 1);
    asubs.add(g);
    return () => void asubs.delete(g);
  }, []);
  return active;
}
export const exec = (c: Command) => {
  if (!active) return false;
  const r = c(active.view.state, active.view.dispatch, active.view);
  active.view.focus();
  return r;
};

// ---------- Markierungen (Codex, Stil, Suche, Vorlesen) ----------
export type Hit = { block: number; from: number; to: number; cls: string; attrs?: Record<string, string>; /** Statt einer Hervorhebung eine Marke an dieser Stelle */ marke?: string };
type Deco = Record<string, DecorationSet>;
export const decoKey = new PluginKey<Deco>('markierungen');
const deco = () =>
  new Plugin<Deco>({
    key: decoKey,
    state: {
      init: () => ({}),
      apply(tr, old) {
        const m = tr.getMeta(decoKey) as { layer: string; hits: Hit[] } | undefined;
        let o = old;
        if (tr.docChanged) o = Object.fromEntries(Object.entries(old).map(([k, s]) => [k, s.map(tr.mapping, tr.doc)]));
        if (m) {
          const b = blocks(tr.doc);
          const d = m.hits.filter((h) => b[h.block]).map((h) => (h.marke ? Decoration.widget(wortAnfang(b[h.block].node, at(b[h.block], h.from), b[h.block].pos + 1), marke(h.cls, h.marke), { side: -1, key: `${h.cls}${h.marke}`, ignoreSelection: true }) : Decoration.inline(at(b[h.block], h.from), at(b[h.block], h.to, true), { class: h.cls, ...h.attrs })));
          o = { ...o, [m.layer]: DecorationSet.create(tr.doc, d) };
        }
        return o;
      },
    },
    props: {
      decorations(s) {
        const v = Object.values(decoKey.getState(s)!);
        const d = v.length > 1 ? v.flatMap((x) => x.find()) : [];
        if (get().prefs.fokusSatz && s.selection.$from.depth) d.push(...sentence(s));
        if (get().prefs.fokusAbsatz && s.selection.$from.depth) d.push(Decoration.node(s.selection.$from.before(1), s.selection.$from.after(1), { class: 'hier' }));
        if (!d.length) return v[0] ?? null;
        return DecorationSet.create(s.doc, v.length === 1 ? [...v[0].find(), ...d] : d);
      },
    },
  });
/** Beginnt eine Seite mitten im getrennten Wort, steht die Marke davor. */
const wortAnfang = (n: PM, pos: number, start: number) => { const s = n.textBetween(0, Math.min(n.content.size, pos - start), '', '\ufffc'); return s.length === pos - start ? pos - (/[\p{L}\p{N}]*$/u.exec(s)?.[0].length ?? 0) : pos; };
const marke = (cls: string, text: string) => () => { const e = document.createElement('span'); e.className = cls; e.contentEditable = 'false'; e.setAttribute('aria-hidden', 'true'); const i = document.createElement('i'); i.dataset.seite = text; i.title = t('Hier beginnt Seite {0} im gedruckten Buch', text); e.append(i); return e; };
/** Der Satz unter der Schreibmarke, für „Nur aktuellen Satz hervorheben“. */
function sentence(s: EditorState): Decoration[] {
  const { $from } = s.selection;
  const p = $from.parent;
  if (!p.isTextblock || !p.content.size) return [];
  const txt = p.textBetween(0, p.content.size, '', '\ufffc');
  const o = $from.parentOffset;
  let from = 0;
  let to = txt.length;
  for (const m of new Intl.Segmenter(get().settings.project?.lang ?? 'de', { granularity: 'sentence' }).segment(txt)) if (m.index <= o && (o < m.index + m.segment.length || m.index + m.segment.length === txt.length)) { from = m.index; to = m.index + m.segment.length; break; }
  return [Decoration.inline($from.start() + from, $from.start() + to, { class: 'satz' })];
}
export function paint(id: string, layer: string, hits: Hit[]) {
  const v = views.get(id);
  if (v) v.dispatch(v.state.tr.setMeta(decoKey, { layer, hits }).setMeta('addToHistory', false));
}

// ---------- Knotenansichten ----------
class ImageView implements NodeView {
  dom = document.createElement('figure');
  img = document.createElement('img');
  cap = document.createElement('figcaption');
  constructor(public node: PM) {
    this.dom.append(this.img, this.cap);
    this.update(node);
  }
  update(n: PM) {
    if (n.type.name !== 'image') return false;
    if (n.attrs.src !== this.dom.dataset.sha) {
      this.dom.dataset.sha = n.attrs.src;
      mediaUrl(n.attrs.src).then((u) => { this.img.src = u; }).catch(() => { this.dom.classList.add('fehlt'); });
    }
    this.node = n;
    this.dom.toggleAttribute('data-ins', !!n.attrs.m_ins && !n.attrs.m_del);
    this.dom.toggleAttribute('data-del', !!n.attrs.m_del);
    this.img.alt = n.attrs.alt ?? '';
    this.img.style.width = `${n.attrs.width ?? 100}%`;
    this.cap.textContent = n.attrs.full && n.attrs.overlay ? `„${n.attrs.overlay}“` : n.attrs.caption ?? '';
    this.dom.dataset.art = n.attrs.spread ? t('Doppelseite') : n.attrs.full ? t('Ganze Seite') : '';
    this.dom.classList.toggle('ohne-alt', !n.attrs.alt && !n.attrs.decorative);
    return true;
  }
}

// ---------- Tastatur ----------
const N = schema.nodes;
const M = schema.marks;
const SP_NEXT: Record<string, string> = { scene: 'action', action: 'action', character: 'dialogue', paren: 'dialogue', dialogue: 'character', transition: 'scene' };
export const SP_KINDS = ['scene', 'action', 'character', 'paren', 'dialogue', 'transition'];
const spEnter: Command = (st, d) => {
  const { $from, empty } = st.selection;
  const p = $from.parent;
  if (p.type !== N.screenplay || !empty) return false;
  if (!d) return true;
  if (!p.content.size) {
    d(st.tr.setNodeMarkup($from.before(), undefined, { kind: p.attrs.kind === 'character' ? 'action' : 'character' }));
    return true;
  }
  const end = $from.parentOffset === p.content.size;
  d(st.tr.split($from.pos, 1, [{ type: N.screenplay, attrs: { kind: end ? SP_NEXT[p.attrs.kind] ?? 'action' : p.attrs.kind } }]).scrollIntoView());
  return true;
};
const spTab = (dir: number): Command => (st, d) => {
  const { $from } = st.selection;
  const p = $from.parent;
  if (p.type !== N.screenplay) return false;
  const i = SP_KINDS.indexOf(p.attrs.kind);
  d?.(st.tr.setNodeMarkup($from.before(), undefined, { kind: SP_KINDS[(i + dir + SP_KINDS.length) % SP_KINDS.length] }));
  return true;
};
const br: Command = (st, d) => {
  d?.(st.tr.replaceSelectionWith(N.hard_break.create()).scrollIntoView());
  return true;
};
/** Über Szenengrenzen hinweg mit den Pfeiltasten gehen. */
const cross = (id: string, dir: 1 | -1): Command => (st, _d, v) => {
  if (!v || !st.selection.empty || !v.endOfTextblock(dir === 1 ? 'down' : 'up')) return false;
  const $p = st.selection.$from;
  const edge = dir === 1 ? $p.after($p.depth === 0 ? 0 : 1) >= st.doc.content.size : $p.before(1) === 0;
  if (!edge) return false;
  const els = [...document.querySelectorAll<HTMLElement>('[data-scene-editor]')];
  const i = els.findIndex((e) => e.contains(v.dom));
  const n = views.get(els[i + dir]?.dataset.sceneEditor ?? '');
  if (!n || els[i + dir]?.dataset.sceneEditor === id) return false;
  n.focus();
  n.dispatch(n.state.tr.setSelection(dir === 1 ? TextSelection.atStart(n.state.doc) : TextSelection.atEnd(n.state.doc)).scrollIntoView());
  return true;
};
/** Nach einer Nachricht antwortet die andere Seite. Eine leere Nachricht beendet den Chat. */
const msgEnter: Command = (st, d) => {
  const { $from, empty } = st.selection;
  if (!empty || $from.parent.type !== N.message) return false;
  if (!$from.parent.content.size) { d?.(st.tr.setNodeMarkup($from.before(), N.paragraph)); return true; }
  if ($from.parentOffset < $from.parent.content.size) return splitBlock(st, d);
  const at = $from.after();
  // Der Name der letzten Nachricht derselben Seite gilt weiter
  const side = $from.parent.attrs.side === 'l' ? 'r' : 'l';
  let name: string | null = null;
  $from.node($from.depth - 1).forEach((n, _o, i) => { if (i < $from.index($from.depth - 1) && n.type === N.message && n.attrs.side === side) name = n.attrs.name; });
  if (d) { const tr = st.tr.insert(at, N.message.create({ side, name })); d(tr.setSelection(TextSelection.create(tr.doc, at + 1)).scrollIntoView()); }
  return true;
};
const keys = (id: string) =>
  keymap({
    'Mod-z': undo, 'Mod-y': redo, 'Mod-Shift-z': redo,
    'Mod-b': toggleMark(M.strong), 'Mod-i': toggleMark(M.em), 'Mod-u': toggleMark(M.underline), 'Mod-Shift-x': toggleMark(M.strike), 'Mod-Shift-k': toggleMark(M.smallcaps),
    'Mod-Shift-h': toggleMark(M.highlight), 'Mod-.': toggleMark(M.sup), 'Mod-,': toggleMark(M.sub),
    'Mod-Alt-0': setBlockType(N.paragraph), 'Mod-Alt-1': setBlockType(N.heading, { level: 2 }), 'Mod-Alt-2': setBlockType(N.heading, { level: 3 }), 'Mod-Alt-3': setBlockType(N.heading, { level: 4 }),
    'Mod-Enter': () => { void newScene(); return true; },
    'Shift-Enter': chainCommands(exitCode, br),
    Enter: chainCommands(spEnter, msgEnter, splitListItem(N.list_item), newlineInCode, createParagraphNear, liftEmptyBlock, splitBlock),
    Tab: chainCommands(spTab(1), goToNextCell(1), sinkListItem(N.list_item), () => true),
    'Shift-Tab': chainCommands(spTab(-1), goToNextCell(-1), liftListItem(N.list_item), () => true),
    Backspace: chainCommands(undoInputRule, deleteSelection, strikeOut(-1), joinBackward, selectNodeBackward),
    Delete: chainCommands(deleteSelection, strikeOut(1), joinForward, selectNodeForward),
    ArrowDown: cross(id, 1), ArrowUp: cross(id, -1),
    'Mod-Shift-Space': (st, d) => { d?.(st.tr.insertText('\u00A0')); return true; },
  });

/** Im Vorschlagsmodus selbst löschen: schon Gestrichenes überspringen, nichts dem Browser überlassen. */
const strikeOut = (dir: 1 | -1): Command => (st, d) => {
  if (!suggesting() || !st.selection.empty) return false;
  const { $from } = st.selection;
  if (!$from.parent.isTextblock) return false;
  const base = $from.start();
  const text: { c: string; at: number; del: boolean }[] = [];
  $from.parent.forEach((n, o) => {
    if (n.isText) for (const g of new Intl.Segmenter().segment(n.text!)) text.push({ c: g.segment, at: base + o + g.index, del: n.marks.some((m) => m.type === M.del) });
    else text.push({ c: ' '.repeat(n.nodeSize), at: base + o, del: !!n.attrs.m_del });
  });
  const l = dir === -1 ? text.filter((x) => x.at < $from.pos).reverse() : text.filter((x) => x.at >= $from.pos);
  const x = l.find((y) => !y.del);
  if (!x) return false;
  if (d) {
    const tr = st.tr.setSelection(TextSelection.create(st.doc, dir === -1 ? x.at + x.c.length : x.at)).delete(x.at, x.at + x.c.length);
    d(tr);
  }
  return true;
};

const RTL = /^(ar|he|fa|ur|yi)\b/;
const ATOMS = ['footnote', 'citation', 'xref', 'index_mark', 'image'];
/** Menü an der Überschrift eines Kastens. */
function boxMenu(v: EditorView, el: HTMLElement, e: MouseEvent) {
  const pos = v.posAtDOM(el, 0) - 1;
  const n = v.state.doc.nodeAt(pos);
  if (n?.type.name !== 'callout') return;
  const S = (a: Record<string, unknown>) => { const now = v.state.doc.nodeAt(pos); if (now?.type.name === 'callout') v.dispatch(v.state.tr.setNodeMarkup(pos, null, { ...now.attrs, ...a })); };
  void Promise.all([import('../ui/kit'), import('../views/Write')]).then(([k, w]) => k.menu(e, [
    { label: t('Überschrift ändern …'), run: () => set({ modal: { name: 'eingabe', data: { title: t('Überschrift des Kastens'), label: t('Überschrift'), value: n.attrs.title, ok: t('Übernehmen'), run: (x: string) => S({ title: x }) } } }) }, { label: t('Ohne Überschrift'), run: () => S({ title: '' }) }, null,
    ...w.BOXES.map(([art, name]) => ({ label: t(name), on: (n.attrs.art ?? '') === art, run: () => S({ art: art || null, ...(w.BOXES.some((b) => t(b[1]) === n.attrs.title) ? { title: t(name) } : {}) }) })), null,
    { label: t('Kasten auflösen'), run: () => { const now = v.state.doc.nodeAt(pos); if (now) v.dispatch(v.state.tr.replaceWith(pos, pos + now.nodeSize, now.content)); } },
  ]));
}
export const editAtom = (view: EditorView, pos: number) => window.dispatchEvent(new CustomEvent('atom', { detail: { view, pos } }));

/** Bilder einfügen: Datei aus Zwischenablage oder Ziehen. */
async function images(v: EditorView, files: File[], pos: number) {
  for (const f of files) {
    const m = await run(() => mediaFile(f));
    if (m) v.dispatch(v.state.tr.insert(Math.min(pos, v.state.doc.content.size), N.image.create({ src: m.sha })));
  }
}

export function SceneEditor({ id, autofocus }: { id: string; autofocus?: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  const [ok, setOk] = useState(false);
  const [gen, setGen] = useState(0);
  useEffect(() => { const f = (e: Event) => { if ((e as CustomEvent).detail === id) setGen((x) => x + 1); }; addEventListener('verworfen', f); return () => removeEventListener('verworfen', f); }, [id]);
  const ro = useStore((s) => s.readOnly);
  useEffect(() => {
    let dead = false;
    let view: EditorView | null = null;
    const d = SceneDoc.open(id);
    run(async () => {
      await d.ready;
      if (dead || !host.current) return;
      const frag = d.y.getXmlFragment('prosemirror');
      const { doc, mapping } = initProseMirrorDoc(frag, schema);
      const state = EditorState.create({
        doc: doc.content.size ? doc : undefined, schema,
        plugins: [ySyncPlugin(frag, { mapping }), yUndoPlugin(), rules, keys(id), keymap(baseKeymap), dropCursor({ color: 'var(--tinte)', width: 2 }), gapCursor(), tableEditing(), deco()],
      });
      view = new EditorView(host.current, {
        state,
        editable: () => !get().readOnly,
        nodeViews: { image: (n) => new ImageView(n) },
        attributes: () => ({ spellcheck: String(get().prefs.spell !== false && get().prefs.woerterbuch !== true), role: 'textbox', 'aria-multiline': 'true', ...(RTL.test(get().settings.project?.lang ?? '') ? { dir: 'rtl' } : {}), 'aria-label': `${t('Text')}: ${find(id)?.title ?? ''}` }),
        dispatchTransaction(tr) {
          const y = tr.getMeta(ySyncPluginKey);
          const local = tr.docChanged && !y && !tr.getMeta('y-sync$') && !tr.getMeta('roh');
          if (local && !allowed(tr)) return;
          if (local) count(tr);
          let t = tr;
          if (local && suggesting()) t = suggest(view!.state, tr);
          else if (local && get().pass > 0) t = markPass(tr, get().pass);
          view!.updateState(view!.state.apply(t));
          if (t.docChanged || t.selectionSet || t.storedMarksSet) notify();
          if (local || (y && tr.docChanged)) window.dispatchEvent(new CustomEvent('getippt', { detail: id }));
        },
        handleDOMEvents: {
          focus: () => {
            active = { id, view: view! };
            if (get().focus !== id) set({ focus: id });
            notify();
            return false;
          },
        },
        handleClickOn(v, _p, node, npos) {
          if (ATOMS.includes(node.type.name)) {
            editAtom(v, npos);
            return node.type.name !== 'image';
          }
          return false;
        },
        handleClick(v, _p, e) {
          const el = e.target as HTMLElement;
          // Überschrift eines Kastens: Art und Text ändern
          if (el.matches('.ProseMirror aside') && (!el.firstElementChild || e.clientY < el.firstElementChild.getBoundingClientRect().top) && !get().readOnly) { boxMenu(v, el, e); return true; }
          const k = el.closest<HTMLElement>('[data-comment]');
          if (k) { const open = !!get().comments[k.dataset.comment!]?.offen; set({ inspector: open ? 'offen' : 'kommentare', modal: null }); setTimeout(() => window.dispatchEvent(new CustomEvent(open ? 'stelle' : 'kommentar', { detail: k.dataset.comment })), 20); }
          const a = el.closest('a[href]') as HTMLAnchorElement | null;
          if (a && (e.ctrlKey || e.metaKey)) return void openExternal(a.href), true;
          return false;
        },
        handlePaste(v, e) {
          const f = [...(e.clipboardData?.files ?? [])].filter((x) => x.type.startsWith('image/'));
          if (!f.length || e.clipboardData?.getData('text/html').includes('<p')) return false;
          void images(v, f, v.state.selection.to);
          return true;
        },
        handleDrop(v, e) {
          // Zitat aus einem PDF: als eigener Block unter dem Absatz, auf den gezogen wurde
          const z = e.dataTransfer?.getData('application/x-zitat');
          if (z) {
            const { text, source } = JSON.parse(z) as { text: string; source: string };
            const $p = v.state.doc.resolve(v.posAtCoords({ left: e.clientX, top: e.clientY })?.pos ?? v.state.doc.content.size);
            const at = $p.depth ? $p.after(1) : $p.pos;
            const { blockquote, paragraph } = schema.nodes;
            v.dispatch(v.state.tr.insert(at, [blockquote.create(null, paragraph.create(null, schema.text(text))), paragraph.create(null, schema.text(source))]).scrollIntoView());
            v.focus();
            return true;
          }
          const f = [...(e.dataTransfer?.files ?? [])].filter((x) => x.type.startsWith('image/'));
          if (!f.length) return false;
          void images(v, f, v.posAtCoords({ left: e.clientX, top: e.clientY })?.pos ?? v.state.doc.content.size);
          return true;
        },
        transformPastedHTML: (h) => h.replace(/<(\/?)o:p>/g, '').replace(/ style="[^"]*mso-[^"]*"/g, ''),
        clipboardTextSerializer: (s) => s.content.textBetween(0, s.content.size, '\n\n', (n) => (n.type.name === 'hard_break' ? '\n' : '')),
      });
      views.set(id, view);
      twins.add([id, view]);
      setOk(true);
      window.dispatchEvent(new CustomEvent('bereit', { detail: id }));
      if (autofocus && !get().modal) view.focus();
    });
    return () => {
      dead = true;
      if (view) {
        for (const x of twins) if (x[1] === view) twins.delete(x);
        // Dieselbe Szene kann links und rechts offen sein
        const other = [...twins].find((x) => x[0] === id)?.[1];
        if (views.get(id) === view) other ? views.set(id, other) : views.delete(id);
        if (active?.view === view) { active = null; notify(); }
        view.destroy();
      }
      d.close();
    };
  }, [id, gen]); // eslint-disable-line
  useEffect(() => { views.get(id)?.setProps({ editable: () => !get().readOnly }); }, [ro, id]);
  return <div ref={host} className={ok ? 'szene-text' : 'szene-text laedt'} data-scene-editor={id} />;
}
