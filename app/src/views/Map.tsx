import { useEffect, useRef, useState } from 'react';
import { mediaFile, mediaUrl } from '../api';
import { t } from '../i18n';
import { get, put, run, set, useStore } from '../store';
import { places } from '../ui/Inspector';
import { Edit, Sel } from '../ui/kit';

type Pin = { x: number; y: number; codex?: string; text?: string };
/** A map of the world of novels: image with needles pointing to places in codex. */
export function WorldMap({ id }: { id: string }) {
  const b = useStore((s) => s.boards[id]) ?? {};
  useStore((s) => s.codex);
  const pins: Pin[] = b.pins ?? [];
  const [u, setU] = useState('');
  const [cur, setCur] = useState<number | null>(null);
  const [z, setZ] = useState(1);
  const img = useRef<HTMLDivElement>(null);
  const drag = useRef<{ i: number; moved: boolean } | null>(null);
  const [tmp, setTmp] = useState<Pin | null>(null);
  useEffect(() => { setU(''); if (b.image) mediaUrl(b.image).then(setU).catch(() => {}); }, [b.image]);
  const save = (p: Pin[]) => put('boards', id, { pins: p });
  const at = (e: { clientX: number; clientY: number }) => { const r = img.current!.getBoundingClientRect(); return { x: Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)), y: Math.max(0, Math.min(1, (e.clientY - r.top) / r.height)) }; };
  const pick = <label className="btn haupt">{b.image ? t('Anderes Bild') : t('Kartenbild wählen')}<input type="file" hidden accept="image/*" onChange={async (e) => { const f = e.target.files?.[0]; const m = f && (await run(() => mediaFile(f))); if (m) void put('boards', id, { image: m.sha }); }} /></label>;
  if (!b.image) return <div className="leer"><p>{t('Wähle ein Bild deiner Welt, einen Stadtplan oder Grundriss. Danach setzt du mit einem Doppelklick Nadeln und verbindest sie mit Orten aus dem Codex.')}</p>{pick}</div>;
  const p = cur !== null ? pins[cur] : null;
  const upd = (q: Partial<Pin>) => save(pins.map((x, i) => (i === cur ? { ...x, ...q } : x)));
  return (
    <div style={{ flex: 1, minHeight: 0, display: 'flex' }}>
      <div style={{ flex: 1, overflow: 'auto', padding: 20 }}>
        <div ref={img} style={{ position: 'relative', width: `${z * 100}%`, margin: '0 auto', boxShadow: 'var(--schatten)' }} onDoubleClick={(e) => { void save([...pins, at(e)]); setCur(pins.length); }}
          onPointerMove={(e) => { if (drag.current) { drag.current.moved = true; setTmp({ ...pins[drag.current.i], ...at(e) }); } }} onPointerUp={() => { const d = drag.current; drag.current = null; if (d && tmp && d.moved) void save(pins.map((x, i) => (i === d.i ? tmp : x))); setTmp(null); }}>
          {u && <img src={u} alt={b.name} draggable={false} style={{ width: '100%', display: 'block' }} />}
          {pins.map((x, i) => { const q = drag.current?.i === i && tmp ? tmp : x; const n = (x.codex && get().codex[x.codex]?.name) || x.text || ''; return (
            <button key={i} aria-label={n || t('Nadel {0}', i + 1)} onPointerDown={(e) => { e.preventDefault(); drag.current = { i, moved: false }; setCur(i); }} onDoubleClick={(e) => e.stopPropagation()}
              style={{ position: 'absolute', left: `${q.x * 100}%`, top: `${q.y * 100}%`, transform: 'translate(-50%, -100%)', border: 0, background: 'none', padding: 0, cursor: 'grab', display: 'grid', justifyItems: 'center' }}>
              {n && <span style={{ background: 'var(--blatt)', color: 'var(--schrift)', borderRadius: 4, padding: '1px 7px', font: '600 13px var(--ui)', boxShadow: 'var(--schatten)', whiteSpace: 'nowrap' }}>{n}</span>}
              <svg width="22" height="28" viewBox="0 0 22 28" aria-hidden><path d="M11 28 C11 28 2 16 2 10 a9 9 0 0 1 18 0 C20 16 11 28 11 28Z" fill={i === cur ? 'var(--rot)' : 'var(--tinte)'} stroke="#fff" strokeWidth="1.5" /><circle cx="11" cy="10" r="3.4" fill="#fff" /></svg></button>); })}
        </div>
      </div>
      <aside className="stapel" style={{ width: 250, padding: 16, borderLeft: '1px solid var(--linie)', overflow: 'auto' }}>
        <div className="zeile">{pick}<button className="btn" aria-label={t('Kleiner')} onClick={() => setZ(Math.max(0.4, z / 1.25))}>−</button><button className="btn" aria-label={t('Größer')} onClick={() => setZ(Math.min(6, z * 1.25))}>+</button></div>
        {p ? <><h3>{t('Nadel')}</h3><label className="feld"><span>{t('Ort aus dem Codex')}</span><Sel v={p.codex ?? ''} on={(v) => upd({ codex: v || undefined })} o={[['', '–'], ...places().map(([i, e]) => [i, e.name] as [string, string])]} /></label><label className="feld"><span>{t('Oder freier Text')}</span><Edit key={cur} value={p.text} onSave={(v) => upd({ text: v || undefined })} /></label>
          {p.codex && get().codex[p.codex]?.summary && <p className="klein">{get().codex[p.codex].summary}</p>}
          {p.codex && <button className="btn" onClick={() => { set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: p.codex })), 40); }}>{t('Im Codex öffnen')}</button>}
          <button className="btn weg" onClick={() => { void save(pins.filter((_, i) => i !== cur)); setCur(null); }}>{t('Nadel entfernen')}</button></> : <p className="leise klein">{t('Doppelklick auf die Karte setzt eine Nadel. Nadeln lassen sich ziehen.')}</p>}
      </aside>
    </div>
  );
}
