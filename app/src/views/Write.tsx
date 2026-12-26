import { AlignCenter, AlignRight, ArrowLeft, Bold, Columns2, Columns3, Eraser, Eye, Focus, Highlighter, Italic, ListChecks, MessageSquarePlus, Mic, Palette as PaletteI, Pause, Pilcrow, Pin, Play, Plus, Redo2, Rows2, Split, Square, Strikethrough, Subscript, Superscript, Type, Underline, Undo2, X } from 'lucide-react';
import { setBlockType, toggleMark, wrapIn, lift } from 'prosemirror-commands';
import { wrapInList } from 'prosemirror-schema-list';
import { TextSelection, type EditorState } from 'prosemirror-state';
import { addColumnAfter, addRowAfter, deleteColumn, deleteRow, deleteTable, isInTable, mergeCells, splitCell, toggleHeaderRow } from 'prosemirror-tables';
import { lazy, memo, Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { redo, undo } from 'y-prosemirror';
import { api, mediaFile } from '../api';
import { editAtom, exec, paint, SceneEditor, SP_KINDS, useActive, views } from '../editor/SceneEditor';
import { at, blocks } from '../editor/pos';
import { schema } from '../editor/schema';
import { relook, VIEWS_ON } from '../editor/layers';
import { author, beginPass, newId } from '../editor/suggest';
import { passNames } from '../editor/passes';
import * as tts from '../editor/tts';
import '../editor/layers';
import '../editor/grammar';
import { spellOn } from '../editor/spell';
import { getLang, num, t } from '../i18n';
import { openDesk, useDeskTheme, useSheet } from '../papier';
import { act, create, find, get, guest, manuscript, parentOf, patch, put, reloadScenes, run, scenes, set, setPrefs, sumWords, toast, useStore, walk, type BNode, placeOf } from '../store';
import { Edit, IB, menuAt, Sel, type Item } from '../ui/kit';
import { colorOf } from '../ui/Binder';
import { KIND, Pic } from './Codex';

const N = schema.nodes;
const M = schema.marks;
/** Kästen für Sachbücher: Aussehen und Vorgabe für die Überschrift. */
export const BOXES: [string, string][] = [['', 'Merke'], ['tipp', 'Tipp'], ['achtung', 'Achtung'], ['beispiel', 'Beispiel'], ['uebung', 'Übung'], ['fazit', 'Das Wichtigste']];
const has = (s: EditorState | undefined, m: any) => !!s && (s.storedMarks ? !!m.isInSet(s.storedMarks) : s.selection.empty ? !!m.isInSet(s.selection.$from.marks()) : s.doc.rangeHasMark(s.selection.from, s.selection.to, m));
export const SP_NAME: Record<string, string> = { scene: 'Szenenüberschrift', action: 'Handlung und Beschreibung', character: 'Figur', paren: 'Regieanweisung', dialogue: 'Dialog', transition: 'Übergang' };

export function addComment() {
  const a = views.get(get().focus ?? '');
  if (!a || a.state.selection.empty) return void run(async () => { throw new Error(t('Markiere zuerst die Stelle, die du kommentieren willst.')); });
  const id = newId();
  const { from, to } = a.state.selection;
  a.dispatch(a.state.tr.addMark(from, to, M.comment.create({ id })).setMeta('roh', true));
  void put('comments', id, { author: author() || t('Ich'), date: new Date().toISOString(), text: '', scene: get().focus });
  set({ inspector: 'kommentare' });
  a.dom.blur();
  setTimeout(() => dispatchEvent(new CustomEvent('kommentar', { detail: id })), 20);
}
function insertAtom(type: any, attrs: any = {}) {
  const a = views.get(get().focus ?? '');
  if (!a) return;
  const pos = a.state.selection.to;
  a.dispatch(a.state.tr.insert(pos, type.create(attrs)));
  if (type.isInline) editAtom(a, pos);
}
const insertBlock = (nodes: any[]) => exec((st, d) => {
  const p = st.selection.$to;
  const at = p.depth ? p.after(1) : p.pos;
  const tr = st.tr.insert(at, nodes);
  d?.(tr.setSelection(TextSelection.near(tr.doc.resolve(at + 1))).scrollIntoView());
  return true;
});
const pickImage = () => {
  const i = document.createElement('input');
  i.type = 'file';
  i.accept = 'image/png,image/jpeg,image/gif,image/webp';
  i.onchange = async () => {
    const m = i.files?.[0] && (await run(() => mediaFile(i.files![0])));
    if (m) insertBlock([N.image.create({ src: m.sha })]);
  };
  i.click();
};
const newTable = () => {
  const row = (type: any) => N.table_row.create(null, [0, 1, 2].map(() => type.create(null, N.paragraph.create())));
  insertBlock([N.table.create(null, [row(N.table_header), row(N.table_cell), row(N.table_cell)]), N.paragraph.create()]);
};

const newParallel = () => {
  const row = () => N.table_row.create(null, [0, 1].map(() => N.table_cell.create(null, N.paragraph.create())));
  insertBlock([N.table.create({ parallel: true }, [row(), row(), row()]), N.paragraph.create()]);
};
/** Wer schreibt die Nachricht? Der Name steht über der Sprechblase. */
function MessageName() {
  const a = useActive();
  const $p = a?.view.state.selection.$from;
  const n = $p?.parent;
  const [v, setV] = useState('');
  const pos = $p && $p.depth ? $p.before() : -1;
  useEffect(() => { setV(n?.attrs.name ?? ''); }, [n?.attrs.name, pos]);
  const save = () => { if (a && n && v !== (n.attrs.name ?? '') && a.view.state.doc.nodeAt(pos)?.type === N.message) a.view.dispatch(a.view.state.tr.setNodeMarkup(pos, undefined, { ...n.attrs, name: v.trim() || null })); };
  return <input value={v} placeholder={t('Name')} aria-label={t('Name über der Nachricht')} style={{ width: 104 }} onChange={(e) => setV(e.target.value)} onBlur={save} onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); a?.view.focus(); } }} />;
}

