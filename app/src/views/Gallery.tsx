import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { getLang, t } from '../i18n';
import { run } from '../store';
import { openFonts } from '../ui/FontShop';
import { Modal } from '../ui/kit';

/** Lädt nacheinander, was im Bild ist: 22 Gestaltungen auf einmal würden den Rechner blockieren. */
let queue: Promise<unknown> = Promise.resolve();
const later = <T,>(f: () => Promise<T>): Promise<T> => { const p = queue.then(f, f); queue = p.catch(() => {}); return p; };
function useSeen() {
  const ref = useRef<HTMLButtonElement>(null);
  const [on, set] = useState(false);
  useEffect(() => { const o = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { set(true); o.disconnect(); } }, { rootMargin: '200px' }); if (ref.current) o.observe(ref.current); return () => o.disconnect(); }, []);
  return [ref, on] as const;
}
type Tpl = { id: string; name: string; layout: any };
const cm = (mm: number) => (mm / 10).toLocaleString(getLang() === 'en' ? 'en-GB' : 'de-DE', { maximumFractionDigits: 1 });
const shots = new Map<string, any>();
function PrintCard({ x, on, pick }: { x: Tpl; on: boolean; pick: () => void }) {
  const [ref, seen] = useSeen();
  const [r, setR] = useState<any>(shots.get(x.id));
  useEffect(() => { let off = false; if (seen && !r) void later(async () => { if (off) return; const v = await api('preview.layout', { layout: x.layout }); shots.set(x.id, v); if (!off) setR(v); }).catch(() => {}); return () => { off = true; }; }, [seen]); // eslint-disable-line
  return <button ref={ref} className="vorlage" aria-pressed={on} onClick={pick}>
    <span className="doppel" style={{ aspectRatio: `${x.layout.width * 2} / ${x.layout.height}` }}>{r?.pages?.map((p: string, i: number) => <span key={i} dangerouslySetInnerHTML={{ __html: p }} />)}</span>
    <b>{t(x.name)}</b><span className="klein leise">{x.layout.font}, {cm(x.layout.width)} × {cm(x.layout.height)} cm</span></button>;
}
/** Alle Gestaltungen des gedruckten Buchs, gesetzt mit dem eigenen Text. */
export function PrintGallery({ tpl, cur, pick, close }: { tpl: Tpl[]; cur: string; pick: (id: string) => void; close: () => void }) {
  useEffect(() => { shots.clear(); }, []);
  return <Modal wide title={t('Gestaltungen')} onClose={close}><p className="leise" style={{ marginBottom: 14 }}>{t('So sieht dein erstes Kapitel in jeder Gestaltung aus. Danach kannst du alles einzeln ändern.')}</p><div className="galerie">{tpl.filter((x) => x.layout.template !== 'drehbuch').map((x) => <PrintCard key={x.id} x={x} on={x.id === cur} pick={() => { pick(x.id); close(); }} />)}</div></Modal>;
}
export const THEME: Record<string, string> = { klassik: 'Klassisch', modern: 'Modern', schlicht: 'Schlicht', roman: 'Roman', spannung: 'Krimi und Thriller', fantasy: 'Fantasy', liebe: 'Liebesroman', literarisch: 'Literarisch', jugend: 'Jugendbuch', maerchen: 'Märchen', sachbuch: 'Sachbuch', ratgeber: 'Ratgeber' };
function ThemeCard({ id, opts, on, pick }: { id: string; opts: any; on: boolean; pick: () => void }) {
  const [ref, seen] = useSeen();
  const [h, setH] = useState('');
  useEffect(() => { let off = false; if (seen && !h) void later(async () => { if (off) return; const v = await api('preview.theme', { opts: { ...opts, theme: id } }); if (!off) setH(v.html); }).catch(() => {}); return () => { off = true; }; }, [seen]); // eslint-disable-line
  return <button ref={ref} className="vorlage" aria-pressed={on} onClick={pick}><span className="lesprobe">{h && <iframe sandbox="" tabIndex={-1} title={t(THEME[id] ?? id)} srcDoc={h.replace('</head>', '<style>html{font-size:15px;overflow:hidden}body{font-family:Georgia,serif;padding:14px 20px!important}</style></head>')} />}</span><b>{t(THEME[id] ?? id)}</b></button>;
}
export function ThemeGallery({ opts, pick, close }: { opts: any; pick: (id: string) => void; close: () => void }) {
  const [l, setL] = useState<string[]>([]);
  useEffect(() => { void run(async () => setL(await api('preview.themes'))); }, []);
  return <Modal wide title={t('Aussehen des E-Books')} onClose={close}><p className="leise" style={{ marginBottom: 14 }}>{t('Leser stellen Schrift und Größe selbst ein. Kapitelanfänge, Abstände und Trenner bleiben so, wie du sie hier wählst.')}</p><div className="galerie schmal">{l.map((k) => <ThemeCard key={k} id={k} opts={opts} on={opts.theme === k} pick={() => { pick(k); close(); }} />)}</div></Modal>;
}

