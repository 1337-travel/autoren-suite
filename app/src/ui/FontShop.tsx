import { Check as Tick, Download, ExternalLink, FolderDown, Search, Trash2, X as Nope } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { api, openExternal, pick } from '../api';
import { groesse, t } from '../i18n';
import { act, flushAll, get, put, set, setPrefs, toast, useStore } from '../store';
import { allowed, ensure, face, fail, GENRES, loadLib, takeToBook, useLib, watchDownloads, type NewFile } from '../laeden';
import { WRITE_FONTS } from '../papier';
import { closeModal, confirm, Modal } from './kit';
import { askNet, NetzFrage } from './Netz';

type E = { id: string; n: string; d: string; l: string; k: string; f: string; z: Record<string, number>; g: Record<string, number>; x: number; b: number; kb: number; F: [string, number, number, number][]; j: string };
const USE: [string, string][] = [['', 'Alle'], ['text', 'Für den Text'], ['titel', 'Titel und Umschlag'], ['sans', 'Klare Überschriften'], ['hand', 'Handschrift'], ['maschine', 'Schreibmaschine'], ['leicht', 'Leicht lesbar'], ['schule', 'Schulschrift']];
/** Nur diese Gattungen haben eigene Schriftlisten. */
const MOOD: Record<string, string> = { krimi: 'krimi', thriller: 'krimi', liebe: 'liebe', historisch: 'historisch', fantasy: 'fantasy', scifi: 'scifi', horror: 'grusel', humor: 'humor', kinder: 'kinder', sach: 'sach', biografie: 'sach' };
const LIC: Record<string, [string, string]> = { OFL: ['SIL Open Font License 1.1', 'https://openfontlicense.org'], APACHE2: ['Apache-Lizenz 2.0', 'https://www.apache.org/licenses/LICENSE-2.0'], UFL: ['Ubuntu Font Licence 1.0', 'https://ubuntu.com/legal/font-licence'] };
/** Bewährte Paare: Textschrift und was darüber gut aussieht. */
const PAIR: Record<string, string[]> = {
  'EB Garamond': ['Cormorant', 'Cinzel', 'Alegreya Sans'], Literata: ['Playfair Display', 'Source Sans 3', 'Josefin Sans'], 'Crimson Pro': ['Work Sans', 'Oswald', 'Cinzel'], 'Crimson Text': ['Montserrat', 'Playfair Display', 'Oswald'], 'Libre Caslon Text': ['Libre Caslon Display', 'Josefin Sans', 'Libre Franklin'], 'Cormorant Garamond': ['Cinzel', 'Montserrat', 'Great Vibes'], 'Source Serif 4': ['Source Sans 3', 'Bebas Neue', 'Archivo Narrow'], Newsreader: ['Libre Franklin', 'DM Serif Display', 'Barlow Condensed'], Lora: ['Montserrat', 'Oswald', 'Dancing Script'], 'Libre Baskerville': ['Abril Fatface', 'Raleway', 'Libre Franklin'], Vollkorn: ['Fira Sans', 'Bebas Neue', 'Yeseva One'], Alegreya: ['Alegreya Sans', 'Almendra', 'Marcellus'], Spectral: ['Work Sans', 'Forum', 'Josefin Sans'], 'PT Serif': ['PT Sans', 'Fjalla One', 'Oswald'], Merriweather: ['Merriweather Sans', 'Oswald', 'Montserrat'], Bitter: ['Barlow Condensed', 'Fjalla One', 'Archivo Narrow'], 'Gentium Book Plus': ['Cinzel', 'Marcellus', 'Open Sans'], Cardo: ['Josefin Sans', 'Cinzel', 'Forum'],
};
const PAGE = 48;

