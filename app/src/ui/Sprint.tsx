import { Timer } from 'lucide-react';
import { useEffect, useState } from 'react';
import { dt, num, t } from '../i18n';
import { get, manuscript, put, set, sumWords, useStore } from '../store';
import { Check, closeModal, F, Modal, Num } from './kit';
import { click } from '../editor/klang';
import { views } from '../editor/SceneEditor';

type Lauf = { ts: number; min: number; woerter: number; ziel: number };
const total = () => { const m = manuscript(); return m ? sumWords(m) : 0; };
const past = (): Lauf[] => get().settings.sprints?.liste ?? [];
function start(min: number, ziel: number, vor: boolean, zen: boolean) {
  set({ modal: null, view: 'schreiben', sprint: { start: Date.now(), end: Date.now() + min * 60_000, from: total(), min, ziel, vor, zen }, ...(zen ? { zen: true } : {}) });
  setTimeout(() => { const v = views.get(get().focus ?? ''); if (v && !v.hasFocus()) v.focus(); }, 250);
  void put('settings', 'sprints', { letzte: { min, ziel, vor, zen } });
}
/** Beenden und Ergebnis zeigen. Unter einer Minute zählt es nicht. */
async function stop() {
  const s = get().sprint;
  if (!s) return;
  const { flushAll, refresh } = await import('../store');
  await flushAll();
  await refresh();
  const l: Lauf = { ts: Date.now(), min: Math.max(1, Math.round((Math.min(Date.now(), s.end) - s.start) / 60_000)), woerter: Math.max(0, total() - s.from), ziel: s.ziel };
  set({ sprint: null, ...(s.zen ? { zen: false } : {}) });
  if (Date.now() - s.start < 45_000) return;
  await put('settings', 'sprints', { liste: [...past().slice(-199), l] });
  if (get().prefs.klang) click('maschine', true);
  set({ modal: { name: 'sprint', data: { fertig: l } } });
}
/** In der Fußleiste: Start, dann Restzeit und Wörter. */
export function SprintPill({ total: now }: { total: number }) {
  const s = useStore((x) => x.sprint);
  const [, tick] = useState(0);
  useEffect(() => { if (!s) return; const i = setInterval(() => { if (Date.now() >= s.end) void stop(); else tick((x) => x + 1); }, 1000); return () => clearInterval(i); }, [s]);
  // „Nur vorwärts“: Löschen ruht, bis die Zeit um ist
  useEffect(() => { if (!s?.vor) return; const k = (e: KeyboardEvent) => { if ((e.target as HTMLElement).closest?.('.ProseMirror') && (['Backspace', 'Delete'].includes(e.key) || ((e.ctrlKey || e.metaKey) && ['z', 'x'].includes(e.key.toLowerCase())))) { e.preventDefault(); e.stopPropagation(); } }; document.addEventListener('keydown', k, true); return () => document.removeEventListener('keydown', k, true); }, [s]);
  if (!s) return <button onClick={() => set({ modal: { name: 'sprint' } })}>{t('Schreibsprint')}</button>;
  const r = Math.max(0, Math.round((s.end - Date.now()) / 1000));
  const w = Math.max(0, now - s.from);
  return <button className="zahl sprintlauf" title={t('Sprint beenden')} onClick={() => void stop()}><Timer size={14} aria-hidden />{Math.floor(r / 60)}:{String(r % 60).padStart(2, '0')}<span className="balken"><i style={{ width: `${Math.min(100, s.ziel ? (w / s.ziel) * 100 : (1 - (r * 1000) / (s.end - s.start)) * 100)}%` }} /></span>{s.ziel ? `${num(w)} / ${num(s.ziel)}` : num(w)} {t('Wörter')}</button>;
}
export function SprintDialog({ data }: { data?: { fertig?: Lauf } }) {
  const l = useStore((s) => s.settings.sprints?.liste) as Lauf[] | undefined;
  const last = get().settings.sprints?.letzte ?? {};
  const [min, setMin] = useState<number>(last.min ?? 25);
  const [ziel, setZiel] = useState<number>(last.ziel ?? 300);
  const [vor, setVor] = useState(!!last.vor);
  const [zen, setZen] = useState(last.zen !== false);
  const f = data?.fertig;
  const all = (l ?? []).slice(-24);
  const max = Math.max(1, ...all.map((x) => x.woerter));
  const pace = (x: Lauf) => Math.round((x.woerter / x.min) * 60);
  const before = (l ?? []).filter((x) => x.ts !== f?.ts);
  const best = Math.max(0, ...before.map((x) => x.woerter));
  const avg = before.length ? Math.round(before.reduce((a, x) => a + pace(x), 0) / before.length) : 0;
  return <Modal title={f ? t('Sprint geschafft') : t('Schreibsprint')} foot={<><button className="btn" onClick={closeModal}>{f ? t('Fertig für jetzt') : t('Abbrechen')}</button><button className="btn haupt" onClick={() => start(min, ziel, vor, zen)}>{f ? t('Noch einmal {0} Minuten', min) : t('Los geht’s')}</button></>}>
    <div className="stapel sprint" style={{ gap: 18 }}>
      {f ? <div className="sprintende"><b>{num(f.woerter)}</b><span>{t('Wörter in {0} Minuten', f.min)}</span>{f.ziel > 0 && <p>{f.woerter >= f.ziel ? t('Ziel erreicht.') : t('{0} Wörter fehlten zum Ziel. Beim nächsten Mal.', num(f.ziel - f.woerter))}</p>}{best > 0 && f.woerter > best && <p><b className="rekord">{t('Dein bester Sprint in diesem Buch.')}</b></p>}{avg > 0 && <p className="klein leise">{t('{0} Wörter in der Stunde. Sonst schaffst du hier im Schnitt {1}.', num(pace(f)), num(avg))}</p>}</div>
        : <p className="leise">{t('Eine feste Zeit, ein kleines Ziel und nichts anderes. Verbessern kannst du später.')}</p>}
      {!f && <><div className="feld"><span className="etikett">{t('Wie lange?')}</span><div className="chips">{[10, 15, 20, 25, 30, 45, 60].map((m) => <button key={m} className="chip" aria-pressed={min === m} onClick={() => setMin(m)}>{t('{0} min', m)}</button>)}</div></div>
        <F l={t('Wie viele Wörter? (0 heißt ohne Ziel)')}><Num v={ziel} min={0} step={50} on={setZiel} /></F>
        <div><Check l={t('Ablenkungsfrei, nur die Seite')} v={zen} on={setZen} /><Check l={t('Nur vorwärts: Löschen ist so lange aus')} v={vor} on={setVor} /></div></>}
      {all.length > 1 && <section className="stapel" style={{ gap: 6 }}><h3>{t('Deine letzten Sprints')}</h3><div className="sprints">{all.map((x) => <i key={x.ts} style={{ height: `${Math.max(3, (x.woerter / max) * 100)}%` }} data-ziel={x.ziel > 0 && x.woerter >= x.ziel ? '' : undefined} title={`${dt(x.ts)}: ${t('{0} Wörter', num(x.woerter))}, ${t('{0} min', x.min)}`} />)}</div><p className="klein leise">{t('Grün heißt: Ziel erreicht. Zusammen {0} Wörter in {1} Sprints.', num((l ?? []).reduce((a, x) => a + x.woerter, 0)), num((l ?? []).length))}</p></section>}
    </div></Modal>;
}
