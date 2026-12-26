import { ArrowDown, ArrowUp, Dices, Plus, Shuffle, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { api, mediaFile, toB64 } from '../api';
import { hex2cmyk } from '../farbe';
import { getLang, komma, t } from '../i18n';
import { GENRES } from '../laeden';
import { te } from '../meldungen';
import { get, project, put, run, set, toast, useStore } from '../store';
import { newId } from '../editor/suggest';
import { bauen, ENTWUERFE, FARBREIHEN, kern, kontrast, type Entwurf, type Zeile } from '../umschlag';
import { breit, Check, Checks, Edit, F, IB, Num, Sel } from '../ui/kit';
import { openFonts } from '../ui/FontShop';
import { Pic } from './Codex';
import { done, layoutOf, save, useFonts, withFont, type Band } from './Publish';

const TABS: [string, string][] = [['entwuerfe', 'Entwürfe'], ['gestalten', 'Gestalten'], ['klein', 'Klein im Shop']];
const FARBE = ['Hintergrund', 'Hauptfarbe', 'Nebenfarbe', 'Akzent', 'Schrift'];
const ROLLE: Record<Zeile['rolle'], string> = { titel: 'Titel', untertitel: 'Untertitel', autor: 'Autorin oder Autor', text: 'Eigener Text' };
const S = (k: string, v: unknown) => put('settings', 'umschlag', { [k]: v });
const uri = (svg: string) => URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
/** Vorderseiten rechnen lassen. Gleiche Anfragen kommen aus dem Gedächtnis. */
const memo = new Map<string, Promise<string>>();
function fronts(layout: any, covers: any[]): Promise<string>[] {
  const L = { width: layout.width, height: layout.height, template: layout.template };
  const keys = covers.map((c) => JSON.stringify([L, c]));
  const miss = keys.map((k, i) => [k, i] as const).filter(([k]) => !memo.has(k));
  if (memo.size > 400) memo.clear();
  for (let a = 0; a < miss.length; a += 9) {
    const part = miss.slice(a, a + 9);
    const r = api<{ svg: string }[]>('export.front', { layout: L, covers: part.map(([, i]) => covers[i]) });
    part.forEach(([k], n) => { const p = r.then((x) => uri(x[n].svg)); p.catch(() => memo.delete(k)); memo.set(k, p); });
  }
  return keys.map((k) => memo.get(k)!);
}
function Front({ layout, cover, w, alt, grau }: { layout: any; cover: any; w?: number; alt: string; grau?: boolean }) {
  const [u, setU] = useState('');
  const key = JSON.stringify([layout.width, layout.height, cover]);
  useEffect(() => { let off = false; void fronts(layout, [cover])[0].then((x) => !off && setU(x)).catch(() => {}); return () => { off = true; }; }, [key]); // eslint-disable-line
  return <span className="front" style={{ width: w, aspectRatio: `${layout.width} / ${layout.height}` }}>{u && <img src={u} alt={alt} style={grau ? { filter: 'grayscale(1)' } : undefined} />}</span>;
}
/** Vorderseite als JPG in guter Größe. */
export async function asImage(url: string, ratio: number, w = 1600): Promise<string> {
  const im = new Image();
  im.src = url;
  await im.decode();
  const c = document.createElement('canvas');
  c.width = w;
  c.height = Math.round(w * ratio);
  const g = c.getContext('2d')!;
  g.fillStyle = '#fff';
  g.fillRect(0, 0, c.width, c.height);
  g.drawImage(im, 0, 0, c.width, c.height);
  const b = await new Promise<Blob>((ok, no) => c.toBlob((x) => (x ? ok(x) : no(new Error(t('Das Bild ließ sich nicht erzeugen.')))), 'image/jpeg', 0.93));
  return toB64(new Uint8Array(await b.arrayBuffer()));
}
export function Cover({ tpl }: { tpl: any }) {
  const saved = useStore((s) => s.settings.layout) ?? {};
  const c = useStore((s) => s.settings.umschlag) ?? {};
  const l = useMemo(() => layoutOf(saved, tpl.templates), [saved, tpl]);
  const p = project();
  const e = c.entwurf as Entwurf | undefined;
  const [tab, setTab] = useState(e || Object.keys(c).length ? 'gestalten' : 'entwuerfe');
  const base = { title: c.title ?? p.title ?? '', subtitle: c.subtitle ?? p.subtitle ?? '', author: c.author ?? p.author ?? '' };
  const cover: any = { ...base, blurb: c.blurb ?? p.description ?? '', isbn: p.isbn ?? '', addon: c.addon ?? '', spine_text: c.spine_text ?? '', background: hex2cmyk(c.bg ?? '#24366e'), ink: hex2cmyk(c.fg ?? '#ffffff'), font: c.font ?? 'EB Garamond', image: c.image ?? '', image_wrap: !!c.wrap, guides: c.guides !== false, barcode: c.barcode !== false && !!p.isbn, title_size: c.title_size ?? 34 };
  const bands: Band[] = l.bands?.length > 1 ? l.bands : [];
  const [bd, setBd] = useState(0);
  const band = bands[bd];
  if (band) Object.assign(cover, { isbn: band.isbn, barcode: c.barcode !== false && !!band.isbn, subtitle: `${t('Band')} ${bd + 1}${band.title ? `: ${band.title}` : ''}`, spine_text: cover.spine_text ? `${cover.spine_text} ${bd + 1}` : `${cover.author ? `${cover.author}: ` : ''}${cover.title} ${bd + 1}` });
  if (e) cover.entwurf = kern(e, cover);
  const pages = (band && saved.baende?.[bd]) || c.pages || saved.seiten || 200;
  const X = { c, e, l, cover, base, pages, band, bands, bd, setBd, isbn: band ? band.isbn : p.isbn, tpl };
  return <><div className="ansicht-kopf"><h2>{t('Umschlag')}</h2><nav className="reiter" role="tablist" style={{ height: 34 }}>{TABS.map(([k, n]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{t(n)}</button>)}</nav></div>
    {tab === 'entwuerfe' ? <Designs X={X} open={() => setTab('gestalten')} /> : tab === 'klein' ? <Small X={X} /> : <Work X={X} more={() => setTab('entwuerfe')} />}</>;
}
type Ctx = { c: any; e?: Entwurf; l: any; cover: any; base: { title: string; subtitle: string; author: string }; pages: number; band?: Band; bands: Band[]; bd: number; setBd: (n: number) => void; isbn?: string; tpl: any };
// ---------- Entwürfe ----------
function Designs({ X, open }: { X: Ctx; open: () => void }) {
  const [g, setG] = useState<string>(() => { const s = String(get().settings.vergleich?.genre ?? get().settings.stil?.genre ?? ''); return ENTWUERFE.some((v) => v.genre.includes(s)) ? s : ''; });
  const [farbe, setFarbe] = useState('');
  const list = ENTWUERFE.filter((v) => !g || v.genre.includes(g));
  const have = GENRES.filter(([k]) => ENTWUERFE.some((v) => v.genre.includes(k)));
  const make = (v: (typeof ENTWUERFE)[number]) => { const d = bauen(v); return farbe ? { ...d, farben: farbe.split(' ') } : d; };
  const take = async (v: (typeof ENTWUERFE)[number] | null) => {
    const old = X.c.entwurf ?? null;
    await S('entwurf', v ? make(v) : null);
    toast(v ? t('Entwurf übernommen: {0}', t(v.name)) : t('Schlichter Umschlag übernommen'), 'ok', { label: t('Rückgängig'), run: () => void S('entwurf', old) });
    open();
  };
  return <div className="ansicht stapel" style={{ gap: 14 }}>
    <p className="leise">{t('Alle Entwürfe zeigen schon deinen Titel. Such einen aus, danach kannst du alles daran verändern: Farben, Schrift, Bild und jede Zeile.')}</p>
    <div className="chips" role="group" aria-label={t('Genre')}><button className="chip" aria-pressed={!g} onClick={() => setG('')}>{t('Alle')}</button>{have.map(([k, n]) => <button key={k} className="chip" aria-pressed={g === k} onClick={() => setG(k)}>{t(n)}</button>)}</div>
    <div className="chips" role="group" aria-label={t('Farben')}><span className="klein leise">{t('Farben')}</span><button className="chip" aria-pressed={!farbe} onClick={() => setFarbe('')}>{t('Wie entworfen')}</button>{FARBREIHEN.map(([n, f]) => <button key={n} className="chip reihe" aria-pressed={farbe === f} title={t(n)} aria-label={t(n)} onClick={() => setFarbe(f)}>{f.split(' ').slice(0, 4).map((x, i) => <i key={i} style={{ background: x }} />)}</button>)}</div>
    <div className="entwuerfe">{list.map((v) => <button key={v.id} data-an={X.e?.von === v.id || undefined} onClick={() => void take(v)}><Front layout={X.l} cover={{ ...X.base, image: v.foto ? X.c.image ?? '' : '', entwurf: kern(make(v), X.base) }} alt="" /><span>{t(v.name)}</span>{v.foto && <small className="leise">{X.c.image ? t('mit deinem Bild') : t('für ein eigenes Bild')}</small>}</button>)}
      <button data-an={(!X.e && Object.keys(X.c).length > 0) || undefined} onClick={() => void take(null)}><Front layout={X.l} cover={{ ...X.cover, entwurf: undefined, guides: false }} alt="" /><span>{t('Ganz schlicht')}</span></button></div>
  </div>;
}
// ---------- Gestalten ----------
function Work({ X, more }: { X: Ctx; more: () => void }) {
  const { c, e, l, cover, pages, band, bands, bd, setBd, isbn } = X;
  const [r, setR] = useState<any>(null);
  const [err, setErr] = useState('');
  const [sel, setSel] = useState<string | null>('titel');
  const [all, setAll] = useState(!e);
  const [motive, setMotive] = useState<[string, string][]>([]);
  const fonts = useFonts(X.tpl.fonts);
  useEffect(() => { void run(async () => setMotive(await api('export.motive'))); }, []);
  const key = JSON.stringify([cover, l, pages]);
  useEffect(() => { let off = false; const h = setTimeout(async () => { try { const x = await api('export.cover', { layout: l, cover, pages }); if (!off) { setR(x); setErr(''); } } catch (x) { if (!off) setErr(te((x as Error).message)); } }, 260); return () => { off = true; clearTimeout(h); }; }, [key]); // eslint-disable-line
  const url = useMemo(() => (r?.svg ? uri(r.svg) : ''), [r]);
  const E = (q: Partial<Entwurf>) => e && void S('entwurf', { ...e, ...q });
  const Z = (id: string, q: Partial<Zeile>) => e && E({ zeilen: e.zeilen.map((x) => (x.id === id ? { ...x, ...q } : x)) });
  const z = e?.zeilen.find((x) => x.id === sel);
  const T = (n: string, k: 'title' | 'subtitle' | 'author' | 'blurb' | 'spine_text', area = false) => <F l={n}><Edit area={area} rows={5} value={String(k === 'spine_text' ? c.spine_text ?? '' : cover[k])} onSave={(v) => S(k, v)} /></F>;
  const Swatches = ({ v, on, none }: { v: number | null | undefined; on: (n: number | null) => void; none?: string }) => <div className="farbwahl">{none && <button aria-pressed={v == null} onClick={() => on(null)} title={none} aria-label={none} className="ohne" />}{e!.farben.map((f, i) => <button key={i} aria-pressed={v === i} style={{ background: f }} title={t(FARBE[i])} aria-label={t(FARBE[i])} onClick={() => on(i)} />)}</div>;
  const outAs = async (v: 'jpg' | 'ebook') => run(async () => {
    const d = await asImage(await fronts(l, [{ ...cover, guides: false }])[0], l.height / l.width, 1800);
    if (v === 'ebook') { const m = await api('media.add', { name: `${t('Titelbild')}.jpg`, mime: 'image/jpeg', data: d }); await put('settings', 'ebook', { cover: m.sha }); toast(t('Das E-Book hat jetzt dieses Titelbild.'), 'ok', { label: t('E-Book ansehen'), run: () => set({ seite: 'ebook' }) }); return; }
    const f = await save('jpg', ` ${t('Titelbild')}`);
    if (f) { await api('export.bild', { path: f, data: d }); done(f); }
  });
  return (
    <div className="zwei umschlag" style={{ gridTemplateColumns: '350px minmax(0,1fr)' }}>
      <nav><div className="stapel" style={{ padding: 6 }}>
        {band && <F l={t('Band')}><Sel v={String(bd)} on={(x) => setBd(+x)} o={bands.map((b, i) => [String(i), `${t('Band')} ${i + 1}${b.title ? `: ${b.title}` : ''}`])} /></F>}
        <button className="btn" onClick={more}>{t('Anderen Entwurf wählen')}</button>
        {T(t('Titel'), 'title')}{!band && T(t('Untertitel'), 'subtitle')}{T(t('Autorin oder Autor'), 'author')}
        {e ? <>
          <details open><summary>{t('Farben')}</summary><div className="stapel" style={{ paddingTop: 8, gap: 8 }}>
            <div className="farbfelder">{e.farben.map((f, i) => <label key={i}><input type="color" value={f} aria-label={t(FARBE[i])} onChange={(x) => E({ farben: e.farben.map((y, k) => (k === i ? x.target.value : y)) })} /><span>{t(FARBE[i])}</span></label>)}</div>
            <div className="chips">{FARBREIHEN.map(([n, f]) => <button key={n} className="chip reihe" title={t(n)} aria-label={t(n)} aria-pressed={e.farben.join(' ') === f} onClick={() => E({ farben: f.split(' ') })}>{f.split(' ').slice(0, 4).map((x, i) => <i key={i} style={{ background: x }} />)}</button>)}<IB title={t('Farben tauschen')} onClick={() => { const [a, b, d, x, y] = e.farben; E({ farben: [a, d, x, b, y] }); }}><Shuffle size={15} /></IB></div></div></details>
          <details open><summary>{t('Motiv')}</summary><div className="stapel" style={{ paddingTop: 8 }}><div className="zeile"><Sel v={e.motiv} on={(v) => E({ motiv: v })} aria-label={t('Motiv')} o={motive.map(([k, n]) => [k, t(n)])} />{!!e.motiv && <IB title={t('Neu würfeln')} onClick={() => E({ saat: Math.floor(Math.random() * 1e6) + 1 })}><Dices size={17} /></IB>}</div>
            {!!e.motiv && <Check l={t('Motiv über den ganzen Umschlag')} v={!!e.ganz} on={(v) => E({ ganz: v })} />}</div></details>
          <details open><summary>{t('Schrift und Zeilen')}</summary><div className="stapel" style={{ paddingTop: 8, gap: 9 }}>
            <div className="chips">{e.zeilen.map((x) => <button key={x.id} className="chip" aria-pressed={sel === x.id} onClick={() => { setSel(x.id); setAll(false); }}>{x.rolle === 'text' ? (x.text || t('Eigener Text')).slice(0, 18) : t(ROLLE[x.rolle])}</button>)}<button className="chip" onClick={() => { const i = newId(); E({ zeilen: [...e.zeilen, { id: i, rolle: 'text', text: t('Roman'), x: 30, y: 46, w: 40, h: 6, schrift: e.zeilen[0]?.schrift ?? 'EB Garamond', groesse: 14, farbe: 4 }] }); setSel(i); setAll(false); }}><Plus size={14} aria-hidden /> {t('Text')}</button></div>
            {z && <div className="stapel zeilenfeld" style={{ gap: 9 }}>
              {z.rolle === 'text' && <F l={t('Text')}><Edit value={z.text} onSave={(v) => Z(z.id, { text: v })} /></F>}
              <F l={t('Schrift')}><div className="zeile"><Sel v={z.schrift} on={(v) => withFont(v, (f) => Z(z.id, { schrift: f }))} o={fonts.map((f) => [f, f])} /><button className="btn" onClick={() => openFonts({ zweck: 'titel' })}>{t('Mehr …')}</button></div></F>
              <div className="zeile"><F l={t('Größe höchstens')}><Num v={z.groesse} min={6} max={160} step={1} on={(v) => Z(z.id, { groesse: v })} /></F><F l={t('Abstand der Buchstaben')}><Num v={Math.round((z.sperr ?? 0) * 100)} min={-10} max={60} step={1} on={(v) => Z(z.id, { sperr: v / 100 })} /></F></div>
              <div className="chips">{([['fett', 'Fett'], ['kursiv', 'Kursiv'], ['gross', 'Großbuchstaben']] as const).map(([k, n]) => <button key={k} className="chip" aria-pressed={!!z[k]} onClick={() => Z(z.id, { [k]: !z[k] })}>{t(n)}</button>)}</div>
              <div className="chips" role="group" aria-label={t('Ausrichtung')}>{([['links', 'Links'], ['mitte', 'Mitte'], ['rechts', 'Rechts']] as const).map(([k, n]) => <button key={k} className="chip" aria-pressed={(z.lage ?? 'mitte') === k} onClick={() => Z(z.id, { lage: k })}>{t(n)}</button>)}</div>
              <div className="feld"><span className="etikett">{t('Farbe')}</span><Swatches v={z.farbe} on={(n) => Z(z.id, { farbe: n ?? 4 })} /></div>
              <div className="feld"><span className="etikett">{t('Fläche dahinter')}</span><Swatches v={z.flaeche} none={t('Keine Fläche')} on={(n) => Z(z.id, { flaeche: n })} /></div>
              <div className="zeile"><F l={t('Drehen (Grad)')}><Num v={z.dreh ?? 0} min={-90} max={90} step={1} on={(v) => Z(z.id, { dreh: v })} /></F><F l={t('Zeilenabstand (%)')}><Num v={Math.round((z.enge || 0.42) * 100)} min={5} max={150} step={5} on={(v) => Z(z.id, { enge: v / 100 })} /></F></div>
              <div className="zeile"><IB title={t('Weiter nach vorn')} onClick={() => E({ zeilen: [...e.zeilen.filter((x) => x.id !== z.id), z] })}><ArrowUp size={16} /></IB><IB title={t('Weiter nach hinten')} onClick={() => E({ zeilen: [z, ...e.zeilen.filter((x) => x.id !== z.id)] })}><ArrowDown size={16} /></IB><span className="fuell" /><button className="btn leicht" onClick={() => { E({ zeilen: e.zeilen.filter((x) => x.id !== z.id) }); setSel(null); }}><Trash2 size={15} />{t('Zeile entfernen')}</button></div></div>}
            {(['titel', 'untertitel', 'autor'] as const).filter((k) => !e.zeilen.some((x) => x.rolle === k)).map((k) => <button key={k} className="btn klein" onClick={() => { const v = bauen(ENTWUERFE.find((x) => x.id === e.von) ?? ENTWUERFE[0]).zeilen.find((x) => x.rolle === k)!; E({ zeilen: [...e.zeilen, v] }); setSel(v.id); }}>{t('{0} wieder zeigen', t(ROLLE[k]))}</button>)}</div></details>
        </> : <>
          <div className="zeile"><F l={t('Hintergrund')}><input type="color" value={c.bg ?? '#24366e'} style={{ width: '100%', height: 32 }} onChange={(x) => S('bg', x.target.value)} /></F><F l={t('Schriftfarbe')}><input type="color" value={c.fg ?? '#ffffff'} style={{ width: '100%', height: 32 }} onChange={(x) => S('fg', x.target.value)} /></F></div>
          <div className="zeile"><F l={t('Schrift')}><Sel v={cover.font} on={(v) => withFont(v, (f) => S('font', f))} o={fonts.map((f) => [f, f])} /></F><F l={t('Titelgröße (pt)')}><Num v={cover.title_size} min={10} max={120} step={1} on={(v) => S('title_size', v)} /></F></div>
        </>}
        <details open={!!cover.image || !e}><summary>{t('Eigenes Bild')}</summary><div className="stapel" style={{ paddingTop: 8 }}>
          <div className="zeile"><label className="btn">{cover.image ? t('Anderes Bild') : t('Bild wählen')}<input type="file" hidden accept="image/png,image/jpeg,image/webp" onChange={async (x) => { const f = x.target.files?.[0]; const m = f && (await run(() => mediaFile(f))); if (m) void S('image', m.sha); }} /></label>{cover.image && <><Pic sha={cover.image} alt="" size={34} /><button className="btn" onClick={() => S('image', '')}>{t('Entfernen')}</button></>}</div>
          {cover.image && !e?.bild && <Check l={t('Bild über den ganzen Umschlag')} v={cover.image_wrap} on={(v) => S('wrap', v)} />}
          {cover.image && e && <><F l={t('Bild abdunkeln')}><Sel v={e.schatten ?? ''} on={(v) => E({ schatten: v })} o={[['', t('Nicht')], ['oben', t('Oben')], ['unten', t('Unten')], ['beide', t('Oben und unten')], ['ganz', t('Überall')]]} /></F>
            <Check l={t('Bild nur in einem Ausschnitt')} v={!!e.bild} on={(v) => E({ bild: v ? [15, 33, 70, 46] : null })} />{e.bild && <Check l={t('Ausschnitt rund')} v={!!e.rund} on={(v) => E({ rund: v })} />}</>}</div></details>
        <details><summary>{t('Rückseite und Rücken')}</summary><div className="stapel" style={{ paddingTop: 8 }}>
          {T(t('Klappentext'), 'blurb', true)}<button className="btn klein" onClick={() => set({ seite: 'klappentext' })}>{t('In der Klappentext-Werkstatt schreiben')}</button>{T(t('Rückentext (leer: Autor und Titel)'), 'spine_text')}
          {e && <><div className="feld"><span className="etikett">{t('Farbe der Rückseite')}</span><Swatches v={e.hinten} none={t('Wie die Vorderseite')} on={(n) => E({ hinten: n })} /></div><div className="feld"><span className="etikett">{t('Schriftfarbe hinten')}</span><Swatches v={e.hintenschrift ?? 4} on={(n) => E({ hintenschrift: n })} /></div></>}
          <Check l={t('Strichcode drucken')} v={cover.barcode} off={!isbn} on={(v) => S('barcode', v)} />{!isbn && <span className="klein leise">{band ? t('Dafür fehlt die ISBN dieses Bands (Gedrucktes Buch, Bände).') : t('Dafür fehlt die ISBN (Einstellungen, Angaben zum Buch).')}</span>}
          <Check l={t('Hilfslinien in der Vorschau')} v={cover.guides} on={(v) => S('guides', v)} />
          <F l={t('Seitenzahl')} hint={t('Kommt aus dem letzten Satz des Buchs.')}><Num v={pages} min={1} step={1} on={(v) => S('pages', v === get().settings.layout?.seiten ? null : v)} /></F></div></details>
        {r && <><Checks v={r.report.checks} /><p className="klein leise">{t('Rücken {0} mm, ganzer Umschlag {1} × {2} mm.', r.spine.toFixed(1).replace('.', komma()), r.width.toFixed(1).replace('.', komma()), r.height.toFixed(1).replace('.', komma()))}</p></>}
        <div className="stapel klebt"><button className="btn haupt" disabled={!r} onClick={async () => { const f = await save('pdf', `${band ? ` ${t('Band')} ${bd + 1}` : ''} ${t('Umschlag')}`); if (f && (await run(() => api('export.cover', { layout: l, cover: { ...cover, guides: false }, pages, path: f })))) done(f); }}>{t('Umschlag-PDF speichern')}</button>
          <div className="zeile"><button className="btn fuell" onClick={() => void outAs('ebook')}>{t('Fürs E-Book nehmen')}</button><button className="btn fuell" onClick={() => void outAs('jpg')}>{t('Als Bild speichern')}</button></div></div>
      </div></nav>
      <div className="umschlagblick">{e && <div className="reiter" role="tablist" aria-label={t('Ansicht')} style={{ height: 34, flex: 'none' }}><button role="tab" aria-selected={!all} onClick={() => setAll(false)}>{t('Vorderseite')}</button><button role="tab" aria-selected={all} onClick={() => setAll(true)}>{t('Ganzer Umschlag')}</button></div>}
        {err ? <p>{err}</p> : e && !all ? <Stage l={l} cover={cover} e={e} sel={sel} pick={setSel} move={Z} /> : url && <img src={url} alt={t('Vorschau des Umschlags')} style={{ maxWidth: '100%', maxHeight: 'calc(100vh - 230px)', boxShadow: 'var(--schatten)' }} />}</div>
    </div>
  );
}
/** Vorderseite mit greifbaren Zeilen: ziehen verschiebt, die Ecke ändert das Feld, Pfeiltasten gehen fein. */
function Stage({ l, cover, e, sel, pick, move }: { l: any; cover: any; e: Entwurf; sel: string | null; pick: (id: string | null) => void; move: (id: string, q: Partial<Zeile>) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [live, setLive] = useState<{ id: string; x: number; y: number; w: number; h: number } | null>(null);
  const [snap, setSnap] = useState(false);
  const cl = (v: number, a: number, b: number) => Math.round(Math.max(a, Math.min(b, v)) * 10) / 10;
  const grab = (ev: React.PointerEvent, z: Zeile, size: boolean) => {
    ev.preventDefault();
    ev.stopPropagation();
    pick(z.id);
    (ev.currentTarget as HTMLElement).focus();
    const b = box.current!.getBoundingClientRect();
    const [sx, sy] = [ev.clientX, ev.clientY];
    let q = { id: z.id, x: z.x, y: z.y, w: z.w, h: z.h };
    let moved = false;
    const go = (m: PointerEvent) => {
      const [dx, dy] = [((m.clientX - sx) / b.width) * 100, ((m.clientY - sy) / b.height) * 100];
      if (!moved && Math.hypot(m.clientX - sx, m.clientY - sy) < 3) return;
      moved = true;
      if (size) q = { ...q, w: cl(z.w + dx, 8, 100 - z.x + 5), h: cl(z.h + dy, 3, 100) };
      else { let x = z.x + dx; const mid = Math.abs(x + z.w / 2 - 50) < 1.3; if (mid) x = 50 - z.w / 2; setSnap(mid); q = { ...q, x: cl(x, -5, 105 - z.w), y: cl(z.y + dy, -5, 105 - z.h) }; }
      setLive(q);
    };
    const up = () => { removeEventListener('pointermove', go); removeEventListener('pointerup', up); setLive(null); setSnap(false); if (moved) move(z.id, { x: q.x, y: q.y, w: q.w, h: q.h }); };
    addEventListener('pointermove', go);
    addEventListener('pointerup', up);
  };
  const key = (ev: React.KeyboardEvent, z: Zeile) => {
    const d = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, [number, number]>)[ev.key];
    if (!d) return;
    ev.preventDefault();
    const k = ev.shiftKey ? 5 : 1;
    move(z.id, { x: cl(z.x + d[0] * k, -5, 105 - z.w), y: cl(z.y + d[1] * k, -5, 105 - z.h) });
  };
  return <><div className="buehne" ref={box} style={{ aspectRatio: `${l.width} / ${l.height}` }} onPointerDown={() => pick(null)}>
    <Front layout={l} cover={live ? { ...cover, guides: false, entwurf: { ...cover.entwurf, zeilen: cover.entwurf.zeilen.map((z: any) => (z.id === live.id ? { ...z, ...live } : z)) } } : { ...cover, guides: false }} alt={t('Vorschau des Umschlags')} />
    {snap && <i className="mittellinie" />}
    {e.zeilen.filter((x) => (x.rolle === 'text' ? x.text : cover[{ titel: 'title', untertitel: 'subtitle', autor: 'author' }[x.rolle]]) || x.id === sel).map((z0) => { const z = live?.id === z0.id ? { ...z0, ...live } : z0; return <div key={z.id} role="button" tabIndex={0} aria-label={t('{0} verschieben', z.rolle === 'text' ? z.text || t('Eigener Text') : t(ROLLE[z.rolle]))} aria-pressed={sel === z.id} className="griff" style={{ left: `${z.x}%`, top: `${z.y}%`, width: `${z.w}%`, height: `${z.h}%`, zIndex: sel === z.id ? 3 : undefined, transform: z.dreh ? `rotate(${z.dreh}deg)` : undefined }} onPointerDown={(ev) => grab(ev, z0, false)} onKeyDown={(ev) => key(ev, z0)}>{sel === z.id && <span className="ecke" aria-hidden onPointerDown={(ev) => grab(ev, z0, true)} />}</div>; })}
  </div><p className="klein leise">{t('Zieh die Zeilen dorthin, wo du sie haben willst. Pfeiltasten verschieben fein.')}</p></>;
}
// ---------- Klein im Shop ----------
function Small({ X }: { X: Ctx }) {
  const { e, l, cover, base } = X;
  const me = { ...cover, guides: false };
  const lang = getLang();
  const others = useMemo(() => { const g = ENTWUERFE.find((v) => v.id === e?.von)?.genre ?? ['roman']; const n: [string, string][] = [[t('Winterlicht'), 'A. Berger'], [t('Die letzte Fähre'), 'Jonas Wolff'], [t('Stille Post'), 'Mara Klein'], [t('Unter uns'), 'Lea Sommer'], [t('Nordwind'), 'T. Hansen']]; return ENTWUERFE.filter((v) => v.id !== e?.von && !v.foto && v.genre.some((x) => g.includes(x))).slice(0, 5).map((v, i) => ({ title: n[i][0], author: n[i][1], subtitle: '', entwurf: kern(bauen(v), { title: n[i][0], author: n[i][1], subtitle: '' }) })); }, [e?.von, lang]);
  const ti = e?.zeilen.find((z) => z.rolle === 'titel');
  const au = e?.zeilen.find((z) => z.rolle === 'autor');
  const grund = (z?: Zeile) => (e && z ? e.farben[z.flaeche ?? 0] : X.c.bg ?? '#24366e');
  const vorn = (z?: Zeile) => (e && z ? e.farben[z.farbe] : X.c.fg ?? '#ffffff');
  const k = kontrast(grund(ti), vorn(ti));
  const words = base.title.trim().split(/\s+/).filter(Boolean).length;
  const v: [string, string][] = [
    [k >= 4.5 ? 'ok' : k >= 3 ? 'warnung' : 'fehler', k >= 4.5 ? t('Der Titel hebt sich gut vom Hintergrund ab.') : t('Titel und Hintergrund sind sich zu ähnlich. Nimm eine hellere oder dunklere Schriftfarbe oder leg eine Fläche dahinter.')],
    [words <= 5 ? 'ok' : 'warnung', words <= 5 ? t('Der Titel ist kurz genug für kleine Bilder.') : t('Der Titel hat {0} Wörter. Setz die wichtigsten größer oder kürze ihn, sonst ist er im Shop kaum zu lesen.', words)],
    [!e || (ti && ti.h >= 14 && ti.groesse >= 30) ? 'ok' : 'warnung', !e || (ti && ti.h >= 14 && ti.groesse >= 30) ? t('Das Titelfeld ist groß genug.') : t('Gib dem Titel mehr Platz. Im Shop ist der Umschlag nur daumennagelgroß.')],
    [!base.author || !e || (au && au.groesse >= 12) ? 'ok' : 'warnung', !base.author || !e || (au && au.groesse >= 12) ? t('Der Name ist lesbar.') : t('Der Name ist sehr klein.')],
  ];
  return <div className="ansicht stapel" tabIndex={0} style={{ gap: 22, ...breit(1100) }}>
    <p className="leise">{t('Die meisten sehen deinen Umschlag zuerst so klein. Kannst du den Titel lesen, ohne näher heranzugehen?')}</p>
    <section className="shopreihe"><h3>{t('In der Trefferliste, neben anderen')}</h3><div>{[others[0], others[1], null, others[2], others[3]].map((o, i) => <figure key={i} data-mein={!o || undefined}><Front layout={l} cover={o ?? me} w={130} alt={o ? '' : t('Dein Umschlag')} /><figcaption>{o ? o.title : base.title || t('Dein Buch')}</figcaption></figure>)}</div></section>
    <div className="zeile" style={{ gap: 40, alignItems: 'start', flexWrap: 'wrap' }}><section className="shopreihe"><h3>{t('Auf dem Handy')}</h3><div>{[others[4] ?? others[0], null, others[1]].map((o, i) => <figure key={i} data-mein={!o || undefined}><Front layout={l} cover={o ?? me} w={66} alt="" /></figure>)}</div></section>
      <section className="shopreihe"><h3>{t('Auf dem Lesegerät, ohne Farbe')}</h3><div><figure><Front layout={l} cover={me} w={130} alt="" grau /></figure></div></section></div>
    <section className="stapel" style={{ gap: 8, maxWidth: 640 }}><h3>{t('Prüfung')}</h3><Checks v={v} /></section>
  </div>;
}