/** Schriften suchen, mit dem eigenen Text ansehen und holen. */
export function FontShop({ data }: { data?: any }) {
  const [tab, setTab] = useState<string>(data?.tab ?? 'finden');
  const [cat, setCat] = useState<E[]>([]);
  const mine = useLib();
  const [q, setQ] = useState('');
  const [use, setUse] = useState<string>(data?.use ?? 'text');
  const [gen, setGen] = useState('');
  const [need, setNeed] = useState<string[]>([]);
  const [own, setOwn] = useState('');
  const [words, setWords] = useState<'name' | 'buch' | 'frei'>('name');
  const [size, setSize] = useState(24);
  const [n, setN] = useState(PAGE);
  const [sel, setSel] = useState<string | null>(null);
  const [busy, setBusy] = useState('');
  const [fresh, setFresh] = useState<NewFile[]>([]);
  const net = useStore((s) => s.prefs.netz?.schriften === true);
  const open = useStore((s) => !!s.path);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { void api('schriften.katalog').then((k) => setCat(k.schriften)).catch(fail); void loadLib().catch(fail); }, []);
  useEffect(() => { void sentence().then(setOwn); }, []);
  useEffect(() => watchDownloads(['ttf', 'otf', 'zip'], (f) => { setFresh((o) => [...f, ...o]); setTab('eigene'); }), []);
  const list = useMemo(() => {
    const s = q.trim().toLowerCase();
    const g = gen ? MOOD[gen] : '';
    const v = cat.filter((e) => (!s || e.n.toLowerCase().includes(s) || e.d.toLowerCase().includes(s)) && (s || !use || e.z[use] !== undefined) && (!g || use === 'text' || e.g[g] !== undefined) && need.every((f) => e.f.includes(f)));
    const rank = (e: E) => (s ? (e.n.toLowerCase().startsWith(s) ? 1e5 : 0) : 0) + (g && use !== 'text' ? e.g[g] ?? 0 : use ? e.z[use] ?? 0 : Math.max(0, ...Object.values(e.z)));
    return v.sort((a, b) => rank(b) - rank(a) || a.n.localeCompare(b.n));
  }, [cat, q, use, gen, need]);
  useEffect(() => { setN(PAGE); box.current?.scrollTo(0, 0); }, [q, use, gen, need]);
  const cur = cat.find((e) => e.id === sel) ?? null;
  const get1 = async (e: E) => {
    if (!allowed('schriften')) return askNet();
    setBusy(e.id);
    try {
      const r = await api('schriften.holen', { id: e.id });
      await loadLib();
      await ensure(r.family);
      toast(t('„{0}“ ist da. Du findest sie jetzt überall bei den Schriften.', e.n));
    } catch (x) { fail(x); }
    setBusy('');
  };
  const add = async (paths: string[]) => {
    try {
      const r = await api('schriften.dazu', { paths });
      await loadLib();
      for (const f of r.families) await ensure(f);
      setFresh((o) => o.filter((x) => !paths.includes(x.path)));
      r.embed ? toast(t('Übernommen: {0}', r.families.join(', '))) : toast(t('Übernommen, aber laut Datei darf eine Schrift nicht eingebettet werden. Frag den Hersteller nach einer Lizenz für Bücher.'), 'fehler');
      setTab('meine');
    } catch (x) { fail(x); }
  };
  const chip = (k: string, l: string) => <button key={k} className="chip" aria-pressed={need.includes(k)} onClick={() => setNeed(need.includes(k) ? need.filter((x) => x !== k) : [...need, k])}>{t(l)}</button>;
  const sample = words === 'name' ? '' : own;
  return <Modal wide title={t('Schriften holen')}><div className="laden">
    <div className="laden-kopf"><nav className="reiter" role="tablist">{([['finden', t('Entdecken')], ['meine', `${t('Geholt')} (${Object.keys(mine).length})`], ['eigene', t('Von anderen Seiten')]] as [string, string][]).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{l}</button>)}</nav>
      {tab === 'finden' && <><label className="suche-feld"><Search size={15} aria-hidden /><input type="search" value={q} placeholder={t('Name oder Gestalter')} aria-label={t('Schrift suchen')} onChange={(e) => setQ(e.target.value)} /></label>
        <select aria-label={t('Womit ansehen')} value={words} onChange={(e) => { const v = e.target.value as any; setWords(v); if (v !== 'name' && !allowed('schriften')) askNet(); }}><option value="name">{t('Name der Schrift')}</option><option value="buch">{t('Satz aus meinem Buch')}</option><option value="frei">{t('Eigener Text')}</option></select>
        {words === 'frei' && <input value={own} maxLength={160} aria-label={t('Eigener Text')} onChange={(e) => setOwn(e.target.value)} style={{ minWidth: 220, flex: 1 }} />}
        <span className="klein leise" aria-hidden>{t('Größe')}</span><input type="range" min={14} max={48} value={size} aria-label={t('Größe der Probe')} title={t('Größe der Probe')} onChange={(e) => setSize(+e.target.value)} style={{ width: 110 }} /></>}</div>
    {tab === 'finden' && <>
      <NetzFrage was="schriften" hosts={['raw.githubusercontent.com', 'cdn.jsdelivr.net']} text={t('Die Namen unten kannst du ohne Internet ansehen. Zum Holen und für die Probe mit deinem Text braucht es eine Verbindung.')} />
      <div className="laden-filter"><div className="chips" role="group" aria-label={t('Wofür')}>{USE.map(([k, l]) => <button key={k} className="chip" aria-pressed={use === k} onClick={() => setUse(k)}>{t(l)}</button>)}</div>
        <div className="chips"><select aria-label={t('Passend zum Genre')} value={gen} onChange={(e) => { setGen(e.target.value); if (e.target.value && use === 'text') setUse('titel'); }}><option value="">{t('Jedes Genre')}</option>{GENRES.filter(([k]) => MOOD[k]).map(([k, l]) => <option key={k} value={k}>{t(l)}</option>)}</select>{chip('k', 'Mit Kursiv')}{chip('f', 'Mit Fett')}{chip('c', 'Mit Kapitälchen')}{chip('m', 'Mit alten Ziffern')}</div></div>
      <div className={`laden-feld${cur ? ' mit' : ''}`}>
        <div className="laden-liste" ref={box} onScroll={(e) => { const b = e.currentTarget; if (b.scrollTop + b.clientHeight > b.scrollHeight - 600 && n < list.length) setN(n + PAGE); }}>
          <p className="klein leise" aria-live="polite">{list.length === 1 ? t('1 Schrift') : t('{0} Schriften', list.length)}{list.length > 0 && ` · ${t('alle frei für Druck, E-Book und Verkauf')}`}</p>
          <div className="schriftkarten">{list.slice(0, n).map((e) => <Card key={e.id} e={e} text={sample} live={words !== 'name' && net} size={size} on={sel === e.id} have={!!mine[e.id] || BUILTIN.has(e.n)} busy={busy === e.id} pick={() => setSel(e.id)} take={() => void get1(e)} />)}</div>
          {!list.length && cat.length > 0 && <p className="leise">{t('Dazu passt keine Schrift. Nimm einen Filter weg oder such nach einem anderen Namen.')}</p>}
        </div>
        {cur && <Detail key={cur.id} e={cur} text={own} net={net} have={mine[cur.id]} busy={busy === cur.id} take={() => void get1(cur)} close={() => setSel(null)} go={(name) => { const x = cat.find((y) => y.n === name); if (x) setSel(x.id); }} open={open} />}
      </div></>}
    {tab === 'meine' && <Mine text={own} open={open} more={() => setTab('finden')} />}
    {tab === 'eigene' && <Elsewhere fresh={fresh} add={add} />}
  </div></Modal>;
}
const BUILTIN = new Set(WRITE_FONTS.flatMap((x) => x[1].map((y) => y[0])));
/** Ein kurzer Satz aus der offenen Szene, sonst ein Beispiel mit allem, was Deutsch braucht. */
async function sentence(): Promise<string> {
  const std = t('„Möchtest du süßen Tee?“, fragte Zoë. Es war 23:45 Uhr, und draußen fiel Schnee.');
  try {
    const f = get().focus;
    if (!get().path || !f) return std;
    await flushAll();
    const plain = (n: any): string => (n.text ?? '') + (n.content ?? []).map(plain).join(['paragraph', 'heading'].includes(n.type) ? '' : ' ');
    // Nur ganze Sätze, nicht das Ende eines langen
    const s = plain(await api('scene.node', { id: f })).split(/(?<=[.!?…][“”"«]?)\s+(?=[„»"“]?\p{Lu})/u).map((x) => x.trim()).filter((x) => x.length >= 30 && x.length <= 130 && /^[„»"“]?\p{Lu}/u.test(x));
    return s.find((x) => /[äöüß]/i.test(x)) ?? s[0] ?? std;
  } catch { return std; }
}
let queue: { id: string; ok: (d: string) => void; no: (e: Error) => void }[] = [];
let timer = 0;
/** Proben bündeln: viele Karten auf einmal, eine Anfrage. */
const sampleFont = (id: string) => face(`p:${id}`, async () => [{ w: '400', it: false, data: await new Promise<string>((ok, no) => {
  queue.push({ id, ok, no });
  clearTimeout(timer);
  timer = window.setTimeout(async () => {
    const l = queue;
    queue = [];
    const r = await api('schriften.proben', { ids: l.map((x) => x.id) }).catch(() => ({}));
    l.forEach((x) => (r[x.id] ? x.ok(r[x.id]) : x.no(new Error('Probe fehlt'))));
  }, 30);
}) }]);
const liveFont = (id: string) => face(`v:${id}`, async () => [{ w: '400', it: false, data: await api('schriften.vorschau', { id }) }]);
function useFace(e: { id: string }, live: boolean): string {
  const [fam, setFam] = useState('');
  useEffect(() => { let off = false; void sampleFont(e.id).then(() => !off && setFam((f) => f || `p:${e.id}`)).catch(() => {}); if (live) void liveFont(e.id).then(() => !off && setFam(`v:${e.id}`)).catch(() => {}); return () => { off = true; }; }, [e.id, live]);
  return fam;
}
function Card({ e, text, live, size, on, have, busy, pick, take }: { e: E; text: string; live: boolean; size: number; on: boolean; have: boolean; busy: boolean; pick: () => void; take: () => void }) {
  const [seen, setSeen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { const o = new IntersectionObserver((x) => { if (x[0].isIntersecting) { setSeen(true); o.disconnect(); } }, { rootMargin: '300px' }); o.observe(ref.current!); return () => o.disconnect(); }, []);
  return <div className="schriftkarte" ref={ref} data-an={on || undefined}>{seen ? <CardIn e={e} text={text} live={live} size={size} pick={pick} /> : <button className="schau" style={{ minHeight: size * 1.6 + 40 }}>{e.n}</button>}
    <div className="fusszeile"><span className="fuell kurz klein leise">{e.d}</span>{have ? <span className="da"><Tick size={14} aria-hidden />{t('Da')}</span> : <button className="btn leicht" disabled={busy} title={t('Holen')} aria-label={`${t('Holen')}: ${e.n}`} onClick={take}>{busy ? t('Moment …') : <><Download size={14} />{t('Holen')}</>}</button>}</div></div>;
}
function CardIn({ e, text, live, size, pick }: { e: E; text: string; live: boolean; size: number; pick: () => void }) {
  const fam = useFace(e, live);
  const ready = !text || fam.startsWith('v:');
  return <button className="schau" onClick={pick}><span style={{ fontFamily: fam ? `"${fam}"` : undefined, fontSize: ready && text ? size : size * 1.1, opacity: fam ? 1 : 0.35 }} className={text && ready ? 'mehr' : 'kurz'}>{ready && text ? text : e.n}</span>{text && ready && <small>{e.n}</small>}{!text && <span className="umlaute" style={{ fontFamily: fam ? `"${fam}"` : undefined }}>{t('Der Regen hörte auf')}</span>}</button>;
}
const Row = ({ ok, l, no }: { ok: boolean; l: string; no?: string }) => <li className={ok ? '' : 'nein'}>{ok ? <Tick size={15} aria-hidden /> : <Nope size={15} aria-hidden />}<span>{ok ? l : no ?? l}</span></li>;
function Detail({ e, text, net, have, busy, take, close, go, open }: { e: E; text: string; net: boolean; have?: { family: string }; busy: boolean; take: () => void; close: () => void; go: (n: string) => void; open: boolean }) {
  const fam = useFace(e, net);
  const has = have || BUILTIN.has(e.n);
  const family = have?.family ?? e.n;
  const serif = e.k === 'SE';
  const good = e.z.text !== undefined;
  const pairs = PAIR[e.n] ?? (serif ? ['Source Sans 3', 'Montserrat', 'Cinzel'] : e.z.titel !== undefined || e.z.hand !== undefined ? ['EB Garamond', 'Literata', 'Source Serif 4'] : ['Lora', 'Literata', 'Source Serif 4']);
  return <aside className="schrift-detail" aria-label={e.n}>
    <header><h3 className="fuell">{e.n}</h3><button className="btn leicht" aria-label={t('Schließen')} title={t('Schließen')} onClick={close}><Nope size={16} /></button></header>
    <div className="probeblatt" style={{ fontFamily: has ? `"${family}"` : fam ? `"${fam}"` : undefined }}>{fam.startsWith('v:') || has ? <><p style={{ fontSize: 30, lineHeight: 1.2 }}>{e.n}</p><p style={{ fontSize: 17 }}>{text}</p><p style={{ fontSize: 13 }}>ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz äöüß ÄÖÜ 0123456789 „ “ ‚ ‘ » « – …</p></> : <><p style={{ fontSize: 30, lineHeight: 1.2 }}>{e.n}</p><p style={{ fontSize: 19 }}>{t('Der Regen hörte auf')}</p></>}</div>
    {has ? <UseIt family={family} open={open} /> : <button className="btn haupt" disabled={busy} onClick={take}><Download size={15} />{busy ? t('Hole die Schrift …') : `${t('Holen')} (${t('rund {0}', groesse(e.kb * 1024 * e.F.length))})`}</button>}
    <ul className="haken-liste"><Row ok={good} l={t('Für lange Texte geeignet')} no={t('Eher für Titel und kurze Texte')} /><Row ok={e.f.includes('d')} l={t('Alle Zeichen für deutsche Bücher')} no={t('Umlaute und ß sind da, einzelne Anführungszeichen fehlen')} /><Row ok={e.f.includes('k')} l={t('Echte Kursive')} no={t('Keine Kursive')} /><Row ok={e.f.includes('f')} l={t('Fett')} no={t('Kein fetter Schnitt')} /><Row ok={e.f.includes('c')} l={t('Kapitälchen')} no={t('Keine Kapitälchen')} /><Row ok={e.f.includes('m')} l={t('Alte Ziffern, die sich in den Text einfügen')} no={t('Nur moderne Ziffern')} /></ul>
    <p className="klein"><b>{t('Darf ich damit Bücher verkaufen?')}</b> {t('Ja. Druck, E-Book, Umschlag und Werbung sind erlaubt, ohne Gebühr und ohne Namensnennung. Nur die Schrift selbst darfst du nicht einzeln verkaufen.')} <a href="#" onClick={(x) => { x.preventDefault(); void openExternal(LIC[e.l]?.[1] ?? LIC.OFL[1]); }}>{LIC[e.l]?.[0] ?? e.l}</a></p>
    <div><h4>{t('Passt gut dazu')}</h4><div className="chips">{pairs.filter((x) => x !== e.n).map((x) => <button key={x} className="chip" onClick={() => go(x)}>{x}</button>)}</div></div>
    <p className="klein leise">{t('Gestaltet von {0}', e.d)}{e.j ? `, ${t('seit {0} in der Sammlung', e.j)}` : ''}</p>
  </aside>;
}
/** Was man mit einer Schrift gleich tun kann. */
export function UseIt({ family, open }: { family: string; open: boolean }) {
  const font = useStore((s) => s.prefs.font ?? 'Literata');
  const l = useStore((s) => s.settings.layout) as any;
  const book = async (k: 'font' | 'heading_font') => { await takeToBook(family); const d = get().settings.layout ?? {}; await put('settings', 'layout', { ...d, eigene: { ...(d.eigene ?? {}), [k]: family } }); toast(k === 'font' ? t('Der Text im gedruckten Buch steht jetzt in {0}.', family) : t('Die Überschriften im gedruckten Buch stehen jetzt in {0}.', family)); };
  const cover = async () => { await takeToBook(family); await put('settings', 'umschlag', { font: family }); toast(t('Der Umschlag benutzt jetzt {0}.', family)); };
  return <div className="benutzen"><button className="btn" aria-pressed={font === family} onClick={() => { void ensure(family).then(() => setPrefs({ font: family })); toast(t('Du schreibst jetzt in {0}. Das gedruckte Buch bleibt, wie es ist.', family)); }}>{t('Damit schreiben')}</button>
    {open && <><button className="btn" aria-pressed={l?.eigene?.font === family} onClick={() => void book('font')}>{t('Text im Buch')}</button><button className="btn" aria-pressed={l?.eigene?.heading_font === family} onClick={() => void book('heading_font')}>{t('Überschriften im Buch')}</button><button className="btn" onClick={() => void cover()}>{t('Umschlag')}</button></>}</div>;
}
export function Mine({ text, open, more }: { text: string; open: boolean; more: () => void }) {
  const mine = useLib();
  const l = Object.entries(mine).sort((a, b) => b[1].ts - a[1].ts);
  const [lic, setLic] = useState<Record<string, string>>({});
  useEffect(() => { l.forEach(([, v]) => void ensure(v.family)); }, [mine]); // eslint-disable-line
  if (!l.length) return <div className="leer-hinweis"><p>{t('Noch keine Schrift geholt. Die 21 mitgelieferten findest du unter „Papier und Schrift“.')}</p><button className="btn haupt" onClick={more}>{t('Schriften entdecken')}</button></div>;
  return <div className="laden-liste"><p className="klein leise">{t('Zusammen {0}. Eine Schrift, die in einem Buch steckt, reist mit dem Projekt mit und bleibt dort, auch wenn du sie hier entfernst.', groesse(l.reduce((a, [, v]) => a + v.files.reduce((b, f) => b + (f.size ?? 0), 0), 0)))}</p>{l.map(([id, v]) => <section key={id} className="geholt"><div style={{ fontFamily: `"${v.family}"` }}><b style={{ fontSize: 24, fontWeight: 400 }}>{v.family}</b><p style={{ fontSize: 16 }}>{text}</p></div>
    <UseIt family={v.family} open={open} />
    <div className="zeile klein leise" style={{ flexWrap: 'wrap' }}><span className="fuell">{v.files.map((f) => `${f.w.replace(' ', '–')}${f.it ? ` ${t('kursiv')}` : ''}`).join(', ')}{v.files.some((f) => f.embed === false) && <b style={{ color: 'var(--rot)' }}> {t('Einbetten nicht erlaubt')}</b>}</span>{v.l ? <button className="btn leicht" onClick={async () => setLic({ ...lic, [id]: lic[id] ? '' : ((await api('schriften.lizenz', { id }).catch(() => '')) || LIC[v.l]?.[0] || v.l) })}>{t('Lizenz')}</button> : <span>{t('Eigene Datei, Lizenz bitte selbst prüfen')}</span>}<button className="btn leicht" onClick={() => confirm(t('Schrift entfernen?'), t('„{0}“ verschwindet aus der Liste. Du kannst sie jederzeit wieder holen.', v.family), t('Entfernen'), () => void (async () => { await act('schriften.weg', { id }); if (get().prefs.font === v.family) await setPrefs({ font: null }); await loadLib(); set({ modal: { name: 'schriftladen', data: { tab: 'meine' } } }); })())}><Trash2 size={14} />{t('Entfernen')}</button></div>
    {lic[id] && <pre className="lizenz">{lic[id]}</pre>}</section>)}</div>;
}
const SITES: [string, string, string][] = [['Google Fonts', 'https://fonts.google.com', 'Alles davon findest du auch hier unter „Entdecken“.'], ['Fontshare', 'https://www.fontshare.com', 'Moderne Schriften. Auch gewerblich frei, die Lizenz steht bei jeder Schrift.'], ['Font Squirrel', 'https://www.fontsquirrel.com', 'Große Sammlung. Prüf bei jeder Schrift die Zeichen für Druck und E-Book.'], ['The League of Moveable Type', 'https://www.theleagueofmoveabletype.com', 'Kleine, feine Auswahl mit offener Lizenz.'], ['Velvetyne', 'https://velvetyne.fr', 'Mutige Schriften für Titel, offene Lizenz.']];
function Elsewhere({ fresh, add }: { fresh: NewFile[]; add: (p: string[]) => Promise<void> }) {
  const off = useStore((s) => !!s.prefs.downloadsAus);
  return <div className="laden-liste"><p>{t('Du hast auf einer anderen Seite etwas Schönes gefunden? Lade die Schrift dort herunter. Solange dieses Fenster offen ist, bemerkt das Programm neue Schriften in deinem Download-Ordner von selbst.')}</p>
    {fresh.length > 0 ? <section className="gefunden"><h3><FolderDown size={18} aria-hidden />{t('Gerade heruntergeladen')}</h3>{fresh.map((f) => <div key={f.path} className="zeile"><span className="fuell kurz">{f.name}</span><span className="leise klein">{groesse(f.size)}</span><button className="btn haupt" onClick={() => void add([f.path])}>{t('Übernehmen')}</button></div>)}</section> : !off && <p className="warten"><i aria-hidden />{t('Warte auf neue Schriften im Download-Ordner …')}</p>}
    <div><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: t('Schrift oder ZIP wählen'), filters: [{ name: t('Schriften'), extensions: ['ttf', 'otf', 'zip'] }] }); if (f) await add([f]); }}>{t('Datei selbst auswählen …')}</button></div>
    <h3>{t('Gute Adressen')}</h3><div className="adressen">{SITES.map(([n, u, d]) => <button key={n} onClick={() => void openExternal(u)}><b>{n}<ExternalLink size={13} aria-hidden /></b><span className="leise">{t(d)}</span></button>)}</div>
    <p className="klein leise">{t('Steht bei einer Schrift „free for personal use“, darfst du damit kein Buch verkaufen. Such dann nach einer Lizenz für „commercial use“.')}</p></div>;
}
export const openFonts = (d?: any) => set({ modal: { name: 'schriftladen', data: d } });
export { closeModal };
