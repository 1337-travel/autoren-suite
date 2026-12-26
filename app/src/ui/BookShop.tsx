import { BookOpen, Check as Tick, Download, ExternalLink, FolderDown, LibraryBig, Search, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { api, fromB64, openExternal, pick } from '../api';
import { dt, groesse, num, t } from '../i18n';
import { act, get, project, set, toast, useStore } from '../store';
import { allowed, fail, genreName, GENRES, watchDownloads, type NewFile } from '../laeden';
import { loadShelf, onShelf, useShelf, type Buch } from '../lernen';
import { confirm, F, Modal, Sel, tone } from './kit';
import { askNet, NetzFrage } from './Netz';

type Hit = { id: string; t: string; a: string; tot: number; j?: number; l: string; g: string[]; w?: number; ue?: string; frei: boolean | null; bis: number; tipp: boolean; da: boolean };
const EXT = ['epub', 'mobi', 'azw', 'azw3', 'prc', 'fb2', 'pdf', 'docx', 'odt', 'rtf', 'txt', 'html', 'htm', 'xml', 'zip'];
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Buch als kleiner Umschlag: gleiche Farbe für denselben Titel. */
export function Einband({ b, w = 92 }: { b: { titel: string; autor: string }; w?: number }) {
  return <span className="einband" style={{ width: w, height: w * 1.5, ['--w' as any]: `${w}px`, ['--farbe' as any]: tone(b.titel + b.autor) }}><b style={{ fontSize: Math.max(9, w / 8.5) }}>{b.titel.slice(0, 70)}</b><small>{b.autor.slice(0, 40)}</small></span>;
}
/** Text aus einem PDF: Kopf- und Fußzeilen fallen weg, Zeilen werden zu Absätzen. */
async function pdfText(path: string, tick: (p: number) => void): Promise<string> {
  const { pdf } = await import('../views/pdf');
  const d = await pdf.getDocument({ data: fromB64(await api('buecher.roh', { path })), ...pdf.opts }).promise;
  const pages: { s: string; x: number; r: number }[][] = [];
  for (let i = 1; i <= d.numPages; i++) {
    const c = await (await d.getPage(i)).getTextContent();
    const l: { s: string; x: number; r: number }[] = [];
    let cur = { s: '', x: 1e9, r: 0 };
    for (const it of c.items as any[]) {
      if (it.str === undefined) continue;
      if (it.str) { cur.x = Math.min(cur.x, it.transform[4]); cur.r = Math.max(cur.r, it.transform[4] + it.width); }
      cur.s += it.str;
      if (it.hasEOL) { if (cur.s.trim()) l.push(cur); cur = { s: '', x: 1e9, r: 0 }; }
    }
    if (cur.s.trim()) l.push(cur);
    pages.push(l);
    if (i % 10 === 0) tick(i / d.numPages);
  }
  const key = (s: string) => s.replace(/\d+/g, '#').trim().toLowerCase();
  const seen = new Map<string, number>();
  pages.forEach((l) => new Set([...l.slice(0, 2), ...l.slice(-2)].map((x) => key(x.s))).forEach((k) => seen.set(k, (seen.get(k) ?? 0) + 1)));
  const often = Math.max(4, pages.length * 0.2);
  let out = '';
  for (const l0 of pages) {
    const l = l0.filter((x, i) => !((i < 2 || i > l0.length - 3) && ((seen.get(key(x.s)) ?? 0) >= often || /^[\s\d–-]+$/.test(x.s))));
    if (!l.length) continue;
    const left = [...l].sort((a, b) => a.x - b.x)[Math.floor(l.length / 3)].x;
    const right = Math.max(...l.map((x) => x.r));
    for (const x of l) {
      const last = out.trimEnd();
      const para = x.x > left + 6 || (/[.!?“”"«:]$/.test(last) && prev < right - 30);
      out = last + (para ? '\n\n' : '\n') + x.s.trim();
      prev = x.r;
    }
  }
  return out;
}
let prev = 0;
/** Eine Datei vom Rechner ins Regal stellen. */
export async function addFile(path: string, tick: (p: number) => void = () => {}): Promise<Buch> {
  if (/\.pdf$/i.test(path)) return api('buecher.dazu', { name: path.split(/[\\/]/).pop(), text: await pdfText(path, tick) });
  return api('buecher.dazu', { path });
}
/** Freie Bücher suchen, eigene dazustellen, das Vergleichsregal pflegen. */
export function BookShop({ data }: { data?: any }) {
  const [tab, setTab] = useState<string>(data?.tab ?? 'finden');
  const shelf = useShelf();
  const [fresh, setFresh] = useState<NewFile[]>([]);
  const [busy, setBusy] = useState<{ text: string; p: number } | null>(null);
  const stop = useRef(false);
  useEffect(() => { void loadShelf().catch(fail); }, []);
  useEffect(() => watchDownloads(EXT.filter((x) => !['docx', 'odt', 'rtf', 'html', 'htm', 'xml'].includes(x)), (f) => { setFresh((o) => [...f, ...o]); setTab('eigene'); }), []);
  /** Mehrere nacheinander, mit Fortschritt. Ein Fehler hält die anderen nicht auf. */
  const many = async (l: { name: string; run: (p: (x: number) => void) => Promise<Buch> }[], pause = 0) => {
    stop.current = false;
    const bad: string[] = [];
    let n = 0;
    for (const [i, x] of l.entries()) {
      if (stop.current) break;
      if (i && pause) await wait(pause);
      setBusy({ text: l.length > 1 ? t('{0} von {1}: {2}', i + 1, l.length, x.name) : x.name, p: i / l.length });
      try { const b = await x.run((p) => setBusy({ text: x.name, p: (i + p) / l.length })); await onShelf(b.id!); n++; } catch (e) { bad.push(`${x.name}: ${String((e as Error)?.message ?? e)}`); }
    }
    setBusy(null);
    await loadShelf();
    if (n) toast(n === 1 ? t('Das Buch steht im Regal.') : t('{0} Bücher stehen im Regal.', n));
    if (bad.length) fail(bad.slice(0, 3).join('\n'));
    return n;
  };
  const files = (p: string[]) => many(p.map((x) => ({ name: x.split(/[\\/]/).pop()!, run: (tick) => addFile(x, tick) }))).then((n) => { setFresh((o) => o.filter((f) => !p.includes(f.path))); if (n) setTab('regal'); });
  return <Modal wide title={t('Bücher zum Vergleichen')}><div className="laden">
    <div className="laden-kopf"><nav className="reiter" role="tablist">{([['finden', t('Freie Bücher')], ['regal', `${t('Mein Regal')} (${Object.keys(shelf).length})`], ['eigene', t('Eigene E-Books')]] as [string, string][]).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{l}</button>)}</nav></div>
    {busy && <div className="ladebalken" role="status"><span className="fuell kurz">{busy.text}</span><progress value={busy.p || undefined} max={1} aria-label={busy.text} /><button className="btn leicht" onClick={() => { stop.current = true; }}>{t('Anhalten')}</button></div>}
    {tab === 'finden' && <Free many={many} busy={!!busy} />}
    {tab === 'regal' && <Shelf more={() => setTab('finden')} start={data?.id} />}
    {tab === 'eigene' && <Own fresh={fresh} files={files} busy={!!busy} />}
  </div></Modal>;
}
function Free({ many, busy }: { many: (l: { name: string; run: () => Promise<Buch> }[], pause?: number) => Promise<number>; busy: boolean }) {
  const [q, setQ] = useState('');
  const [lang, setLang] = useState<string>(() => (/^en/.test(project().lang ?? 'de') ? 'en' : 'de'));
  const [g, setG] = useState<string>(() => get().settings.vergleich?.genre ?? '');
  const [all, setAll] = useState(false);
  const [r, setR] = useState<{ anzahl: number; treffer: Hit[] } | null>(null);
  const [n, setN] = useState(40);
  const [st, setSt] = useState<{ katalog: number | null; anzahl: number } | null>(null);
  const [load, setLoad] = useState(false);
  const shelf = useShelf();
  const state = () => void api('buecher.stand').then(setSt).catch(fail);
  useEffect(state, []);
  useEffect(() => setN(40), [q, lang, g, all]);
  useEffect(() => { let off = false; const h = setTimeout(() => void api('buecher.suchen', { q, lang, genre: g, frei: !all, limit: n }).then((x) => !off && setR(x)).catch(fail), 160); return () => { off = true; clearTimeout(h); }; }, [q, lang, g, all, n, st, shelf]);
  const take = (h: Hit) => { if (!allowed('buecher')) return askNet(); void many([{ name: h.t, run: () => api('buecher.holen', { id: h.id, genre: g || undefined }) }]); };
  const list = async () => {
    if (!allowed('buecher')) return askNet();
    setLoad(true);
    try { await api('buecher.katalog'); state(); } catch (e) { fail(e); }
    setLoad(false);
  };
  const tips = (r?.treffer ?? []).filter((x) => x.tipp && !x.da && x.frei).slice(0, 8);
  return <>
    <NetzFrage was="buecher" hosts={['www.gutenberg.org', 'aleph.gutenberg.org', 'raw.githubusercontent.com']} text={t('Suchen geht ohne Internet. Zum Holen eines Buchs braucht es eine Verbindung.')} />
    {st && !st.katalog && <div className="hinweis-gross"><LibraryBig size={22} aria-hidden /><div className="fuell"><b>{t('{0} Romane und Theaterstücke sind schon gelistet.', num(st.anzahl))}</b><p>{t('Bei Project Gutenberg gibt es rund 60.000 weitere auf Deutsch und Englisch, von Krimi bis Kinderbuch. Dafür lädt das Programm einmal die Liste (5 MB).')}</p></div><button className="btn haupt" disabled={load} onClick={list}>{load ? t('Lade die Liste …') : t('Liste laden')}</button></div>}
    <div className="laden-filter"><div className="zeile"><label className="suche-feld fuell"><Search size={15} aria-hidden /><input type="search" value={q} placeholder={t('Titel oder Autor')} aria-label={t('Buch suchen')} onChange={(e) => setQ(e.target.value)} /></label><Sel v={lang} on={setLang} aria-label={t('Sprache')} o={[['de', t('Deutsch')], ['en', t('Englisch')]]} style={{ width: 'auto' }} /><label className="haken klein"><input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} /><span>{t('Auch geschützte zeigen')}</span></label></div>
      <div className="chips" role="group" aria-label={t('Genre')}><button className="chip" aria-pressed={!g} onClick={() => setG('')}>{t('Alle')}</button>{GENRES.map(([k, l]) => <button key={k} className="chip" aria-pressed={g === k} onClick={() => setG(k)}>{t(l)}</button>)}</div></div>
    <div className="laden-liste" onScroll={(e) => { const b = e.currentTarget; if (r && b.scrollTop + b.clientHeight > b.scrollHeight - 400 && n < r.anzahl && n <= r.treffer.length) setN(n + 40); }}>
      {r && <div className="zeile"><p className="klein leise fuell" aria-live="polite">{r.anzahl === 1 ? t('1 Buch') : t('{0} Bücher', num(r.anzahl))}</p>{g && tips.length > 2 && <button className="btn" disabled={busy} title={t('Holt sie nacheinander. Daraus entsteht ein Vergleich für dieses Genre.')} onClick={() => { if (!allowed('buecher')) return askNet(); void many(tips.map((h) => ({ name: h.t, run: () => api('buecher.holen', { id: h.id, genre: g }) })), 2000); }}><Download size={14} />{t('{0} empfohlene Bücher auf einmal holen', tips.length)}</button>}</div>}
      <div className="buchliste">{r?.treffer.map((h) => <div key={h.id} className="buchzeile"><span aria-hidden><Einband b={{ titel: h.t, autor: h.a }} w={46} /></span><div className="fuell"><b>{h.t}</b><span className="leise">{h.a || t('Unbekannt')}{h.j ? `, ${h.j}` : ''}{h.ue ? `, ${t('übersetzt von {0}', h.ue)}` : ''}</span><span className="klein leise">{[h.g.slice(0, 3).map((x) => genreName(x)).filter(Boolean).join(', '), h.w ? t('{0} Wörter', num(h.w)) : ''].filter(Boolean).join(' · ')}{h.tipp && <i className="tipp-marke">{t('Empfohlen')}</i>}</span></div>
        {h.frei === true ? <span className="frei" title={t('Alle Beteiligten sind seit mehr als 70 Jahren tot.')}><Tick size={14} aria-hidden />{t('Frei')}</span> : h.frei === false ? <span className="leise klein">{t('Geschützt bis Ende {0}', h.bis - 1)}</span> : <span className="leise klein" title={t('In der Liste fehlt ein Sterbejahr, oft das der Übersetzerin. Prüf es selbst, bevor du Texte daraus weitergibst.')}>{t('Rechte unklar')}</span>}
        {h.da ? <span className="da"><Tick size={14} aria-hidden />{t('Im Regal')}</span> : <button className="btn" disabled={busy || h.frei === false} aria-label={`${t('Ins Regal')}: ${h.t}`} onClick={() => take(h)}><Download size={14} />{t('Ins Regal')}</button>}</div>)}</div>
      {r && !r.anzahl && <div className="leer-hinweis"><p>{st?.katalog ? t('Dazu gibt es nichts. Versuch es mit weniger Wörtern oder der anderen Sprache.') : t('In der kleinen Liste ist dazu nichts. Lade oben die große Liste, dort ist die Auswahl viel größer.')}</p></div>}
      <p className="klein leise">{t('Quellen: Project Gutenberg, ELTeC (CC BY 4.0) und DraCor (CC0). „Frei“ bezieht sich auf Deutschland, Österreich und die Schweiz.')}{st?.katalog ? ` ${t('Liste vom {0}.', dt(st.katalog, false))} ` : ' '}{st?.katalog && <button className="btn leicht" disabled={load} onClick={list}>{load ? t('Lade die Liste …') : t('Liste erneuern')}</button>}</p>
    </div></>;
}
const FROM: Record<string, string> = { frei: 'Freies Buch', eigen: 'Eigene Datei, nur auf diesem Rechner', mein: 'Von dir geschrieben' };
function Shelf({ more, start }: { more: () => void; start?: string }) {
  const shelf = useShelf();
  const here = useStore((s) => s.settings.vergleich?.regal) as string[] | undefined;
  const open = useStore((s) => !!s.path);
  const [sel, setSel] = useState<string | null>(start ?? null);
  const l = Object.entries(shelf).sort((a, b) => b[1].ts - a[1].ts);
  const b = sel ? shelf[sel] : null;
  if (!l.length) return <div className="leer-hinweis"><LibraryBig size={34} aria-hidden /><p>{t('Dein Regal ist noch leer. Stell fünf bis zehn Bücher hinein, die deinem ähnlich sind. Daran misst das Programm dann deinen Text.')}</p><button className="btn haupt" onClick={more}>{t('Freie Bücher ansehen')}</button></div>;
  return <div className={`laden-feld${b ? ' mit' : ''}`}><div className="laden-liste"><p className="klein leise">{open ? t('Mit Haken: Damit wird das offene Buch verglichen.') : t('Diese Bücher stehen für alle deine Projekte bereit.')}</p><div className="regalbrett">{l.map(([id, x]) => { const on = !here || here.includes(id); return <div key={id} className="stellplatz" data-an={sel === id || undefined}><button onClick={() => setSel(id)}><Einband b={x} /></button>{open && <label className="haken klein"><input type="checkbox" checked={on} aria-label={t('{0} zum Vergleichen benutzen', x.titel)} onChange={(e) => void onShelf(id, e.target.checked)} /></label>}<span className="kurz klein">{x.titel}</span></div>; })}</div></div>{b && sel && <BookCard key={sel} id={sel} b={b} close={() => setSel(null)} />}</div>;
}
function BookCard({ id, b, close }: { id: string; b: Buch; close: () => void }) {
  const [ch, setCh] = useState<{ t: string; w: number; aus: boolean; a: string }[]>([]);
  const [busy, setBusy] = useState(false);
  useEffect(() => { void api('buecher.inhalt', { id }).then(setCh).catch(fail); }, [id]);
  const save = async (patch: Record<string, unknown>) => { await act('buecher.aendern', { id, patch }); await loadShelf(); };
  const flip = async (i: number) => { const n = ch.map((c, k) => (k === i ? { ...c, aus: !c.aus } : c)); if (n.every((c) => c.aus)) return; setCh(n); setBusy(true); await act('buecher.aendern', { id, aus: n.flatMap((c, k) => (c.aus ? [String(k)] : [])) }); await loadShelf(); setBusy(false); };
  return <aside className="schrift-detail" aria-label={b.titel}><header><h3 className="fuell">{b.titel}</h3><button className="btn leicht" onClick={close}>{t('Schließen')}</button></header>
    <p className="leise">{b.autor}{b.jahr ? `, ${b.jahr}` : ''}. {t(FROM[b.art] ?? '')}{b.von ? ` (${b.von})` : ''}.</p>
    <div className="zeile"><F l={t('Genre')}><Sel v={b.genre ?? ''} on={(v) => void save({ genre: v })} o={[['', '–'], ...GENRES.map(([k, l]) => [k, t(l)] as [string, string])]} /></F><F l={t('Jahr')}><input inputMode="numeric" defaultValue={b.jahr ?? ''} onBlur={(e) => void save({ jahr: +e.target.value || null })} /></F></div>
    <p className="klein">{t('{0} Wörter in {1} Kapiteln', num(b.profil.z.laenge ?? 0), num(b.profil.z.kapitel ?? 0))}{busy ? `. ${t('Rechne neu …')}` : ''}</p>
    <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn" onClick={() => set({ modal: null, view: 'vergleich', vergleichTab: 'lesen', vergleichBuch: id })} disabled={!get().path} title={get().path ? undefined : t('Öffne dafür ein Buch.')}><BookOpen size={15} />{t('Lesen wie ein Autor')}</button>{b.url && <button className="btn leicht" onClick={() => void openExternal(b.url!)}>{t('Quelle')}<ExternalLink size={13} /></button>}<button className="btn leicht" onClick={() => confirm(t('Aus dem Regal nehmen?'), t('„{0}“ und sein Steckbrief werden von diesem Rechner gelöscht. Deine Originaldatei bleibt, wo sie ist.', b.titel), t('Entfernen'), () => void (async () => { await act('buecher.weg', { ids: [id] }); await loadShelf(); set({ modal: { name: 'buecherladen', data: { tab: 'regal' } } }); })())}><Trash2 size={14} />{t('Entfernen')}</button></div>
    <h4>{t('Was zählt mit?')}</h4><p className="klein leise">{t('Impressum, Verzeichnisse und Werbung hat das Programm schon abgewählt. Stimmt etwas nicht, ändere es hier.')}</p>
    <div className="kapitelwahl">{ch.map((c, i) => <label key={i} className="haken klein"><input type="checkbox" checked={!c.aus} disabled={busy} onChange={() => void flip(i)} /><span className="fuell kurz" title={c.a}>{c.t || c.a.slice(0, 50) || t('Ohne Titel')}</span><span className="leise zahl">{num(c.w)}</span></label>)}</div></aside>;
}
const SITES: [string, string, string][] = [['Standard Ebooks', 'https://standardebooks.org/ebooks', 'Englische Klassiker, sehr sorgfältig gesetzt. Nimm die Fassung „Compatible epub“.'], ['Projekt Gutenberg-DE', 'https://www.projekt-gutenberg.org', 'Größte deutsche Sammlung. Nur für dich privat, deshalb lädt das Programm dort nicht selbst.'], ['Wikisource', 'https://de.wikisource.org', 'Geprüfte Texte. Links unter „Herunterladen“ gibt es EPUB.'], ['StoryWeaver', 'https://storyweaver.org.in', 'Moderne Kinderbücher mit freier Lizenz, in vielen Sprachen.'], ['OAPEN', 'https://www.oapen.org', 'Moderne Fachbücher, frei zu lesen.']];
function Own({ fresh, files, busy }: { fresh: NewFile[]; files: (p: string[]) => Promise<void>; busy: boolean }) {
  const recent = useStore((s) => s.prefs.recent) as any[] | undefined;
  const path = useStore((s) => s.path);
  const off = useStore((s) => !!s.prefs.downloadsAus);
  const mine = (recent ?? []).filter((r) => r.path !== path).slice(0, 8);
  return <div className="laden-liste"><p>{t('Die besten Vergleiche sind die Bücher, die heute in deinem Genre gelesen werden. Stell E-Books dazu, die du gekauft hast. Sie bleiben auf diesem Rechner und werden nirgendwohin geschickt.')}</p>
    {fresh.length > 0 ? <section className="gefunden"><h3><FolderDown size={18} aria-hidden />{t('Gerade heruntergeladen')}</h3>{fresh.map((f) => <div key={f.path} className="zeile"><span className="fuell kurz">{f.name}</span><span className="leise klein">{groesse(f.size)}</span><button className="btn haupt" disabled={busy} onClick={() => void files([f.path])}>{t('Ins Regal')}</button></div>)}</section> : !off && <p className="warten"><i aria-hidden />{t('Warte auf neue E-Books im Download-Ordner …')}</p>}
    <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn haupt" disabled={busy} onClick={async () => { const f = await pick({ mode: 'open', title: t('E-Book wählen'), filters: [{ name: t('Bücher'), extensions: EXT }] }); if (f) await files([f]); }}>{t('E-Book auswählen …')}</button><button className="btn" disabled={busy} onClick={async () => { const d = await pick({ mode: 'folder', title: t('Ordner mit E-Books') }); if (!d) return; const l = await api('buecher.dateien', { dir: d }).catch(fail); if (l?.length) await files(l); else if (l) toast(t('In diesem Ordner liegt kein E-Book, das gelesen werden kann.'), 'fehler'); }}>{t('Ganzen Ordner einlesen …')}</button></div>
    <p className="klein leise">{t('Geht: EPUB, Kindle (MOBI, AZW3), PDF, FB2, Word, OpenDocument, RTF, HTML und Text. Geht nicht: Bücher mit Kopierschutz. Das Programm erkennt ihn und sagt Bescheid. Thalia, Hugendubel und viele Verlage verkaufen E-Books auch ohne, dann steht „Wasserzeichen“ dabei.')}</p>
    {mine.length > 0 && <><h3>{t('Deine eigenen Bücher')}</h3><p className="klein leise">{t('Klingt der zweite Band noch wie der erste? Stell deine anderen Projekte dazu.')}</p><div className="chips">{mine.map((r) => <button key={r.path} className="chip" disabled={busy} onClick={() => void (async () => { const b = await act('buecher.projekt', { dir: r.path }); if (b) { await onShelf(b.id); await loadShelf(); toast(t('Das Buch steht im Regal.')); } })()}>{r.title}</button>)}</div></>}
    <h3>{t('Gute Adressen')}</h3><div className="adressen">{SITES.map(([n, u, d]) => <button key={n} onClick={() => void openExternal(u)}><b>{n}<ExternalLink size={13} aria-hidden /></b><span className="leise">{t(d)}</span></button>)}</div></div>;
}
export const openBooks = (d?: any) => set({ modal: { name: 'buecherladen', data: d } });
