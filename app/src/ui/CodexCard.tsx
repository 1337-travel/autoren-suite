import { age } from '../kalender';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { t } from '../i18n';
import { find, get, scenes, set } from '../store';
import { KIND, Pic } from '../views/Codex';

/** Zustand eines Eintrags an einer Stelle der Geschichte: der letzte, der bis dahin gilt. */
export function stateAt(e: any, scene: string): string {
  const order = scenes(get().binder).map((n) => n.id);
  const at = order.indexOf(scene);
  let best = '';
  let pos = -1;
  for (const s of e.states ?? []) { const p = order.indexOf(s.from); if (p >= 0 && p <= at && p >= pos) { pos = p; best = s.text; } }
  return best;
}
/** Kärtchen beim Überfahren eines erkannten Namens. */
export function CodexCard() {
  const [c, setC] = useState<{ id: string; scene: string; x: number; y: number } | null>(null);
  useEffect(() => {
    let h: number | undefined;
    const over = (e: MouseEvent) => {
      const el = (e.target as HTMLElement).closest?.<HTMLElement>('.codex[data-codex]');
      clearTimeout(h);
      if (el) h = window.setTimeout(() => { const r = el.getBoundingClientRect(); setC({ id: el.dataset.codex!, scene: el.closest<HTMLElement>('[data-scene-editor]')?.dataset.sceneEditor ?? '', x: r.left, y: r.bottom + 6 }); }, 450);
      else if (!(e.target as HTMLElement).closest?.('[data-kaertchen]')) h = window.setTimeout(() => setC(null), 180);
    };
    const off = () => { clearTimeout(h); setC(null); };
    document.addEventListener('mouseover', over);
    document.addEventListener('keydown', off);
    document.addEventListener('wheel', off, { passive: true });
    return () => { document.removeEventListener('mouseover', over); document.removeEventListener('keydown', off); document.removeEventListener('wheel', off); };
  }, []);
  const [last, setLast] = useState<{ title: string; ago: number; text: string } | null | undefined>(undefined);
  useEffect(() => { let off = false; setLast(undefined); if (c?.scene) void api('codex.last', { id: c.id, scene: c.scene }).then((r: any) => { if (!off) setLast(r ? { title: find(r.scene)?.title ?? '', ago: r.ago, text: r.text } : null); }).catch(() => {}); return () => { off = true; }; }, [c?.id, c?.scene]); // eslint-disable-line
  const e = c && get().codex[c.id];
  if (!c || !e) return null;
  const K = KIND[e.kind ?? 'figur'] ?? KIND.figur;
  const now = stateAt(e, c.scene);
  return (
    <div className="menue" data-kaertchen role="tooltip" style={{ left: Math.min(c.x, innerWidth - 330), top: c.y > innerHeight - 220 ? undefined : c.y, bottom: c.y > innerHeight - 220 ? innerHeight - c.y + 34 : undefined, width: 310, padding: 14, zIndex: 38 }}>
      <div className="zeile" style={{ alignItems: 'start' }}>{e.image && <Pic sha={e.image} alt="" size={54} />}<div className="fuell"><b style={{ font: '600 17px var(--buch)' }}>{e.name}</b><div className="klein leise">{t(K.name)}{e.role ? `, ${e.role}` : ''}{(() => { const a = age(e.born, find(c.scene)?.date); return a !== null && a >= 0 ? `, ${t('hier {0} Jahre alt', a)}` : e.age ? `, ${e.age}` : ''; })()}</div></div></div>
      {now && <p className="klein" style={{ marginTop: 8 }}><b>{t('Hier')}:</b> {now}</p>}
      {(e.summary || e.look) && <p className="klein" style={{ marginTop: 6 }}>{(e.summary || e.look).slice(0, 260)}</p>}
      {last !== undefined && <p className="klein leise" style={{ marginTop: 6 }}>{last ? <>{t('Zuletzt vorgekommen in „{0}“', last.title)}{last.ago > 1 ? `, ${t('vor {0} Szenen', last.ago)}` : ''}: „…{last.text}…“</> : t('Kommt hier zum ersten Mal vor.')}</p>}
      <button className="btn klein" style={{ marginTop: 10, justifyContent: 'center' }} onClick={() => { setC(null); set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: c.id })), 40); }}>{t('Im Codex öffnen')}</button>
    </div>
  );
}
