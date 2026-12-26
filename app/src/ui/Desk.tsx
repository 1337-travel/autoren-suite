import { Download, X } from 'lucide-react';
import { ensure, loadLib, useLib } from '../shops';
import { openFonts } from './FontShop';
import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { setPrefs, useStore } from '../store';
import { DESKS, INKS, MOODS, moodOf, PAPERS, paperOf, tile, wear, WRITE_FONTS } from '../paper';
import { Check, closeModal, F, IB } from './kit';

/** Small piece of paper or table as a sample. */
function Swatch({ bild, color, line, size = 300, alpha }: { bild?: string; color: string; line?: boolean; size?: number; alpha: number }) {
  const [u, setU] = useState('');
  useEffect(() => { let off = false; if (bild) void tile(bild, color, alpha).then((x) => !off && setU(x)).catch(() => {}); return () => { off = true; }; }, [bild, color, alpha]);
  return <span className="probe-p" style={{ background: `${line ? 'linear-gradient(90deg, transparent 13px, rgb(200 60 70 / .5) 13px 14px, transparent 14px), repeating-linear-gradient(transparent 0 11px, rgb(70 110 190 / .35) 11px 12px), ' : ''}${u ? `url(${u}) 0 0 / ${size}px, ` : ''}${color}` }} />;
}
/** Paper, writing, ink and table. Located next to the text so that every choice can be seen immediately. */
export function Desk() {
  const p = useStore((s) => s.prefs) as Record<string, any>;
  const ref = useRef<HTMLElement>(null);
  const [k, setK] = useState<number>(p.papierStark ?? 100);
  const tm = useRef(0);
  const dark = document.documentElement.dataset.theme === 'nacht';
  const night = dark && !p.papierHell;
  const mood = moodOf(p);
  const zeile = useStore((s) => s.stand?.zeile ?? 0) as number;
  // Where else there is no paper to see, there the bar would only be in the way
  const view = useStore((s) => (s.path ? s.view : 'schreiben'));
  useEffect(() => { if (!['schreiben', 'karten', 'recherche'].includes(view)) closeModal(); }, [view]);
  useEffect(() => { const old = document.activeElement as HTMLElement | null; ref.current?.querySelector<HTMLElement>('[aria-pressed=true]')?.focus({ preventScroll: true }); return () => old?.focus?.(); }, []);
  useEffect(() => { const f = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); closeModal(); } }; addEventListener('keydown', f, true); return () => removeEventListener('keydown', f, true); }, []);
  const plain = document.documentElement.dataset.theme === 'kontrast';
  const font = p.font ?? 'Literata';
  const lib = useLib();
  const mine = [...new Set(Object.values(lib).map((f) => f.family))];
  useEffect(() => { void loadLib().then((l) => Object.values(l).forEach((f) => void ensure(f.family))).catch(() => {}); }, []);
  return <aside className="schublade" ref={ref} aria-label={t('Papier und Schrift')}>
    <header><h2 className="fuell">{t('Papier und Schrift')}</h2><IB title={t('Schließen')} onClick={closeModal}><X size={18} /></IB></header>
    <div className="inhalt">
      {plain && <p className="leise">{t('Bei hohem Kontrast bleiben Papier und Tisch schlicht, damit alles gut lesbar ist.')}</p>}
      <section><h3>{t('Stimmungen')}</h3><div className="stimmung">{MOODS.map((m) => { const pa = PAPERS.find((x) => x.id === m.p.papier)!; const de = DESKS.find((x) => x.id === m.p.tisch)!; const dn = m.p.theme === 'nacht'; const pn = pa.dunkel || (dn && !m.p.papierHell); return <button key={m.id} aria-pressed={mood === m.id} onClick={() => wear(m.id)}>
        <span className="mini" aria-hidden style={{ background: de.bild ? (dn ? de.nacht : de.tag) : 'linear-gradient(135deg, #b4c9f8, #f3bfc9)' }}><i style={{ background: (pn ? pa.nacht : pa.tag) || '#fff', color: pn ? '#e9e4d8' : INKS.find((x) => x[0] === m.p.tinte)![2], fontFamily: `"${m.p.font}"` }}>Aa</i>{m.p.lampe && <b />}</span><span className="fuell">{t(m.name)}</span></button>; })}</div></section>
      <section><h3>{t('Papier')}</h3><div className="papiere">{PAPERS.map((x) => <button key={x.id} aria-pressed={paperOf(p).id === x.id} onClick={() => setPrefs({ papier: x.id })}><Swatch bild={x.bild} color={(x.dunkel || night ? x.nacht : x.tag) || (night ? '#1c2130' : '#ffffff')} line={x.linien} alpha={0.42} />{t(x.name)}</button>)}</div>
        <F l={`${t('Wie deutlich man es sieht')}: ${k} %`}><input type="range" min={0} max={250} step={10} value={k} onChange={(e) => { const v = +e.target.value; setK(v); clearTimeout(tm.current); tm.current = window.setTimeout(() => void setPrefs({ papierStark: v }), 90); }} /></F>
        {dark && <Check l={t('Helles Papier auch im dunklen Thema')} v={!!p.papierHell} on={(v) => setPrefs({ papierHell: v })} />}
        <Check l={t('Papierstapel, der mit dem Buch wächst')} v={p.stapel !== false} on={(v) => setPrefs({ stapel: v })} /><Check l={t('Am Rand zeigen, wo eine Buchseite beginnt')} v={p.buchseiten !== false} on={(v) => setPrefs({ buchseiten: v })} /></section>
      <section><h3>{t('Schrift')}</h3><button className="btn" onClick={() => openFonts()}><Download size={15} />{t('Mehr Schriften holen …')}</button>{mine.length > 0 && <div className="schriften"><span className="klein leise">{t('Geholt')}</span>{mine.map((f) => <button key={f} aria-pressed={font === f} onClick={() => setPrefs({ font: f })}><span style={{ fontFamily: `"${f}"` }}>{f}</span></button>)}</div>}{WRITE_FONTS.map(([g, l]) => <div key={g} className="schriften"><span className="klein leise">{t(g)}</span>{l.map(([f, d]) => <button key={f} aria-pressed={font === f} onClick={() => setPrefs({ font: f })}><span style={{ fontFamily: `"${f}"` }}>{f}</span><small>{t(d)}</small></button>)}</div>)}
        <F l={`${t('Größe')}: ${p.size ?? 18} px`}><input type="range" min={13} max={32} value={p.size ?? 18} onChange={(e) => setPrefs({ size: +e.target.value })} /></F>
        <F l={`${t('Zeilenabstand')}: ${p.leading ?? 1.6}`}><input type="range" min={1.2} max={2.4} step={0.05} value={p.leading ?? 1.6} onChange={(e) => setPrefs({ leading: +e.target.value })} /></F>
        <F l={`${t('Zeilenlänge')}: ${p.width ?? 38}`}><input type="range" min={24} max={70} value={p.width ?? 38} onChange={(e) => setPrefs({ width: +e.target.value })} /></F>{zeile > 0 && <button className="btn" disabled={(p.width ?? 38) === Math.round(zeile)} onClick={() => setPrefs({ width: Math.round(zeile) })}>{t('Zeilen wie im gedruckten Buch')}</button>}</section>
      <section><h3>{t('Tinte')}</h3><div className="tinten">{INKS.map(([id, n, c]) => <button key={id} disabled={night || paperOf(p).dunkel} aria-pressed={(p.tinte ?? 'schwarz') === id} onClick={() => setPrefs({ tinte: id })}><i style={{ background: c }} />{t(n)}</button>)}</div>{(night || paperOf(p).dunkel) && <p className="klein leise">{t('Auf dunklem Papier ist die Schrift immer hell.')}</p>}</section>
      <section><h3>{t('Unter dem Papier')}</h3><div className="papiere vier">{DESKS.map((x) => <button key={x.id} aria-pressed={(p.tisch ?? 'glas') === x.id} onClick={() => setPrefs({ tisch: x.id })}>{x.bild ? <Swatch bild={x.bild} color={dark ? x.nacht : x.tag} size={x.id === 'holz' ? 420 : 240} alpha={0.42} /> : <span className="probe-p" style={{ background: dark ? 'linear-gradient(135deg, #2a4391, #5a2745)' : 'linear-gradient(135deg, #a8c2f7, #f4b9c4)' }} />}{t(x.name)}</button>)}</div>
        <Check l={t('Lampenlicht')} v={!!p.lampe} on={(v) => setPrefs({ lampe: v })} /></section>
    </div></aside>;
}
