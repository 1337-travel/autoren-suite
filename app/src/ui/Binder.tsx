import { BookOpen, ChevronDown, ChevronRight, File, FileText, Folder, Globe, Image, Library, Plus, Search, StickyNote, Trash2, FileBox } from 'lucide-react';
import { memo, useMemo, useRef, useState } from 'react';
import { num, t } from '../i18n';
import { act, create, find, get, guest, live, manuscript, newChapter, newScene, parentOf, patch, select, set, setPrefs, sumWords, toast, useStore, walk, type BNode } from '../store';
import { api } from '../api';
import { active, collect, Collections, collections, FilterBox, hits, type Filter } from './Filter';
import { confirm, IB, initials, tone, menu, menuAt, Modal, type Item } from './kit';

export const icon = (n: { kind: string; mime?: string }, s = 15) => {
  switch (n.kind) {
    case 'manuscript': return <BookOpen size={s} />;
    case 'part': return <Library size={s} />;
    case 'chapter': return <Folder size={s} />;
    case 'folder': return <FileBox size={s} />;
    case 'note': return <StickyNote size={s} />;
    case 'web': return <Globe size={s} />;
    case 'file': return n.mime?.startsWith('image/') ? <Image size={s} /> : <File size={s} />;
    default: return <FileText size={s} />;
  }
};
export const labels = (): { name: string; color: string }[] => get().settings.labels?.list ?? [
  { name: t('Entwurf'), color: '#8a94a8' }, { name: t('Haupthandlung'), color: '#2b3fa8' }, { name: t('Nebenhandlung'), color: '#1b6e47' }, { name: t('Rückblende'), color: '#a87500' }, { name: t('Prüfen'), color: '#b3212f' }];
export const statuses = (): string[] => get().settings.status?.list ?? [t('Idee'), t('Entwurf'), t('Überarbeitet'), t('Lektorat'), t('Fertig')];
export const colorOf = (l?: string) => labels().find((x) => x.name === l)?.color;

const closed = new Set<string>(JSON.parse(localStorageGet('zu') ?? '[]'));
/** Notizen, Dateien und Webseiten außerhalb des Manuskripts gehören zur Recherche und haben keine Buchseiten. */
const outside = (n: BNode) => { let x: BNode | null = n; while (x && x.kind !== 'manuscript') x = parentOf(x.id); return !x; };
function localStorageGet(k: string) { try { return localStorage.getItem(k); } catch { return null; } }
function keep() { try { localStorage.setItem('zu', JSON.stringify([...closed].slice(-500))); } catch { /* egal */ } }

