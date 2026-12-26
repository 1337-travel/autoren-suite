import '@excalidraw/excalidraw/index.css';
import { useEffect, useMemo, useRef, useState } from 'react';
import { fromB64, mediaFile, toB64, api } from '../api';
import { newId } from '../editor/suggest';
import { getLang, t } from '../i18n';
import { create, del, find, flushers, get, guest, manuscript, put, reloadScenes, run, scenes, set, toast, useStore } from '../store';
import { confirm, Edit, IB, menuAt, Pfad } from '../ui/kit';
import { openCodex } from '../ui/Seite';
import { WorldMap } from './Map';
import { BookImage, BookOpen, Copy, Ellipsis, FileText, ImagePlus, Map as MapIcon, Mountain, Plus, Search, Trash2, User } from 'lucide-react';
import { AVATARE, BAUSTEINE, DINGE, FIGUREN, ORTE, svgText, WESEN, type Bild } from '../bilder';
import { Gruppen, passt, Zeichnung } from '../ui/Bilder';
import { dateien, free, fresh, kueste, LINIEN, linie, mitBildern, neueKueste, newTies, refArt, refCard, refText, stein, TAFELN, wandeln, zeichnung, type Tafel } from '../tafel';
import { KIND, Pic } from './Codex';

(window as any).EXCALIDRAW_ASSET_PATH = new URL('./excalidraw/', document.baseURI).href;
/** Kleines Bild einer Tafel, ohne den Zeichner zu laden. */
export function Mini({ el }: { el: readonly any[] }) {
  const l = el.filter((e) => !e.isDeleted).slice(0, 260);
  if (!l.length) return <svg viewBox="0 0 200 120" aria-hidden />;
  const box = (e: any) => { const p: number[][] = e.points ?? [[0, 0], [e.width ?? 0, e.height ?? 0]]; const xs = p.map((q) => q[0]); const ys = p.map((q) => q[1]); return [e.x + Math.min(...xs), e.y + Math.min(...ys), e.x + Math.max(...xs), e.y + Math.max(...ys)]; };
  const b = l.filter((e) => e.type !== 'text' || e.width).map(box);
  const [x0, y0, x1, y1] = [Math.min(...b.map((q) => q[0])), Math.min(...b.map((q) => q[1])), Math.max(...b.map((q) => q[2])), Math.max(...b.map((q) => q[3]))];
  const m = Math.max(x1 - x0, y1 - y0) * 0.03;
  const glatt = (p: number[][]) => p.map((q, i) => { if (!i) return `M${q[0]} ${q[1]}`; const [a, c, z] = [p[i - 1], q, p[i + 1] ?? q]; const v = p[i - 2] ?? a; return `C${a[0] + (c[0] - v[0]) / 6} ${a[1] + (c[1] - v[1]) / 6} ${c[0] - (z[0] - a[0]) / 6} ${c[1] - (z[1] - a[1]) / 6} ${c[0]} ${c[1]}`; }).join(' ');
  return <svg viewBox={`${x0 - m} ${y0 - m} ${x1 - x0 + 2 * m} ${y1 - y0 + 2 * m}`} aria-hidden>{l.map((e, i) => e.type === 'image' ? (() => { const z = zeichnung(e.fileId); return e.customData?.media ? null : z ? <svg key={i} x={e.x} y={e.y} width={e.width} height={e.height} viewBox={`0 0 ${200 * (z.breit ?? 1)} 200`} dangerouslySetInnerHTML={{ __html: z.svg() }} /> : <circle key={i} cx={e.x + e.width / 2} cy={e.y + e.height / 2} r={e.width / 2} fill="var(--linie)" />; })()
    : e.points ? <path key={i} transform={`translate(${e.x} ${e.y})`} d={e.roundness === null || e.points.length < 3 ? `M${e.points.map((q: number[]) => q.join(' ')).join('L')}` : glatt(e.points)} fill={e.type === 'line' && e.backgroundColor && e.backgroundColor !== 'transparent' ? e.backgroundColor : 'none'} stroke={e.strokeColor ?? '#495057'} strokeWidth={Math.max(e.strokeWidth ?? 2, (x1 - x0) / 420)} />
    : e.type === 'rectangle' || e.type === 'diamond' ? <rect key={i} x={e.x} y={e.y} width={e.width} height={e.height} rx={10} fill={e.backgroundColor ?? '#fff'} stroke={e.strokeColor ?? '#495057'} strokeWidth={Math.max(2, (x1 - x0) / 420)} /> : e.type === 'ellipse' ? <ellipse key={i} cx={e.x + e.width / 2} cy={e.y + e.height / 2} rx={e.width / 2} ry={e.height / 2} fill={e.backgroundColor ?? 'none'} stroke={e.strokeColor} strokeWidth="3" /> : null)}</svg>;
}
/** Eine Tafel als Bild vorn ins Buch stellen, zum Beispiel die Landkarte. */
const insBuch = (name: string, bild: () => Promise<string>) => run(async () => {
  const sha = await bild();
  const id = await create('front', manuscript()!.id, name, 0);
  if (!id) return;
  await api('scene.set', { id, doc: { type: 'doc', content: [{ type: 'image', attrs: { src: sha, alt: name, width: 100 } }] } });
  reloadScenes([id]);
  set({ view: 'schreiben', sel: [id], focus: id });
  toast(t('„{0}“ steht jetzt vorn im Buch.', name));
});
/** Tafeln und Landkarten: erst die Übersicht, dann die einzelne Tafel. */
export function Board() {
  const boards = useStore((s) => s.boards);
  const theme = useStore((s) => s.prefs.theme);
  const role = useStore((s) => s.role);
  const list = Object.entries(boards).sort((a, b) => (a[1].created ?? 0) - (b[1].created ?? 0));
  const [id, setId] = useState<string | null>(null);
  const add = async (kind?: string) => { const i = newId(); await put('boards', i, { name: kind ? t('Landkarte {0}', list.length + 1) : t('Tafel {0}', list.length + 1), created: Date.now(), ...(kind ? { kind, pins: [] } : { elements: '[]' }) }); setId(i); };
  const b = id ? boards[id] : null;
  const [Ex, setEx] = useState<any>(null);
  const [side, setSide] = useState<'' | 'steine' | 'buch'>('');
  const from = async (v: Tafel) => { const i = newId(); const roh = mitBildern(v.make()); const files = await run(() => dateien(roh)); await put('boards', i, { name: t(v.name), created: Date.now(), neu: true, roh: true, art: v.g, files: files ?? {}, elements: JSON.stringify(roh) }); setSide(v.g === 'karte' ? 'steine' : ''); setId(i); neueKueste(); };
  useEffect(() => { const f = () => setId(null); addEventListener('uebersicht', f); return () => removeEventListener('uebersicht', f); }, []);
  useEffect(() => { if (b && b.kind !== 'karte' && !Ex) void run(async () => { const m = await import('@excalidraw/excalidraw'); setEx(() => m.Excalidraw); }); }, [!!b]); // eslint-disable-line
  const open = (i: string) => { setSide(boards[i]?.art === 'karte' ? 'steine' : ''); setId(i); };
  const remove = (i: string) => confirm(t('Tafel löschen?'), t('„{0}“ wird gelöscht.', boards[i].name), t('Löschen'), () => { void del('boards', [i]); setId(null); });
  const vorlagen = useMemo(() => TAFELN.map((v) => ({ v, el: v.make() })), [b === null]); // eslint-disable-line
  const minis = useMemo(() => Object.fromEntries(list.map(([i, x]) => { try { return [i, JSON.parse(x.elements ?? '[]')]; } catch { return [i, []]; } })), [boards]); // eslint-disable-line
  if (!b) return <>
    <div className="ansicht-kopf"><h2>{t('Tafel')}</h2></div>
    <div className="ansicht tafeluebersicht">
      {list.length > 0 && <section><h3>{t('Deine Tafeln')}</h3><div className="tafelkarten">{list.map(([i, x]) => <div key={i} className="tafelkarte"><button onClick={() => open(i)}><span className="tafelbild">{x.kind === 'karte' ? (x.image ? <Pic sha={x.image} alt="" size={400} /> : <MapIcon size={34} aria-hidden />) : <Mini el={minis[i]} />}</span><b>{x.name}</b></button><IB title={t('Mehr')} aria-haspopup="menu" onClick={(e: any) => menuAt(e.currentTarget, [{ label: t('Öffnen'), run: () => open(i) }, { label: t('Verdoppeln'), icon: <Copy size={15} />, run: () => void put('boards', newId(), { ...x, name: `${x.name} 2`, created: Date.now() }) }, null, { label: t('Löschen'), icon: <Trash2 size={15} />, run: () => remove(i) }])}><Ellipsis size={17} /></IB></div>)}</div></section>}
      {([['karte', t('Neue Landkarte'), t('Zieh Berge, Wälder, Städte und Straßen auf die Karte. Alles lässt sich verschieben, vergrößern und beschriften.')], ['denken', t('Ideen ordnen'), t('Zum Nachdenken mit Karten, Pfeilen, Bildern und Skizzen.')], ['buch', t('Aus deinem Buch'), t('Diese Tafeln füllen sich von selbst mit deinen Figuren und Szenen und bleiben damit verbunden.')]] as [string, string, string][]).map(([g, h, p]) => <section key={g}><h3>{h}</h3><p className="leise">{p}</p><div className="tafelkarten">
        {g === 'denken' && <div className="tafelkarte"><button onClick={() => void add()}><span className="tafelbild leerblatt"><Plus size={30} aria-hidden /></span><b>{t('Leere Tafel')}</b><small>{t('Ein leeres Blatt für alles.')}</small></button></div>}
        {vorlagen.filter((x) => x.v.g === g).map(({ v, el }) => <div key={v.id} className="tafelkarte"><button onClick={() => void from(v)}><span className="tafelbild"><Mini el={el} /></span><b>{t(v.name)}</b><small>{t(v.text)}</small></button></div>)}
        {g === 'karte' && <div className="tafelkarte"><button onClick={() => void add('karte')}><span className="tafelbild leerblatt"><ImagePlus size={30} aria-hidden /></span><b>{t('Eigenes Bild als Karte')}</b><small>{t('Stadtplan, Grundriss oder Zeichnung laden und Nadeln mit Orten setzen.')}</small></button></div>}
      </div></section>)}
    </div></>;
  return (
    <>
      <div className="ansicht-kopf"><Pfad root={t('Alle Tafeln')} back={() => setId(null)}><Edit value={b.name} aria-label={t('Name der Tafel')} style={{ width: 230, fontWeight: 600 }} onSave={(v) => put('boards', id!, { name: v })} /></Pfad><IB title={t('Tafel löschen')} onClick={() => remove(id!)}><Trash2 size={16} /></IB><span className="fuell" />{(b.kind !== 'karte' || b.image) && !guest(role) && <button className="btn" onClick={() => (b.kind === 'karte' ? void insBuch(b.name, async () => String(b.image)) : dispatchEvent(new Event('tafel-ins-buch')))}><BookImage size={16} />{t('Ins Buch einsetzen')}</button>}{b.kind !== 'karte' && <><button className="btn" aria-pressed={side === 'steine'} onClick={() => setSide(side === 'steine' ? '' : 'steine')}><Mountain size={16} />{t('Bausteine')}</button><button className="btn" aria-pressed={side === 'buch'} onClick={() => setSide(side === 'buch' ? '' : 'buch')}><BookOpen size={16} />{t('Aus dem Buch')}</button></>}</div>
      {b.kind === 'karte' ? <WorldMap key={id} id={id!} /> : Ex ? <Canvas key={id} id={id!} Ex={Ex} side={side} dark={document.documentElement.dataset.theme === 'nacht'} theme={theme} /> : <div className="leer">{t('Lade …')}</div>}
    </>
  );
}
/** Die Kartenschrift muss da sein, sonst werden Zeilen falsch umbrochen. */
const font = async () => { for (let i = 0; i < 25; i++) { if ([...document.fonts].some((f) => f.family.includes('Nunito'))) break; await new Promise((k) => setTimeout(k, 80)); } await Promise.race([document.fonts.load('15px Nunito', 'Aäß'), new Promise((k) => setTimeout(k, 2500))]).catch(() => {}); };
function Canvas({ id, Ex, dark, side }: { id: string; Ex: any; dark: boolean; side: '' | 'steine' | 'buch'; theme: string }) {
  const ed = useRef<any>(null);
  const [ties, setTies] = useState<ReturnType<typeof newTies>>([]);
  const [on, setOn] = useState<string[]>([]);
  const known = useRef<Record<string, { sha: string; mime: string }>>({});
  const last = useRef('');
  const there = useRef(false);
  const redo = useRef(false);
  const pend = useRef<{ el: readonly any[]; files: any } | null>(null);
  const tm = useRef<number | undefined>(undefined);
  const init = useMemo(() => run(async () => {
    const b = get().boards[id];
    known.current = { ...(b.files ?? {}) };
    last.current = b.elements ?? '[]';
    const files: any = {};
    for (const [f, m] of Object.entries(known.current)) { try { const d = await api('media.get', { sha: m.sha }); files[f] = { id: f, mimeType: m.mime, dataURL: `data:${m.mime};base64,${d.data}`, created: 1 }; } catch { /* Bild fehlt */ } }
    const el = JSON.parse(last.current);
    const f = fresh(b.roh ? wandeln(await import('@excalidraw/excalidraw'), el) : el);
    redo.current = f.changed;
    return { elements: f.el, files, appState: { viewBackgroundColor: 'transparent', currentItemRoughness: 0, currentItemFontFamily: get().boards[id]?.art === 'karte' ? 5 : 6, currentItemStrokeColor: '#4a3a30', ...(get().boards[id]?.art === 'karte' ? { currentItemFontSize: 32 } : {}) }, scrollToContent: true };
  }), [id]);
  const save = async () => {
    clearTimeout(tm.current);
    tm.current = undefined;
    const p = pend.current;
    pend.current = null;
    if (!p) return;
    const el = p.el.filter((e) => !e.isDeleted);
    const j = JSON.stringify(el);
    if (j === last.current) return;
    last.current = j;
    for (const e of el) if (e.type === 'image' && e.fileId && !known.current[e.fileId] && p.files[e.fileId]) {
      const f = p.files[e.fileId];
      const m = await run(() => api('media.add', { name: 'tafel', mime: f.mimeType, data: f.dataURL.split(',')[1] }));
      if (m) known.current[e.fileId] = { sha: m.sha, mime: f.mimeType };
    }
    await put('boards', id, { elements: j, files: known.current, roh: null, neu: null });
  };
  useEffect(() => { flushers.add(save); return () => { void save(); flushers.delete(save); }; }, []); // eslint-disable-line
  // Beim Anlegen war die Schrift noch nicht geladen: Zeilen in den Karten einmal neu umbrechen
  const settle = async () => {
    const m = await import('@excalidraw/excalidraw');
    for (let i = 0; i < 100 && !ed.current?.getSceneElements().length; i++) await new Promise((k) => setTimeout(k, 100));
    await font();
    // Noch nichts geladen: nichts anfassen, sonst würde eine leere Tafel gespeichert
    if (!ed.current?.getSceneElements().length) return;
    ed.current.updateScene({ elements: m.restoreElements(ed.current.getSceneElements().map((e: any) => (e.type === 'text' && e.containerId && e.originalText ? { ...e, text: e.originalText } : e)), null, { refreshDimensions: true, repairBindings: true }), captureUpdate: m.CaptureUpdateAction.NEVER });
    ed.current.scrollToContent(undefined, { fitToViewport: true, viewportZoomFactor: get().boards[id]?.art === 'karte' ? 0.97 : 0.85, maxZoom: 1 });
    
  };
  // Beim Öffnen die ganze Tafel zeigen, nicht nur einen Ausschnitt
  const whole = async () => { for (let i = 0; i < 60 && !ed.current?.getSceneElements().length; i++) await new Promise((k) => setTimeout(k, 100)); if (ed.current?.getSceneElements().length) ed.current.scrollToContent(undefined, { fitToViewport: true, viewportZoomFactor: 0.85, maxZoom: 1 }); };
  useEffect(() => { void init.then(() => { if (redo.current || get().boards[id]?.neu) void settle(); else void whole(); }); }, []); // eslint-disable-line
  const place = async (ref: string, at?: { clientX: number; clientY: number }) => {
    const m = await import('@excalidraw/excalidraw');
    await font();
    const s = ed.current.getAppState();
    const p = at ? m.viewportCoordsToSceneCoords(at, s) : { x: 0, y: 0 };
    const roh = mitBildern([refCard(ref, { x: p.x - 105, y: p.y - 46 })]);
    for (const e of roh) if (e.type === 'image') { known.current[e.fileId] ??= { sha: e.customData.media, mime: 'image/png' }; const d = await run(() => api('media.get', { sha: e.customData.media })); if (d) ed.current.addFiles([{ id: e.fileId, mimeType: 'image/png', dataURL: `data:image/png;base64,${d.data}`, created: 1 }]); }
    const el = wandeln(m, roh);
    const z = s.zoom.value;
    const view = { x: -s.scrollX + 16 / z, y: -s.scrollY + 76 / z, w: (s.width - 32) / z, h: (s.height - 140) / z };
    if (!at) { const f = free(ed.current.getSceneElements(), el[0].width, el[0].height, view); const [dx, dy] = [f.x - el[0].x, f.y - el[0].y]; for (const e of el) { e.x += dx; e.y += dy; } }
    ed.current.updateScene({ elements: [...ed.current.getSceneElements(), ...el], captureUpdate: m.CaptureUpdateAction.IMMEDIATELY });
    if (!at && (el[0].x < view.x || el[0].y < view.y || el[0].x + el[0].width > view.x + view.w || el[0].y + el[0].height > view.y + view.h)) ed.current.scrollToContent(undefined, { fitToViewport: true, viewportZoomFactor: 0.85, maxZoom: 1, animate: true });
  };
  /** Baustein, Linie oder Fläche einsetzen: an der Mausstelle oder in der Mitte. */
  const setze = async (k: string, at?: { clientX: number; clientY: number }) => {
    const m = await import('@excalidraw/excalidraw');
    const s = ed.current.getAppState();
    const z = s.zoom.value;
    const p = at ? m.viewportCoordsToSceneCoords(at, s) : { x: -s.scrollX + s.width / 2 / z + (Math.random() - 0.5) * 60, y: -s.scrollY + s.height / 2 / z + (Math.random() - 0.5) * 60 };
    const l = LINIEN.find((x) => x.id === k);
    const b = zeichnung(k);
    if (b) ed.current.addFiles([{ id: k, mimeType: 'image/svg+xml', dataURL: `data:image/svg+xml;base64,${toB64(new TextEncoder().encode(svgText(b, 512, undefined, true)))}`, created: Date.now() }]);
    const roh = k === 'land' ? linie(k, p.x, p.y, kueste(Math.random() * 1e6, 260 / z, 170 / z), { roundness: null }) : l ? linie(k, p.x - 125, p.y - 80) : stein(k, p.x, p.y, b?.frei ? undefined : 120);
    const el = wandeln(m, [roh]);
    const old = ed.current.getSceneElements();
    // Flächen gehören unter alles, was schon steht, aber über den Hintergrund
    const base = l?.flaeche ? old.filter((e: any) => e.locked || (e.type === 'line' && e.backgroundColor !== 'transparent')) : old;
    ed.current.updateScene({ elements: l?.flaeche ? [...base, ...el, ...old.filter((e: any) => !base.includes(e))] : [...old, ...el], appState: { selectedElementIds: { [el[0].id]: true } }, captureUpdate: m.CaptureUpdateAction.IMMEDIATELY });
  };
  useEffect(() => {
    const f = () => void insBuch(String(get().boards[id]?.name ?? t('Tafel')), async () => {
      const m = await import('@excalidraw/excalidraw');
      const karte = get().boards[id]?.art === 'karte';
      const b = await m.exportToBlob({ elements: ed.current.getSceneElements(), files: ed.current.getFiles(), appState: { exportBackground: true, viewBackgroundColor: '#ffffff' }, exportPadding: karte ? 0 : 24, mimeType: 'image/png', getDimensions: (w: number, h: number) => { const k = Math.min(4, 3000 / Math.max(w, h)); return { width: w * k, height: h * k, scale: k }; } });
      return (await mediaFile(new File([b], 'Tafel.png', { type: 'image/png' }))).sha;
    });
    addEventListener('tafel-ins-buch', f);
    return () => removeEventListener('tafel-ins-buch', f);
  }, [id]);
  const look = (el: readonly any[]) => { const x = newTies(el); setTies((o) => (JSON.stringify(o) === JSON.stringify(x) ? o : x)); const r = [...new Set(el.filter((e) => !e.isDeleted && e.customData?.ref).map((e) => e.customData.ref as string))]; setOn((o) => (o.join() === r.join() ? o : r)); };
  const visit = (e: any, ev: any) => { const r = e.customData?.ref as string | undefined; if (!r) return; ev.preventDefault(); const i = r.slice(r.indexOf(':') + 1); if (!refText(r)) return void toast(t('Den Eintrag gibt es im Buch nicht mehr.'), 'fehler'); if (r.startsWith('codex:')) openCodex(i); else if (find(i)) set({ view: 'schreiben', sel: [i], focus: i }); };
  return <div style={{ flex: 1, minHeight: 0, display: 'flex' }}><div className="tafelfeld" onDragOver={(e) => { if (e.dataTransfer.types.includes('application/x-karte') || e.dataTransfer.types.includes('application/x-stein')) e.preventDefault(); }} onDropCapture={(e) => { const k = e.dataTransfer.getData('application/x-stein'); if (k) { e.preventDefault(); e.stopPropagation(); void setze(k, { clientX: e.clientX, clientY: e.clientY }); return; } const r = e.dataTransfer.getData('application/x-karte'); if (r) { e.preventDefault(); e.stopPropagation(); void place(r, { clientX: e.clientX, clientY: e.clientY }); } }}>
    {ties.length > 0 && <div className="tafelhinweis"><span>{ties.length === 1 ? t('{0} und {1} sind hier verbunden, im Codex noch nicht.', get().codex[ties[0].a]?.name, get().codex[ties[0].b]?.name) : t('{0} Verbindungen stehen noch nicht im Codex.', ties.length)}</span><button className="btn klein" onClick={() => void (async () => { for (const x of ties) await put('relations', newId(), x); setTies([]); toast(t('Als Beziehung im Codex eingetragen')); })()}>{t('Eintragen')}</button></div>}
    <Ex excalidrawAPI={(a: any) => { ed.current = a; if ('__s' in window) Object.assign(window, { __tafel: a }); setTimeout(() => document.querySelector('.main-menu-trigger')?.setAttribute('aria-label', t('Menü')), 400); }} onLinkOpen={visit} initialData={init} langCode={getLang() === 'en' ? 'en' : 'de-DE'} theme={dark && get().boards[id]?.art !== 'karte' ? 'dark' : 'light'} onChange={(el: readonly any[], _s: any, files: any) => { if (!there.current && !el.length && last.current !== '[]') return; there.current = true; pend.current = { el, files }; look(el); tm.current ??= window.setTimeout(save, 1200); }} UIOptions={{ canvasActions: { loadScene: false, export: { saveFileToDisk: true }, toggleTheme: false } }} /></div>{side === 'buch' ? <FromBook on={on} place={(r) => void place(r)} /> : side === 'steine' ? <Steine nimm={(k) => void setze(k)} karte={get().boards[id]?.art === 'karte'} /> : null}</div>;
}
/** Alles zum Hineinziehen: Landschaft, Bauten, Wege, Zeichen, Figuren, Wesen und Dinge. */
function Steine({ nimm, karte }: { nimm: (k: string) => void; karte: boolean }) {
  const [tab, setTab] = useState(karte ? 'karte' : 'figur');
  const [q, setQ] = useState('');
  const zieh = (k: string) => ({ draggable: true, onDragStart: (e: React.DragEvent) => { e.dataTransfer.setData('application/x-stein', k); e.dataTransfer.effectAllowed = 'copy'; }, onClick: () => nimm(k) });
  const T: [string, string, Bild[]][] = [['karte', t('Karte'), BAUSTEINE], ['figur', t('Figuren'), [...FIGUREN, ...WESEN]], ['ort', t('Orte'), ORTE], ['ding', t('Dinge'), DINGE]];
  const [gr, setGr] = useState('');
  const alle = T.find((x) => x[0] === tab)![2];
  const l = q.trim() ? [...BAUSTEINE, ...AVATARE].filter((b) => passt(b, q)) : gr ? alle.filter((b) => b.g === gr) : alle;
  const groups = [...new Set(l.map((b) => b.g))];
  return <aside className="ausbuch steine"><p className="klein leise">{t('Zieh etwas auf die Tafel oder klick es an. Beschriften kannst du mit dem Werkzeug A oben.')}</p>
    <label className="suchzeile"><Search size={15} aria-hidden /><input value={q} placeholder={t('Suchen, z. B. Drache')} aria-label={t('Baustein suchen')} onChange={(e) => setQ(e.target.value)} /></label>
    <nav className="reiter klein-reiter" role="tablist" aria-label={t('Bausteine')}>{T.map(([k, n]) => <button key={k} role="tab" aria-selected={!q && tab === k} onClick={() => { setQ(''); setGr(''); setTab(k); }}>{n}</button>)}</nav>
    {!q.trim() && <Gruppen l={alle} v={gr} on={setGr} />}
    {!q && !gr && tab === 'karte' && <section><h4>{t('Wege und Flächen')}</h4><div className="steinfeld">{LINIEN.map((x) => <button key={x.id} {...zieh(x.id)} title={x.flaeche ? t('Fläche. Doppelklick darauf, dann ziehst du an den Punkten.') : t('Linie. Doppelklick darauf, dann ziehst du an den Punkten.')}><Mini el={[linie(x.id, 0, 0)]} /><span>{t(x.name)}</span></button>)}</div></section>}
    {groups.map((g) => <section key={g}><h4>{t(g)}</h4><div className="steinfeld">{l.filter((b) => b.g === g).map((b) => <button key={b.id} {...zieh(b.id)}><Zeichnung b={b} size={62} rund={!b.frei} /><span>{t(b.name)}</span></button>)}</div></section>)}
    {!l.length && <p className="leise">{t('Nichts gefunden.')}</p>}</aside>;
}
/** Szenen und Codex-Einträge zum Hinüberziehen. */
function FromBook({ on, place }: { on: string[]; place: (r: string) => void }) {
  const codex = useStore((s) => s.codex);
  const binder = useStore((s) => s.binder);
  const [q, setQ] = useState('');
  const m = manuscript(binder);
  const all: [string, string, string][] = [...Object.entries(codex).map(([i, e]) => [`codex:${i}`, String(e.name ?? ''), (e.kind ?? 'figur') === 'figur' ? t('Figuren') : e.kind === 'ort' ? t('Orte') : t('Dinge und Begriffe')] as [string, string, string]), ...(m ? scenes([m]).filter((n) => n.kind === 'scene').map((n) => [`scene:${n.id}`, n.title, t('Szenen')] as [string, string, string]) : [])];
  const l = all.filter((x) => !q || x[1].toLowerCase().includes(q.toLowerCase()));
  return <aside className="ausbuch"><p className="klein leise">{t('Zieh Karten auf die Tafel oder klick sie an. Ändert sich der Eintrag im Buch, ändert sich auch die Karte.')}</p><input value={q} placeholder={t('Suchen')} aria-label={t('Suchen')} onChange={(e) => setQ(e.target.value)} />
    {[t('Figuren'), t('Orte'), t('Dinge und Begriffe'), t('Szenen')].map((g) => { const x = l.filter((y) => y[2] === g); return x.length > 0 && <section key={g}><h4>{g}</h4>{x.slice(0, 200).map(([r, n]) => <button key={r} draggable onDragStart={(e) => { e.dataTransfer.setData('application/x-karte', r); e.dataTransfer.effectAllowed = 'copy'; }} onClick={() => place(r)}>{r.startsWith('scene') ? <FileText size={15} /> : (() => { const I = KIND[refArt(r)]?.icon ?? User; return <I size={15} />; })()}<span className="kurz">{n}</span>{on.includes(r) && <small className="leise">{t('liegt schon da')}</small>}</button>)}</section>; })}
    {!all.length && <p className="leise">{t('Noch keine Szenen und Figuren im Buch.')}</p>}</aside>;
}
export { fromB64, toB64 };