function splitScene() {
  const a = views.get(get().focus ?? '');
  if (!a) return;
  const b = a.state.selection.$from.index(0);
  if (!b) return void run(async () => { throw new Error(t('Setze den Cursor in den Absatz, mit dem die neue Szene beginnen soll.')); });
  const id = get().focus!;
  void act('scene.split', { id, block: b, title: t('Neue Szene') }).then((n) => { if (n) set({ sel: get().sel.length > 1 ? [...get().sel, n as string] : [n as string], focus: n as string }); });
}

function Toolbar() {
  const a = useActive();
  const st = a?.view.state;
  const pass = useStore((s) => s.pass);
  const sug = useStore((s) => s.suggest);
  const role = useStore((s) => s.role);
  const prefs = useStore((s) => s.prefs);
  const split = useStore((s) => s.prefs.geteilt);
  const talk = tts.useTts();
  const p = st?.selection.$from.parent;
  const kind = !p ? 'paragraph' : p.type === N.heading ? `h${p.attrs.level}` : p.type === N.screenplay ? `sp-${p.attrs.kind}` : p.type === N.message ? `msg-${p.attrs.side}` : p.type.name;
  const script = get().settings.project?.archetype === 'drehbuch' || kind.startsWith('sp-');
  const setKind = (k: string) => {
    if (k.startsWith('h')) exec(setBlockType(N.heading, { level: +k[1] }));
    else if (k.startsWith('sp-')) exec(setBlockType(N.screenplay, { kind: k.slice(3) }));
    else if (k.startsWith('msg-')) exec(setBlockType(N.message, { side: k[4], name: p?.type === N.message && p.attrs.side === k[4] ? p.attrs.name : null }));
    else exec(setBlockType(N[k]));
  };
  const align = (v: string) => exec((s, d) => {
    const { $from, from, to } = s.selection;
    const cur = $from.parent.attrs.align;
    const tr = s.tr;
    s.doc.nodesBetween(from, to, (n, pos) => { if (n.isTextblock && 'align' in n.attrs) tr.setNodeMarkup(pos, undefined, { ...n.attrs, align: cur === v ? null : v }); });
    d?.(tr);
    return true;
  });
  const mk = (m: any, title: string, icon: any, keys = '') => <IB title={title + (keys ? ` (${keys})` : '')} on={has(st, m)} disabled={!a} onClick={() => exec(toggleMark(m))}>{icon}</IB>;
  const insert: Item[] = [
    { label: t('Fußnote'), run: () => insertAtom(N.footnote) }, { label: t('Endnote'), run: () => insertAtom(N.footnote, { kind: 'end' }) },
    { label: t('Beleg (Quelle)'), run: () => insertAtom(N.citation) }, { label: t('Registereintrag'), run: () => insertAtom(N.index_mark, { term: st && !st.selection.empty ? st.doc.textBetween(st.selection.from, st.selection.to) : '' }) }, { label: t('Querverweis'), run: () => insertAtom(N.xref) }, null,
    { label: t('Bild …'), run: pickImage }, { label: t('Tabelle'), run: newTable }, { label: t('Zwei Sprachen nebeneinander'), run: newParallel }, { label: t('Chatnachrichten'), run: () => insertBlock([N.message.create({ side: 'l' }), N.message.create({ side: 'r' }), N.paragraph.create()]) }, null,
    { label: t('Szenentrenner'), keys: '***', run: () => insertBlock([N.scene_break.create(), N.paragraph.create()]) }, { label: t('Seitenumbruch'), run: () => insertBlock([N.page_break.create(), N.paragraph.create()]) }, null,
    { label: t('Zitatblock'), keys: '>', run: () => exec(wrapIn(N.blockquote)) }, ...BOXES.map(([k, n]) => ({ label: `${t('Kasten')}: ${t(n)}`, run: () => exec(wrapIn(N.callout, { title: t(n), art: k || null })) })),
    { label: t('Aufzählung'), keys: '-', run: () => exec(wrapInList(N.bullet_list)) }, { label: t('Nummerierte Liste'), keys: '1.', run: () => exec(wrapInList(N.ordered_list)) },
    { label: t('Einrückung aufheben'), run: () => exec(lift) },
  ];
  const table: Item[] = [
    { label: t('Zeile darunter'), run: () => exec(addRowAfter) }, { label: t('Spalte rechts'), run: () => exec(addColumnAfter) }, { label: t('Zeile löschen'), run: () => exec(deleteRow) }, { label: t('Spalte löschen'), run: () => exec(deleteColumn) },
    { label: t('Zellen verbinden'), run: () => exec(mergeCells) }, { label: t('Zelle teilen'), run: () => exec(splitCell) }, { label: t('Kopfzeile an/aus'), run: () => exec(toggleHeaderRow) }, { label: t('Tabelle löschen'), run: () => exec(deleteTable) },
  ];
  const format: Item[] = [
    { label: t('Durchgestrichen'), keys: 'Strg+Umschalt+X', icon: <Strikethrough size={15} />, run: () => exec(toggleMark(M.strike)), on: has(st, M.strike) },
    { label: t('Kapitälchen'), keys: 'Strg+Umschalt+K', icon: <Type size={15} />, run: () => exec(toggleMark(M.smallcaps)), on: has(st, M.smallcaps) },
    { label: t('Hochgestellt'), keys: 'Strg+.', icon: <Superscript size={15} />, run: () => exec(toggleMark(M.sup)), on: has(st, M.sup) }, { label: t('Tiefgestellt'), keys: 'Strg+,', icon: <Subscript size={15} />, run: () => exec(toggleMark(M.sub)), on: has(st, M.sub) },
    { label: t('Hervorheben'), keys: 'Strg+Umschalt+H', icon: <Highlighter size={15} />, run: () => exec(toggleMark(M.highlight)), on: has(st, M.highlight) }, null,
    { label: t('Zentriert'), icon: <AlignCenter size={15} />, run: () => align('center'), on: p?.attrs.align === 'center' }, { label: t('Rechtsbündig'), icon: <AlignRight size={15} />, run: () => align('right'), on: p?.attrs.align === 'right' }, null,
    ...['en', 'fr', 'es', 'it', 'la', 'ar', 'he', 'tr', 'ru', 'pl', 'de'].map((l) => ({ label: `${t('Sprache')}: ${new Intl.DisplayNames([get().prefs.lang ?? 'de'], { type: 'language' }).of(l)}`, run: () => exec(toggleMark(M.lang, { lang: l })) })), null,
    { label: t('Link …'), run: () => set({ modal: { name: 'link' } }), off: st?.selection.empty },
    { label: t('Auszeichnungen entfernen'), icon: <Eraser size={15} />, run: () => exec((s, d) => { const tr = s.tr; for (const m of [M.strong, M.em, M.underline, M.strike, M.sup, M.sub, M.smallcaps, M.code, M.highlight, M.lang, M.link]) tr.removeMark(s.selection.from, s.selection.to, m); d?.(tr); return true; }) },
  ];
  const passes = passNames();
  return (
    <div className="leiste" role="toolbar" aria-label={t('Text gestalten')}>
      <IB title={t('Rückgängig (Strg+Z)')} disabled={!a} onClick={() => exec(undo as any)}><Undo2 size={17} /></IB>
      <IB title={t('Wiederholen (Strg+Y)')} disabled={!a} onClick={() => exec(redo as any)}><Redo2 size={17} /></IB>
      <span className="strich" />
      {role !== 'kommentar' && <>
      <Sel v={kind} on={setKind} disabled={!a} aria-label={t('Absatzart')} style={{ width: 118 }} o={[
        ...(script ? SP_KINDS.map((k) => [`sp-${k}`, t(SP_NAME[k])] as [string, string]) : []),
        ['paragraph', t('Absatz')], ['h2', t('Überschrift 1')], ['h3', t('Überschrift 2')], ['h4', t('Überschrift 3')], ['h5', t('Überschrift 4')], ['verse', t('Vers')], ['msg-l', t('Nachricht links')], ['msg-r', t('Nachricht rechts')], ['code_block', t('Code')],
        ...(!script ? [['sp-scene', t('Drehbuch: Szenenüberschrift')] as [string, string]] : [])]} />
      {p?.type === N.message && <MessageName />}
      <span className="strich" />
      {mk(M.strong, t('Fett'), <Bold size={17} />, 'Strg+B')}{mk(M.em, t('Kursiv'), <Italic size={17} />, 'Strg+I')}{mk(M.underline, t('Unterstrichen'), <Underline size={17} />, 'Strg+U')}
      <IB title={t('Mehr Auszeichnungen')} disabled={!a} onClick={(e) => menuAt(e.currentTarget, format)}><Pilcrow size={17} /></IB>
      <span className="strich" />
      <button className="btn" style={{ minHeight: 30, border: 0, background: 'none' }} disabled={!a} onMouseDown={(e) => e.preventDefault()} onClick={(e) => menuAt(e.currentTarget, insert)}><Plus size={16} />{t('Einfügen')}</button>
      {st && isInTable(st) && <button className="btn" style={{ minHeight: 30 }} onMouseDown={(e) => e.preventDefault()} onClick={(e) => menuAt(e.currentTarget, table)}>{t('Tabelle')}</button>}
      </>}
      <IB title={t('Kommentar zur Auswahl (Strg+Alt+K)')} disabled={!a || st?.selection.empty} onClick={addComment}><MessageSquarePlus size={17} /></IB>
      {!guest(role) && <IB title={t('Szene hier teilen')} disabled={!a} onClick={splitScene}><Split size={17} /></IB>}
      <span className="fuell" />
      {role === 'lektorat' ? <span className="klein" style={{ color: 'var(--gruen)', fontWeight: 600 }} title={t('Alles, was du schreibst oder streichst, wird als Vorschlag gezeigt.')}>{t('Vorschläge')}</span> : role === 'kommentar' ? <span className="klein leise">{t('Nur kommentieren')}</span> : <><IB title={sug ? t('Änderungen werden vorgeschlagen') : t('Änderungen vorschlagen statt direkt ändern')} on={sug} onClick={() => set({ suggest: !sug, pass: 0 })}><ListChecks size={17} /></IB>
      <Sel v={String(pass)} on={(v) => { if (+v) beginPass(+v); set({ pass: +v, suggest: false }); }} aria-label={t('Überarbeitungsdurchgang')} title={t('Neuer Text bekommt die Farbe des Durchgangs')} style={{ width: 104, color: pass ? `var(--p${pass})` : undefined, fontWeight: pass ? 600 : 400 }} o={passes.map((x, i) => [String(i), i ? `${t('Durchgang')} ${i}: ${x}` : x])} /></>}
      <span className="strich" />
      {talk === 'aus' ? <IB title={t('Ab hier vorlesen')} onClick={tts.speak}><Play size={17} /></IB> : <><IB title={t('Pause')} on={talk === 'pause'} onClick={tts.pause}>{talk === 'pause' ? <Play size={17} /> : <Pause size={17} />}</IB><IB title={t('Vorlesen beenden')} onClick={tts.stop}><Square size={15} /></IB></>}
      {split && <IB title={t('Dieses Feld festhalten: Klicks in der Gliederung öffnen daneben')} on={!!prefs.fest} onClick={() => setPrefs({ fest: !prefs.fest })}><Pin size={17} /></IB>}
      <IB title={t('Etwas daneben zeigen: Szene, Notiz, PDF, Codex')} on={!!split} onClick={() => setPrefs({ geteilt: split ? null : 'szene' })}><Columns2 size={17} /></IB>
      <IB title={t('Ansicht')} onClick={(e) => menuAt(e.currentTarget, [
        { label: t('Ablenkungsfrei'), keys: 'F11', icon: <Focus size={15} />, run: () => set({ zen: true }) },
        { label: t('Nur aktuellen Absatz hervorheben'), icon: <Pilcrow size={15} />, on: !!prefs.fokusAbsatz, run: () => setPrefs({ fokusAbsatz: !prefs.fokusAbsatz, fokusSatz: false }) },
        { label: t('Nur aktuellen Satz hervorheben'), icon: <Pilcrow size={15} />, on: !!prefs.fokusSatz, run: () => setPrefs({ fokusSatz: !prefs.fokusSatz, fokusAbsatz: false }) },
        ...VIEWS_ON.slice(1).map(([k, l]) => ({ label: `${t('Hervorheben')}: ${t(l)}`, on: prefs.blick === k, run: () => { void setPrefs({ blick: prefs.blick === k ? '' : k, fokusSatz: false, fokusAbsatz: false }); relook(); } })), null,
        { label: t('Schreibmaschine: die Zeile bleibt auf halber Höhe'), icon: <Type size={15} />, on: !!prefs.schreibmaschine, run: () => setPrefs({ schreibmaschine: !prefs.schreibmaschine }) }, null,
        { label: pass ? t('Durchgang {0} abschließen (Farbe entfernen)', pass) : t('Alle Durchgänge abschließen (Farben entfernen)'), icon: <Eraser size={15} />, run: async () => { const r = (await act('pass.clear', { level: pass })) as string[]; reloadScenes(r); toast(t('Farbe in {0} Szenen entfernt', r?.length ?? 0)); } },
        { label: t('Diktieren'), icon: <Mic size={15} />, run: () => set({ modal: { name: 'diktat' } }) },
        { label: t('Papier und Schrift …'), icon: <PaletteI size={15} />, run: openDesk },
      ])}><Eye size={17} /></IB>
    </div>
  );
}