/** Geräte mit ihrer sichtbaren Lesefläche in CSS-Punkten. */
const DEVICES: { id: string; name: string; w: number; h: number; ink?: boolean; r: number; rand: [number, number, number, number]; font: string; size: number }[] = [
  { id: 'kindle', name: 'Kindle', w: 340, h: 454, ink: true, r: 14, rand: [26, 24, 48, 24], font: '"Literata", Georgia, serif', size: 16 },
  { id: 'tolino', name: 'tolino', w: 340, h: 454, ink: true, r: 20, rand: [24, 22, 56, 22], font: '"Source Serif 4", Georgia, serif', size: 16 },
  { id: 'handy', name: 'Handy', w: 300, h: 600, r: 38, rand: [16, 11, 16, 11], font: '"Literata", Georgia, serif', size: 17 },
  { id: 'tablet', name: 'Tablet', w: 520, h: 690, r: 26, rand: [22, 22, 22, 22], font: '"Literata", Georgia, serif', size: 19 },
];
/** Das E-Book auf einem Gerät: blättern, Schrift ändern, Nachtmodus. */
export function Device({ version }: { version: number }) {
  const [dev, setDev] = useState('kindle');
  const [spine, setSpine] = useState<{ href: string; title: string }[]>([]);
  const [ch, setCh] = useState(0);
  const [html, setHtml] = useState('');
  const [size, setSize] = useState(0);
  const [night, setNight] = useState(false);
  const [page, setPage] = useState(0);
  const [pages, setPages] = useState(1);
  const last = useRef(false);
  const frame = useRef<HTMLIFrameElement>(null);
  const D = DEVICES.find((x) => x.id === dev)!;
  useEffect(() => { if (version) void run(async () => { const s = await api('preview.spine'); setSpine(s); setCh((c) => { const k = c || s.findIndex((x: any) => x.kind === 'kapitel'); return Math.max(0, Math.min(s.length - 1, k)); }); }); }, [version]);
  const href = spine[ch]?.href;
  useEffect(() => { if (href) void run(async () => { setHtml(await api('preview.page', { href })); }); }, [href, version]);
  const [bg, fg] = night ? ['#15171c', '#d9d6cf'] : D.ink ? ['#efeee8', '#1b1b1b'] : ['#ffffff', '#1a1a1a'];
  const px = Math.round(D.size * (1 + size * 0.12));
  const pad = Math.round(D.w * 0.075);
  const css = `<style>html{font-size:${px}px;height:${D.h}px;overflow:hidden;background:${bg};color:${fg};${D.ink ? 'filter:grayscale(1);' : ''}}body{box-sizing:border-box;height:${D.h}px;margin:0!important;padding:${pad}px ${pad}px ${pad + 14}px!important;column-width:${D.w - pad * 2}px;column-gap:${pad * 2}px;column-fill:auto;font-family:${D.font};}body.fest{column-width:auto;padding:0!important}img{max-height:${D.h - pad * 3}px;object-fit:contain}a{color:inherit}${night ? '.kasten,.mr{background:#262a33!important;color:inherit!important}' : ''}</style>`;
  const measure = () => {
    const d = frame.current?.contentDocument;
    if (!d?.body) return;
    const n = Math.max(1, Math.round((d.body.scrollWidth + 1) / D.w));
    setPages(n);
    const p = last.current ? n - 1 : 0;
    last.current = false;
    setPage(p);
    d.addEventListener('click', (e) => { e.preventDefault(); });
  };
  useEffect(() => { const b = frame.current?.contentDocument?.documentElement; if (b) b.scrollLeft = page * D.w; frame.current?.contentWindow?.scrollTo(page * D.w, 0); }, [page, pages, html, dev, size, night]); // eslint-disable-line
  const turn = (d: 1 | -1) => { const p = page + d; if (p >= 0 && p < pages) setPage(p); else if (spine[ch + d]) { last.current = d < 0; setCh(ch + d); } };
  if (!spine.length) return <p className="leise">{t('Baue das E-Book …')}</p>;
  return <div className="geraet-feld" tabIndex={0} role="group" aria-label={t('Vorschau auf dem Gerät')} onKeyDown={(e) => { if (e.key === 'ArrowRight' || e.key === 'PageDown') turn(1); else if (e.key === 'ArrowLeft' || e.key === 'PageUp') turn(-1); else return; e.preventDefault(); }}>
    <div className="zeile" style={{ flexWrap: 'wrap', justifyContent: 'center' }}><nav className="reiter" role="tablist" aria-label={t('Gerät')}>{DEVICES.map((x) => <button key={x.id} role="tab" aria-selected={dev === x.id} onClick={() => setDev(x.id)}>{t(x.name)}</button>)}</nav><button className="btn" title={t('Schrift kleiner')} disabled={size <= -2} onClick={() => setSize(size - 1)}>A−</button><button className="btn" title={t('Schrift größer')} disabled={size >= 6} onClick={() => setSize(size + 1)}>A+</button><button className="btn" aria-pressed={night} onClick={() => setNight(!night)}>{night ? t('Hell') : t('Dunkel')}</button></div>
    <div className={`geraet ${dev}`} style={{ padding: D.rand.map((x) => `${x}px`).join(' '), borderRadius: D.r }}><iframe ref={frame} sandbox="allow-same-origin" tabIndex={-1} title={t('Vorschau auf dem Gerät')} width={D.w} height={D.h} style={{ background: bg, borderRadius: D.ink ? 2 : Math.max(4, D.r - 12) }} srcDoc={html.replace('</head>', `${css}</head>`)} onLoad={measure} /><button className="blatt-l" aria-label={t('Zurückblättern')} onClick={() => turn(-1)} /><button className="blatt-r" aria-label={t('Weiterblättern')} onClick={() => turn(1)} /></div>
    <div className="zeile" style={{ width: '100%', maxWidth: 520 }}><button className="btn" disabled={!page && !ch} onClick={() => turn(-1)}>{t('Zurück')}</button><select value={ch} aria-label={t('Kapitel')} onChange={(e) => setCh(+e.target.value)}>{spine.map((s, i) => <option key={s.href} value={i}>{s.title || s.href}</option>)}</select><span className="zahl klein leise" style={{ whiteSpace: 'nowrap' }}>{page + 1} / {pages}</span><button className="btn" disabled={page >= pages - 1 && ch >= spine.length - 1} onClick={() => turn(1)}>{t('Weiter')}</button></div>
  </div>;
}

