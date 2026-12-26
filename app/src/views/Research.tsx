import { FilePlus, Globe, Library, Paperclip, StickyNote } from 'lucide-react';
import { DOMParser } from 'prosemirror-model';
import { useEffect, useRef, useState } from 'react';
import { api, fromB64, mediaUrl, openExternal, pick } from '../api';
import { schema } from '../editor/schema';
import { SceneEditor } from '../editor/SceneEditor';
import { newId } from '../editor/suggest';
import { num, t } from '../i18n';
import { useSheet } from '../papier';
import { act, create, del, find, get, lastScene, live, manuscript, parentOf, patch, put, run, scenes, set, setPrefs, toast, useStore, walk, type BNode } from '../store';
import { confirm, Edit, F, menuAt, Modal, Pfad, Sel } from '../ui/kit';
import { attach } from '../ui/Seite';
import { Muster, note, NOTIZEN } from './Vorlagen';

const parse = (html: string) => { const d = document.implementation.createHTMLDocument(''); d.body.innerHTML = html; return DOMParser.fromSchema(schema).parse(d.body).toJSON(); };
/** Ordner „Recherche“ auf oberster Ebene, bei Bedarf angelegt. */
export async function folder() {
  const f = get().binder.find((n) => n.kind === 'folder' && !n.trashed && n.title === t('Recherche'));
  return f?.id ?? ((await act('node.create', { kind: 'folder', parent: null, title: t('Recherche') })) as string);
}
async function pdfText(sha: string): Promise<string> {
  const { pdf } = await import('./pdf');
  const m = await api('media.get', { sha });
  const d = await pdf.getDocument({ data: fromB64(m.data), ...pdf.opts }).promise;
  let s = '';
  for (let i = 1; i <= Math.min(d.numPages, 800); i++) s += (await (await d.getPage(i)).getTextContent()).items.map((x: any) => x.str + (x.hasEOL ? '\n' : ' ')).join('') + '\n';
  return s;
}
export async function addFile() {
  const p = await pick({ mode: 'open', title: t('Datei hinzufügen'), filters: [{ name: t('Dateien'), extensions: ['pdf', 'png', 'jpg', 'jpeg', 'gif', 'webp', 'mp3', 'wav', 'm4a', 'mp4', 'txt', 'md', 'html'] }] });
  if (!p) return;
  const m = await run(() => api('media.add', { path: p }));
  if (!m) return;
  const id = await create('file', await folder(), m.name, undefined, { media: m.sha, mime: m.mime });
  if (m.mime === 'application/pdf' && id) void run(async () => { await api('index.text', { ref: id, title: m.name, body: await pdfText(m.sha) }); });
}
export function Research() {
  const sheet = useSheet();
  const focus = useStore((s) => s.focus);
  const binder = useStore((s) => s.binder);
  const [tab, setTab] = useState<'inhalt' | 'quellen'>('inhalt');
  const [clip, setClip] = useState(false);
  const [copy, setCopy] = useState(false);
  const n = find(focus, binder);
  const show = n && ['file', 'web', 'note'].includes(n.kind) && live(n) ? n : null;
  const mat: BNode[] = [];
  walk(binder, (x) => { if (x.trashed || x.kind === 'manuscript') return false; if (['file', 'web', 'note'].includes(x.kind)) mat.push(x); });
  useEffect(() => { setCopy(false); if (show) setTab('inhalt'); }, [show?.id]); // eslint-disable-line
  // Zurück zur Übersicht: die Auswahl geht wieder auf den Text, an dem du gerade schreibst
  const back = () => { setTab('inhalt'); const m = manuscript(); const l = m ? scenes([m]) : []; const last = l.find((x) => x.id === lastScene) ?? l[0]; set({ sel: last ? [last.id] : [], focus: last?.id ?? null }); };
  useEffect(() => { addEventListener('uebersicht', back); return () => removeEventListener('uebersicht', back); }, []); // eslint-disable-line
  return (
    <>
      <div className="ansicht-kopf">{tab === 'quellen' || show ? <Pfad root={t('Recherche')} back={back} name={tab === 'quellen' ? t('Quellen') : show!.title} /> : <h2>{t('Recherche')}</h2>}<span className="fuell" />{tab === 'inhalt' && show && <Pinned id={show.id} />}{tab === 'inhalt' && !!show?.archive && <Sel v={copy ? 'kopie' : 'text'} on={(v) => setCopy(v === 'kopie')} aria-label={t('Darstellung')} style={{ width: 'auto' }} o={[['text', t('Artikeltext')], ['kopie', t('Ganze Seite')]]} />}
        <button className="btn" onClick={() => setClip(true)}><Globe size={16} />{t('Webseite speichern')}</button><button className="btn" onClick={addFile}><FilePlus size={16} />{t('Datei hinzufügen')}</button><button className="btn" onClick={(e) => menuAt(e.currentTarget, [{ label: t('Leere Notiz'), run: () => void folder().then((f) => create('note', f, t('Neue Notiz'))) }, null, ...NOTIZEN.map((x) => ({ label: t(x.name), run: () => void folder().then((f) => note(x.id, f)) }))])}><StickyNote size={16} />{t('Neue Notiz')}</button><button className="btn" aria-pressed={tab === 'quellen'} onClick={() => setTab(tab === 'quellen' ? 'inhalt' : 'quellen')}><Library size={16} />{tab === 'quellen' ? t('Material') : t('Quellen')}</button></div>
      {tab === 'quellen' ? <Sources /> : !show ? <Muster top={mat.length ? <div className="material-feld"><h2>{t('Dein Material')}</h2><div className="musterkarten">{mat.map((x) => <button key={x.id} onClick={() => set({ sel: [x.id], focus: x.id })}><b>{x.title}</b><span>{x.kind === 'web' ? t('Webseite') : x.kind === 'file' ? t('Datei') : t('Notiz, {0} Wörter', num(x.words))}</span></button>)}</div></div> : undefined} h={mat.length ? t('Etwas Neues anlegen') : t('Material zu deinem Buch')} p={t('Notizen, Webseiten, PDFs, Bilder und Tonaufnahmen liegen im Projekt und sind auch ohne Internet da. Alles wird mit durchsucht, nichts davon landet im Buch.')} l={NOTIZEN.map((x) => ({ id: x.id, name: t(x.name), text: t(x.text), run: () => void folder().then((f) => note(x.id, f)) }))} />
        : show.kind === 'file' ? <FileView key={show.id} n={show} /> : show.archive && copy ? <Archived key={show.id} sha={show.archive as string} title={show.title} /> : (
          <div className="rolle"><div className="blatt" {...sheet}><Edit className="t" aria-label={t('Titel')} style={{ font: '600 24px var(--titel)', border: 0, background: 'none', padding: 0, marginBottom: 8 }} value={show.title} onSave={(v) => patch(show.id, { title: v })} />{show.url && <p className="klein leise" style={{ marginBottom: 18 }}><a href="#" onClick={(e) => { e.preventDefault(); void openExternal(show.url!); }}>{show.url}</a>, {t('gespeichert am {0}', String(show.saved ?? ''))}</p>}<SceneEditor key={show.id} id={show.id} /></div></div>)}
      {clip && <Clip close={() => setClip(false)} />}
    </>
  );
}
/** An welchen Szenen dieses Material hängt. Dort erscheint es rechts neben dem Text. */
function Pinned({ id }: { id: string }) {
  const binder = useStore((s) => s.binder);
  const m = manuscript(binder);
  const sc = m ? scenes([m]).filter((n) => n.kind === 'scene') : [];
  const on = (n: any) => ((n.material as string[] | undefined) ?? []).includes(id);
  const c = sc.filter(on).length;
  return <button className="btn" disabled={!sc.length} onClick={(e) => menuAt(e.currentTarget, sc.slice(0, 300).map((n) => ({ label: `${parentOf(n.id)?.kind === 'chapter' ? `${parentOf(n.id)!.title} › ` : ''}${n.title}`, on: on(n), run: () => attach(n.id, id, !on(n)) })))}><Paperclip size={16} />{c === 1 ? t('An 1 Szene') : c ? t('An {0} Szenen', c) : t('An Szene heften')}</button>;
}
/** Webseite im Ordner „Recherche“ ablegen. `html` kommt nur von der Browser-Erweiterung. */
export async function storePage(a: { url: string; full: boolean; html?: string }, quiet = false): Promise<boolean> {
  const r = await run(() => api('web.clip', a));
  if (!r) return false;
  const f = await folder();
  if (r.pdf) { const id = await create('file', f, r.title, undefined, { media: r.pdf, mime: 'application/pdf', url: r.url }); void run(async () => { await api('index.text', { ref: id, title: r.title, body: await pdfText(r.pdf) }); }); }
  else {
    const id = await act('node.create', { kind: 'web', parent: f, title: r.title || a.url, extra: { url: r.url, saved: r.date, byline: r.byline, ...(r.full ? { archive: r.full } : {}) } });
    if (id) { if (r.html) await run(() => api('scene.set', { id, doc: parse(r.html), label: t('Webseite') })); if (!quiet) set({ sel: [id], focus: id }); }
  }
  toast(quiet ? t('Aus dem Browser abgelegt: {0}', r.title || a.url) : r.missed ? t('Gespeichert. {0} Bilder oder Gestaltungsdateien waren nicht zu bekommen.', r.missed) : t('Gespeichert'));
  return true;
}
function Clip({ close }: { close: () => void }) {
  const [u, setU] = useState('');
  const [full, setFull] = useState(get().prefs.webVoll !== false);
  const [busy, setBusy] = useState(false);
  const go = async () => {
    setBusy(true);
    void setPrefs({ webVoll: full });
    if (await storePage({ url: u, full })) close();
    setBusy(false);
  };
  return <Modal title={t('Webseite speichern')} onClose={close} foot={<button className="btn haupt" disabled={!u.trim() || busy} onClick={go}>{busy ? t('Lade …') : t('Speichern')}</button>}><F l={t('Adresse')} hint={t('Gespeichert wird der Artikeltext mit Bildern, ohne Menüs und Werbung.')}><input value={u} placeholder="https://" onChange={(e) => setU(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && go()} /></F><label className="haken"><input type="checkbox" checked={full} onChange={(e) => setFull(e.target.checked)} />{t('Dazu eine vollständige Kopie der Seite ablegen, wie sie heute aussieht')}</label></Modal>;
}
/** Gespeicherte Webseite: Artikeltext oder die vollständige Kopie. Die Kopie läuft ohne Skripte und ohne Netz. */
export function Archived({ sha, title }: { sha: string; title: string }) {
  const [u, setU] = useState('');
  useEffect(() => { let x = ''; void run(async () => { const m = await api('media.get', { sha }); x = URL.createObjectURL(new Blob([fromB64(m.data) as BlobPart], { type: 'text/html;charset=utf-8' })); setU(x); }); return () => { if (x) URL.revokeObjectURL(x); }; }, [sha]);
  return u ? <iframe title={title} src={u} sandbox="" referrerPolicy="no-referrer" style={{ flex: 1, width: '100%', border: 0, background: '#fff' }} /> : <div className="leer">{t('Lade …')}</div>;
}
export function FileView({ n, narrow }: { n: any; narrow?: boolean }) {
  const [u, setU] = useState('');
  useEffect(() => { void run(async () => setU(await mediaUrl(n.media))); }, [n.media]);
  if (!u) return <div className="leer">{t('Lade …')}</div>;
  const m = n.mime ?? '';
  if (m === 'application/pdf') return <Pdf sha={n.media} title={n.title} id={n.id} narrow={narrow} />;
  return <div className="ansicht" style={{ textAlign: 'center' }}>{m.startsWith('image/') ? <img src={u} alt={n.title} style={{ maxWidth: '100%', maxHeight: '100%' }} /> : m.startsWith('audio/') ? <audio controls src={u} style={{ width: '100%', marginTop: 60 }} /> : m.startsWith('video/') ? <video controls src={u} style={{ maxWidth: '100%' }} /> : <iframe sandbox="" title={n.title} src={u} style={{ width: '100%', height: '100%', border: 0, background: '#fff' }} />}</div>;
}
type Mark = { p: number; r: [number, number, number, number][]; text: string; note?: string };
function Pdf({ sha, title, id: nid, narrow }: { sha: string; title: string; id: string; narrow?: boolean }) {
  const binder = useStore((s) => s.binder);
  const marks = (find(nid, binder)?.annot as Mark[] | undefined) ?? [];
  const [cur, setCur] = useState<number | null>(null);
  const saveMarks = (m: Mark[]) => patch(nid, { annot: m.length ? m : null });
  const box = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(narrow ? 0.9 : 1.25);
  const [pages, setPages] = useState(0);
  const doc = useRef<any>(null);
  const [sel, setSel] = useState('');
  useEffect(() => { let off = false; void run(async () => { const { pdf } = await import('./pdf'); const m = await api('media.get', { sha }); const d = await pdf.getDocument({ data: fromB64(m.data), ...pdf.opts }).promise; if (off) return; doc.current = d; setPages(d.numPages); }); return () => { off = true; doc.current?.destroy?.(); }; }, [sha]);
  useEffect(() => { const f = () => { const s = getSelection(); setSel(s && box.current?.contains(s.anchorNode) ? s.toString().trim() : ''); }; document.addEventListener('selectionchange', f); return () => document.removeEventListener('selectionchange', f); }, []);
  /** Markierung in Seitenmaßen ablegen, damit sie bei jedem Zoom passt. Das PDF bleibt unverändert. */
  const mark = () => {
    const s = getSelection();
    if (!s?.rangeCount) return;
    const rs = [...s.getRangeAt(0).getClientRects()].filter((r) => r.width > 1);
    const by = new Map<number, Mark>();
    for (const el of box.current!.querySelectorAll<HTMLElement>('[data-seite]')) {
      const b = el.getBoundingClientRect();
      const inside = rs.filter((r) => r.top + r.height / 2 > b.top && r.top + r.height / 2 < b.bottom);
      if (inside.length) by.set(+el.dataset.seite!, { p: +el.dataset.seite!, r: inside.map((r) => [(r.left - b.left) / zoom, (r.top - b.top) / zoom, r.width / zoom, r.height / zoom].map((x) => Math.round(x * 10) / 10) as Mark['r'][0]), text: sel.replace(/\s+/g, ' ').slice(0, 2000) });
    }
    if (by.size) { void saveMarks([...marks, ...by.values()]); s.removeAllRanges(); setCur(marks.length); }
  };
  // Auswahl in den Text ziehen: kommt dort als Zitatblock mit Quelle und Seite an
  const drag = (e: React.DragEvent) => {
    const s = clean(String(getSelection() ?? ''));
    if (!s) return;
    const p = getSelection()?.anchorNode?.parentElement?.closest<HTMLElement>('[data-seite]')?.dataset.seite ?? '?';
    const x = (y: string) => y.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    e.dataTransfer.setData('text/html', `<blockquote><p>${x(s)}</p></blockquote><p>${x(title)}, S. ${p}</p>`);
    e.dataTransfer.setData('application/x-zitat', JSON.stringify({ text: s, source: `${title}, S. ${p}` }));
    e.dataTransfer.setData('text/plain', `„${s}“ (${title}, S. ${p})`);
    e.dataTransfer.effectAllowed = 'copy';
  };
  const quote = async () => {
    const el = getSelection()?.anchorNode?.parentElement?.closest<HTMLElement>('[data-seite]');
    const id = await act('node.create', { kind: 'note', parent: await folder(), title: t('Zitat aus {0}', title) });
    if (id) { await run(() => api('scene.set', { id, doc: { type: 'doc', content: [{ type: 'blockquote', content: [{ type: 'paragraph', content: [{ type: 'text', text: clean(sel) }] }] }, { type: 'paragraph', content: [{ type: 'text', text: `${title}, S. ${el?.dataset.seite ?? '?'}` }] }] } })); toast(t('Als Notiz gespeichert')); }
  };
  return <>
    <div className="leiste"><button className="btn" onClick={() => setZoom(zoom / 1.2)} aria-label={t('Kleiner')}>−</button><span className="zahl" style={{ width: 56, textAlign: 'center' }}>{Math.round(zoom * 100)} %</span><button className="btn" onClick={() => setZoom(zoom * 1.2)} aria-label={t('Größer')}>+</button><span className="leise" style={{ marginLeft: 12 }}>{t('{0} Seiten', pages)}</span><span className="fuell" /><button className="btn" disabled={!sel} onMouseDown={(e) => e.preventDefault()} onClick={mark}>{t('Markieren')}</button><button className="btn" disabled={!sel} onMouseDown={(e) => e.preventDefault()} onClick={quote}>{t('Auswahl als Notiz')}</button></div>
    <div style={{ display: 'flex', flex: 1, minHeight: 0 }}><div className="rolle" ref={box} style={{ padding: 20 }} onDragStart={drag}>{Array.from({ length: pages }, (_, i) => <div key={i} style={{ position: 'relative', width: 'fit-content', margin: '0 auto' }}><PdfPage doc={doc.current} i={i + 1} zoom={zoom} root={box} />{marks.map((m, k) => m.p === i + 1 && m.r.map((r, j) => <button key={`${k}-${j}`} aria-label={t('Markierung: {0}', m.text.slice(0, 60))} onClick={() => setCur(k)} style={{ position: 'absolute', left: r[0] * zoom, top: r[1] * zoom, width: r[2] * zoom, height: r[3] * zoom, border: 0, padding: 0, background: k === cur ? '#ffd23f' : '#ffe98a', mixBlendMode: 'multiply', cursor: 'pointer' }} />))}</div>)}</div>
      {marks.length > 0 && !narrow && <aside className="stapel" style={{ width: 250, flex: 'none', padding: 12, borderLeft: '1px solid var(--linie)', overflow: 'auto' }}><h3>{t('Markierungen')}</h3>{marks.map((m, k) => <div key={k} className={`kommentar${k === cur ? ' jetzt' : ''}`} onClick={() => { setCur(k); box.current?.querySelector(`[data-seite="${m.p}"]`)?.scrollIntoView({ block: 'start' }); }}><div className="klein leise">{t('Seite {0}', m.p)}</div><div className="klein">„{m.text.slice(0, 180)}{m.text.length > 180 ? '…' : ''}“</div><div onClick={(e) => e.stopPropagation()}><Edit area rows={2} value={m.note} placeholder={t('Notiz')} aria-label={t('Notiz')} onSave={(v) => saveMarks(marks.map((x, i) => (i === k ? { ...x, note: v || undefined } : x)))} /></div><button className="btn klein weg" onClick={(e) => { e.stopPropagation(); setCur(null); void saveMarks(marks.filter((_, i) => i !== k)); }}>{t('Entfernen')}</button></div>)}</aside>}
    </div></>;
}
/** Trennstriche am Zeilenende und Umbrüche aus dem PDF entfernen */
const clean = (s: string) => s.replace(/-\n(\p{Ll})/gu, '$1').replace(/\s+/g, ' ').trim();
function PdfPage({ doc, i, zoom, root }: { doc: any; i: number; zoom: number; root: React.RefObject<HTMLDivElement | null> }) {
  const ref = useRef<HTMLDivElement>(null);
  const [on, setOn] = useState(false);
  const [sz, setSz] = useState<[number, number]>([612, 792]);
  useEffect(() => { const io = new IntersectionObserver((e) => setOn(e.at(-1)!.isIntersecting), { root: root.current, rootMargin: '900px' }); io.observe(ref.current!); return () => io.disconnect(); }, []); // eslint-disable-line
  useEffect(() => {
    if (!on) return;
    let task: any;
    let off = false;
    void run(async () => {
      const { pdf } = await import('./pdf');
      const p = await doc.getPage(i);
      if (off) return;
      const v1 = p.getViewport({ scale: 1 });
      setSz([v1.width, v1.height]);
      const vp = p.getViewport({ scale: zoom });
      const r = devicePixelRatio || 1;
      const c = document.createElement('canvas');
      c.width = vp.width * r; c.height = vp.height * r;
      c.style.cssText = `width:${vp.width}px;height:${vp.height}px;display:block`;
      task = p.render({ canvas: c, viewport: vp, transform: [r, 0, 0, r, 0, 0] });
      await task.promise.catch(() => {});
      if (off) return;
      const tx = document.createElement('div');
      tx.className = 'textLayer';
      tx.style.setProperty('--total-scale-factor', String(zoom));
      tx.style.setProperty('--scale-factor', String(zoom));
      ref.current?.replaceChildren(c, tx);
      await new pdf.TextLayer({ textContentSource: p.streamTextContent(), container: tx, viewport: vp }).render();
    });
    return () => { off = true; task?.cancel?.(); ref.current?.replaceChildren(); };
  }, [on, zoom, doc, i]);
  return <div ref={ref} data-seite={i} style={{ position: 'relative', width: sz[0] * zoom, height: sz[1] * zoom, margin: '0 auto 16px', background: '#fff', boxShadow: 'var(--schatten)' }} />;
}

const TYPES: [string, string][] = [['book', 'Buch'], ['article', 'Zeitschriftenaufsatz'], ['incollection', 'Beitrag im Sammelband'], ['online', 'Internetquelle'], ['thesis', 'Hochschulschrift'], ['misc', 'Sonstiges']];
const SF: Record<string, [string, string][]> = {
  book: [['publisher', 'Verlag'], ['place', 'Ort'], ['edition', 'Auflage'], ['isbn', 'ISBN']], article: [['journal', 'Zeitschrift'], ['volume', 'Band'], ['number', 'Heft'], ['pages', 'Seiten'], ['doi', 'DOI']],
  incollection: [['booktitle', 'Titel des Sammelbands'], ['editor', 'Herausgeber'], ['publisher', 'Verlag'], ['place', 'Ort'], ['pages', 'Seiten']], online: [['url', 'Adresse'], ['accessed', 'Abgerufen am (JJJJ-MM-TT)']], thesis: [['publisher', 'Hochschule'], ['place', 'Ort']], misc: [['publisher', 'Verlag'], ['url', 'Adresse']],
};
const B2: Record<string, string> = { author: 'author', editor: 'editor', title: 'title', subtitle: 'subtitle', year: 'year', date: 'year', publisher: 'publisher', address: 'place', location: 'place', journal: 'journal', journaltitle: 'journal', booktitle: 'booktitle', volume: 'volume', number: 'number', issue: 'number', pages: 'pages', edition: 'edition', doi: 'doi', url: 'url', urldate: 'accessed', isbn: 'isbn', translator: 'translator', school: 'publisher', institution: 'publisher' };
const TEX: [RegExp, string][] = [[/\{?\\"\{?([aouAOU])\}?\}?/g, '$1\u0308'], [/\{?\\'\{?(\w)\}?\}?/g, '$1\u0301'], [/\{?\\`\{?(\w)\}?\}?/g, '$1\u0300'], [/\{?\\ss\}?/g, 'ß'], [/\\([&%#_$])/g, '$1'], [/--/g, '–'], [/[{}]/g, '']];
/** BibTeX/BibLaTeX (Zotero, Citavi, Google Scholar) lesen. */
export function readBib(src: string) {
  const o: any[] = [];
  const re = /@(\w+)\s*\{\s*([^,\s]+)\s*,/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(src))) {
    const e: any = { type: { inbook: 'incollection', inproceedings: 'incollection', phdthesis: 'thesis', mastersthesis: 'thesis', webpage: 'online' }[m[1].toLowerCase()] ?? (TYPES.some((x) => x[0] === m![1].toLowerCase()) ? m[1].toLowerCase() : 'misc'), key: m[2] };
    if (/^(comment|string|preamble)$/i.test(m[1])) continue;
    let i = re.lastIndex;
    while (i < src.length) {
      const f = /^\s*,?\s*(\w+)\s*=\s*/.exec(src.slice(i));
      if (!f) break;
      i += f[0].length;
      let v = '';
      if (src[i] === '{' || src[i] === '"') { const q = src[i] === '"'; let d = q ? 0 : 1; let j = i + 1; for (; j < src.length; j++) { if (src[j] === '\\') { j++; continue; } if (src[j] === '{') d++; if (src[j] === '}') d--; if (q ? src[j] === '"' && d === 0 : d === 0) break; } v = src.slice(i + 1, j); i = j + 1; }
      else { const w = /^[^,}\s]+/.exec(src.slice(i)); v = w?.[0] ?? ''; i += v.length || 1; }
      const k = B2[f[1].toLowerCase()];
      if (k && !e[k]) { for (const [a, b] of TEX) v = v.replace(a, b); v = v.normalize('NFC').replace(/\s+/g, ' ').trim(); e[k] = k === 'year' ? (/\d{4}/.exec(v)?.[0] ?? v) : k === 'author' || k === 'editor' ? v.split(/\s+and\s+/).join('; ') : v; }
    }
    o.push(e);
  }
  return o;
}
function Sources() {
  const src = useStore((s) => s.sources);
  const [id, setId] = useState<string | null>(null);
  const [bib, setBib] = useState<string | null>(null);
  const l = Object.entries(src).sort((a, b) => (a[1].author ?? a[1].title ?? '').localeCompare(b[1].author ?? b[1].title ?? ''));
  const e = id ? src[id] : null;
  const S = (k: string, v: string) => put('sources', id!, { [k]: v });
  const add = async () => { const i = newId(); await put('sources', i, { type: 'book', key: `quelle${l.length + 1}`, title: t('Neue Quelle') }); setId(i); };
  const take = async () => { const v = readBib(bib!); const have = new Map(l.map(([i, x]) => [x.key, i])); for (const x of v) await put('sources', have.get(x.key) ?? newId(), x); setBib(null); toast(t('{0} Quellen übernommen', v.length)); };
  return (
    <div className="zwei">
      <nav><div className="zeile" style={{ marginBottom: 8, flexWrap: 'wrap' }}><button className="btn haupt" style={{ flex: '1 1 100%' }} onClick={add}>{t('Neue Quelle')}</button><button className="btn fuell" onClick={() => setBib('')}>BibTeX</button><button className="btn fuell" title={t('Bibliothek aus dem laufenden Zotero holen')} onClick={async () => { const r = await run(() => api('web.zotero')); if (r) setBib(r.bib); }}>Zotero</button></div><div className="liste">{l.map(([i, x]) => <button key={i} className={i === id ? 'an' : ''} onClick={() => setId(i)}><div className="fuell" style={{ minWidth: 0 }}><div className="kurz">{x.author || t('Ohne Verfasser')} {x.year && `(${x.year})`}</div><div className="kurz klein leise">{x.title}</div></div></button>)}</div>{!l.length && <p className="klein leise" style={{ padding: 9 }}>{t('Quellen kannst du im Text über „Einfügen, Beleg“ zitieren. Das Literaturverzeichnis entsteht von selbst. Aus Zotero: Bibliothek als BibTeX exportieren und hier einfügen.')}</p>}</nav>
      <div>{!e ? <div className="leer"><h2>{t('Quellen')}</h2><p>{t('Wähle links eine Quelle.')}</p></div> : <div className="stapel" key={id} style={{ padding: '22px 28px', maxWidth: 720 }}>
        <div className="zeile"><F l={t('Art')}><Sel v={e.type ?? 'book'} on={(v) => S('type', v)} o={TYPES.map(([k, n]) => [k, t(n)])} /></F><F l={t('Kürzel')}><Edit value={e.key} onSave={(v) => S('key', v.replace(/[^\p{L}\p{N}\-_:.]/gu, ''))} /></F></div>
        <F l={t('Verfasser')} hint={t('Nachname, Vorname; mehrere mit Strichpunkt trennen')}><Edit value={e.author} onSave={(v) => S('author', v)} /></F><F l={t('Titel')}><Edit value={e.title} onSave={(v) => S('title', v)} /></F><F l={t('Untertitel')}><Edit value={e.subtitle} onSave={(v) => S('subtitle', v)} /></F><F l={t('Jahr')}><Edit value={e.year} onSave={(v) => S('year', v)} /></F>
        {(SF[e.type ?? 'book'] ?? SF.misc).map(([k, n]) => <F key={k} l={t(n)}><Edit value={e[k]} onSave={(v) => S(k, v)} /></F>)}
        <F l={t('Notizen')}><Edit area value={e.notes} onSave={(v) => S('notes', v)} /></F><button className="btn weg" style={{ justifySelf: 'start' }} onClick={() => confirm(t('Quelle löschen?'), t('Belege im Text, die darauf zeigen, werden bei der Ausgabe als fehlend gemeldet.'), t('Löschen'), () => { void del('sources', [id!]); setId(null); })}>{t('Quelle löschen')}</button></div>}</div>
      {bib !== null && <Modal title={t('BibTeX übernehmen')} onClose={() => setBib(null)} foot={<button className="btn haupt" disabled={!readBib(bib).length} onClick={take}>{t('{0} Quellen übernehmen', readBib(bib).length)}</button>}><textarea rows={14} value={bib} aria-label="BibTeX" placeholder="@book{mann1901, …" onChange={(x) => setBib(x.target.value)} style={{ fontFamily: '"Courier Prime", monospace' }} /></Modal>}
    </div>
  );
}
