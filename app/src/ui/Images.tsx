import { useEffect, useMemo, useState } from 'react';
import { mediaFile } from '../api';
import { AVATARE, DINGE, FIGUREN, GRUND, HAARE, HAUT, ORTE, svgText, svgUrl, WESEN, type Bild, type Farben } from '../illustrations';
import { t } from '../i18n';
import { get, put, run } from '../store';
import { closeModal, Modal } from './kit';
import { ImagePlus, Search } from 'lucide-react';

/** Drawing as embedded SVG. */
export const Zeichnung = ({ b, c, size = 72, rund = true }: { b: Bild; c?: Farben; size?: number; rund?: boolean }) => <img className="zeichnung" src={svgUrl(b, c)} alt="" loading="lazy" decoding="async" draggable={false} style={{ width: size, height: size, objectFit: 'contain', borderRadius: rund ? '50%' : 8 }} />;
/** Place as PNG in the project so that the image also goes into issues and on the website. */
export async function alsBild(b: Bild, c?: Farben): Promise<string | undefined> {
  const u = URL.createObjectURL(new Blob([svgText(b, 512, c)], { type: 'image/svg+xml' }));
  try {
    const i = new Image();
    i.src = u;
    await i.decode();
    const cv = document.createElement('canvas');
    cv.width = cv.height = 512;
    cv.getContext('2d')!.drawImage(i, 0, 0, 512, 512);
    const blob = await new Promise<Blob>((ok, no) => cv.toBlob((x) => (x ? ok(x) : no(new Error('PNG'))), 'image/png'));
    return (await mediaFile(new File([blob], `${b.id}.png`, { type: 'image/png' }))).sha;
  } finally { URL.revokeObjectURL(u); }
}
const REITER: [string, string, Bild[]][] = [['figur', 'Figuren', FIGUREN], ['wesen', 'Wesen', WESEN], ['ort', 'Orte', ORTE], ['ding', 'Gegenstände', DINGE]];
const Punkte = ({ l, name, v, on }: { l: [string, string, string][]; name: string; v?: string; on: (v?: string) => void }) => <div className="farbreihe"><span className="klein leise">{name}</span><div>{l.map(([k, c, n]) => <button key={k} className="farbpunkt" style={{ background: c }} aria-label={`${name}: ${n}`} aria-pressed={v === k} onClick={() => on(v === k ? undefined : k)} />)}</div></div>;
const FARBNAMEN: Record<string, string> = { schwarz: 'schwarz', braun: 'braun', hell: 'hellbraun', blond: 'blond', rot: 'rot', grau: 'grau', weiss: 'weiß', blau: 'blau', pink: 'pink', sand: 'Sand', gruen: 'grün', rosa: 'rosa', flieder: 'Flieder', tuerkis: 'türkis', nacht: 'Nacht', rost: 'Rost', ocker: 'Ocker' };
/** Seek in name, group and short name so that "Oma" also finds the old woman. */
export const passt = (b: Bild, q: string) => { const w = q.trim().toLowerCase(); return [t(b.name), t(b.g), b.id.slice(b.id.indexOf('-') + 1)].some((x) => x.toLowerCase().includes(w)); };
/** Jump to a group or show all groups when none is selected. */
export function Gruppen({ l, v, on }: { l: Bild[]; v: string; on: (g: string) => void }) {
  const g = [...new Set(l.map((b) => b.g))];
  return g.length < 2 ? null : <div className="gruppen" role="group" aria-label={t('Gruppe')}>{['', ...g].map((x) => <button key={x} className="chip" aria-pressed={v === x} onClick={() => on(x)}>{x ? t(x) : t('Alle')}</button>)}</div>;
}
/** Built-in illustrations for characters, creatures, locations and objects. */
export function BildWahl({ data }: { data?: any }) {
  const id = String(data?.id ?? '');
  const e = get().codex[id] ?? {};
  const [tab, setTab] = useState<string>(e.kind === 'ort' ? 'ort' : ['gegenstand', 'begriff', 'ereignis'].includes(e.kind) ? 'ding' : 'figur');
  const [q, setQ] = useState('');
  const [cur, setCur] = useState<Bild | undefined>(() => AVATARE.find((b) => b.id === e.avatar?.id));
  const [c, setC] = useState<Farben>(e.avatar?.farben ?? {});
  const [busy, setBusy] = useState(false);
  const [gr, setGr] = useState('');
  const alle = REITER.find((r) => r[0] === tab)![2];
  const list = q.trim() ? AVATARE.filter((b) => passt(b, q)) : gr ? alle.filter((b) => b.g === gr) : alle;
  const groups = useMemo(() => [...new Set(list.map((b) => b.g))], [list]);
  useEffect(() => { if (cur) setTab(REITER.find((r) => r[2].includes(cur))?.[0] ?? 'figur'); }, []); // eslint-disable-line
  const own = async (f?: File) => { const m = f && (await run(() => mediaFile(f))); if (m) { await put('codex', id, { image: m.sha, avatar: null }); closeModal(); } };
  const take = async (b = cur) => { if (!b) return; setBusy(true); const sha = await run(() => alsBild(b, c)); setBusy(false); if (sha) { await put('codex', id, { image: sha, avatar: { id: b.id, farben: c } }); closeModal(); } };
  return <Modal title={t('Bild für {0}', e.name || t('Eintrag'))} wide foot={<><label className="btn"><ImagePlus size={16} />{t('Eigenes Bild wählen')}<input type="file" hidden accept="image/*" onChange={(x) => void own(x.target.files?.[0])} /></label>{e.image && <button className="btn" onClick={() => void put('codex', id, { image: null, avatar: null }).then(closeModal)}>{t('Bild entfernen')}</button>}<span className="fuell" /><button className="btn haupt" disabled={!cur || busy} onClick={() => void take()}>{t('Dieses Bild nehmen')}</button></>}>
    <div className="bildwahl"><div className="stapel" style={{ gap: 12, minHeight: 0 }}>
      <div className="zeile"><nav className="reiter klein-reiter" role="tablist" aria-label={t('Art')}>{REITER.map(([k, n]) => <button key={k} role="tab" aria-selected={!q && tab === k} onClick={() => { setQ(''); setGr(''); setTab(k); }}>{t(n)}</button>)}</nav><span className="fuell" /><label className="suchzeile"><Search size={15} aria-hidden /><input value={q} aria-label={t('Bild suchen')} placeholder={t('Suchen, z. B. Pirat')} onChange={(x) => setQ(x.target.value)} /></label></div>
      {!q.trim() && <Gruppen l={alle} v={gr} on={setGr} />}
      <div className="bilderfeld" key={`${tab}${gr}`}>{groups.map((g) => <section key={g}>{groups.length > 1 && <h4>{t(g)}</h4>}<div>{list.filter((b) => b.g === g).map((b) => <button key={b.id} aria-pressed={cur?.id === b.id} onClick={() => setCur(b)} onDoubleClick={() => { setCur(b); void take(b); }}><Zeichnung b={b} size={78} c={cur?.id === b.id ? c : undefined} /><span>{t(b.name)}</span></button>)}</div></section>)}{!list.length && <p className="leise">{t('Nichts gefunden.')}</p>}</div>
    </div>
    <aside>{cur ? <><Zeichnung b={cur} c={c} size={176} /><b>{t(cur.name)}</b>
      {cur.farben?.includes('haut') && <Punkte name={t('Haut')} l={HAUT.map((x, i) => [String(i), x, t('Ton {0}', i + 1)])} v={c.haut === undefined ? undefined : String(c.haut)} on={(v) => setC({ ...c, haut: v === undefined ? undefined : +v })} />}
      {cur.farben?.includes('haar') && <Punkte name={t('Haare')} l={Object.entries(HAARE).map(([n, x]) => [x, x, t(FARBNAMEN[n])])} v={c.haar} on={(v) => setC({ ...c, haar: v })} />}
      {cur.farben?.includes('bg') && <Punkte name={t('Hintergrund')} l={Object.entries(GRUND).map(([n, x]) => [x, x, t(FARBNAMEN[n])])} v={c.bg} on={(v) => setC({ ...c, bg: v })} />}</> : <p className="leise">{t('Such dir links ein Bild aus. Bei Figuren kannst du danach Haut, Haare und Hintergrund ändern.')}</p>}</aside></div>
  </Modal>;
}