/** Wofür sich eine Schrift eignet. Alle mitgelieferten stehen unter der SIL Open Font License. */
const TITEL = 'Titel und Umschlag';
const USE: Record<string, string> = { 'Alfa Slab One': TITEL, 'Amatic SC': TITEL, Anton: TITEL, 'DM Serif Display': TITEL, Limelight: TITEL, Marcellus: TITEL, Orbitron: TITEL, 'Poiret One': TITEL, Righteous: TITEL, 'Special Elite': 'Alte Schreibmaschine', Kalam: 'Handschrift für Briefe und Titel', 'IBM Plex Mono': 'Schreibmaschine', OpenDyslexic: 'Gut lesbar bei Leseschwäche',  'Playfair Display': 'Titel und Umschlag', Oswald: 'Titel und Umschlag', Cinzel: 'Titel und Umschlag', 'Josefin Sans': 'Titel und Umschlag', 'Great Vibes': 'Titel und Umschlag', 'Bebas Neue': 'Titel und Umschlag', 'Abril Fatface': 'Titel und Umschlag', Caveat: 'Handschrift für Briefe und Titel', Montserrat: 'Titel und Umschlag', 'Source Sans 3': 'Sachbuch, Überschriften', 'Atkinson Hyperlegible': 'Gut lesbar bei Sehschwäche', 'Courier Prime': 'Drehbuch', 'Noto Naskh Arabic': 'Arabische Texte', 'Noto Serif Hebrew': 'Hebräische Texte', 'Liberation Serif': 'Normseite' };
/** Schriften ohne lateinische Buchstaben zeigen einen Satz in ihrer eigenen Schrift. */
const PROBE: Record<string, string> = { 'Noto Naskh Arabic': 'توقفت الحافلة عند المحطة الأخيرة، وكانت هي الوحيدة التي نزلت.', 'Noto Serif Hebrew': 'האוטובוס עצר בתחנה האחרונה, והיא הייתה היחידה שירדה.' };
function FontCard({ f, own, on, pick }: { f: string; own: boolean; on: boolean; pick: () => void }) {
  const [ref, seen] = useSeen();
  const [svg, setSvg] = useState('');
  useEffect(() => { let off = false; if (seen && !svg) void later(async () => { const r = await api('preview.font', { family: f, ...(PROBE[f] ? { text: PROBE[f] } : {}) }); if (!off) setSvg(r.svg ?? ''); }).catch(() => {}); return () => { off = true; }; }, [seen]); // eslint-disable-line
  const note = own ? t('Deine eigene Schrift') : `${PROBE[f] ? `${f}: ` : ''}${t(USE[f] ?? 'Fließtext')}`;
  return <button ref={ref} data-ohne-hinweis className="vorlage schriftprobe" aria-pressed={on} onClick={pick} aria-label={`${f}. ${note}`}><span className="probe-bild" dangerouslySetInnerHTML={{ __html: svg }} /><span className="klein leise">{note}</span></button>;
}
export function FontGallery({ fonts, own, cur, pick, close }: { fonts: string[]; own: string[]; cur: string; pick: (f: string) => void; close: () => void }) {
  const text = fonts.filter((f) => !USE[f] || own.includes(f));
  return <Modal wide title={t('Schriften')} onClose={close}><p className="leise" style={{ marginBottom: 14 }}>{t('Alle mitgelieferten Schriften darfst du in gedruckten Büchern und E-Books verwenden und verkaufen (SIL Open Font License). Bei eigenen Schriften prüft das Programm, ob die Datei das Einbetten erlaubt.')} <button className="btn leicht" onClick={() => openFonts()}>{t('Mehr Schriften holen …')}</button></p>
    <h3 style={{ marginBottom: 10 }}>{t('Für den Text')}</h3><div className="galerie">{text.map((f) => <FontCard key={f} f={f} own={own.includes(f)} on={f === cur} pick={() => { pick(f); close(); }} />)}</div>
    <h3 style={{ margin: '20px 0 10px' }}>{t('Für Titel und Besonderes')}</h3><div className="galerie">{fonts.filter((f) => !text.includes(f)).map((f) => <FontCard key={f} f={f} own={false} on={f === cur} pick={() => { pick(f); close(); }} />)}</div></Modal>;
}