export async function trash(ids: string[]) {
  await act('node.trash', { ids });
  const s = get();
  if (ids.includes(s.focus ?? '') || s.sel.some((i) => ids.includes(i))) set({ sel: [], focus: null });
}
export function nodeMenu(n: BNode): Item[] {
  const sel = get().sel.includes(n.id) ? get().sel : [n.id];
  const many = sel.length > 1;
  const can = ['manuscript', 'part', 'chapter', 'folder'].includes(n.kind);
  if (n.trashed) return [
    { label: t('Wiederherstellen'), run: () => act('node.trash', { ids: sel, on: false }) },
  ];
  if (guest()) return [{ label: t('Öffnen'), run: () => { select(n.id); set({ view: 'schreiben' }); } }];
  return [
    { label: t('Neue Szene'), run: () => (can ? create('scene', n.id, t('Neue Szene')) : (select(n.id), newScene())) },
    ...(n.kind === 'manuscript' || n.kind === 'part' ? [{ label: t('Neues Kapitel'), run: async () => { const c = await create('chapter', n.id, t('Neues Kapitel')); if (c) await create('scene', c, t('Neue Szene')); } }] : []),
    ...(n.kind === 'manuscript' ? [
      { label: t('Neuer Teil'), run: () => create('part', n.id, t('Neuer Teil')) },
      { label: t('Neuer Vorspann (Widmung, Vorwort)'), run: () => create('front', n.id, t('Vorwort'), 0) },
      { label: t('Neuer Nachspann (Nachwort, Dank)'), run: () => create('back', n.id, t('Nachwort')) }] : []),
    ...(n.kind === 'folder' ? [{ label: t('Neue Notiz'), run: () => create('note', n.id, t('Neue Notiz')) }, { label: t('Neuer Ordner'), run: () => create('folder', n.id, t('Neuer Ordner')) }] : []),
    null,
    { label: t('Umbenennen'), keys: 'F2', run: () => window.dispatchEvent(new CustomEvent('umbenennen', { detail: n.id })), off: many },
    { label: t('Nach oben'), keys: `Alt+${t('Umschalt')}+↑`, run: () => void shift(sel, -1), off: n.kind === 'manuscript' }, { label: t('Nach unten'), keys: `Alt+${t('Umschalt')}+↓`, run: () => void shift(sel, 1), off: n.kind === 'manuscript' },
    { label: t('Verschieben nach …'), run: () => set({ modal: { name: 'verschieben', data: { ids: sel } } }), off: n.kind === 'manuscript' },
    { label: t('Duplizieren'), run: () => act('node.duplicate', { id: n.id }), off: many || n.kind === 'manuscript' },
    { label: t('Zusammenführen'), run: () => act('scene.merge', { ids: order(sel) }), off: !many || !sel.every((i) => find(i)?.kind === 'scene') },
    ...(n.kind === 'scene' ? [{ label: t('In eigenem Kapitel'), run: () => toChapter(sel) }] : []),
    { label: n.compile === false ? t('Mit ausgeben') : t('Nicht mit ausgeben'), run: () => patch(sel, { compile: n.compile === false ? null : false }), off: n.kind === 'manuscript' },
    ...(n.kind === 'chapter' || n.kind === 'part' ? [
      { label: n.numbered === false ? t('Nummerieren') : t('Nicht nummerieren'), run: () => patch(sel, { numbered: n.numbered === false ? null : false }) },
      { label: n.hide_title ? t('Titel im Buch zeigen') : t('Titel im Buch verbergen'), run: () => patch(sel, { hide_title: n.hide_title ? null : true }) }] : []),
    null,
    ...collections().filter((x) => x.f.ids).slice(0, 6).map((x) => ({ label: t('In die Sammlung „{0}“', x.name), run: () => collect(order(sel), x.name) })), { label: t('In eine neue Sammlung …'), run: () => collect(order(sel)), off: n.kind === 'manuscript' }, null,
    { label: t('In den Papierkorb'), keys: 'Entf', run: () => trash(sel), off: n.kind === 'manuscript' },
  ];
}
const order = (ids: string[]) => {
  const o: string[] = [];
  walk(get().binder, (n) => { if (ids.includes(n.id)) o.push(n.id); });
  return o;
};
async function toChapter(ids: string[]) {
  const l = order(ids);
  let c = parentOf(l[0]);
  if (!c) return;
  const up = c.kind === 'chapter' ? parentOf(c.id) : c;
  const i = up!.children.findIndex((x) => x.id === c!.id) + 1;
  const id = await act('node.create', { kind: 'chapter', parent: up!.id, title: find(l[0])!.title, index: i });
  await act('node.move', { ids: l, parent: id, index: 0 });
}