const heights = new Map<string, number>();
const Block = memo(function Block({ n, root, single, first, head }: { n: BNode; root: React.RefObject<HTMLDivElement | null>; single: boolean; first: boolean; head: string | null }) {
  const ref = useRef<HTMLElement>(null);
  const [on, setOn] = useState(first || single);
  useEffect(() => {
    const el = ref.current!;
    const io = new IntersectionObserver((x) => {
      const v = x[x.length - 1].isIntersecting;
      if (v) setOn(true);
      else if (get().focus !== n.id) {
        const h = el.querySelector('.szene-text')?.getBoundingClientRect().height;
        if (h && h > 40) heights.set(n.id, h);
        setOn(false);
      }
    }, { root: root.current, rootMargin: '1400px 0px' });
    io.observe(el);
    return () => io.disconnect();
  }, [n.id]); // eslint-disable-line
  const c = colorOf(n.label);
  const von = useStore((s) => s.stand?.von[n.id]) as [number, number] | undefined;
  return (
    <section className="szene" ref={ref} data-szene={n.id}>
      {head && <div className="kapitel-kopf">{head}</div>}
      <div className="szene-kopf">
        {c && <span className="punkt" style={{ background: c }} title={n.label} />}
        {single ? <Edit className="t fuell" aria-label={t('Titel')} value={n.title} onSave={(v) => patch(n.id, { title: v })} placeholder={t('Titel')} /> : <span className="fuell kurz">{n.title}</span>}
        {n.status && <span>{n.status}</span>}<span className="zahl">{num(n.words)} {t('Wörter')}{von && n.words > 0 ? `, ${von[0] === von[1] ? (getLang() === 'en' ? `page ${num(von[0])}` : t('Seite {0}', num(von[0]))) : t('Seite {0} bis {1}', num(von[0]), num(von[1]))}` : ''}</span>
      </div>
      {on ? <SceneEditor id={n.id} autofocus={first} /> : <div className="platz" style={{ height: heights.get(n.id) ?? Math.max(60, n.words * 2.7) }} />}
    </section>
  );
}, (a, b) => a.n === b.n && a.single === b.single && a.head === b.head);

