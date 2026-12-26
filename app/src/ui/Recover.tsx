import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { dt, num, t } from '../i18n';
import { act, find, flushAll, get, refresh, reloadScenes, run, scenes, set, toast, useStore } from '../store';
import { closeModal, confirm, Modal } from './kit';

type Ver = { key: string; ts: number; name: string; words?: number; snap?: string; file?: string };
type Sc = { id: string; title: string; gone?: boolean };
/** Text mit Einfügungen und Streichungen gegenüber heute. */
export function Diff({ d, only }: { d: any[]; only?: boolean }) {
  return <div className="ProseMirror" style={{ fontSize: 16 }}>{d.filter((x) => !only || x.op !== '=').map((x, i) => <p key={i} style={{ textIndent: 0, marginBottom: '.7em' }}>{x.pieces.map((p: any, k: number) => <span key={k} className={p.op === '+' ? 'ins' : p.op === '-' ? 'del' : ''}>{p.text}</span>)}</p>)}{d.every((x) => x.op === '=') && <p className="leise">{t('Kein Unterschied zum jetzigen Text.')}</p>}</div>;
}
/** Frühere Fassungen jeder Szene: gesicherte Stände und alle Sicherungen an einem Ort. */
export function Recover() {
  const binder = useStore((s) => s.binder);
  const ro = useStore((s) => s.readOnly);
  const now = useMemo<Sc[]>(() => scenes(binder).map((n) => ({ id: n.id, title: n.title || t('Ohne Titel') })), [binder]);
  const [files, setFiles] = useState<any[]>([]);
  const [lost, setLost] = useState<Sc[] | null>(null);
  const [q, setQ] = useState('');
  const [id, setId] = useState(get().focus && now.some((n) => n.id === get().focus) ? get().focus! : now[0]?.id ?? '');
  const [snaps, setSnaps] = useState<any[]>([]);
  const [cur, setCur] = useState<Ver | null>(null);
  const [d, setD] = useState<{ diff?: any[]; missing?: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => { void run(async () => { await flushAll(); setFiles(await api('backup.list')); }); }, []);
  // Gelöschte Szenen stehen noch in der neuesten Sicherung, in der es sie gab
  const seek = () => run(async () => {
    setBusy(true);
    const have = new Set(now.map((x) => x.id));
    const m = new Map<string, Sc>();
    const pick = files.length > 6 ? [0, 1, 2, 3, Math.floor(files.length / 2), files.length - 1].map((i) => files[i]) : files;
    try { for (const f of pick) { const r = await api('recover.look', { file: f.path }).catch(() => null); for (const s of r?.scenes ?? []) if (s.words > 0 && !have.has(s.id) && !m.has(s.id)) m.set(s.id, { id: s.id, title: s.title || t('Ohne Titel'), gone: true }); } } finally { setBusy(false); }
    setLost([...m.values()]);
  });
  useEffect(() => { setCur(null); setD(null); if (id) void run(async () => setSnaps(await api('snap.list', { scene: id }))); }, [id]);
  const gone = !!lost?.some((x) => x.id === id);
  const vers = useMemo<Ver[]>(() => [...snaps.map((s): Ver => ({ key: s.id, ts: s.ts, name: s.name, words: s.words, snap: s.id })), ...files.map((f): Ver => ({ key: f.path, ts: f.ts, name: t('Sicherung'), file: f.path }))].sort((a, b) => b.ts - a.ts), [snaps, files]);
  const show = (v: Ver) => run(async () => { setCur(v); setD(null); const r = v.snap ? { diff: await api('snap.diff', { scene: id, a: v.snap }) } : await api('recover.scene', { file: v.file, scene: id }); setD(r); });
  const take = () => confirm(t('Diese Fassung zurückholen?'), gone ? t('Die Szene wird am Ende des Manuskripts neu angelegt.') : t('Der jetzige Text bleibt als eigener Stand erhalten. Du kannst jederzeit zurück.'), t('Zurückholen'), () => void run(async () => {
    const v = cur!;
    let to = id;
    if (v.snap) await act('snap.restore', { id: v.snap, scene: id }); else to = (await api('recover.take', { file: v.file, scene: id })).id;
    await refresh();
    reloadScenes([to]);
    set({ view: 'schreiben', sel: [to], focus: to });
    toast(t('Zurückgeholt: {0}', find(to)?.title ?? ''));
  }));
  const list = [...now, ...(lost ?? [])].filter((x) => !q || x.title.toLowerCase().includes(q.toLowerCase()));
  const day = (ts: number) => dt(ts, false);
  return (
    <Modal wide title={t('Frühere Fassungen')} foot={<><span className="fuell klein leise">{files[0] ? t('Letzte Sicherung: {0}, geöffnet und geprüft.', dt(files[0].ts)) : t('Noch keine Sicherung')}</span><button className="btn" onClick={closeModal}>{t('Schließen')}</button><button className="btn haupt" disabled={!d?.diff || ro} onClick={take}>{t('Diese Fassung zurückholen')}</button></>}>
      <div className="fassungen">
        <div className="stapel" style={{ gridTemplateRows: 'auto minmax(0,1fr) auto', gap: 8 }}><input value={q} placeholder={t('Szene suchen')} aria-label={t('Szene suchen')} onChange={(e) => setQ(e.target.value)} />
          <div className="liste" style={{ overflow: 'auto', alignContent: 'start' }}>{list.map((x) => <button key={x.id} className={x.id === id ? 'an' : ''} aria-current={x.id === id} onClick={() => setId(x.id)}><span className="fuell kurz">{x.title}</span>{x.gone && <span className="klein leise">{t('gelöscht')}</span>}</button>)}</div>
          {lost === null ? <button className="btn" disabled={busy || !files.length} onClick={() => void seek()}>{busy ? t('Suche in den Sicherungen …') : t('Gelöschte Szenen suchen')}</button> : !lost.length && <p className="klein leise">{t('In den Sicherungen steht keine Szene, die heute fehlt.')}</p>}</div>
        <div className="liste zeitachse">{!vers.length && <p className="leise">{t('Von dieser Szene gibt es noch keine frühere Fassung.')}</p>}{vers.map((v, i) => <div key={v.key}>{(i === 0 || day(vers[i - 1].ts) !== day(v.ts)) && <div className="gruppe">{day(v.ts)}</div>}<button className={cur?.key === v.key ? 'an' : ''} onClick={() => void show(v)}><span className="punkt" style={{ background: v.snap ? 'var(--tinte)' : 'var(--gruen)' }} /><span className="fuell" style={{ minWidth: 0 }}><span className="kurz" style={{ display: 'block' }}>{v.name}</span><span className="klein leise">{new Date(v.ts).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}{v.words != null ? `, ${num(v.words)} ${t('Wörter')}` : ''}</span></span></button></div>)}</div>
        <div style={{ overflow: 'auto', minWidth: 0 }}>{!cur ? <div className="leer"><p>{t('Wähle eine Fassung. Grün ist neu dazugekommen, Rot stand damals da und fehlt heute.')}</p></div> : !d ? <p className="leise">{t('Lade …')}</p> : d.missing ? <p className="leise">{t('Zu diesem Zeitpunkt gab es die Szene noch nicht.')}</p> : <Diff d={d.diff!} />}</div>
      </div>
    </Modal>
  );
}