/** Eine Stelle hoch oder runter, am Rand eines Kapitels ins nächste. Geht ohne Ziehen, mit Tasten und im Menü. */
export async function shift(ids: string[], d: 1 | -1) {
  const l = order(ids);
  const p = parentOf(l[0]);
  const sib = (p ? p.children : get().binder).filter((x) => live(x) || l.includes(x.id));
  const all = p ? p.children : get().binder;
  const at = d < 0 ? sib.findIndex((x) => x.id === l[0]) - 1 : sib.findIndex((x) => x.id === l.at(-1)) + 1;
  const to = sib[at];
  if (to) return void act('node.move', { ids: l, parent: p?.id ?? null, index: all.findIndex((x) => x.id === to.id) + (d > 0 ? 1 : 0) });
  // Szenen wandern ins Kapitel davor oder danach
  if (!p || p.kind !== 'chapter' || find(l[0])?.kind !== 'scene') return;
  const chapters: BNode[] = [];
  walk(get().binder, (n) => { if (n.trashed) return false; if (n.kind === 'chapter') chapters.push(n); });
  const c = chapters[chapters.findIndex((x) => x.id === p.id) + d];
  if (c) await act('node.move', { ids: l, parent: c.id, index: d < 0 ? c.children.length : 0 });
}
/** Ziel aus einer Liste wählen statt zu ziehen. */
export function MoveTo({ data }: { data: { ids: string[] } }) {
  const [q, setQ] = useState('');
  const l: { n: BNode; d: number }[] = [];
  walk(get().binder, (n, d) => { if (n.trashed || data.ids.includes(n.id)) return false; if (['manuscript', 'part', 'chapter', 'folder'].includes(n.kind)) l.push({ n, d }); });
  const go = (n: BNode) => { set({ modal: null }); void act('node.move', { ids: order(data.ids), parent: n.id, index: n.children.length }).then(() => toast(t('Verschoben nach „{0}“', n.title))); };
  return <Modal title={t('Verschieben nach …')}><input autoFocus value={q} placeholder={t('Kapitel suchen')} aria-label={t('Kapitel suchen')} onChange={(e) => setQ(e.target.value)} /><div className="liste" style={{ marginTop: 8, maxHeight: 380, overflow: 'auto' }}>{l.filter((x) => !q || x.n.title.toLowerCase().includes(q.toLowerCase())).map(({ n, d }) => <button key={n.id} style={{ paddingLeft: 10 + d * 18 }} onClick={() => go(n)}>{icon(n)}<span className="fuell kurz">{n.title || t('Ohne Titel')}</span></button>)}</div></Modal>;
}
type Drop = { id: string; where: 'vor' | 'in' | 'nach' } | null;
const Row = memo(function Row({ n, d, open, sel, focus, drop, edit, h, who }: { who: string; n: BNode; d: number; open: boolean; sel: boolean; focus: boolean; drop: string; edit: boolean; h: Record<string, (e: any, n: BNode) => void> }) {
  const w = n.children.length ? sumWords(n) : n.words;
  const c = colorOf(n.label);
  return (
    <div className={`ast ${n.kind === 'chapter' ? 'kapitel' : n.kind === 'part' ? 'teil' : n.kind === 'manuscript' ? 'manuscript' : `art-${n.kind}`}${focus ? ' fokus' : ''}${n.compile === false ? ' aus' : ''}${drop ? ` ziel-${drop}` : ''}`}
      role="treeitem" aria-selected={sel} aria-level={d + 1} aria-expanded={n.children.length ? open : undefined} data-id={n.id} style={{ paddingLeft: 2 + d * 15 }}
      draggable={!edit && n.kind !== 'manuscript'} onClick={(e) => h.click(e, n)} onDoubleClick={(e) => h.edit(e, n)} onContextMenu={(e) => h.menu(e, n)}
      onDragStart={(e) => h.start(e, n)} onDragOver={(e) => h.over(e, n)} onDrop={(e) => h.drop(e, n)} onDragEnd={(e) => h.end(e, n)}>
      <button className="klapp" tabIndex={-1} aria-hidden onClick={(e) => { e.stopPropagation(); h.fold(e, n); }}>{n.children.some((x) => live(x) || n.kind === 'trash') ? (open ? <ChevronDown size={14} /> : <ChevronRight size={14} />) : null}</button>
      {icon(n)}
      {edit ? <input autoFocus defaultValue={n.title} aria-label={t('Titel')} onFocus={(e) => e.target.select()} onBlur={(e) => h.name(e, n)} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') (e.target as HTMLElement).blur(); if (e.key === 'Escape') { (e.target as HTMLInputElement).value = n.title; (e.target as HTMLElement).blur(); } }} />
        : <span className="t kurz fuell">{n.title || <i className="leise">{t('Ohne Titel')}</i>}</span>}
      {who && who.split('\n').map((x) => <span key={x} className="dabei-hier" title={t('{0} ist gerade hier', x)} style={{ background: tone(x) }}>{initials(x)}</span>)}
      {c && <span className="punkt" style={{ background: c }} title={n.label} />}
      {w > 0 && !edit && <span className="w zahl">{num(w)}</span>}
    </div>
  );
});