export function useShown(): BNode[] {
  const binder = useStore((s) => s.binder);
  const sel = useStore((s) => s.sel);
  return useMemo(() => {
    const top = sel.filter((i) => !sel.some((j) => { let p = parentOf(i); while (p) { if (p.id === j) return true; p = parentOf(p.id); } return false; }));
    const l = scenes(top.map((i) => find(i, binder)).filter(Boolean) as BNode[]);
    // Kapitel ohne Szenen: eigener Text ist trotzdem erreichbar
    if (!l.length && top.length === 1) { const n = find(top[0], binder); if (n && !['file', 'web', 'manuscript'].includes(n.kind)) return [n]; }
    return l;
  }, [binder, sel]);
}
export function Page({ list, side }: { list: BNode[]; side?: boolean }) {
  const root = useRef<HTMLDivElement>(null);
  const jump = useStore((s) => s.jump);
  const type = useStore((s) => s.prefs.schreibmaschine);
  const para = useStore((s) => (s.prefs.fokusSatz ? 'fokus-satz' : s.prefs.fokusAbsatz ? 'fokus-absatz' : s.prefs.blick && s.prefs.blick !== 'satzlaenge' ? 'fokus-blick' : ''));
  const act_ = useActive();
  const single = list.length === 1;
  const sheet = useSheet(useStore((s) => { const m = manuscript(s.binder); return m ? Math.round(sumWords(m) / 500) * 500 : 0; }));
  // Zu einer Fundstelle springen
  useEffect(() => {
    if (!jump) return;
    let n = 0;
    const go = () => {
      const v = views.get(jump.scene);
      const el = root.current?.querySelector(`[data-szene="${jump.scene}"]`);
      if (!v) { el?.scrollIntoView({ block: 'start' }); if (n++ < 60) setTimeout(go, 50); return; }
      const b = blocks(v.state.doc)[jump.block];
      if (!b) return;
      const [f, e] = [at(b, jump.from), at(b, jump.to, true)];
      v.dispatch(v.state.tr.setSelection(TextSelection.create(v.state.doc, f, e)));
      if (!get().modal) v.focus();
      paint(jump.scene, 'such', [{ block: jump.block, from: jump.from, to: jump.to, cls: 'such jetzt' }]);
      const y = v.coordsAtPos(f).top - root.current!.getBoundingClientRect().top;
      root.current!.scrollBy({ top: y - root.current!.clientHeight * 0.35 });
      setTimeout(() => paint(jump.scene, 'such', []), 2500);
      set({ jump: null });
    };
    go();
  }, [jump]);
  // Schreibmaschine: Zeile bleibt auf halber Höhe
  useLayoutEffect(() => {
    const v = act_?.view;
    if (!type || !v?.hasFocus() || !root.current?.contains(v.dom) || !v.state.selection.empty) return;
    const y = v.coordsAtPos(v.state.selection.head).top - root.current.getBoundingClientRect().top;
    const d = y - root.current.clientHeight * 0.45;
    if (Math.abs(d) > 4) root.current.scrollBy({ top: d });
  });
  let last = '';
  return (
    <div className={`rolle ${para}`} ref={root} onMouseDown={(e) => {
      // Klick aufs leere Blatt: am Ende weiterschreiben
      const el = e.target as HTMLElement;
      if (!el.matches('.rolle, .blatt, .szene') || e.clientX > root.current!.getBoundingClientRect().left + root.current!.clientWidth) return;
      const id = (el.closest('[data-szene]') as HTMLElement | null)?.dataset.szene ?? list.at(-1)!.id;
      const v = views.get(id);
      if (!v || e.clientY < v.dom.getBoundingClientRect().bottom) return;
      e.preventDefault();
      v.focus();
      v.dispatch(v.state.tr.setSelection(TextSelection.atEnd(v.state.doc)));
    }}>
      <div className="blatt" {...sheet}>
        {list.map((n, i) => {
          const p = parentOf(n.id);
          let head: string | null = null;
          if (!single && p?.kind === 'chapter' && p.id !== last) head = p.title || t('Ohne Titel');
          last = p?.id ?? '';
          return <Block key={n.id} n={n} root={root} single={single} first={i === 0 && !side} head={head} />;
        })}
      </div>
    </div>
  );
}
const FileView = lazy(() => import('./Research').then((m) => ({ default: m.FileView })));
/** Rechte Hälfte: Szene, Notiz, Webseite, PDF, Bild oder Codex-Eintrag. */
function Second({ k = 'geteilt' }: { k?: 'geteilt' | 'drittes' }) {
  const v = useStore((s) => s.prefs[k]) as string;
  const third = useStore((s) => s.prefs.drittes);
  const down = useStore((s) => !!s.prefs.untereinander);
  const other = useStore((s) => s.prefs[k === 'geteilt' ? 'drittes' : 'geteilt']) as string;
  const binder = useStore((s) => s.binder);
  const codex = useStore((s) => s.codex);
  const { all, extra } = useMemo(() => { const extra: BNode[] = []; walk(binder, (n) => { if (n.trashed) return false; if (['file', 'web'].includes(n.kind)) extra.push(n); }); return { all: scenes(binder), extra }; }, [binder]);
  const c = v?.startsWith('codex:') ? v.slice(6) : null;
  const known = (c && codex[c]) || [...all, ...extra].some((n) => n.id === v);
  // Einmal gewählt und dann fest: hinge die Vorgabe am Fokus, sprängen beide Hälften hin und her
  const start = useRef<string | null>(null);
  start.current ??= all.find((n) => n.id !== get().focus && n.id !== other && !get().sel.includes(n.id))?.id ?? extra[0]?.id ?? all[0]?.id ?? '';
  const id = known ? v : start.current;
  const n = find(id, binder);
  // Eigener Verlauf je Feld
  const [past, setPast] = useState<string[]>([]);
  const last = useRef(id);
  useEffect(() => { if (last.current !== id) { const b = last.current; last.current = id; if (b) setPast((p) => [...p.slice(-49), b]); } }, [id]);
  if (!n && !c) return null;
  const cx = Object.entries(codex);
  return (
    <div className="nebenfeld">
      <div className="zeile" style={{ padding: 6 }}><IB title={t('Zurück')} disabled={!past.length} onClick={() => { const b = past.at(-1)!; setPast(past.slice(0, -1)); last.current = b; void setPrefs({ [k]: b }); }}><ArrowLeft size={16} /></IB><select value={id} aria-label={t('Rechts zeigen')} onChange={(e) => setPrefs({ [k]: e.target.value })}>
        <optgroup label={t('Manuskript und Notizen')}>{all.map((x) => <option key={x.id} value={x.id}>{placeOf(x.id) ? `${placeOf(x.id)} › ` : ''}{x.title}</option>)}</optgroup>
        {extra.length > 0 && <optgroup label={t('Recherche')}>{extra.map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}</optgroup>}
        {cx.length > 0 && <optgroup label={t('Codex')}>{cx.map(([i, e]) => <option key={i} value={`codex:${i}`}>{e.name}</option>)}</optgroup>}
      </select>{k === 'geteilt' && !third && <IB title={t('Drittes Feld öffnen')} onClick={() => setPrefs({ drittes: 'szene' })}><Columns3 size={16} /></IB>}{k === 'geteilt' && <IB title={down ? t('Felder nebeneinander') : t('Felder untereinander')} onClick={() => setPrefs({ untereinander: !down })}>{down ? <Columns2 size={16} /> : <Rows2 size={16} />}</IB>}<IB title={t('Schließen')} onClick={() => setPrefs(k === 'geteilt' ? { geteilt: third ?? null, drittes: null } : { drittes: null })}><X size={16} /></IB></div>
      {c && codex[c] ? <CodexRead e={codex[c]} /> : n?.kind === 'file' ? <Suspense fallback={null}><FileView key={n.id} n={n} narrow /></Suspense> : n && <Page key={n.id} list={[n]} side />}
    </div>
  );
}
function CodexRead({ e }: { e: any }) {
  const sheet = useSheet();
  const K = KIND[e.kind ?? 'figur'] ?? KIND.figur;
  return <div className="rolle"><div className="blatt stapel" {...sheet} style={{ ...sheet.style, fontSize: 16 }}><div className="zeile" style={{ alignItems: 'start' }}>{e.image && <Pic sha={e.image} alt={e.name} size={110} />}<div><h2>{e.name}</h2><p className="leise">{t(K.name)}</p>{e.summary && <p style={{ marginTop: 8 }}>{e.summary}</p>}</div></div>{[...K.fields.map(([k, l]) => [t(l), e[k]]), ...(e.own ?? []).map((o: any) => [o.k, o.v]), [t('Notizen'), e.notes]].filter((x) => x[1]).map(([l, v], i) => <div key={i}><div className="etikett">{l}</div><div style={{ whiteSpace: 'pre-wrap' }}>{v}</div></div>)}</div></div>;
}
/** Einmal je Rechner: ohne eigenes Wörterbuch bleibt die Prüfung je nach Windows stumm. */
function SpellOffer() {
  const p = useStore((s) => s.prefs);
  const [name, setName] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const lang = useStore((s) => String(s.settings.project?.lang ?? 'de'));
  const open = p.spell !== false && !p.woerterbuchNein && p.woerterbuch !== false;
  useEffect(() => { if (open) void api('spell.status', { lang }).then((r) => setName(r.ready && p.woerterbuch ? null : r.name), () => {}); }, [open, lang, p.woerterbuch]);
  if (!open || !name) return null;
  const go = async () => { setBusy(true); if (await spellOn()) toast(t('Rechtschreibung ist eingeschaltet')); setBusy(false); };
  return <div className="angebot" role="region" aria-label={t('Rechtschreibung')}>
    <b>{t('Rechtschreibung prüfen?')}</b><span style={{ flex: '1 1 300px' }}>{busy ? t('Lade das Wörterbuch …') : t('Dafür wird einmal das Wörterbuch „{0}“ geladen (rund 5 MB). Danach läuft die Prüfung ohne Internet.', t(name))}</span>
    <button className="btn haupt" disabled={busy} onClick={() => void go()}>{t('Einschalten')}</button><button className="btn" disabled={busy} onClick={() => setPrefs({ woerterbuchNein: true })}>{t('Nein danke')}</button>
  </div>;
}
export function Write() {
  const desk = useDeskTheme();
  const list = useShown();
  const split = useStore((s) => s.prefs.geteilt);
  const third = useStore((s) => s.prefs.drittes);
  const zen = useStore((s) => s.zen);
  const down = useStore((s) => !!s.prefs.untereinander);
  if (!list.length) return (
    <div className="leer" data-theme={desk}><h2>{t('Noch kein Text')}</h2><p>{t('Wähle links eine Szene aus oder lege eine neue an.')}</p>
      <button className="btn haupt" onClick={() => create('scene', manuscript()?.children.at(-1)?.id ?? manuscript()?.id ?? null, t('Neue Szene'))}>{t('Neue Szene')}</button></div>
  );
  return (
    <>
      {!zen && <Toolbar />}
      {!zen && <SpellOffer />}
      <div className={`felder${down && split && !zen ? ' unter' : ''}`}><Page key={list.length === 1 ? list[0].id : 'viele'} list={list} />{split && !zen && <Second key="zwei" />}{split && third && !zen && <Second key="drei" k="drittes" />}</div>
    </>
  );
}
