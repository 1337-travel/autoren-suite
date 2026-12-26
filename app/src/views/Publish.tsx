import { More } from './More';
import { Cover } from './Umschlag';
import { Blurb, Price } from './Verkauf';
import { Listen } from './Listen';
import { Catalogue, Ways } from './Ways';
import { Device, FontGallery, PrintGallery, THEME, ThemeGallery } from './Gallery';
import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { api, mediaFile, openExternal, pick, showInFolder } from '../api';
import { dt, groesse, komma, num, t } from '../i18n';
import { te } from '../meldungen';
import { act, flushAll, manuscript, project, put, refresh, reloadScenes, run, set, setPrefs, toast, useStore, walk, type BNode } from '../store';
import { Check, Checks, confirm, Edit, F, Num, Sel, Head } from '../ui/kit';
import { layoutOf, SIZES, sizeOf, vorlagen, vorlagenDa, type Vorlagen } from '../buchseiten';
import { Pic } from './Codex';
import { loadLib, takeToBook, useLib } from '../laeden';
import { openFonts } from '../ui/FontShop';

type Vorl = Vorlagen;
/** Angaben einer Druckerei, die nicht in der Liste steht, etwa für Offset- oder Dünndruck. */
function OwnPrinter({ l, set }: { l: any; set: (p: any) => void }) {
  const o = { name: '', min: 1, max: 0, multiple: 4, bleed: 3, gutter: 13, outer: 10, ink: 300, gsm: 80, volume: 1.3, board: 0.5, ...(l.own_print ?? {}) };
  const S = (p: any) => set({ own_print: { ...o, ...p } });
  const N = (k: string, n: string, step = 1, hint?: string) => <F l={n} hint={hint}><Num v={o[k]} min={0} step={step} on={(v) => S({ [k]: v })} /></F>;
  return <div className="stapel" style={{ gap: 8, borderLeft: '2px solid var(--linie)', paddingLeft: 10 }}><p className="klein leise">{t('Trag ein, was die Druckerei in ihrem Angebot nennt. Rücken, Ränder und Prüfung richten sich danach.')}</p>
    <F l={t('Name')}><Edit value={o.name} onSave={(v) => S({ name: v })} /></F>
    <div className="zeile">{N('gsm', t('Papier (g/m²)'))}{N('volume', t('Volumen (cm³/g)'), 0.05)}</div>
    <p className="klein leise">{t('Dünndruckpapier hat 30 bis 50 g/m² und ein Volumen um 1,0, Werkdruckpapier 80 bis 90 g/m² und 1,3 bis 2,0. 1.000 Seiten werden so {0} mm dick.', ((o.gsm * o.volume) / 2).toFixed(0).replace('.', komma()))}</p>
    <div className="zeile">{N('board', t('Einband am Rücken (mm)'), 0.1)}{N('max', t('Höchstens Seiten'), 10)}</div>
    <div className="zeile">{N('multiple', t('Seiten teilbar durch'))}{N('bleed', t('Beschnitt (mm)'), 0.5)}</div>
    <div className="zeile">{N('gutter', t('Bund mindestens (mm)'), 0.5)}{N('outer', t('Rand mindestens (mm)'), 0.5)}</div>
    {N('ink', t('Farbauftrag höchstens (%)'), 10)}
  </div>;
}
const PRINTER: [string, string][] = [['kdp', 'Amazon KDP'], ['ingram', 'IngramSpark'], ['bod', 'BoD'], ['epubli', 'epubli'], ['tolino', 'tolino media'], ['tredition', 'tredition'], ['eigen', 'Andere Druckerei …'], ['pdf', 'Ohne Dienstleister']];
export const save = async (ext: string, name: string) => { const n = await api<string>('export.name'); return pick({ mode: 'save', title: t('Speichern unter'), name: `${n}${name}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] }); };
export const done = (path: string) => toast(t('Gespeichert: {0}', path.split(/[\\/]/).pop()!), 'ok', { label: t('Im Ordner zeigen'), run: () => void showInFolder(path) });

export function Publish() {
  const tab = useStore((s) => s.seite);
  const [tpl, setTpl] = useState(vorlagenDa());
  useEffect(() => { if (!tpl) void run(async () => setTpl(await vorlagen())); }, []); // eslint-disable-line
  if (!tpl) return <div className="leer">{t('Lade …')}</div>;
  return tab === 'druck' ? <Print tpl={tpl} /> : tab === 'umschlag' ? <Cover tpl={tpl} /> : tab === 'ebook' ? <Ebook tpl={tpl} /> : tab === 'klappentext' ? <Blurb /> : tab === 'preis' ? <Price /> : tab === 'mehr' ? <More /> : tab === 'meta' ? <Meta tpl={tpl} /> : tab === 'word' ? <Word /> : tab === 'leser' ? <Readers /> : tab === 'hoeren' ? <Listen /> : tab === 'text' ? <Text /> : tab === 'katalog' ? <Catalogue /> : <Ways />;
}
export { layoutOf };

function Print({ tpl }: { tpl: Vorl }) {
  const saved = useStore((s) => s.settings.layout) ?? {};
  const binder = useStore((s) => s.binder);
  const lock = useStore((s) => s.settings.sperre) ?? {};
  const l = useMemo(() => { const x = layoutOf(saved, tpl.templates); return x.template === 'drehbuch' && lock.pages?.length ? { ...x, locked: lock.pages } : x; }, [saved, tpl, lock]);
  const own = saved.eigene ?? {};
  const S = (p: any) => put('settings', 'layout', { eigene: { ...own, ...p } });
  const [r, setR] = useState<any>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const [v, setV] = useState(0);
  const [bd, setBd] = useState(0);
  const [gal, setGal] = useState(false);
  const [fg, setFg] = useState(false);
  const key = JSON.stringify(l);
  useEffect(() => {
    let off = false;
    const h = setTimeout(async () => {
      setBusy(true);
      try { await flushAll(); const x = await api('layout.run', { layout: l, print: true }); if (!off) { setR(x); setErr(''); setV((n) => n + 1); void put('settings', 'layout', { seiten: x.pages, woerter: x.words, ...(x.max ? { max: x.max } : {}), baende: x.bands?.map((b: any) => b.pages) ?? null }); } } catch (e) { if (!off) setErr(te((e as Error).message)); }
      if (!off) setBusy(false);
    }, 350);
    return () => { off = true; clearTimeout(h); };
  }, [key, binder === null]); // eslint-disable-line
  const bands: any[] | undefined = r?.bands;
  const cur = Math.min(bd, (bands?.length ?? 1) - 1);
  const rep = bands ? bands[cur]?.report : r?.report;
  const size = sizeOf(l)?.[0] ?? '';
  const out = async (mode: string, standard = 'x1a') => {
    const p = await save('pdf', mode === 'druck' ? ` ${t('Druck')}` : '');
    if (!p) return;
    setBusy(true);
    const x = await run(() => api('export.pdf', { path: p, layout: l, mode, standard, accessible: mode !== 'druck' }));
    setBusy(false);
    if (x) { if (mode === 'druck') setR(x.bands ? { ...r, bands: r.bands.map((b: any) => ({ ...b, report: x.bands.find((y: any) => y.nr === b.nr)?.report ?? b.report })) } : { ...r, report: x.report }); x.errors ? toast(t('Gespeichert. Offene Punkte laut Prüfung: {0}. Bitte links nachsehen, bevor du die Datei hochlädst.', x.errors), 'fehler') : done(p); }
  };
  const lockPages = () => run(async () => { await flushAll(); const pages = await api('layout.lock', { layout: l }); await put('settings', 'sperre', { pages, date: Date.now() }); toast(t('Seiten gesperrt')); });
  const mm = (k: string, n: string) => <F l={n}><Num v={l[k]} min={0} max={60} step={0.5} on={(x) => S({ [k]: x })} /></F>;
  const sp = l.template === 'drehbuch';
  const fonts = useFonts(tpl.fonts);
  const csl = useStore((s) => s.settings.csl?.name) as string | undefined;
  return (
    <div className="zwei" style={{ gridTemplateColumns: '340px minmax(0,1fr)' }}>
      <nav><div className="stapel" style={{ padding: 6 }}>
        <F l={t('Gestaltung')}><Sel v={saved.vorlage ?? tpl.templates[0].id} on={(x) => { const d = tpl.templates.find((y) => y.id === x)?.layout.template === 'drehbuch'; void put('settings', 'layout', { vorlage: x, eigene: d || sp ? {} : { printer: l.printer, binding: l.binding, paper: l.paper } }); }} o={tpl.templates.map((x) => [x.id, t(x.name)])} /></F>
        {!sp && <button className="btn" onClick={() => setGal(true)}>{t('Alle Gestaltungen ansehen')}</button>}{gal && <PrintGallery tpl={tpl.templates} cur={saved.vorlage ?? tpl.templates[0].id} pick={(x) => void put('settings', 'layout', { vorlage: x, eigene: { printer: l.printer, binding: l.binding, paper: l.paper } })} close={() => setGal(false)} />}
        {!sp && <F l={t('Druckerei')}><Sel v={l.printer} on={(x) => S({ printer: x })} o={PRINTER.map(([k, n]) => [k, t(n)])} /></F>}
        {!sp && l.printer === 'eigen' && <OwnPrinter l={l} set={S} />}
        {!sp && l.printer !== 'pdf' && l.printer !== 'eigen' && <p className="klein leise">{tpl.printers[l.printer]?.checked ? <>{t('Vorgaben zuletzt beim Anbieter geprüft am {0}.', dt(new Date(tpl.printers[l.printer].checked).getTime(), false))} <a href="#" onClick={(e) => { e.preventDefault(); void openExternal(tpl.printers[l.printer].source); }}>{t('Quelle ansehen')}</a></> : t('Diese Vorgaben sind nicht beim Anbieter geprüft. Bitte vor dem Druck dort nachsehen.')}</p>}
        {!sp && <F l={t('Endformat')}><Sel v={size} on={(x) => { const s = SIZES.find((y) => y[0] === x); if (s) void S({ width: s[2], height: s[3] }); }} o={[...(size ? [] : [['', `${l.width} × ${l.height} mm`] as [string, string]]), ...SIZES.map((s) => [s[0], s[1]] as [string, string])]} /></F>}
        {!sp && <div className="zeile"><F l={t('Einband')}><Sel v={l.binding} on={(x) => S({ binding: x })} o={[['taschenbuch', t('Taschenbuch')], ['hardcover', t('Hardcover')]]} /></F><F l={t('Papier')}><Sel v={l.paper} on={(x) => S({ paper: x })} o={[['creme', t('Creme')], ['weiss', t('Weiß')]]} /></F></div>}
        {!sp && <details open><summary>{t('Schrift')}</summary><div className="stapel" style={{ paddingTop: 8 }}><F l={t('Text')}><div className="zeile"><Sel v={l.font} on={(x) => withFont(x, (f) => S({ font: f }))} o={fonts.map((f) => [f, f])} /><button className="btn" onClick={() => setFg(true)}>{t('Ansehen')}</button></div></F>{fg && <FontGallery fonts={fonts} own={fonts.filter((f) => !tpl.fonts.includes(f))} cur={l.font} pick={(x) => withFont(x, (f) => S({ font: f }))} close={() => setFg(false)} />}<F l={t('Überschriften')}><Sel v={l.heading_font} on={(x) => withFont(x, (f) => S({ heading_font: f }))} o={[['', t('wie Text')], ...fonts.map((f) => [f, f] as [string, string])]} /></F><OwnFonts /><div className="zeile"><F l={t('Größe (pt)')}><Num v={l.size} min={7} max={24} step={0.1} on={(x) => S({ size: x })} /></F><F l={t('Zeilenabstand (pt)')}><Num v={l.leading} min={8} max={40} step={0.1} on={(x) => S({ leading: x })} /></F></div><Check l={t('Blocksatz')} v={l.justify} on={(x) => S({ justify: x })} /><Check l={t('Silbentrennung')} v={l.hyphenate} on={(x) => S({ hyphenate: x })} /></div></details>}
        {!sp && <details><summary>{t('Kapitel und Szenen')}</summary><div className="stapel" style={{ paddingTop: 8 }}>
          <F l={t('Kapitelanfang')}><Sel v={l.chapter_style} on={(x) => S({ chapter_style: x })} o={[['zentriert', t('Zentriert')], ['links', t('Links')], ['gross', t('Große Zahl')], ['schlicht', t('Schlicht, kursiv')], ['linie', t('Mit Linien')], ['nummer', t('Nummer und Titel in einer Zeile')]]} /></F>
          <F l={t('Kapitelnummer')}><Sel v={l.chapter_number} on={(x) => S({ chapter_number: x })} o={[['keine', t('Keine')], ['nummer', '1, 2, 3'], ['wort', t('Kapitel Eins')], ['kapitel', t('Kapitel 1')]]} /></F>
          <F l={t('Kapitel beginnen')}><Sel v={l.chapter_start} on={(x) => S({ chapter_start: x })} o={[['rechts', t('immer rechts')], ['neue', t('auf der nächsten Seite')]]} /></F>
          <F l={t('Zwischen zwei Szenen')}><Sel v={l.scene_sep} on={(x) => S({ scene_sep: x })} o={[['***', '* * *'], ['leer', t('Leerzeile')], ['❦', '❦'], ['~', '~'], ['—', '—'], ['#', '#']]} /></F>
          <Check l={t('Großer Anfangsbuchstabe')} v={l.drop_cap} on={(x) => S({ drop_cap: x })} /><Check l={t('Erste Wörter in Kapitälchen')} v={l.first_caps} on={(x) => S({ first_caps: x })} /></div></details>}
        {!sp && <Ornaments l={l} set={S} />}
        {!sp && <details><summary>{t('Seiten und Ränder')}</summary><div className="stapel" style={{ paddingTop: 8 }}>
          <F l={t('Kopfzeile')}><Sel v={l.header} on={(x) => S({ header: x })} o={[['aussen', t('Außen')], ['mitte', t('Mitte')], ['keine', t('Keine')]]} /></F><F l={t('Seitenzahl')}><Sel v={l.folio} on={(x) => S({ folio: x })} o={[['unten', t('Unten Mitte')], ['aussen', t('Unten außen')], ['oben', t('Oben')], ['keine', t('Keine')]]} /></F>
          <div className="zeile">{mm('inner', t('Innen (mm)'))}{mm('outer', t('Außen (mm)'))}</div><div className="zeile">{mm('top', t('Oben (mm)'))}{mm('bottom', t('Unten (mm)'))}</div><span className="klein leise">{t('0 heißt automatisch: Der innere Rand richtet sich dann nach Seitenzahl und Druckerei.')}</span>
          <Check l={t('Bilder bis an den Rand (Anschnitt)')} v={l.bleed} on={(x) => S({ bleed: x })} /><Check l={t('Farbig drucken')} v={l.color} on={(x) => S({ color: x })} /><Check l={t('Schnittmarken (nur wenn die Druckerei sie verlangt)')} v={l.marks} on={(x) => S({ marks: x })} />
          <F l={t('Druckprofil')} hint={t('FOGRA39 passt für fast alle Druckereien. Verlangt deine ein anderes, wähle hier ihre CMYK-Datei.')}><div className="zeile"><Sel v={l.icc ? 'eigen' : ''} on={(x) => { if (!x) S({ icc: '', icc_name: '' }); }} o={[['', 'Coated FOGRA39'], ...(l.icc ? [['eigen', l.icc_name || t('Eigenes Profil')] as [string, string]] : [])]} /><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: t('Eigenes Druckprofil (.icc)'), filters: [{ name: 'ICC', extensions: ['icc', 'icm'] }] }); const r = f && (await run(() => api('layout.icc', { path: f }))); if (r) S({ icc: r.sha, icc_name: r.name }); }}>{t('Eigenes …')}</button></div></F></div></details>}
        {!sp && <details><summary>{t('Verzeichnisse und Anfang')}</summary><div className="stapel" style={{ paddingTop: 8 }}><Check l={t('Titelseite')} v={l.title_page} on={(x) => S({ title_page: x })} /><Check l={t('Impressum')} v={l.copyright_page} on={(x) => S({ copyright_page: x })} /><Check l={t('Inhaltsverzeichnis')} v={l.toc} on={(x) => S({ toc: x })} /><Check l={t('Register, wenn es Einträge gibt')} v={l.index} on={(x) => S({ index: x })} /><F l={t('Zitierstil')} hint={t('Gilt für PDF, E-Book und Word.')}><div className="zeile"><Sel v={l.cite_style} on={(x) => S({ cite_style: x })} o={[...(csl ? [['datei', csl] as [string, string]] : []), ...tpl.styles]} /><button className="btn" title={t('Stildatei aus dem Zotero-Verzeichnis (zotero.org/styles)')} onClick={async () => { const f = await pick({ mode: 'open', title: t('Eigener Zitierstil (.csl)'), filters: [{ name: 'CSL', extensions: ['csl'] }] }); const r = f && (await act('layout.style', { path: f })); if (r) S({ cite_style: 'datei' }); }}>{t('Eigener …')}</button></div></F><Check l={t('Abbildungsverzeichnis')} v={l.figures_list} on={(x) => S({ figures_list: x })} /><F l={t('Widmung')}><Edit value={l.dedication} onSave={(x) => S({ dedication: x })} /></F><F l={t('Anmerkungen')}><Sel v={l.notes === 'end' ? 'end' : 'fuss'} on={(x) => S({ notes: x })} o={[['fuss', t('Als Fußnoten')], ['end', t('Am Ende des Buchs')]]} /></F></div></details>}
        {!sp && <Volumes l={l} r={r} set={S} busy={busy} cur={cur} show={setBd} />}
        {sp && <details open><summary>{t('Fassung')}</summary><div className="stapel" style={{ paddingTop: 8 }}><F l={t('Name in der Kopfzeile')}><Edit value={l.revision} placeholder={t('z. B. Blau, 24.12.2026')} onSave={(x) => S({ revision: x })} /></F>
          {lock.pages?.length ? <><p className="klein">{t('Seiten sind gesperrt seit {0}. Neuer Text bekommt Zwischenseiten wie 12A, gestrichene Seiten werden zu 12-13.', dt(lock.date))}</p><div className="zeile"><button className="btn fuell" disabled={busy} onClick={lockPages}>{t('Neu sperren')}</button><button className="btn fuell" disabled={busy} onClick={() => put('settings', 'sperre', { pages: null, date: null })}>{t('Sperre aufheben')}</button></div></>
            : <><p className="klein leise">{t('Sperre die Seiten, sobald das Drehbuch verteilt ist. Dann behält jede Seite ihre Nummer, auch wenn du weiterschreibst.')}</p><button className="btn" disabled={busy || !r} onClick={lockPages}>{t('Seiten sperren')}</button></>}</div></details>}
        {rep && <section className="stapel" style={{ gap: 6 }}><h3>{bands ? t('Prüfung, Band {0}', cur + 1) : t('Prüfung')}</h3><Checks v={rep.checks} />{rep.spine != null && <p className="klein leise">{t('Rücken {0} mm, ganzer Umschlag {1} × {2} mm.', rep.spine.toFixed(1).replace('.', komma()), rep.cover_width.toFixed(1).replace('.', komma()), rep.cover_height.toFixed(1).replace('.', komma()))}{rep.spine_estimated && ` ${t('Geschätzt, vor dem Druck beim Dienstleister nachrechnen.')}`}</p>}<p className="klein leise">{t('Vorgaben der Druckereien, Stand {0}.', dt(new Date(tpl.date).getTime(), false))}</p></section>}
        <div className="stapel klebt"><button className="btn haupt" disabled={busy || !r} onClick={() => out('druck')}>{bands ? t('Druck-PDFs aller Bände speichern') : t('Druck-PDF speichern')}</button><div className="zeile"><button className="btn fuell" disabled={busy || !r} onClick={() => out('schirm')}>{t('PDF zum Lesen')}</button><button className="btn fuell" disabled={busy || !r} title="PDF/X-3:2002" onClick={() => out('druck', 'x3')}>PDF/X-3</button></div></div>
      </div></nav>
      <div style={{ position: 'relative' }}>{err ? <div className="leer"><p>{err}</p></div> : r ? <Pages key={`${v}-${cur}`} papier={l.paper} n={bands ? bands[cur].pages : r.pages} band={cur} head={bands && <Sel v={String(cur)} on={(x) => setBd(+x)} aria-label={t('Band')} style={{ width: 230, flex: 'none' }} o={bands.map((b, i) => [String(i), `${t('Band')} ${b.nr}${b.title ? `: ${b.title}` : ''}`])} />} w={l.width} h={l.height} busy={busy} ms={r.millis ?? rep.millis} /> : <div className="leer">{t('Setze dein Buch …')}</div>}</div>
    </div>
  );
}
/** Mitgelieferte Schriften und die eigenen dieses Buchs. */
export function useFonts(base: string[]) {
  const own = useStore((s) => s.settings.schriften);
  const lib = useLib();
  useEffect(() => { void loadLib().catch(() => {}); }, []);
  return useMemo(() => [...new Set([...Object.values(own ?? {}).map((f: any) => f?.family).filter(Boolean), ...Object.values(lib).map((f) => f.family), ...base])] as string[], [own, base, lib]);
}
/** Erst die Schrift ins Projekt legen, dann auswählen, sonst setzt der Satz mit einer Ersatzschrift. */
export const withFont = (f: string, then: (f: string) => unknown) => void run(async () => { await takeToBook(f); await run(refresh); then(f); });
function OwnFonts() {
  const own = useStore((s) => s.settings.schriften) ?? {};
  const list = Object.entries(own).filter(([, f]: any) => f?.family) as [string, any][];
  const add = async () => { const f = await pick({ mode: 'open', title: t('Eigene Schrift (.ttf, .otf)'), filters: [{ name: t('Schriften'), extensions: ['ttf', 'otf'] }] }); const r = f && (await act('layout.font', { path: f })); if (!r) return; r.embed ? toast(t('„{0}“ ist jetzt in der Liste der Schriften.', r.family)) : toast(t('Laut Datei darf „{0}“ nicht eingebettet werden. Frag den Hersteller nach einer Lizenz für Bücher.', r.family), 'fehler'); };
  return <div className="stapel" style={{ gap: 4 }}><button className="btn" onClick={add}>{t('Eigene Schrift hinzufügen …')}</button><button className="btn" onClick={() => openFonts()}>{t('Schriften holen …')}</button>{list.length > 0 && <p className="klein leise">{t('Dazu gehört auch die kursive und die fette Datei. Achte auf die Lizenz für Druck und E-Book.')}</p>}{list.map(([k, f]) => <div key={k} className="zeile klein"><span className="fuell kurz">{f.family} {f.weight}{f.italic ? ` ${t('kursiv')}` : ''}{f.embed === false && <b style={{ color: 'var(--rot)' }}> {t('Einbetten nicht erlaubt')}</b>}</span><button className="btn leicht" onClick={() => put('settings', 'schriften', { [k]: null })}>{t('Entfernen')}</button></div>)}</div>;
}
/** Schmuck für Sonderausgaben: Bilder am Kapitelanfang und zwischen Szenen, Rahmen, Farbschnitt. */
function Ornaments({ l, set }: { l: any; set: (p: any) => unknown }) {
  const Pick = ({ k, name }: { k: string; name: string }) => <div className="zeile">{l[k] && l[k] !== 'karte' && <Pic sha={l[k]} alt="" size={34} />}<label className="btn">{l[k] && l[k] !== 'karte' ? t('Anderes Bild') : name}<input type="file" hidden accept="image/png,image/jpeg" onChange={async (e) => { const f = e.target.files?.[0]; const m = f && (await run(() => mediaFile(f))); if (m) set({ [k]: m.sha }); }} /></label>{l[k] && <button className="btn leicht" onClick={() => set({ [k]: '' })}>{t('Entfernen')}</button>}</div>;
  const edge = !!(l.edge_color || l.edge_image);
  return <details open={!!(l.chapter_image || l.sep_image || edge || (l.frame && l.frame !== 'keine'))}><summary>{t('Schmuck')}</summary><div className="stapel" style={{ paddingTop: 8 }}>
    <F l={t('Bild am Kapitelanfang')}><Sel v={l.chapter_image === 'karte' ? 'karte' : l.chapter_image ? 'eins' : ''} on={(x) => set({ chapter_image: x === 'eins' ? l.chapter_image : x })} o={[['', t('Keins')], ...(l.chapter_image && l.chapter_image !== 'karte' ? [['eins', t('Dasselbe Bild vor jedem Kapitel')] as [string, string]] : []), ['karte', t('Das Bild der Karteikarte des Kapitels')]]} /></F>
    {l.chapter_image !== 'karte' && <Pick k="chapter_image" name={t('Bild für alle Kapitel wählen')} />}
    {l.chapter_image && <F l={t('Platz')}><Sel v={l.chapter_image_place} on={(x) => set({ chapter_image_place: x })} o={[['kopf', t('Über dem Titel')], ['seite', t('Hinter der ganzen ersten Seite')]]} /></F>}
    <div className="feld"><span>{t('Bild zwischen zwei Szenen')}</span></div><Pick k="sep_image" name={t('Bild wählen')} />
    <F l={t('Rahmen um die Seite')}><Sel v={l.frame} on={(x) => set({ frame: x })} o={[['keine', t('Keiner')], ['linie', t('Eine Linie')], ['doppelt', t('Doppelte Linie')], ['ecken', t('Nur Ecken')]]} /></F>
    <F l={t('Farbschnitt')} hint={edge ? t('Wird als Streifen am Seitenrand mitgedruckt. Braucht farbigen Druck und Anschnitt, beides ist jetzt eingeschaltet.') : undefined}><Sel v={l.edge_image ? 'bild' : l.edge_color ? 'farbe' : ''} on={(x) => set(x === 'farbe' ? { edge_color: l.edge_color || '#7a1f3d', edge_image: '', color: true, bleed: true } : { edge_color: '', edge_image: '' })} o={[['', t('Keiner')], ['farbe', t('Eine Farbe')], ...(l.edge_image ? [['bild', t('Ein Bild')] as [string, string]] : [])]} /></F>
    {l.edge_color && <input type="color" aria-label={t('Farbe des Schnitts')} value={l.edge_color} style={{ width: '100%', height: 32 }} onChange={(e) => set({ edge_color: e.target.value })} />}
    <div className="zeile"><label className="btn">{l.edge_image ? t('Anderes Bild') : t('Bild über den Schnitt legen')}<input type="file" hidden accept="image/png,image/jpeg" onChange={async (e) => { const f = e.target.files?.[0]; const m = f && (await run(() => mediaFile(f))); if (m) set({ edge_image: m.sha, edge_color: '', color: true, bleed: true }); }} /></label>{l.edge_image && <button className="btn leicht" onClick={() => set({ edge_image: '' })}>{t('Entfernen')}</button>}</div>
    {edge && <Check l={t('Auch oben und unten')} v={l.edge_all} on={(x) => set({ edge_all: x })} />}
    <F l={t('Verszeilen zählen')}><Sel v={String(l.verse_numbers ?? 0)} on={(x) => set({ verse_numbers: +x })} o={[['0', t('Nicht zählen')], ['5', t('Jede fünfte Zeile')], ['10', t('Jede zehnte Zeile')]]} /></F>
  </div></details>;
}
/** Aufteilung in Bände: vorschlagen, verschieben, benennen. */
export type Band = { start: string; title: string; isbn: string };
function Volumes({ l, r, set, busy, cur, show }: { l: any; r: any; set: (p: any) => unknown; busy: boolean; cur: number; show: (n: number) => void }) {
  const binder = useStore((s) => s.binder);
  const list: Band[] = l.bands ?? [];
  const [n, setN] = useState(0);
  const [wait, setWait] = useState(false);
  const chapters = useMemo(() => { const m = manuscript(binder); const o: BNode[] = []; if (m) walk(m.children, (x) => { if (x.trashed || x.compile === false) return false; if (['part', 'chapter', 'folder', 'front', 'back'].includes(x.kind)) o.push(x); }); return o; }, [binder]);
  const pages: number[] = r?.bands?.map((b: any) => b.pages) ?? [];
  const suggest = async () => {
    setWait(true);
    await flushAll();
    const p = await run(() => api('layout.propose', { layout: l, count: n }));
    setWait(false);
    if (!p) return;
    if (p.bands.length < 2) return toast(t('{0} Seiten passen in einen Band. Wähle eine Anzahl, wenn du trotzdem teilen willst.', num(p.total)));
    void set({ bands: p.bands.map((b: any, i: number) => ({ start: b.start, title: list[i]?.title ?? '', isbn: list[i]?.isbn ?? '' })) });
  };
  const edit = (i: number, x: Partial<Band>) => set({ bands: list.map((b, k) => (k === i ? { ...b, ...x } : b)) });
  const drop = (i: number) => { const v = list.filter((_, k) => k !== i); show(0); void set({ bands: v.length < 2 ? [] : v }); };
  const max = r?.max ?? 0;
  const need = !list.length && max > 0 && r?.pages > max;
  return <details open={list.length > 0 || need}><summary>{t('Bände')}{list.length > 1 ? ` (${list.length})` : ''}</summary><div className="stapel" style={{ paddingTop: 8 }}>
    {need && <p className="klein" style={{ color: 'var(--rot)' }}>{t('Dein Buch hat {0} Seiten. Diese Druckerei bindet höchstens {1}.', num(r.pages), num(max))}</p>}
    <div className="zeile"><Sel v={String(n)} on={(x) => setN(+x)} aria-label={t('Anzahl der Bände')} o={[['0', t('So wenige wie nötig')], ...[2, 3, 4, 5, 6, 7, 8, 9, 10].map((x) => [String(x), t('{0} Bände', x)] as [string, string])]} /><button className="btn" disabled={busy || wait} onClick={suggest}>{wait ? t('Rechne …') : t('Aufteilen')}</button></div>
    {list.map((b, i) => <div key={i} className="stapel" style={{ gap: 6, borderTop: '1px solid var(--linie)', paddingTop: 8 }}>
      <div className="zeile"><button className="btn leicht" aria-pressed={cur === i} style={{ fontWeight: 600, padding: '0 4px' }} onClick={() => show(i)}>{t('Band')} {i + 1}</button><span className="klein leise fuell zahl">{pages[i] ? t('{0} Seiten', num(pages[i])) : ''}</span>{i > 0 && <button className="btn leicht" title={t('Diesen Band mit dem davor zusammenlegen')} onClick={() => drop(i)}>{t('Zusammenlegen')}</button>}</div>
      {i > 0 && <F l={t('Beginnt mit')}><Sel v={b.start} on={(x) => edit(i, { start: x })} o={[...(chapters.some((c) => c.id === b.start) ? [] : [[b.start, t('(gelöscht)')] as [string, string]]), ...chapters.slice(1).map((c) => [c.id, c.title || t('Ohne Titel')] as [string, string])]} /></F>}
      <F l={t('Titel des Bands')}><Edit value={b.title} placeholder={t('nicht nötig')} onSave={(x) => edit(i, { title: x })} /></F><F l="ISBN"><Edit value={b.isbn} onSave={(x) => edit(i, { isbn: x })} /></F></div>)}
    {list.length > 1 && <>
      <F l={t('Seitenzahlen')}><Sel v={l.band_pages} on={(x) => set({ band_pages: x })} o={[['weiter', t('laufen durch alle Bände')], ['neu', t('beginnen in jedem Band neu')]]} /></F>
      <F l={t('Register')}><Sel v={l.band_index} on={(x) => set({ band_index: x })} o={[['letzter', t('Gesamtregister im letzten Band')], ['alle', t('Gesamtregister in jedem Band')], ['jeder', t('Jeder Band nur mit seinen Einträgen')]]} /></F>
      <Check l={t('Überblick über alle Bände am Anfang')} v={l.band_toc} on={(x) => set({ band_toc: x })} /><Check l={t('„Ende von Band I“ am Schluss')} v={l.band_end} on={(x) => set({ band_end: x })} />
      <button className="btn leicht" onClick={() => { show(0); void set({ bands: [] }); }}>{t('Wieder ein Band')}</button></>}
  </div></details>;
}
const Leaf = memo(function Leaf({ i, w, h, band }: { i: number; w: number; h: number; band: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const [src, setSrc] = useState('');
  useEffect(() => {
    let url = '';
    const io = new IntersectionObserver((e) => { if (e.at(-1)!.isIntersecting && !url) { url = '-'; void run(async () => { const s = await api<string | null>('layout.page', { i, band }); if (s) { url = URL.createObjectURL(new Blob([s], { type: 'image/svg+xml' })); setSrc(url); } }); } }, { rootMargin: '900px' });
    io.observe(ref.current!);
    return () => { io.disconnect(); if (url.length > 1) URL.revokeObjectURL(url); };
  }, [i, band]);
  return <div ref={ref} style={{ width: w, height: h }}>{src && <img src={src} alt={t('Seite {0}', i + 1)} style={{ width: '100%', height: '100%', display: 'block' }} draggable={false} />}</div>;
});
function Pages({ papier, n, w, h, busy, ms, band = 0, head }: { papier?: string; n: number; w: number; h: number; busy: boolean; ms: number; band?: number; head?: ReactNode }) {
  const [z, setZ] = useState(2.1);
  const [go, setGo] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const W = w * z;
  const H = h * z;
  const sp: number[][] = [[-1, 0]];
  for (let i = 1; i < n; i += 2) sp.push([i, i + 1 < n ? i + 1 : -1]);
  return <>
    <div style={{ position: 'sticky', top: 0, zIndex: 3, display: 'flex', gap: 8, alignItems: 'center', padding: '8px 14px', background: 'var(--tisch)' }}><span className="zahl leise fuell" style={{ whiteSpace: 'nowrap' }}>{busy ? t('Setze …') : t('{0} Seiten', num(n))}</span>{head}<label className="zeile klein">{t('Seite')}<input value={go} style={{ width: 60 }} aria-label={t('Gehe zu Seite')} onChange={(e) => setGo(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') box.current?.querySelector(`[data-s="${Math.floor(+go / 2)}"]`)?.scrollIntoView({ block: 'start' }); }} /></label><button className="btn" aria-label={t('Kleiner')} onClick={() => setZ(Math.max(0.7, z / 1.25))}>−</button><button className="btn" aria-label={t('Größer')} onClick={() => setZ(Math.min(6, z * 1.25))}>+</button></div>
    <div className="seiten" data-farbe={papier} ref={box}>{sp.map(([a, b], k) => <div key={k} data-s={k} className="bogen" style={{ margin: '0 14px', scrollMarginTop: 60 }}>{[a, b].map((i, s) => (i < 0 ? <span key={s} style={{ width: W }} /> : <Leaf key={i} i={i} w={W} h={H} band={band} />))}</div>)}</div></>;
}

const FEST: [string, string, [number, number]][] = [['quer', 'Querformat 4:3', [1024, 768]], ['hoch', 'Hochformat 3:4', [768, 1024]], ['quadrat', 'Quadratisch', [1000, 1000]]];
function Ebook({ tpl }: { tpl: Vorl }) {
  const e = useStore((s) => s.settings.ebook) ?? {};
  const useSaved = useStore((s) => s.settings.layout) ?? {};
  const S = (k: string, v: unknown) => put('settings', 'ebook', { [k]: v });
  const [r, setR] = useState<any>(null);
  const [last, setLast] = useState<string | null>(null);
  const [ver, setVer] = useState(0);
  const [gal, setGal] = useState(false);
  const [busy, setBusy] = useState(false);
  const p = project();
  const lay = layoutOf(useSaved, tpl.templates);
  const bands: Band[] = lay.bands?.length > 1 ? lay.bands : [];
  const [bd, setBd] = useState(0);
  const nr = bands.length ? bd : 0;
  const opts = { store: e.store ?? 'generisch', theme: e.theme ?? 'klassik', cover: e.cover ?? '', cover_alt: e.cover_alt || `${t('Titelbild')}: ${p.title ?? ''}`, scene_sep: e.scene_sep ?? '* * *', chapter_number: e.chapter_number ?? 'keine', drop_cap: !!e.drop_cap, toc_page: !!e.toc_page, print_isbn: p.isbn ?? '', isbn: nr ? (e.bandIsbn?.[nr] ?? '') : (e.isbn ?? ''), ...(e.schmuck !== false && !e.fest ? { chapter_image: lay.chapter_image ?? '', sep_image: lay.sep_image ?? '' } : {}), fixed: e.fest ? FEST.find((x) => x[0] === e.fest)?.[2] ?? [0, 0] : [0, 0] };
  const fonts = useFonts(tpl.fonts);
  // Eine Datei je Händler, jede mit den Links dieses Ladens
  const every = async () => {
    const d = await pick({ mode: 'folder', title: t('Ordner für die E-Books') });
    if (!d) return;
    setBusy(true);
    await flushAll();
    let bad = 0;
    await run(async () => {
      const n = await api<string>('export.name');
      const sep = d.includes('\\') ? '\\' : '/';
      for (const [k, l] of [['kindle', 'Amazon'], ['tolino', 'tolino'], ['apple', 'Apple'], ['kobo', 'Kobo'], ['generisch', '']]) {
        const x = await api('export.epub', { path: `${d}${sep}${n}${l ? ` ${l}` : ''}${nr ? ` ${t('Band')} ${nr}` : ''}.epub`, opts: { ...opts, store: k }, font: e.font || undefined, layout: lay, band: nr });
        if (x.errors) bad++;
      }
      bad ? toast(t('Gespeichert, aber mit Fehlern. Siehe Prüfung.'), 'fehler') : done(d);
    });
    setBusy(false);
  };
  const go = async (path?: string) => { setBusy(true); await flushAll(); const x = await run(() => api('export.epub', { path, keep: !path, opts, font: e.font || undefined, layout: path || nr ? lay : undefined, band: nr })); setBusy(false); if (x) { setR(x); if (!path) setVer((n) => n + 1); if (path) setLast(path); if (path) x.errors ? toast(t('Gespeichert, aber mit Fehlern. Siehe Prüfung.'), 'fehler') : done(path); } };
  useEffect(() => { void go(); }, [JSON.stringify(opts), e.font, nr]); // eslint-disable-line
  return <div className="zwei" style={{ gridTemplateColumns: '350px minmax(0,1fr)' }}>
    <nav className="einstell"><div className="stapel" style={{ padding: 8 }}>
      {bands.length > 0 && <F l={t('Umfang')} hint={t('Ein E-Book kennt keine Seitengrenze, alles in einer Datei ist meist besser.')}><Sel v={String(nr)} on={(v) => setBd(+v)} o={[['0', t('Alle Bände in einem E-Book')], ...bands.map((b, i) => [String(i + 1), t('Nur Band {0}', i + 1)] as [string, string])]} /></F>}
      <F l={t('Für')}><Sel v={opts.store} on={(v) => S('store', v)} o={[['generisch', t('Alle Händler')], ['kindle', 'Amazon Kindle'], ['tolino', 'tolino'], ['apple', 'Apple Books'], ['kobo', 'Kobo']]} /></F>
      <F l={t('Aufbau')} hint={e.fest ? t('Ganzseitige Bilder und Doppelseiten werden zu eigenen Seiten, der Text dazwischen steht auf Textseiten. Leser können die Schrift nicht ändern.') : undefined}><Sel v={e.fest ?? ''} on={(v) => S('fest', v)} o={[['', t('Fließender Text (Romane, Sachbücher)')], ...FEST.map(([k, n]) => [k, `${t('Bilderbuch mit festen Seiten')}: ${t(n)}`] as [string, string])]} /></F>
      {!e.fest && (lay.chapter_image || lay.sep_image) && <Check l={t('Schmuckbilder aus dem gedruckten Buch übernehmen')} v={e.schmuck !== false} on={(v) => S('schmuck', v)} />}
      {!e.fest && <F l={t('Aussehen')}><div className="zeile"><Sel v={opts.theme} on={(v) => S('theme', v)} o={Object.entries(THEME).map(([k, v]) => [k, t(v)] as [string, string])} /><button className="btn" onClick={() => setGal(true)}>{t('Alle ansehen')}</button></div></F>}{gal && <ThemeGallery opts={opts} pick={(v) => void S('theme', v)} close={() => setGal(false)} />}
      <F l={t('Eingebettete Schrift')} hint={t('Leser können die Schrift in ihrem Gerät trotzdem ändern.')}><Sel v={e.font ?? ''} on={(v) => withFont(v, (f) => S('font', f))} o={[['', t('Keine (Schrift des Lesegeräts)')], ...fonts.map((f) => [f, f] as [string, string])]} /></F>
      <div className="zeile"><label className="btn">{opts.cover ? t('Anderes Titelbild') : t('Titelbild wählen')}<input type="file" hidden accept="image/png,image/jpeg" onChange={async (x) => { const f = x.target.files?.[0]; const m = f && (await run(() => mediaFile(f))); if (m) void S('cover', m.sha); }} /></label>{opts.cover && <button className="btn" onClick={() => S('cover', '')}>{t('Entfernen')}</button>}</div>
      <F l={t('Beschreibung des Titelbilds')}><Edit value={e.cover_alt} placeholder={opts.cover_alt} onSave={(v) => S('cover_alt', v)} /></F>
      <F l={t('ISBN des E-Books')} hint={t('Eine eigene, nicht die des gedruckten Buchs. Amazon braucht keine.')}><Edit value={opts.isbn} onSave={(v) => (nr ? S('bandIsbn', { ...(e.bandIsbn ?? {}), [nr]: v }) : S('isbn', v))} /></F>
      <div className="zeile"><F l={t('Kapitelnummer')}><Sel v={opts.chapter_number} on={(v) => S('chapter_number', v)} o={[['keine', t('Keine')], ['nummer', '1, 2, 3'], ['wort', t('Kapitel 1')]]} /></F><F l={t('Zwischen zwei Szenen')}><Sel v={opts.scene_sep} on={(v) => S('scene_sep', v)} o={[['* * *', '* * *'], ['leer', t('Leerzeile')], ['❦', '❦'], ['~', '~']]} /></F></div>
      <Check l={t('Großer Anfangsbuchstabe')} v={opts.drop_cap} on={(v) => S('drop_cap', v)} /><Check l={t('Inhaltsverzeichnis auch als Seite vorn')} v={opts.toc_page} on={(v) => S('toc_page', v)} />
      <button className="btn haupt" disabled={busy} onClick={async () => { const f = await save('epub', nr ? ` ${t('Band')} ${nr}` : ''); if (f) await go(f); }}>{t('E-Book speichern')}</button>
      <button className="btn" disabled={busy} onClick={every}>{t('Eine Datei je Händler speichern')}</button>
    <h3>{t('Prüfung')}</h3>{r ? <><Checks v={r.checks} /><p className="klein leise">{t('Größe')}: {groesse(r.size)}</p></> : <p className="leise">{t('Prüfe …')}</p>}<p className="klein leise">{t('Das E-Book enthält Bildbeschreibungen, Sprachangaben und Gliederung für Vorleseprogramme, wie es das Barrierefreiheitsstärkungsgesetz verlangt.')}</p><Outside last={last} /></div></nav>
    <div style={{ padding: 22 }}><Device version={ver} /></div>
  </div>;
}
/** Angaben für VLB, Großhandel, Nationalbibliothek und die Formulare der Händler. */
function Meta({ tpl }: { tpl: Vorl }) {
  const m = useStore((s) => s.settings.meldung) ?? {};
  const saved = useStore((s) => s.settings.layout) ?? {};
  const eb = useStore((s) => s.settings.ebook) ?? {};
  const pr = useStore((s) => s.settings.project) ?? {};
  const l = useMemo(() => layoutOf(saved, tpl.templates), [saved, tpl]);
  const S = (k: string, v: unknown) => put('settings', 'meldung', { [k]: v });
  const [r, setR] = useState<any>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => { let off = false; const h = setTimeout(async () => { await flushAll(); const x = await run(() => api('meta.check', { layout: l })); if (!off && x) setR(x); }, 300); return () => { off = true; clearTimeout(h); }; }, [JSON.stringify([m, l, eb, pr, saved.seiten])]); // eslint-disable-line
  const E = (n: string, k: string, ph = '', hint?: string, area = false) => <F l={n} hint={hint}><Edit area={area} rows={3} value={/^price_/.test(k) ? String(m[k] ?? '').replace('.', komma()) : m[k]} placeholder={ph && !/ /.test(ph) ? t('z. B. {0}', ph) : ph} onSave={(v) => S(k, v)} /></F>;
  const onix = async () => { const f = await save('xml', ' ONIX'); if (f && (await run(() => api('meta.onix', { path: f, layout: l })))) done(f); };
  const dnb = async () => {
    const d = await pick({ mode: 'folder', title: t('Ordner für die Ablieferung') });
    if (!d) return;
    setBusy(true);
    await run(async () => {
      const x = await api('meta.dnb', { dir: d, layout: l });
      const n = await api<string>('export.name');
      const sep = x.dir.includes('\\') ? '\\' : '/';
      if (!m.no_ebook) await api('export.epub', { path: `${x.dir}${sep}${n}.epub`, layout: l, font: eb.font || undefined, opts: { store: 'generisch', theme: eb.theme ?? 'klassik', cover: eb.cover ?? '', cover_alt: eb.cover_alt || `${t('Titelbild')}: ${pr.title ?? ''}`, scene_sep: eb.scene_sep ?? '* * *', chapter_number: eb.chapter_number ?? 'keine', drop_cap: !!eb.drop_cap, print_isbn: pr.isbn ?? '', isbn: eb.isbn ?? '' } });
      await api('export.pdf', { path: `${x.dir}${sep}${n}.pdf`, layout: l, mode: 'schirm', accessible: true });
      done(x.dir);
    });
    setBusy(false);
  };
  const im = r?.images;
  const kdp = !im ? '' : im.all - im.deco === 0 ? t('Keine Bilder mit Aussage im Buch') : im.alt >= im.all - im.deco ? t('Alle Bilder mit Aussage haben eine Beschreibung') : im.alt === 0 ? t('Kein Bild hat eine Beschreibung') : t('Nur einige Bilder haben eine Beschreibung');
  return <div className="ansicht"><Head h={t('Metadaten')} p={t('Diese Angaben gehen als ONIX-Datei an das VLB oder deinen Großhändler. Bei Amazon, tolino und anderen trägst du sie im Formular ein.')} /><div style={{ display: 'grid', gridTemplateColumns: 'minmax(300px, 460px) minmax(280px, 440px)', gap: 44 }}>
    <div className="stapel">
      <div className="zeile"><F l={t('Erscheint am')}><input type="date" value={/^\d{4}-\d\d-\d\d$/.test(m.date ?? '') ? m.date : ''} onChange={(e) => S('date', e.target.value || null)} /></F>{E(t('Auflage'), 'edition', '1')}</div>
      <div className="zeile">{E(t('Preis gedruckt (€)'), 'price_print', '14,90')}{E(t('Preis E-Book (€)'), 'price_ebook', '4,99')}</div>
      <div className="zeile">{E(t('Österreich gedruckt (€)'), 'price_print_at')}{E(t('Österreich E-Book (€)'), 'price_ebook_at')}</div>
      <div className="zeile">{E(t('Warengruppe'), 'wgs', '112', t('Drei Ziffern, zum Beispiel 112 Gegenwartsliteratur, 121 Krimis, 130 Science-Fiction und Fantasy.'))}{E(t('Thema-Kategorie'), 'thema', 'FBA', t('Weltweites Schema, zum Beispiel FBA, FF Krimi, FM Fantasy, FR Liebe.'))}</div>
      {E(t('Schlagwörter'), 'keywords', t('mit Komma trennen'))}{E(t('Kurzbeschreibung (höchstens 350 Zeichen)'), 'short', '', undefined, true)}
      <div className="zeile">{E(t('Reihe'), 'series')}{E(t('Nummer in der Reihe'), 'series_nr')}</div>
      <details><summary>{t('Weitere Beteiligte')}</summary><div className="stapel" style={{ paddingTop: 8 }}>{E(t('Illustration'), 'illustrator')}{E(t('Übersetzung'), 'translator')}{E(t('Originalsprache (Kürzel)'), 'orig_lang', 'en')}{E(t('Herausgabe'), 'editor')}{E(t('Über die Autorin oder den Autor'), 'bio', '', undefined, true)}<div className="zeile">{E('ISNI', 'isni')}{E('ORCID', 'orcid')}</div></div></details>
      <details><summary>{t('Alter, Ort, Lieferant')}</summary><div className="stapel" style={{ paddingTop: 8 }}><div className="zeile">{E(t('Alter von'), 'age_from')}{E(t('bis'), 'age_to')}</div><div className="zeile">{E(t('Verlagsort'), 'city')}{E(t('Land (Kürzel)'), 'country', 'DE')}</div>{E(t('Ausgeliefert durch'), 'supplier', t('leer: der Verlag selbst'))}{E(t('E-Mail für Fragen'), 'mail')}<F l={t('Kopierschutz des E-Books')}><Sel v={m.drm ?? ''} on={(v) => S('drm', v)} o={[['', t('Keiner')], ['wasserzeichen', t('Digitales Wasserzeichen')], ['hart', t('Harter Kopierschutz (DRM)')]]} /></F></div></details>
      <Check l={t('Es gibt kein gedrucktes Buch')} v={!!m.no_print} on={(v) => S('no_print', v)} /><Check l={t('Es gibt kein E-Book')} v={!!m.no_ebook} on={(v) => S('no_ebook', v)} />
    </div>
    <div className="stapel" style={{ alignContent: 'start' }}>
      <h3>{t('Prüfung')}</h3>{r ? <Checks v={r.checks.length ? r.checks : [['ok', 'Alle Angaben sind da.']]} /> : <p className="leise">{t('Prüfe …')}</p>}
      {r?.products.map((p: any) => <p key={p.isbn} className="klein"><b>{p.name}</b> {p.isbn}{p.pages ? `, ${t('{0} Seiten', num(p.pages))}` : ''}{p.price ? `, ${p.price.replace('.', komma())} €` : ''}</p>)}
      <button className="btn haupt" disabled={!r?.products.length} onClick={onix}>{t('ONIX-Datei speichern')}</button>
      <button className="btn" disabled={busy || !r} onClick={dnb}>{busy ? t('Stelle zusammen …') : t('Paket für die Nationalbibliothek')}</button>
      <p className="klein leise">{t('E-Book, PDF und ein Blatt mit allen Angaben für das Webformular der DNB, in einem Ordner.')}</p>
      <h3 style={{ marginTop: 10 }}>{t('Barrierefreiheit')}</h3>
      <F l={t('Barrierefreiheitsstärkungsgesetz (BFSG)')} hint={t('Kleinstunternehmen haben weniger als 10 Beschäftigte und höchstens 2 Millionen Euro Umsatz oder Bilanzsumme im Jahr. Auf Nachfrage musst du das belegen können. Das ist keine Rechtsberatung.')}><Sel v={m.bfsg ?? ''} on={(v) => S('bfsg', v)} o={[['', t('Keine Ausnahme, das E-Book ist barrierefrei')], ['klein', t('Ausnahme als Kleinstunternehmen')]]} /></F>
      {m.bfsg === 'klein' && <div className="zeile">{E(t('Beschäftigte'), 'staff', '1')}{E(t('Umsatz im Jahr'), 'turnover')}</div>}
      <button className="btn" onClick={async () => { const f = await save('docx', ' BFSG'); if (f && (await run(() => api('meta.bfsg', { path: f, layout: l })))) done(f); }}>{t('Nachweis als Word-Datei speichern')}</button>
      {im && <div className="stapel" style={{ gap: 4 }}><b className="klein">{t('Was du bei den Händlern ankreuzt')}</b><p className="klein">Amazon KDP, <i>{t('Funktionen für Barrierefreiheit')}</i>: {kdp}</p><p className="klein">tolino media: {r.fixed ? t('Vorlesbar, Schrift nicht anpassbar') : t('Vorlesbar, Darstellung anpassbar, Navigation über Inhaltsverzeichnis')}{im.alt >= im.all - im.deco ? `, ${t('WCAG 2.1 AA')}` : ''}</p><p className="klein leise">{t('{0} Bilder, davon {1} mit Beschreibung und {2} nur Schmuck.', im.all, im.alt, im.deco)}</p></div>}
    </div>
  </div></div>;
}
/** Prüfung mit EPUBCheck oder Ace, wenn die Programme auf diesem Rechner liegen. */
function Outside({ last }: { last: string | null }) {
  const p = useStore((s) => s.prefs);
  const [r, setR] = useState<{ tool: string; errors: number; messages: { level: string; id: string; text: string; where: string }[] } | null>(null);
  const [busy, setBusy] = useState('');
  const go = async (w: 'epubcheck' | 'ace') => { const f = last ?? await pick({ mode: 'open', title: t('E-Book wählen'), filters: [{ name: 'EPUB', extensions: ['epub'] }] }); if (!f) return; setBusy(w); setR(null); setR(await run(() => api('export.epubcheck', { path: f, with: w })) ?? null); setBusy(''); };
  const P = (k: 'epubcheck' | 'ace', name: string, hint: string) => <F l={name} hint={p[k] ? undefined : hint}><div className="zeile"><input readOnly value={p[k] ?? ''} placeholder={t('nicht eingerichtet')} /><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: name }); if (f) await setPrefs({ [k]: f }); }}>{t('Wählen')}</button>{p[k] && <button className="btn haupt" disabled={!!busy} onClick={() => go(k)}>{busy === k ? t('Prüfe …') : t('Prüfen')}</button>}</div></F>;
  return <details open={!!(p.epubcheck || p.ace)}><summary>{t('Mit eigenen Prüfprogrammen prüfen')}</summary><div className="stapel" style={{ paddingTop: 10 }}>
    {P('epubcheck', 'EPUBCheck', t('Das Prüfprogramm des W3C, das auch die Händler benutzen. Lade es von w3.org/publishing/epubcheck, entpacke es und wähle hier epubcheck.jar. Es braucht Java.'))}
    {P('ace', 'Ace by DAISY', t('Prüft die Barrierefreiheit. Braucht Node. Wähle hier die Programmdatei ace.'))}
    {r && <div className="stapel" style={{ gap: 6 }}><b>{r.tool}: {!r.messages.length ? t('keine Fehler und keine Warnungen') : t('{0} Fehler, {1} Warnungen', r.errors, r.messages.length - r.errors)}</b>{r.messages.slice(0, 40).map((m, i) => <p key={i} className="klein"><b style={{ color: m.level === 'fehler' ? 'var(--rot)' : undefined }}>{m.id}</b> {m.text} <span className="leise">{m.where}</span></p>)}</div>}
  </div></details>;
}
function Expose() {
  const x = useStore((s) => s.settings.expose) ?? {};
  const [open, setOpen] = useState(false);
  const E = (l: string, k: string, area = false, ph = '') => <F l={l}><Edit area={area} rows={3} value={x[k]} placeholder={ph} onSave={(v) => put('settings', 'expose', { [k]: v })} /></F>;
  const go = async () => { await flushAll(); const f = await save('docx', ` ${t('Exposé')}`); const r = f && (await run(() => api('export.expose', { path: f }))); if (r) r.missing ? toast(t('Gespeichert. {0} Szenen haben noch keine Zusammenfassung und fehlen in der Handlung.', r.missing)) : done(f!); };
  return <section className="stapel" style={{ borderTop: '1px solid var(--linie)', padding: '18px 0' }}><div className="zeile"><div className="fuell"><h3>{t('Exposé')}</h3><p className="leise" style={{ maxWidth: '62ch', marginTop: 4 }}>{t('Eckdaten, Hauptfiguren aus dem Codex und die Handlung aus deinen Zusammenfassungen, als Word-Datei zum Weiterbearbeiten.')}</p></div><button className="btn" onClick={() => setOpen(!open)}>{t('Angaben')}</button><button className="btn" onClick={go}>{t('Exposé speichern')}</button></div>
    {open && <div className="stapel" style={{ gridTemplateColumns: '1fr 1fr' }}>{E(t('Genre'), 'genre')}{E(t('Zielgruppe'), 'audience')}{E(t('Stand'), 'state', false, t('z. B. Rohfassung fertig'))}{E(t('Vergleichstitel'), 'comparable')}{E(t('Worum es geht (leer: Beschreibung)'), 'premise', true)}{E(t('Über dich'), 'bio', true)}</div>}</section>;
}
function Word() {
  const cites = useStore((s) => Object.keys(s.sources).length > 0);
  const [zotero, setZotero] = useState(false);
  const go = async (layout: string, name: string, extra = {}) => { await flushAll(); const f = await save('docx', name); if (f && (await run(() => api('export.docx', { path: f, layout, ...extra })))) done(f); };
  const C = (h: string, x: string, b: string, f: () => void, main = false) => <section className="stapel" style={{ borderTop: '1px solid var(--linie)', padding: '18px 0', gridTemplateColumns: 'minmax(0,1fr) auto', alignItems: 'center' }}><div><h3>{h}</h3><p className="leise" style={{ maxWidth: '62ch', marginTop: 4 }}>{x}</p></div><button className={main ? 'btn haupt' : 'btn'} onClick={f}>{b}</button></section>;
  return <div className="ansicht"><Head h={t('Word und Normseite')} p={t('Für alle, die am Text weiterarbeiten oder ihn beurteilen: Lektorat, Verlag und Agentur.')} /><div className="zeilen" style={{ maxWidth: 860 }}>
    {C(t('Fürs Lektorat'), t('Word-Datei mit eingeschalteter Änderungsverfolgung. Kommt sie zurück, erscheinen alle Korrekturen und Kommentare hier als Vorschläge, auch wenn du inzwischen weitergeschrieben hast.'), t('Word-Datei speichern'), () => go('lektorat', ` ${t('Lektorat')}`), true)}
    <section className="stapel" style={{ borderTop: '1px solid var(--linie)', padding: '18px 0', gridTemplateColumns: 'minmax(0,1fr) auto', alignItems: 'center' }}><div><h3>{t('Zurück aus dem Lektorat')}</h3><p className="leise" style={{ marginTop: 4 }}>{t('Die bearbeitete Word-Datei einlesen und Änderung für Änderung entscheiden.')}</p></div><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', filters: [{ name: 'Word', extensions: ['docx'] }] }); if (f) set({ modal: { name: 'wordzurueck', data: { path: f } } }); }}>{t('Datei wählen')}</button></section>
    {C(t('Zum Weitergeben'), t('Saubere Word-Datei ohne Vorschläge und Kommentare, mit fertigem Literaturverzeichnis. Zum Weiterbearbeiten außerhalb des Programms.'), t('Speichern'), () => go('rein', '', { zotero: cites && zotero }))}
    {cites && <div style={{ marginTop: -10, paddingBottom: 16 }}><Check l={t('Belege als aktive Zotero-Felder')} v={zotero} on={setZotero} /><p className="klein leise">{t('Nur, wenn du in Word mit Zotero weiterarbeitest. Zusammen mit der Änderungsverfolgung kann Word dabei Fehler machen.')}</p></div>}
    {C(t('Normseite'), t('30 Zeilen zu 60 Anschlägen, Schreibmaschinenschrift. Das übliche Format für Verlage und Agenturen im deutschsprachigen Raum.'), t('Normseiten speichern'), () => go('normseite', ` ${t('Normseiten')}`))}
    <Expose />
    {C(t('US-Manuskript, modern'), t('Shunn-Format mit Times, doppelter Zeilenabstand, Letter.'), t('Speichern'), () => go('shunn_modern', ' Manuscript'))}
    {C(t('US-Manuskript, klassisch'), t('Shunn-Format mit Courier und Unterstreichungen statt Kursiv.'), t('Speichern'), () => go('shunn_classic', ' Manuscript'))}
  </div></div>;
}
function Text() {
  const go = async (ext: string, format: string) => { await flushAll(); const f = await save(ext, ''); if (f && (await run(() => api('export.text', { path: f, format })))) done(f); };
  const L: [string, string, () => void][] = [['Markdown (.md)', t('Für andere Programme und Archive'), () => go('md', 'md')], [t('Reiner Text (.txt)'), t('Ohne Auszeichnungen'), () => go('txt', 'txt')], ['Fountain (.fountain)', t('Drehbuch als Textdatei'), () => go('fountain', 'fountain')], ['Final Draft (.fdx)', t('Drehbuch für Final Draft'), () => go('fdx', 'fdx')],
    [t('Alles als Ordner'), t('Jede Szene als Markdown-Datei, dazu Codex, Plot und Quellen'), async () => { const d = await pick({ mode: 'folder', title: t('Alles als Ordner') }); const r = d && (await run(() => api('mirror.write', { dir: d }))); if (r) toast(t('{0} Dateien geschrieben', r.files)); }],
    [t('Sicherung (.zip)'), t('Das ganze Projekt, wieder einlesbar'), async () => { const d = await pick({ mode: 'folder', title: t('Sicherung (.zip)') }); const r = d && (await run(() => api('backup.now', { dir: d }))); if (r) done(r.path); }]];
  return <div className="ansicht"><Head h={t('Andere Formate')} p={t('Dein Buch gehört dir: So nimmst du den Text in jedes andere Programm mit.')} /><div className="zeilen" style={{ maxWidth: 860 }}>{L.map(([a, b, f]) => <section key={a} className="stapel" style={{ borderTop: '1px solid var(--linie)', padding: '14px 0', gridTemplateColumns: 'minmax(0,1fr) auto', alignItems: 'center' }}><div><h3>{a}</h3><p className="leise" style={{ marginTop: 2 }}>{b}</p></div><button className="btn" aria-label={`${t('Speichern')}: ${a}`} onClick={f}>{t('Speichern')}</button></section>)}</div></div>;
}

/** Nur mit eigenem Server (Einstellung `eigener_server`, ohne Schalter in der Oberfläche). Leseprobe als Link über den eigenen Server: verschlüsselt, Rückmeldungen kommen von selbst zurück. */
function ReaderLinks({ ids, r }: { ids: string[]; r: any }) {
  const p = useStore((s) => s.prefs);
  const [l, setL] = useState<any[]>([]);
  const [server, setServer] = useState<string>(p.leser_server ?? '');
  const [invite, setInvite] = useState('');
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { void run(async () => setL(await api('reader.portals'))); }, []);
  const make = async () => {
    setBusy(true);
    await flushAll();
    const x = await run(() => api('reader.publish', { ids, greeting: r.greeting ?? '', questions: r.questions ?? '', server, invite, name }));
    setBusy(false);
    if (x) { setL(x); setName(''); void setPrefs({ leser_server: server }); toast(t('Link angelegt')); }
  };
  const fetchNew = async () => {
    setBusy(true);
    await flushAll();
    const x = await run(() => api<any[]>('reader.fetch'));
    setBusy(false);
    if (!x) return;
    if (!x.length) return toast(t('Noch keine neuen Rückmeldungen.'));
    await refresh(); reloadScenes();
    toast(x.map((y) => t('{0}: {1} Anmerkungen eingelesen', y.name, y.comments)).join('\n'));
    setL(await api('reader.portals'));
  };
  return <details open={l.length > 0}><summary>{t('Oder als Link verschicken')}</summary><div className="stapel" style={{ paddingTop: 10 }}>
    <p className="leise">{t('Der Text liegt verschlüsselt auf deinem Abgleich-Server. Lesen kann ihn nur, wer den ganzen Link hat. Ein Link im Browser ist trotzdem schwächer geschützt als die Datei, weil die Seite selbst vom Server kommt.')}</p>
    {l.map((x) => <div key={x.id} className="kommentar" style={{ cursor: 'default' }}><b>{x.name || t('Leseprobe')}</b><div className="klein leise">{dt(x.datum)}, {num(x.woerter)} {t('Wörter')}, {t('{0} Rückmeldungen', x.antworten)}</div><div className="zeile"><input readOnly aria-label={t('Link')} value={x.link} onFocus={(e) => e.target.select()} /><button className="btn klein" onClick={() => run(async () => { await navigator.clipboard.writeText(x.link); toast(t('Kopiert')); })}>{t('Kopieren')}</button><button className="btn klein weg" onClick={() => confirm(t('Leseprobe vom Server löschen?'), t('Der Link führt danach ins Leere. Noch nicht abgeholte Rückmeldungen gehen verloren.'), t('Löschen'), () => void run(async () => setL(await api('reader.unpublish', { id: x.id }))))}>{t('Löschen')}</button></div></div>)}
    {l.length > 0 && <button className="btn haupt" disabled={busy} onClick={fetchNew}>{t('Neue Rückmeldungen holen')}</button>}
    <F l={t('Name der Leseprobe')}><input value={name} placeholder={t('z. B. Runde 1, Lena und Tom')} onChange={(e) => setName(e.target.value)} /></F>
    <div className="zeile"><F l={t('Adresse des Servers')}><input value={server} placeholder="https://" onChange={(e) => setServer(e.target.value)} /></F><F l={t('Einladungscode, falls verlangt')}><input value={invite} onChange={(e) => setInvite(e.target.value)} /></F></div>
    <button className="btn" disabled={busy || !server.trim()} onClick={make}>{busy ? t('Verschlüssele …') : t('Link anlegen')}</button>
  </div></details>;
}
/** Was man den Testlesern dazu schreibt. Die Datei selbst geht als Anhang mit, dafür braucht es keinen Server. */
function Nachricht() {
  const title = String(project().title ?? '');
  const text = t('Hallo!\n\nIm Anhang ist mein Buch „{0}“. So liest du es:\n1. Speichere die Datei auf deinem Rechner und öffne sie mit einem Doppelklick. Sie geht im Browser auf.\n2. Klick auf einen Absatz, wenn dir etwas auffällt, und schreib es dazu.\n3. Klick am Ende auf „Rückmeldung als Datei speichern“ und schick mir die Datei zurück, die dabei entsteht.\n\nDanke, dass du mitliest!', title);
  return <details><summary>{t('So kommt die Datei zu deinen Testlesern')}</summary><div className="stapel" style={{ paddingTop: 10 }}>
    <p>{t('Häng sie an eine E-Mail an oder leg sie in deine Cloud, etwa Dropbox, OneDrive oder iCloud, und verschick den Link von dort. Diesen Text kannst du dazuschreiben:')}</p>
    <textarea readOnly rows={9} aria-label={t('Nachricht an Testleser')} value={text} onFocus={(e) => e.target.select()} />
    <button className="btn" style={{ justifySelf: 'start' }} onClick={() => run(async () => { await navigator.clipboard.writeText(text); toast(t('Kopiert')); })}>{t('Text kopieren')}</button>
    <p className="klein leise">{t('iPhone und iPad zeigen solche Dateien nur als Vorschau, dort lassen sich keine Anmerkungen schreiben. Schick dafür das E-Book.')}</p></div></details>;
}
function Readers() {
  const eigen = useStore((s) => !!s.prefs.eigener_server);
  const r = useStore((s) => s.settings.testleser) ?? {};
  const binder = useStore((s) => s.binder);
  const ch: [string, string][] = [];
  walk(binder, (n) => { if (n.trashed) return false; if (['chapter', 'front', 'back'].includes(n.kind)) ch.push([n.id, n.title]); });
  const S = (k: string, v: unknown) => put('settings', 'testleser', { [k]: v });
  const pickd: string[] = (r.chapters ?? []).filter((i: string) => ch.some((c) => c[0] === i));
  const go = async () => { await flushAll(); const f = await save('html', ` ${t('Testleser')}`); if (f && (await run(() => api('reader.export', { path: f, ids: pickd, greeting: r.greeting ?? '', questions: r.questions ?? '' })))) done(f); };
  const back = async () => {
    const f = await pick({ mode: 'open', title: t('Rückmeldung einlesen'), filters: [{ name: t('Rückmeldung'), extensions: ['json'] }] });
    if (!f) return;
    await flushAll();
    const x = await run(() => api('reader.import', { path: f }));
    if (x) { await refresh(); reloadScenes(); toast(t('{0}: {1} Anmerkungen eingelesen', x.name, x.comments)); set({ view: 'schreiben', inspector: 'kommentare' }); }
  };
  return <div className="ansicht"><Head h={t('Testleser')} p={t('Testleser bekommen eine einzige Datei, die sie am Rechner im Browser öffnen. Sie klicken auf einen Absatz und schreiben etwas dazu. Es braucht keine Anmeldung und kein Internet.')} /><div style={{ display: 'grid', gridTemplateColumns: 'minmax(280px, 460px) minmax(240px, 380px)', gap: 44 }}>
    <div className="stapel">
      <F l={t('Begrüßung')}><Edit area rows={4} value={r.greeting} placeholder={t('Danke, dass du liest! Mich interessiert vor allem …')} onSave={(v) => S('greeting', v)} /></F>
      <F l={t('Fragen am Ende, eine je Zeile')}><Edit area rows={5} value={r.questions} placeholder={t('An welcher Stelle hättest du aufgehört zu lesen?')} onSave={(v) => S('questions', v)} /></F>
      <button className="btn haupt" onClick={go}>{t('Datei für Testleser speichern')}</button>
      <Nachricht />
      {eigen && <ReaderLinks ids={pickd} r={r} />}
      <h3 style={{ marginTop: 14 }}>{t('Rückmeldung einlesen')}</h3><p className="leise">{t('Die Anmerkungen erscheinen als Kommentare an der richtigen Stelle, Antworten auf deine Fragen als Notiz.')}</p>
      <button className="btn" onClick={back}>{t('Datei wählen')}</button>
    </div>
    <div className="stapel"><h3>{t('Kapitel')}</h3><Check l={t('Das ganze Buch')} v={!pickd.length} on={(v) => S('chapters', v ? [] : ch.slice(0, 1).map((c) => c[0]))} /><div style={{ maxHeight: 460, overflow: 'auto' }}>{ch.map(([i, n]) => <Check key={i} l={n} v={pickd.includes(i)} on={(v) => S('chapters', v ? [...pickd, i] : pickd.filter((x) => x !== i))} />)}</div></div>
  </div></div>;
}
