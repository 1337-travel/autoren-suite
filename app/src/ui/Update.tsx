import { useEffect, useState } from 'react';
import { api, inApp, invokeApp, openExternal } from '../api';
import { dt, getLang, t } from '../i18n';
import { flushAll, get, run, setPrefs, useStore } from '../store';

/** Solange noch keine Fassung im Internet liegt, fragt das Programm dort auch nicht nach. Mit der ersten Veröffentlichung auf `true` stellen. */
export const UPDATES_IM_NETZ = false;
const an = () => UPDATES_IM_NETZ || !!get().prefs.update_adresse;
/** Updates: im Hintergrund suchen und laden, eingespielt wird beim Schließen oder auf Knopfdruck. */
type Up = { step: 'ruhe' | 'sucht' | 'aktuell' | 'laedt' | 'bereit'; version?: string; notes?: Record<string, string>; part?: number; manual?: string };
let st: Up = { step: 'ruhe' };
const subs = new Set<() => void>();
const put = (p: Partial<Up>) => { st = { ...st, ...p }; subs.forEach((f) => f()); };
export const useUpdate = () => { const [, f] = useState(0); useEffect(() => { const g = () => f((x) => x + 1); subs.add(g); return () => void subs.delete(g); }, []); return st; };

export async function lookForUpdate(now = false) {
  if (st.step === 'sucht' || st.step === 'laedt') return;
  const go = async () => {
    put({ step: 'sucht' });
    const r = await api('update.check', { now });
    if (!r.new) return put({ step: r.offline ? 'ruhe' : 'aktuell' });
    if (r.manual) return put({ step: 'bereit', version: r.version, notes: r.notes, manual: r.manual });
    if (!r.ready) {
      put({ step: 'laedt', version: r.version, notes: r.notes, part: 0 });
      const p = setInterval(() => void api('update.progress').then((x) => put({ part: x.all ? x.have / x.all : 0 })), 500);
      try { await api('update.load'); } finally { clearInterval(p); }
    }
    put({ step: 'bereit', version: r.version, notes: r.notes });
  };
  if (now) { if ((await run(async () => { await go(); return true; })) === undefined) put({ step: 'ruhe' }); }
  else try { await go(); } catch { put({ step: 'ruhe' }); /* ohne Netz still bleiben, morgen wieder */ }
}
/** Nach dem Start und dann alle paar Stunden, höchstens einmal am Tag. */
export function watchUpdates() {
  const f = () => { const p = get().prefs; if (an() && p.updates !== false && Date.now() - (p.update_zuletzt ?? 0) > 20 * 3600_000 && st.step !== 'bereit') void lookForUpdate(); };
  const a = setTimeout(f, 8000);
  const b = setInterval(f, 3 * 3600_000);
  return () => { clearTimeout(a); clearInterval(b); };
}
export const applyUpdate = (back = false) => run(async () => { if (!back && st.manual) return void openExternal(st.manual); await flushAll(); await invokeApp('install_update', { back }); });
export function UpdateNote() {
  const u = useUpdate();
  return u.step === 'bereit' ? <button style={{ color: 'var(--tinte)', fontWeight: 600 }} title={t('Dein Text ist gespeichert. Das Programm öffnet sich danach von selbst wieder.')} onClick={() => void applyUpdate()}>{u.manual ? t('Version {0} ist da: herunterladen', u.version ?? '') : t('Version {0} ist da: jetzt neu starten', u.version ?? '')}</button> : null;
}
export function UpdateSettings() {
  const u = useUpdate();
  const p = useStore((s) => s.prefs);
  const info = useStore((s) => s.info);
  const [old, setOld] = useState(false);
  useEffect(() => { if (inApp) void invokeApp<boolean>('has_old_version').then(setOld).catch(() => {}); }, []);
  const n = u.notes?.[getLang()] ?? u.notes?.de;
  if (!an()) return <div className="stapel"><p>{t('Installiert ist Version {0}.', info.version ?? '')}</p><p className="leise">{t('Neue Fassungen kommen zurzeit als Setup-Datei. Starte sie einfach, die alte Fassung wird ersetzt. Projekte und Einstellungen bleiben, wie sie sind.')}</p>{old && <p><button className="btn" onClick={() => void applyUpdate(true)}>{t('Zurück zur vorherigen Version')}</button></p>}</div>;
  return <div className="stapel">
    <p>{t('Installiert ist Version {0}.', info.version ?? '')} {p.update_zuletzt ? t('Zuletzt gesucht: {0}', dt(p.update_zuletzt)) : ''}</p>
    <label className="haken"><input type="checkbox" checked={p.updates !== false} onChange={(e) => setPrefs({ updates: e.target.checked })} />{t('Einmal am Tag nach Updates suchen und sie im Hintergrund laden')}</label>
    <label className="haken"><input type="checkbox" checked={p.update_beim_schliessen !== false} onChange={(e) => setPrefs({ update_beim_schliessen: e.target.checked })} />{t('Geladene Updates beim Schließen einspielen')}</label>
    <p className="klein leise">{t('Übertragen werden nur Version und Betriebssystem. Jedes Update trägt eine Signatur und wird vor dem Einspielen geprüft. Projekte und Einstellungen bleiben, wie sie sind.')}</p>
    <div className="zeile">{u.step === 'bereit' ? <button className="btn haupt" onClick={() => void applyUpdate()}>{u.manual ? t('Version {0} herunterladen', u.version ?? '') : t('Version {0} einspielen und neu starten', u.version ?? '')}</button> : <button className="btn haupt" disabled={u.step === 'sucht' || u.step === 'laedt'} onClick={() => void lookForUpdate(true)}>{u.step === 'sucht' ? t('Suche …') : u.step === 'laedt' ? t('Lade {0} % …', Math.round((u.part ?? 0) * 100)) : t('Jetzt suchen')}</button>}{u.step === 'aktuell' && <span role="status">{t('Du hast die neueste Version.')}</span>}</div>
    {n && <><h3>{t('Neu in Version {0}', u.version ?? '')}</h3><p style={{ whiteSpace: 'pre-wrap' }}>{n}</p></>}
    {old && <p><button className="btn" onClick={() => void applyUpdate(true)}>{t('Zurück zur vorherigen Version')}</button></p>}
  </div>;
}