export function Binder() {
  const binder = useStore((s) => s.binder);
  const sel = useStore((s) => s.sel);
  const present = useStore((s) => s.present);
  const role = useStore((s) => s.role);
  const focus = useStore((s) => s.focus);
  const [, redraw] = useState(0);
  const [edit, setEdit] = useState<string | null>(null);
  const [drop, setDrop] = useState<Drop>(null);
  const [bin, setBin] = useState(false);
  const drag = useRef<string[]>([]);
  const box = useRef<HTMLDivElement>(null);
  const [q, setQ] = useState<Filter | null>(null);
  const [box_, setBox] = useState(false);
  const rows = useMemo(() => {
    const o: { n: BNode; d: number }[] = [];
    if (q && active(q)) return hits(q).map((n) => ({ n, d: 0 }));
    walk(binder, (n, d) => {
      if (n.trashed) return false;
      o.push({ n, d });
      if (closed.has(n.id)) return false;
    });
    return o;
    // eslint-disable-next-line
  }, [binder, q, closed.size, [...closed].length]);
  const gone = useMemo(() => { const o: BNode[] = []; walk(binder, (n) => { if (n.trashed) { o.push(n); return false; } }); return o; }, [binder]);
  useState(() => { addEventListener('umbenennen', (e) => setEdit((e as CustomEvent).detail)); });
  const fold = (n: BNode, v = !closed.has(n.id)) => { if (v) closed.add(n.id); else closed.delete(n.id); keep(); redraw((x) => x + 1); };
  const h = useMemo<Record<string, (e: any, n: BNode) => void>>(() => ({
    click: (e, n) => {
      if (e.shiftKey && get().sel[0]) {
        const ids = [...box.current!.querySelectorAll<HTMLElement>('[data-id]')].map((x) => x.dataset.id!);
        const [a, b] = [ids.indexOf(get().sel[0]), ids.indexOf(n.id)].sort((x, y) => x - y);
        set({ sel: ids.slice(a, b + 1), focus: n.id });
      } else if (get().prefs.fest && get().prefs.geteilt && get().view === 'schreiben' && !(e.ctrlKey || e.metaKey) && (n.kind === 'file' || n.kind === 'web' || !n.children.length)) {
        // Linkes Feld ist festgehalten: im zweiten Feld öffnen
        void setPrefs({ geteilt: n.id });
        return;
      } else select(n.id, e.ctrlKey || e.metaKey);
      if (outside(n)) { if (get().view !== 'recherche' && get().view !== 'gliederung') set({ view: 'recherche' }); }
      else if (get().view === 'recherche' || get().view === 'ausgabe') set({ view: 'schreiben' });
      box.current?.focus({ preventScroll: true });
    },
    edit: (_e, n) => setEdit(n.id),
    menu: (e, n) => { if (!get().sel.includes(n.id)) select(n.id); menu(e, nodeMenu(n)); },
    fold: (_e, n) => fold(n),
    name: (e, n) => { setEdit(null); const v = e.target.value.trim(); if (v !== n.title) void patch(n.id, { title: v }); },
    start: (e, n) => { drag.current = get().sel.includes(n.id) ? order(get().sel) : [n.id]; e.dataTransfer.setData('text/x-knoten', drag.current.join(',')); e.dataTransfer.effectAllowed = 'move'; },
    over: (e, n) => {
      if (!e.dataTransfer.types.includes('text/x-knoten') || drag.current.includes(n.id)) return;
      e.preventDefault();
      const r = e.currentTarget.getBoundingClientRect();
      const y = (e.clientY - r.top) / r.height;
      const box = ['manuscript', 'part', 'chapter', 'folder'].includes(n.kind);
      const where = n.kind === 'manuscript' ? 'in' : box ? (y < 0.27 ? 'vor' : y > 0.75 ? 'nach' : 'in') : y < 0.5 ? 'vor' : 'nach';
      setDrop((o) => (o?.id === n.id && o.where === where ? o : { id: n.id, where }));
    },
    drop: async (e, n) => {
      e.preventDefault();
      const ids = drag.current;
      setDrop((d) => {
        if (d && ids.length) {
          const p = d.where === 'in' ? n : parentOf(n.id);
          const sib = p ? p.children : get().binder;
          const i = d.where === 'in' ? sib.length : sib.findIndex((x) => x.id === n.id) + (d.where === 'nach' ? 1 : 0);
          queueMicrotask(() => act('node.move', { ids, parent: p?.id ?? null, index: i }));
        }
        return null;
      });
      drag.current = [];
    },
    end: () => { setDrop(null); drag.current = []; },
  }), []); // eslint-disable-line
  const key = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).tagName === 'INPUT') return;
    if (e.altKey && e.shiftKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && sel.length) { e.preventDefault(); void shift(sel, e.key === 'ArrowUp' ? -1 : 1); return; }
    const i = rows.findIndex((r) => r.n.id === (sel.at(-1) ?? focus));
    const n = rows[i]?.n;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const x = rows[Math.max(0, Math.min(rows.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
      if (x) { select(x.n.id); box.current?.querySelector(`[data-id="${x.n.id}"]`)?.scrollIntoView({ block: 'nearest' }); }
    } else if (e.key === 'ArrowLeft' && n) (n.children.length && !closed.has(n.id)) ? fold(n, true) : parentOf(n.id) && select(parentOf(n.id)!.id);
    else if (e.key === 'ArrowRight' && n) fold(n, false);
    else if (e.key === 'F2' && n) setEdit(n.id);
    else if (e.key === 'Delete' && sel.length && !sel.some((s) => find(s)?.kind === 'manuscript')) void trash(sel);
    else return;
    e.preventDefault();
  };
  return (
    <>
      <div className="binder-kopf">
        {guest(role) ? <b className="fuell">{t('Gliederung')}</b> : <>
        <button className="btn haupt fuell" onClick={() => newScene()} title={`${t('Neue Szene')} (Strg+Eingabe)`}><Plus size={16} />{t('Neue Szene')}</button>
        <IB title={t('Mehr anlegen')} onClick={(e) => menuAt(e.currentTarget, [
          { label: t('Neues Kapitel'), run: () => newChapter() },
          { label: t('Neuer Teil'), run: () => create('part', manuscript()!.id, t('Neuer Teil')) }, null,
          { label: t('Neue Notiz'), run: () => create('note', null, t('Neue Notiz')) },
          { label: t('Neuer Ordner'), run: () => create('folder', null, t('Neuer Ordner')) }, null,
          { label: t('Datei einlesen …'), run: () => set({ modal: { name: 'einlesen' } }) },
        ])}><ChevronDown size={16} /></IB>
        </>}
        <IB title={t('Gliederung filtern')} on={box_ || !!(q && active(q))} onClick={() => { if (box_ || q) setQ(null); setBox(!(box_ || q)); }}><Search size={16} /></IB>
      </div>
      {box_ && <FilterBox f={q ?? {}} on={setQ} close={() => { setQ(null); setBox(false); }} />}
      <Collections f={q} on={(f) => { setQ(f); if (!f) setBox(false); }} />
      <div className="baum" role="tree" aria-label={t('Gliederung')} aria-multiselectable tabIndex={0} ref={box} onKeyDown={key} style={{ outline: 'none' }}>
        {rows.map(({ n, d }) => <Row key={n.id} who={present.filter((p) => p.scene === n.id).map((p) => p.name || '?').join('\n')} n={n} d={d} open={!closed.has(n.id)} sel={sel.includes(n.id)} focus={focus === n.id} drop={drop?.id === n.id ? drop.where : ''} edit={edit === n.id} h={h} />)}
        {gone.length > 0 && !(q && active(q)) && (
          <>
            <div className="ast" onClick={() => setBin(!bin)} onContextMenu={(e) => menu(e, [{ label: t('Papierkorb leeren …'), run: () => confirm(t('Papierkorb leeren?'), t('{0} Einträge werden endgültig gelöscht. In älteren Sicherungen bleiben sie erhalten.', gone.length), t('Endgültig löschen'), async () => { await act('node.purge', { days: 0 }); }) }])}>
              <span className="klapp">{bin ? <ChevronDown size={14} /> : <ChevronRight size={14} />}</span><Trash2 size={15} /><span className="fuell">{t('Papierkorb')}</span><span className="w">{gone.length}</span>
            </div>
            {bin && gone.map((n) => <Row key={n.id} who="" n={n} d={1} open={false} sel={sel.includes(n.id)} focus={false} drop="" edit={false} h={h} />)}
          </>
        )}
      </div>
    </>
  );
}
export const mirror = (dir: string) => api('mirror.write', { dir });
