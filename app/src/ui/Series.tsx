import { ArrowDown, ArrowUp, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, pick } from '../api';
import { num, t } from '../i18n';
import { flushAll, project, refresh, reloadScenes, run, toast, useStore } from '../store';
import { openDir } from '../views/Start';
import { layoutOf } from '../views/Publish';
import { confirm, F, IB, Modal } from './kit';

/** Book series: Volumes, Common Codex, Replace everywhere, Compilation volume. */
export function Series() {
  const [l, setL] = useState<any[] | null>(null);
  const [f, setF] = useState('');
  const [r, setR] = useState('');
  const [hits, setHits] = useState<any[] | null>(null);
  const [title, setTitle] = useState(`${project().title ?? ''} – ${t('Sammelband')}`);
  const [busy, setBusy] = useState(false);
  const saved = useStore((s) => s.settings.layout) ?? {};
  useEffect(() => { void run(async () => setL(await api('series.list'))); }, []);
  const order = (v: any[]) => { setL(v); void run(async () => setL(await api('series.order', { paths: v.map((x) => x.path) }))); };
  const act = async (g: () => Promise<void>) => { setBusy(true); await flushAll(); await run(g); setBusy(false); };
  const many = (l?.length ?? 0) > 1;
  const box = (kind: 'pdf' | 'epub') => act(async () => {
    const p = await pick({ mode: 'save', title: t('Sammelband speichern'), name: `${title}.${kind}`, filters: [{ name: kind.toUpperCase(), extensions: [kind] }] });
    if (!p) return;
    const tpl = (await api('layout.templates')).templates;
    const x = kind === 'pdf' ? await api('export.pdf', { path: p, layout: layoutOf(saved, tpl), boxset: title }) : await api('export.epub', { path: p, opts: {}, boxset: title });
    x.errors ? toast(`${t('Gespeichert, aber mit Fehlern. Siehe Prüfung.')} ${(x.report?.checks ?? x.checks).filter((c: any) => c[0] === 'fehler').map((c: any) => c[1]).join(' ')}`, 'fehler') : toast(t('Gespeichert: {0}', p.split(/[\\/]/).pop()!));
  });
  return (
    <Modal wide title={t('Buchreihe')}>
      <div className="stapel" style={{ gap: 18 }}>
        <div className="liste">{l?.map((b, i) => <div key={b.path} className="eintrag" style={{ cursor: 'default' }}><b className="zahl leise">{i + 1}</b><div className="fuell" style={{ minWidth: 0 }}><b>{b.title}</b>{b.here && <span className="leise"> ({t('geöffnet')})</span>}<div className="klein leise kurz">{b.error ?? `${num(b.words)} ${t('Wörter')}, ${b.path}`}</div></div>
          <IB title={t('Nach oben')} disabled={!i} onClick={() => { const v = [...l]; [v[i - 1], v[i]] = [v[i], v[i - 1]]; order(v); }}><ArrowUp size={15} /></IB><IB title={t('Nach unten')} disabled={i === l.length - 1} onClick={() => { const v = [...l]; [v[i + 1], v[i]] = [v[i], v[i + 1]]; order(v); }}><ArrowDown size={15} /></IB>
          {!b.here && <button className="btn" disabled={!!b.error} onClick={() => openDir(b.path)}>{t('Öffnen')}</button>}{!b.here && <IB title={t('Aus der Reihe nehmen')} onClick={() => order(l.filter((x) => x !== b))}><X size={15} /></IB>}</div>)}</div>
        <button className="btn" style={{ justifySelf: 'start' }} onClick={async () => { const d = await pick({ mode: 'folder', title: t('Projektordner wählen') }); if (d) await run(async () => setL(await api('series.add', { dir: d }))); }}>{t('Band hinzufügen')}</button>
        {!many ? <p className="leise">{t('Füge einen weiteren Band hinzu. Dann teilen sich die Bände Codex-Einträge, und du kannst in allen zugleich ersetzen oder einen Sammelband ausgeben.')}</p> : <>
          <section className="stapel" style={{ gap: 8 }}><h3>{t('Gemeinsamer Codex')}</h3><p className="leise">{t('Einträge mit dem Haken „In der ganzen Reihe“ werden in alle Bände übertragen. Bei Unterschieden gilt der zuletzt geänderte Eintrag.')}</p><button className="btn" style={{ justifySelf: 'start' }} disabled={busy} onClick={() => act(async () => { const x = await api('series.codex'); await refresh(); toast(t('{0} gemeinsame Einträge, {1} Mal übertragen', x.entries, x.written)); })}>{t('Codex abgleichen')}</button></section>
          <section className="stapel" style={{ gap: 8 }}><h3>{t('In allen Bänden ersetzen')}</h3><div className="zeile"><input value={f} placeholder={t('Suchen nach')} aria-label={t('Suchen nach')} onChange={(e) => { setF(e.target.value); setHits(null); }} /><input value={r} placeholder={t('Ersetzen durch')} aria-label={t('Ersetzen durch')} onChange={(e) => setR(e.target.value)} /><button className="btn" disabled={!f || busy} onClick={() => act(async () => setHits(await api('series.refactor', { find: f, replace: r, whole: true, case: true, meta: true })))}>{t('Zählen')}</button></div>
            {hits && <p>{hits.map((h) => `${h.title}: ${h.count}`).join(', ')} <button className="btn" disabled={!hits.some((h) => h.count)} onClick={() => confirm(t('In allen Bänden ersetzen?'), t('Jeder Band sichert vorher einen eigenen Stand. Ersetzt werden ganze Wörter, groß und klein genau wie eingegeben.'), t('Ersetzen'), () => act(async () => { const x = await api('series.refactor', { find: f, replace: r, whole: true, case: true, meta: true, apply: true }); await refresh(); reloadScenes(); toast(t('{0} Stellen ersetzt', x.reduce((a: number, b: any) => a + b.count, 0))); }))}>{t('Ersetzen')}</button></p>}</section>
          <section className="stapel" style={{ gap: 8 }}><h3>{t('Sammelband')}</h3><F l={t('Titel')}><input value={title} onChange={(e) => setTitle(e.target.value)} /></F><div className="zeile"><button className="btn" disabled={busy} onClick={() => box('epub')}>{t('Als E-Book')}</button><button className="btn" disabled={busy} onClick={() => box('pdf')}>{t('Als Druck-PDF')}</button><span className="klein leise">{t('Gestaltung und Druckerei wie bei diesem Band.')}</span></div></section></>}
      </div>
    </Modal>
  );
}
