import { lazy, Suspense, useEffect, useState } from 'react';
import { api, pick } from '../api';
import { exec, activeView } from '../editor/SceneEditor';
import { respell, spellOn } from '../editor/spell';
import { paint, views } from '../editor/SceneEditor';
import { blocks, blockText } from '../editor/pos';
import * as tts from '../editor/tts';
import { schema } from '../editor/schema';
import { dt, groesse, num, t } from '../i18n';
import { te } from '../meldungen';
import { act, find, get, opened, project, put, refresh, reloadScenes, ROLES, run, scenes, set, setPrefs, toast, useStore, placeOf } from '../store';
import { labels, MoveTo, statuses } from './Binder';
import { Check, closeModal, confirm, tone, Ask, Confirm, Edit, F, Modal, Num, Sel } from './kit';
import { Import } from './Import';
import { Palette } from './Palette';
import { FontShop } from './FontShop';
import { BookShop } from './BookShop';
import { Desk } from './Desk';
import { Guide } from './Guide';
import { News } from './News';
import { Phone } from './Phone';
import { Recover } from './Recover';
import { Directory, Names } from './CodexTools';
import { CalendarDialog } from './StoryDate';
import { Curve, GoalForm, Heatmap } from '../views/Progress';
import { Help } from './Help';
import { Qr, QrRead } from './Qr';
import { FieldsDialog } from './Fields';
import { Series } from './Series';
import { Settings } from './Settings';
import { StrangDialog } from '../views/Straenge';
import { EreignisDialog } from '../views/Time';
import { ModellWahl } from '../views/Stationen';
const BildWahl = lazy(() => import('./Bilder').then((m) => ({ default: m.BildWahl })));
import { Mix } from './Mix';
import { SprintDialog } from './Sprint';
import { Umfang } from './Umfang';
import { Busy, Conflicts, Damaged, NewProject } from '../views/Start';

export function WordBack({ data }: { data: any }) {
  const [r, setR] = useState<any>(null);
  const [fmt, setFmt] = useState(false);
  const load = (format: boolean) => run(async () => { try { setR(await api('import.word_check', { path: data.path, format })); } catch (e) { closeModal(); throw e; } });
  useEffect(() => { void load(false); }, []); // eslint-disable-line
  const cancel = () => { void api('import.word_cancel'); closeModal(); };
  const S = (x: any) => [x.insertions && t('{0} Einfügungen', x.insertions), x.deletions && t('{0} Löschungen', x.deletions), x.formats && t('{0} Formatänderungen', x.formats), x.comments && t('{0} Kommentare', x.comments), x.untracked && t('{0} ohne Änderungsverfolgung', x.untracked), x.conflicts?.length && t('{0} Überschneidungen', x.conflicts.length)].filter(Boolean).join(', ');
  return (
    <Modal wide title={t('Word-Datei aus dem Lektorat')} onClose={cancel} foot={<><button className="btn" onClick={cancel}>{t('Abbrechen')}</button><button className="btn haupt" disabled={!r || (!r.reports.length && !r.lost)} onClick={() => run(async () => { const x: any = await act('import.word_apply', {}); reloadScenes(x.scenes); await refresh(); closeModal(); set({ inspector: 'aenderungen', view: 'schreiben', ...(x.scenes[0] ? { sel: [x.scenes[0]], focus: x.scenes[0] } : {}) }); toast(t('Übernommen. Jede Änderung wartet als Vorschlag auf dich.')); })}>{t('Als Vorschläge übernehmen')}</button></>}>
      {!r ? <p className="leise">{t('Vergleiche mit deinem heutigen Text …')}</p> : (
        <div className="stapel">
          <p>{t('Exportiert am {0}. Alles, was du seitdem geschrieben hast, bleibt erhalten. Die Änderungen erscheinen als Vorschläge, die du einzeln annimmst oder ablehnst.', dt(r.date))}</p>
          <Check l={t('Auch Formatänderungen ohne Änderungsverfolgung suchen')} v={fmt} on={(v) => { setFmt(v); void load(v); }} />
          {!r.reports.length && <p><b>{t('Die Datei enthält keine Änderungen.')}</b></p>}
          <div className="liste">{r.reports.map((x: any) => <div key={x.id} className="eintrag" style={{ cursor: 'default' }}><b className="fuell kurz">{x.title}</b><span className="klein">{S(x)}</span></div>)}</div>
          {r.moved?.length > 0 && <div className="stapel" style={{ gap: 5 }}><b>{t('In eine andere Szene verschoben')}</b>{r.moved.map((x: any, i: number) => <p key={i} className="klein">„{x.text}“<br /><span className="leise">{t('Von „{0}“ nach „{1}“. Nimm in beiden Szenen den Vorschlag an oder lehn beide ab.', x.from, x.to)}</span></p>)}</div>}
          {r.lost > 0 && <p>{t('{0} Absätze ließen sich keiner Szene zuordnen. Sie kommen in einen eigenen Ordner.', r.lost)}</p>}
          {r.warnings.map((w: string, i: number) => <p key={i} className="klein leise">{te(w)}</p>)}
        </div>)}
    </Modal>
  );
}
function Compare({ data }: { data: any }) {
  const [d, setD] = useState<any[] | null>(null);
  const [all, setAll] = useState<any[]>([]);
  const [a, setA] = useState<string>(data.a);
  const [b, setB] = useState<string>('');
  const [only, setOnly] = useState(false);
  useEffect(() => { void run(async () => setAll(await api('snap.list', { scene: data.scene }))); }, [data.scene]);
  useEffect(() => { void run(async () => setD(await api('snap.diff', { scene: data.scene, a, b: b || undefined }))); }, [a, b, data.scene]);
  const o = all.map((s) => [s.id, `${s.name} (${dt(s.ts)})`] as [string, string]);
  const [mix, setMix] = useState(!!data.mix);
  if (mix) return <Mix scene={data.scene} a={a} b={b} setA={setA} setB={setB} o={o} back={() => setMix(false)} />;
  return (
    <Modal wide title={t('Stände vergleichen')}>
      <div className="stapel">
        <nav className="reiter" role="tablist" style={{ justifySelf: 'start' }}><button role="tab" aria-selected>{t('Unterschiede')}</button><button role="tab" aria-selected={false} onClick={() => setMix(true)}>{t('Nebeneinander und auswählen')}</button></nav>
        <div className="zeile"><F l={t('Vorher')}><Sel v={a} on={setA} o={o} /></F><F l={t('Nachher')}><Sel v={b} on={setB} o={[['', t('Jetziger Text')], ...o]} /></F><Check l={t('Nur Geändertes')} v={only} on={setOnly} /></div>
        <div className="ProseMirror" style={{ fontSize: 16 }}>{d?.filter((x) => !only || x.op !== '=').map((x, i) => <p key={i} style={{ textIndent: 0, marginBottom: '.7em' }}>{x.pieces.map((p: any, k: number) => <span key={k} className={p.op === '+' ? 'ins' : p.op === '-' ? 'del' : ''}>{p.text}</span>)}</p>)}
          {d && d.every((x) => x.op === '=') && <p className="leise">{t('Kein Unterschied.')}</p>}</div>
      </div>
    </Modal>
  );
}
export function Search({ data }: { data?: any }) {
  const [q, setQ] = useState<string>(data?.q ?? '');
  const [rep, setRep] = useState('');
  const [o, setO] = useState({ case: false, whole: false, regex: false, meta: false });
  const [here, setHere] = useState(false);
  const [r, setR] = useState<any>(null);
  const [mode, setMode] = useState<'suchen' | 'ersetzen'>(data?.replace ? 'ersetzen' : 'suchen');
  const [fts, setFts] = useState<any[]>([]);
  const args = () => ({ find: q, replace: rep, ...o, scenes: here ? scenes(get().sel.map((i) => find(i)!).filter(Boolean)).map((n) => n.id) : undefined });
  useEffect(() => {
    if (!q.trim()) { setR(null); setFts([]); return; }
    let off = false;
    const h = setTimeout(async () => {
      const [x, y] = await Promise.all([api('refactor', args()).catch((e) => ({ error: te((e as Error).message), hits: [], count: 0 })), mode === 'suchen' && !here ? api('search', { q }).catch(() => []) : []]);
      if (!off) { setR(x); setFts(y.filter((z: any) => z.kind !== 'text' && z.kind !== 'szene' && z.kind !== 'scene')); }
    }, 220);
    return () => { off = true; clearTimeout(h); };
  }, [q, rep, o, here, mode]); // eslint-disable-line
  const jump = (h: any) => {
    closeModal();
    if (h.field.startsWith('codex')) return set({ view: 'codex', modal: null }), dispatchEvent(new CustomEvent('codex', { detail: h.scene }));
    set({ view: 'schreiben', sel: get().sel.includes(h.scene) ? get().sel : [h.scene], focus: h.scene, jump: h.field === 'text' ? { scene: h.scene, block: h.block, from: h.from, to: h.to, n: Math.random() } : null });
  };
  const apply = async () => {
    const x = await act('refactor', { ...args(), apply: true });
    if (!x) return;
    reloadScenes();
    closeModal();
    toast(t('{0} Stellen ersetzt', x.count), 'ok', { label: t('Rückgängig'), run: async () => { const { undoStructure } = await import('../store'); await undoStructure(); } });
  };
  let last = '';
  return (
    <Modal wide title={mode === 'suchen' ? t('Suchen') : t('Suchen und ersetzen')} foot={mode === 'ersetzen' ? <button className="btn haupt" disabled={!r?.count || !!r?.error} onClick={apply}>{t('{0} Stellen ersetzen', r?.count ?? 0)}</button> : undefined}>
      <div className="stapel">
        <div className="zeile"><input autoFocus value={q} placeholder={t('Suchen nach')} aria-label={t('Suchen nach')} onChange={(e) => setQ(e.target.value)} />{mode === 'ersetzen' && <input value={rep} placeholder={t('Ersetzen durch')} aria-label={t('Ersetzen durch')} onChange={(e) => setRep(e.target.value)} />}<button className="btn" onClick={() => setMode(mode === 'suchen' ? 'ersetzen' : 'suchen')}>{mode === 'suchen' ? t('Ersetzen …') : t('Nur suchen')}</button></div>
        <div className="zeile" style={{ flexWrap: 'wrap', gap: 18 }}><Check l={t('Groß/klein beachten')} v={o.case} on={(v) => setO({ ...o, case: v })} /><Check l={t('Ganze Wörter')} v={o.whole} on={(v) => setO({ ...o, whole: v })} /><Check l={t('Regulärer Ausdruck')} v={o.regex} on={(v) => setO({ ...o, regex: v })} /><Check l={t('Auch Titel, Notizen und Codex')} v={o.meta} on={(v) => setO({ ...o, meta: v })} /><Check l={t('Nur in der Auswahl')} v={here} on={setHere} /></div>
        {r?.error && <p style={{ color: 'var(--rot)' }}>{r.error}</p>}
        {r && !r.error && <p className="leise">{t('{0} Fundstellen', num(r.count))}{r.count > r.hits.length ? `, ${t('die ersten {0} sind zu sehen', r.hits.length)}` : ''}</p>}
        <div className="liste klein">
          {fts.map((f, i) => <button key={'f' + i} onClick={() => { closeModal(); if (f.kind === 'codex') { set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: f.ref })), 50); } else set({ view: 'recherche', sel: [f.ref], focus: f.ref }); }}><span className="leise">{f.kind}</span><b>{f.title}</b><span className="fuell kurz">{f.snippet.replace(/[\u0001\u0002]/g, '')}</span></button>)}
          {r?.hits.map((h: any, i: number) => {
            const head = h.scene !== last; last = h.scene;
            return <div key={i}>{head && <div style={{ fontWeight: 600, padding: '10px 9px 3px' }}>{placeOf(h.scene) ? `${placeOf(h.scene)} › ` : ''}{h.title}</div>}
              <button className="eintrag" style={{ display: 'block', width: '100%', border: 0, background: 'none', textAlign: 'left', padding: '4px 9px', cursor: 'pointer' }} onClick={() => jump(h)}>{h.field !== 'text' && <i className="leise">{h.field}: </i>}{h.before && '…'}{h.before}{mode === 'ersetzen' && h.new !== h.hit ? <><s style={{ color: 'var(--rot)' }}>{h.hit}</s> <b style={{ color: 'var(--gruen)' }}>{h.new}</b></> : <mark style={{ background: 'var(--gelb)', color: 'inherit' }}>{h.hit}</mark>}{h.after}{h.after && '…'}</button></div>;
          })}
        </div>
      </div>
    </Modal>
  );
}
function LinkBox() {
  const a = activeView();
  const cur = a?.view.state.doc.nodeAt(a.view.state.selection.from)?.marks.find((m) => m.type === schema.marks.link)?.attrs.href;
  const [v, setV] = useState(cur ?? 'https://');
  const go = () => { closeModal(); setTimeout(() => exec((s, d) => { const tr = s.tr.removeMark(s.selection.from, s.selection.to, schema.marks.link); if (v.trim() && v !== 'https://') tr.addMark(s.selection.from, s.selection.to, schema.marks.link.create({ href: v.trim() })); d?.(tr); return true; })); };
  return <Modal title={t('Link')} foot={<button className="btn haupt" onClick={go}>{t('Übernehmen')}</button>}><F l={t('Adresse (leer lassen zum Entfernen)')}><input value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && go()} /></F></Modal>;
}
function Dictate() {
  const win = get().info.os === 'windows';
  return <Modal title={t('Diktieren')} foot={<button className="btn haupt" onClick={closeModal}>{t('Verstanden')}</button>}><div className="stapel"><p>{win ? t('Windows bringt eine Diktierfunktion mit, die in jedem Textfeld arbeitet. Klick in deinen Text und drück die Windows-Taste zusammen mit H.') : t('Dein Betriebssystem bringt eine Diktierfunktion mit, die in jedem Textfeld arbeitet. Auf dem Mac startest du sie mit zweimal Fn.')}</p><p className="leise">{t('Das Mikrofon und die Spracherkennung gehören zum Betriebssystem. Diese Software hört nicht mit.')}</p></div></Modal>;
}
function Join() {
  const [dir, setDir] = useState('');
  const [link, setLink] = useState('');
  const [pass, setPass] = useState('');
  const [title, setTitle] = useState('');
  const eigen = useStore((s) => !!s.prefs.eigener_server);
  const [parent, setParent] = useState<string>(get().prefs.ordner ?? get().info.home ?? '');
  const [busy, setBusy] = useState(false);
  const P = (l: string, v: string, s: (x: string) => void) => <F l={l}><div className="zeile"><input value={v} onChange={(e) => s(e.target.value)} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: l }); if (d) s(d); }}>{t('Wählen')}</button></div></F>;
  return (
    <Modal title={t('Von anderem Gerät holen')} foot={<button className="btn haupt" disabled={!(dir || link.trim()) || !pass || !title || busy} onClick={async () => { setBusy(true); await run(async () => opened(await api('sync.join', { dir, link, pass, parent, title }))); setBusy(false); }}>{busy ? t('Hole …') : t('Holen')}</button>}>
      <div className="stapel"><p className="leise">{t('Wähle den Ordner „Abgleich …“, den das andere Gerät in deiner Cloud oder auf dem Stick angelegt hat.')}</p>{!link && P(t('Abgleich-Ordner'), dir, setDir)}{eigen && !dir && <F l={t('Oder Verbindungscode vom Abgleich-Server')}><input value={link} placeholder="https://…/#…" onChange={(e) => setLink(e.target.value)} /></F>}{eigen && !dir && !link && <QrRead on={(x) => { setLink(x.trim()); toast(t('Code gelesen')); }} />}<F l={t('Passwort, Wiederherstellungscode oder Einladungscode')}><input type="password" value={pass} onChange={(e) => setPass(e.target.value)} /></F><F l={t('Name für dieses Gerät')}><input value={title} onChange={(e) => setTitle(e.target.value)} /></F>{P(t('Speichern in'), parent, setParent)}</div>
    </Modal>
  );
}

// ---------- Einstellungen ----------
/** Vorlesestimme wählen: mitgeliefert, vom Betriebssystem oder ein eigenes Programm. Mit Hörprobe. */
export function VoicePick() {
  const v = useStore((s) => s.prefs.stimme) ?? '';
  const lang = useStore((s) => s.settings.project?.lang) ?? 'de';
  const b = tts.useBuiltin();
  const [busy, setBusy] = useState(false);
  const play = async () => { setBusy(true); await run(async () => { const x = /^en/.test(lang) ? 'It had stopped raining when Greta reached the bridge. “Who’s there?” she called.' : 'Der Regen hatte aufgehört, als Greta die Brücke erreichte. „Wer ist da?“, rief sie.'; if (!(await tts.sample(x, /^en/.test(lang) ? 'en' : 'de'))) { const u = new SpeechSynthesisUtterance(x); u.voice = tts.voices().find((y) => y.voiceURI === v) ?? null; u.lang = u.voice?.lang ?? lang; speechSynthesis.speak(u); } }); setBusy(false); };
  return <F l={t('Vorlesestimme')} hint={b.ready ? t('Die mitgelieferten Stimmen laufen ohne Internet auf deinem Rechner. Wie ein Name klingen soll, trägst du im Codex unter „Aussprache“ ein.') : undefined}><div className="zeile"><select value={v || (b.ready ? 'suite:1' : '')} onChange={(e) => setPrefs({ stimme: e.target.value || null })}>
    {b.ready && <optgroup label={t('Mitgeliefert')}>{b.voices.map((x) => <option key={x.id} value={x.id}>{x.name} ({x.female ? t('Frauenstimme') : t('Männerstimme')})</option>)}</optgroup>}
    <optgroup label={t('Vom Betriebssystem')}>{!b.ready && <option value="">{t('Passend zur Buchsprache')}</option>}{tts.voices().map((x) => <option key={x.voiceURI} value={x.voiceURI}>{x.name} ({x.lang})</option>)}</optgroup>
    <optgroup label={t('Andere')}><option value="eigen">{t('Eigenes Vorleseprogramm (z. B. Piper)')}</option></optgroup>
  </select><button className="btn" disabled={busy} onClick={play}>{busy ? t('Moment …') : t('Anhören')}</button></div></F>;
}
export function Lists() {
  const [l, setL] = useState(labels());
  const [s, setS] = useState(statuses());
  const sl = (v: typeof l) => { setL(v); void put('settings', 'labels', { list: v }, true); };
  const ss = (v: string[]) => { setS(v); void put('settings', 'status', { list: v }, true); };
  return <>
    <h3>{t('Etiketten')}</h3>{l.map((x, i) => <div key={i} className="zeile"><input type="color" value={x.color} aria-label={t('Farbe')} onChange={(e) => sl(l.map((y, k) => (k === i ? { ...y, color: e.target.value } : y)))} /><Edit value={x.name} aria-label={t('Name')} onSave={(v) => sl(l.map((y, k) => (k === i ? { ...y, name: v } : y)))} /><button className="btn weg" onClick={() => sl(l.filter((_, k) => k !== i))}>{t('Entfernen')}</button></div>)}<button className="btn" onClick={() => sl([...l, { name: t('Neu'), color: '#7b4bc4' }])}>{t('Etikett hinzufügen')}</button>
    <h3>{t('Status')}</h3>{s.map((x, i) => <div key={i} className="zeile"><Edit value={x} aria-label={t('Name')} onSave={(v) => ss(s.map((y, k) => (k === i ? v : y)))} /><button className="btn weg" onClick={() => ss(s.filter((_, k) => k !== i))}>{t('Entfernen')}</button></div>)}<button className="btn" onClick={() => ss([...s, t('Neu')])}>{t('Status hinzufügen')}</button>
  </>;
}
/** Umfang des Buchs über die Zeit, mit Ziel und Hochrechnung aus den letzten vier Wochen. */
export function Goals() {
  const g = useStore((s) => s.settings.ziele) ?? {};
  const days = useStore((s) => s.days);
  return <><GoalForm /><h3>{t('Umfang im Verlauf')}</h3><Curve days={days?.days ?? []} goal={g.words ?? 0} /><h3>{t('Schreibtage')}</h3><Heatmap goal={g.daily ?? 0} /></>;
}
export function Polish() {
  const [busy, setBusy] = useState(false);
  return <button className="btn" disabled={busy} onClick={() => confirm(t('Ganzes Buch vereinheitlichen?'), t('Anführungszeichen, Gedankenstriche, Auslassungspunkte und doppelte Leerzeichen werden im ganzen Manuskript angepasst. Vorher wird ein Stand des Projekts gesichert.'), t('Vereinheitlichen'), async () => {
    setBusy(true);
    await run(async () => {
      const { polish } = await import('../editor/typo');
      await api('snap.create', { name: t('Vor Typografie') });
      const ids = scenes(get().binder).map((n) => n.id);
      const docs = await api<Record<string, any>>('scene.nodes', { ids });
      let c = 0;
      for (const [id, d] of Object.entries(docs)) {
        const before = JSON.stringify(d);
        const go = (n: any) => { if (n.type === 'code_block') return; let prev = ''; for (const x of n.content ?? []) { if (x.type === 'text') { if (!x.marks?.some((m: any) => m.type === 'code')) x.text = polish(x.text, prev); prev = x.text; } else { go(x); prev = ' '; } } };
        go(d);
        if (JSON.stringify(d) !== before) { await api('scene.set', { id, doc: d, label: t('Typografie') }); c++; }
      }
      reloadScenes();
      toast(t('{0} Szenen angepasst', c));
    });
    setBusy(false);
  })}>{t('Ganzes Buch vereinheitlichen …')}</button>;
}
export function Backup({ open }: { open: boolean }) {
  const p = useStore((s) => s.prefs);
  const local = useStore((s) => s.settings.local) ?? {};
  const dir = useStore((s) => s.backupDir);
  const [l, setL] = useState<any[]>([]);
  const load = () => { if (open) void run(async () => setL(await api('backup.list'))); };
  useEffect(load, [p.backup_dir]); // eslint-disable-line
  return <>
    <Check l={t('Automatisch sichern')} v={p.backup !== false} on={(v) => setPrefs({ backup: v })} />
    <F l={t('Abstand zwischen zwei Sicherungen, in Minuten')}><Num v={p.backup_minutes ?? 30} min={5} max={600} on={(v) => setPrefs({ backup_minutes: v })} /></F>
    <F l={t('Ort der Sicherungen')} hint={t('Am besten auf einem anderen Laufwerk als das Projekt.')}><div className="zeile"><input readOnly value={p.backup_dir ?? dir ?? ''} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Ort der Sicherungen') }); if (d) await setPrefs({ backup_dir: d }); }}>{t('Ändern')}</button></div></F>
    {open && <>
      <F l={t('Lesbare Kopie als Textdateien')} hint={t('Jede Szene liegt dort als Markdown-Datei. So kommst du auch ohne dieses Programm an deinen Text.')}><div className="zeile"><input readOnly value={local.mirror ?? ''} placeholder={t('aus')} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Lesbare Kopie als Textdateien') }); if (d) { await put('settings', 'local', { mirror: d }); const r = await run(() => api('mirror.write', { dir: d })); if (r) toast(t('{0} Dateien geschrieben', r.files)); } }}>{t('Wählen')}</button>{local.mirror && <button className="btn" onClick={() => put('settings', 'local', { mirror: '' })}>{t('Aus')}</button>}</div></F>
      <button className="btn haupt" style={{ justifySelf: 'start' }} onClick={async () => { const r = await act('backup.now', {}); if (r) { toast(t('Gesichert und geprüft')); load(); } }}>{t('Jetzt sichern')}</button>
      <div className="liste klein" style={{ maxHeight: 210, overflow: 'auto' }}>{l.map((b) => <div key={b.path} className="eintrag" style={{ cursor: 'default' }}><span className="fuell kurz">{b.name}</span><span className="leise">{groesse(b.size)}</span><button className="btn" onClick={() => confirm(t('Als neues Projekt öffnen?'), t('Die Sicherung wird neben dem jetzigen Projekt als eigener Ordner angelegt. Das jetzige Projekt bleibt, wie es ist.'), t('Öffnen'), () => run(async () => opened(await api('backup.restore', { file: b.path, parent: get().path!.replace(/[\\/][^\\/]+$/, '') }))))}>{t('Öffnen')}</button></div>)}</div>
    </>}
  </>;
}
export function Move() {
  const path = useStore((s) => s.path);
  const cloud = useStore((s) => s.cloud);
  return <section className="stapel" style={{ gap: 6 }}><h3>{t('Ort des Projekts')}</h3><span className="klein leise">{path}</span>{cloud && <p>{t('Dieser Ordner wird von {0} abgeglichen. Dabei können Projektdateien beschädigt werden. Leg das Projekt in einen Ordner nur auf diesem Rechner und nimm für mehrere Geräte den eingebauten Abgleich.', cloud)}</p>}<button className="btn" style={{ justifySelf: 'start' }} onClick={async () => { const d = await pick({ mode: 'folder', title: t('Projekt verschieben nach') }); if (!d) return; const v = await act('project.move', { parent: d }); if (v) { opened(v); toast(t('Verschoben. Der alte Ordner liegt noch da, du kannst ihn löschen: {0}', v.old)); } }}>{t('Projekt verschieben …')}</button></section>;
}
/** Andere einladen: eigener Code je Person, mit Rolle. */
function People({ st }: { st: any }) {
  const [l, setL] = useState<any[]>([]);
  const [name, setName] = useState('');
  const [role, setRole] = useState('lektorat');
  const [text, setText] = useState('');
  const mine = useStore((s) => s.role);
  useEffect(() => { void run(async () => setL(await api('sync.people'))); }, []);
  const make = async () => {
    const r = await act('sync.invite', { name, role });
    if (!r) return;
    const title = project().title ?? '';
    setText([t('Einladung zu „{0}“ für {1} ({2})', title, name.trim(), t(ROLES[role])), '', t('1. Die Autoren-Suite installieren und öffnen.'), t('2. Auf der Startseite „Von anderem Gerät holen“ wählen.'), r.link ? t('3. Als Verbindungscode einfügen: {0}', r.link) : t('3. Den gemeinsamen Ordner „{0}“ wählen, den ich dir in der Cloud freigebe.', r.dir), t('4. Als Passwort diesen Einladungscode eintragen: {0}', r.code)].join('\n'));
    setName('');
    setL(await api('sync.people'));
  };
  if (mine) return <><h3>{t('Zusammenarbeit')}</h3><p>{t('Du bist eingeladen als {0} ({1}).', get().person, t(ROLES[mine]))}</p></>;
  return <><h3>{t('Gemeinsam an diesem Buch arbeiten')}</h3>
    <p className="klein">{t('Jede Person bekommt einen eigenen Einladungscode und braucht dein Passwort nicht. Im Lektorat werden alle Änderungen zu Vorschlägen, die du annimmst oder ablehnst.')}</p>
    <div className="zeile" style={{ alignItems: 'end' }}><F l={t('Name')}><input value={name} onChange={(e) => setName(e.target.value)} /></F><F l={t('Rolle')}><Sel v={role} on={setRole} o={[['coautor', t('Co-Autor oder Übersetzung: darf alles schreiben')], ['lektorat', t('Lektorat: schlägt Änderungen vor')], ['kommentar', t('Testleser: darf nur kommentieren')]]} /></F><button className="btn haupt" disabled={!name.trim()} onClick={make}>{t('Einladen')}</button></div>
    {text && <div className="stapel" style={{ gap: 6 }}><textarea readOnly rows={7} value={text} aria-label={t('Einladung')} onFocus={(e) => e.target.select()} /><div className="zeile"><button className="btn haupt" onClick={() => run(async () => { await navigator.clipboard.writeText(text); toast(t('Kopiert')); })}>{t('Einladung kopieren')}</button><button className="btn" onClick={() => setText('')}>{t('Fertig')}</button></div><p className="klein leise">{t('Der Code wird nur jetzt gezeigt.')}</p></div>}
    {l.length > 0 && <div className="liste">{l.map((x) => <div key={x.id} className="eintrag" style={{ cursor: 'default' }}><span className="fuell">{x.name} <span className="klein leise">{t(ROLES[x.role] ?? '')}, {dt(x.since)}</span></span><button className="btn" onClick={() => confirm(t('Einladung von {0} zurücknehmen?', x.name), t('Der Code öffnet danach nichts mehr. Ein Gerät, das schon verbunden ist, meldest du unter „Gerät verloren oder Zugang entziehen“ ab.'), t('Zurücknehmen'), async () => { const r = await act('sync.uninvite', { id: x.id }); if (r) setL(r as any[]); })}>{t('Zurücknehmen')}</button></div>)}</div>}
    <p className="klein leise">{t('Die Rolle gilt in der Autoren-Suite. Wer eingeladen ist, bekommt das ganze Manuskript auf sein Gerät. Lade deshalb nur Menschen ein, denen du es anvertraust.')}</p>
  </>;
}
export function Sync() {
  const [st, setSt] = useState<any>(null);
  const [dir, setDir] = useState('');
  const [p1, setP1] = useState('');
  const [p2, setP2] = useState('');
  const [busy, setBusy] = useState(false);
  const [code, setCode] = useState('');
  const [way, setWay] = useState('ordner');
  const eigen = useStore((s) => !!s.prefs.eigener_server);
  const [server, setServer] = useState('');
  const [invite, setInvite] = useState('');
  const load = () => run(async () => setSt(await api('sync.status')));
  useEffect(() => { void load(); }, []);
  if (!st) return null;
  if (code) return <><h3>{t('Dein Wiederherstellungscode')}</h3><p>{t('Mit diesem Code kommst du wieder an den Abgleich, wenn du das Passwort vergisst. Schreib ihn auf oder druck ihn aus. Er wird nur dieses eine Mal gezeigt.')}</p><p className="zahl" style={{ font: '600 20px/1.6 "Courier Prime", monospace', background: 'var(--gelb)', padding: '12px 16px', borderRadius: 5, userSelect: 'all' }}>{code}</p><button className="btn haupt" style={{ justifySelf: 'start' }} onClick={() => setCode('')}>{t('Ich habe ihn aufgeschrieben')}</button></>;
  if (st.on) return <>{st.link ? <><p>{t('Der Abgleich läuft über den Server {0}.', String(st.link).split('/#')[0])}</p><F l={t('Verbindungscode für weitere Geräte')} hint={t('Auf dem anderen Gerät bei „Von anderem Gerät holen“ einfügen. Dort wird zusätzlich das Passwort gebraucht.')}><div className="zeile"><input readOnly value={st.link} onFocus={(e) => e.target.select()} /><button className="btn" onClick={() => run(async () => { await navigator.clipboard.writeText(st.link); toast(t('Kopiert')); })}>{t('Kopieren')}</button></div></F><details><summary>{t('Als QR-Code zeigen')}</summary><div className="stapel" style={{ paddingTop: 8, gap: 6 }}><Qr text={st.link} /><p className="klein leise">{t('Das andere Gerät liest ihn mit der Kamera. Zeig ihn niemandem, der nicht mitschreiben soll.')}</p></div></details></> : <><p>{t('Der Abgleich läuft über diesen Ordner:')}</p><input readOnly value={st.dir} aria-label={t('Abgleich-Ordner')} /></>}<div className="zeile"><button className="btn haupt" disabled={busy} onClick={async () => { setBusy(true); await syncNow(true); setBusy(false); }}>{t('Jetzt abgleichen')}</button><button className="btn" onClick={() => run(async () => { await api('sync.off'); set({ present: [] }); await refresh(); await load(); })}>{t('Auf diesem Gerät beenden')}</button></div><div className="zeile" hidden={!!get().role} style={{ alignItems: 'end', ...(get().role ? { display: 'none' } : {}) }}><F l={t('Neues Passwort')}><input type="password" value={p1} onChange={(e) => setP1(e.target.value)} /></F><button className="btn" disabled={p1.length < 10} onClick={async () => { const r = await run(() => api('sync.password', { pass: p1 })); if (r) { setP1(''); setCode(r.code); } }}>{t('Passwort ändern')}</button></div>
    <People st={st} />
    <details hidden={!!get().role}><summary>{t('Gerät verloren oder Zugang entziehen')}</summary><div className="stapel" style={{ paddingTop: 8 }}><p className="klein">{t('Der Abgleich bekommt einen neuen Schlüssel. Alle anderen Geräte sind danach abgemeldet und müssen neu verbunden werden. Was sie schon haben, bleibt dort liegen.')}</p><div className="zeile" style={{ alignItems: 'end' }}><F l={t('Dein jetziges Passwort')}><input type="password" value={p2} onChange={(e) => setP2(e.target.value)} /></F><button className="btn weg" disabled={busy || !p2} onClick={async () => { setBusy(true); const r = await act('sync.renew', { pass: p2 }); setBusy(false); if (r) { setP2(''); setCode(r.code); await load(); } }}>{t('Alle anderen Geräte abmelden')}</button></div></div></details>{!st.link && <p className="klein leise">{t('Auf dem anderen Gerät: Startbildschirm, „Von anderem Gerät holen“, diesen Ordner und dein Passwort angeben.')}</p>}</>;
  return <>
    {eigen && <F l={t('Abgleich über')}><Sel v={way} on={setWay} o={[['ordner', t('einen gemeinsamen Ordner')], ['server', t('einen eigenen Abgleich-Server')]]} /></F>}
    {way === 'server' && <><p>{t('Der Server speichert nur verschlüsselte Pakete und kann nichts lesen. Du brauchst die Adresse eines Abgleich-Servers, den du selbst oder jemand für dich betreibt.')}</p><div className="zeile"><F l={t('Adresse des Servers')}><input value={server} placeholder="https://" onChange={(e) => setServer(e.target.value)} /></F><F l={t('Einladungscode, falls verlangt')}><input value={invite} onChange={(e) => setInvite(e.target.value)} /></F></div></>}
    {way === 'ordner' && <><p>{t('Das Projekt wird verschlüsselt in einen Ordner gelegt, den deine Geräte teilen, etwa Nextcloud, Dropbox, OneDrive oder ein USB-Stick. Beide Geräte dürfen gleichzeitig schreiben, die Texte werden zusammengeführt.')}</p>
    <F l={t('Gemeinsamer Ordner')}><div className="zeile"><input value={dir} onChange={(e) => setDir(e.target.value)} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Gemeinsamer Ordner') }); if (d) setDir(d); }}>{t('Wählen')}</button></div></F></>}
    <div className="zeile"><F l={t('Passwort (mindestens 10 Zeichen)')}><input type="password" value={p1} onChange={(e) => setP1(e.target.value)} /></F><F l={t('Passwort wiederholen')}><input type="password" value={p2} onChange={(e) => setP2(e.target.value)} /></F></div>
    <p className="klein leise">{t('Du bekommst danach einen Wiederherstellungscode. Ohne Passwort oder Code kann niemand den Ordner lesen, auch wir nicht.')}</p>
    <button className="btn haupt" style={{ justifySelf: 'start' }} disabled={busy || !(way === 'server' ? server.trim() : dir) || p1.length < 10 || p1 !== p2} onClick={async () => { setBusy(true); const r = await act('sync.setup', way === 'server' ? { server, invite, pass: p1 } : { dir, pass: p1 }); setBusy(false); if (r) { setP1(''); setP2(''); setCode(r.code); await refresh(); await load(); } }}>{busy ? t('Verschlüssele …') : t('Abgleich einrichten')}</button>
  </>;
}
export function SpellSettings() {
  const p = useStore((s) => s.prefs);
  const [st, setSt] = useState<any>(null);
  const [busy, setBusy] = useState(false);
  const lang = String(project().lang ?? 'de');
  const load = () => run(async () => setSt(await api('spell.status', { lang })));
  useEffect(() => { void load(); }, []);
  if (!st) return null;
  const words: string[] = [...st.own];
  const mode = p.spell === false ? 'aus' : p.woerterbuch ? 'eigen' : 'system';
  const pick1 = async (m: string) => {
    if (m === 'eigen') {
      setBusy(true);
      await spellOn();
      setBusy(false);
      return void load();
    }
    await setPrefs({ spell: m !== 'aus', woerterbuch: false });
    views.forEach((v) => v.dom.setAttribute('spellcheck', String(m === 'system')));
    respell();
  };
  return <div className="stapel" style={{ gap: 8 }}>
    <F l={t('Rechtschreibung')} hint={busy ? t('Lade das Wörterbuch …') : mode === 'eigen' ? t('Läuft ganz auf diesem Rechner. Namen aus dem Codex gelten als richtig. Rechtsklick auf ein markiertes Wort zeigt Vorschläge.') : st.ready ? '' : t('Das Wörterbuch „{0}“ wird beim Einschalten einmal aus der freien Sammlung von LibreOffice geladen (rund 5 MB) und bleibt dann hier.', st.name)}>
      <Sel v={mode} on={(m) => void pick1(m)} disabled={busy} o={[['eigen', t('Eingebaute Prüfung mit Wörterbuch')], ['system', t('Prüfung des Betriebssystems')], ['aus', t('Aus')]]} /></F>
    {words.length > 0 && <details><summary>{t('Eigene Wörter ({0})', words.length)}</summary><div style={{ display: 'flex', flexWrap: 'wrap', gap: 5, paddingTop: 8 }}>{words.map((w) => <button key={w} className="btn klein" title={t('Aus dem Wörterbuch nehmen')} onClick={() => run(async () => { await api('spell.forget', { word: w }); await load(); respell(); })}>{w} ×</button>)}</div></details>}
  </div>;
}
export function BrowserLink() {
  const [st, setSt] = useState<any>(null);
  const go = (c: string) => run(async () => { setSt(await api(`bridge.${c}`)); await setPrefs({ bruecke: c === 'on' ? (await api('app.prefs')).bruecke : c === 'off' ? null : get().prefs.bruecke }); });
  useEffect(() => { void run(async () => setSt(await api('bridge.status'))); }, []);
  if (!st) return null;
  return <><p>{t('Mit der Erweiterung legst du die Seite, die du gerade liest, mit einem Klick in der Recherche ab, auch hinter einer Anmeldung. Sie geht nur an dieses Programm auf diesem Rechner.')}</p>
    <Check l={t('Seiten aus dem Browser annehmen')} v={st.on} on={(v) => void go(v ? 'on' : 'off')} />
    {st.on && <><F l={t('Kopplungscode')} hint={t('In den Einstellungen der Erweiterung einfügen.')}><div className="zeile"><input readOnly value={st.code} onFocus={(e) => e.target.select()} /><button className="btn" onClick={() => run(async () => { await navigator.clipboard.writeText(st.code); toast(t('Kopiert')); })}>{t('Kopieren')}</button></div></F>
      <h3>{t('Erweiterung einrichten')}</h3><ol style={{ paddingLeft: 20, display: 'grid', gap: 5 }}><li>{t('Öffne in Chrome oder Edge die Seite chrome://extensions und schalte den Entwicklermodus ein.')}</li><li>{t('Klick auf „Entpackte Erweiterung laden“ und wähle den Ordner „Browser-Erweiterung“ im Programmordner:')} <code style={{ userSelect: 'all' }}>%LOCALAPPDATA%\Programs\Autoren-Suite\Browser-Erweiterung</code></li><li>{t('Trag in der Erweiterung den Kopplungscode ein.')}</li></ol></>}
  </>;
}
let syncing = false;
/** Absatz, in dem gerade geschrieben wird. Andere sehen daran, wo man ist. */
function whereAmI(id: string): number | null {
  const v = views.get(id);
  if (!v?.hasFocus()) return null;
  const p = v.state.selection.head;
  const l = blocks(v.state.doc);
  for (let i = l.length - 1; i >= 0; i--) if (l[i].pos <= p) return i;
  return null;
}
/** Absätze markieren, an denen andere gerade schreiben. */
function others(l: { name: string; scene: string | null; at?: number | null }[]) {
  views.forEach((v, id) => { const b = blocks(v.state.doc); paint(id, 'andere', l.filter((p) => p.scene === id && p.at != null && b[p.at]).map((p) => ({ block: p.at!, from: 0, to: blockText(b[p.at!].node).length, cls: 'andere', attrs: { style: `--wer: ${tone(p.name)}`, title: t('{0} schreibt hier', p.name || t('Unbekannt')) } }))); });
}
export async function syncNow(loud = false) {
  if (syncing || !get().path) return;
  syncing = true;
  try {
    const { flushAll } = await import('../store');
    await flushAll();
    const here = get().view === 'schreiben' ? get().focus : null;
    const r = await api('sync.run', { scene: here, at: here ? whereAmI(here) : null });
    set({ present: r.present ?? [] });
    others(r.present ?? []);
    if (r.received) { await refresh(); reloadScenes(r.scenes); }
    if (r.stale) toast(t('Im Abgleich liegt ein älterer Stand als beim letzten Mal. Dein Text hier ist vollständig. Prüfe, ob der Ordner oder Server zurückgesetzt wurde.'), 'fehler');
    if (loud) toast(r.received || r.sent ? t('Abgeglichen: {0} erhalten, {1} gesendet', r.received, r.sent) : t('Alles ist auf dem neuesten Stand.'));
  } catch (e) {
    if (loud) toast(te((e as Error).message), 'fehler');
  } finally {
    syncing = false;
  }
}
export function Dialogs() {
  const m = useStore((s) => s.modal);
  if (!m) return null;
  const k = m.name;
  return k === 'umfang' ? <Umfang /> : k === 'schriftladen' ? <FontShop data={m.data} /> : k === 'buecherladen' ? <BookShop data={m.data} /> : k === 'besetzt' ? <Busy data={m.data} /> : k === 'konflikte' ? <Conflicts /> : k === 'frage' ? <Confirm data={m.data} /> : k === 'eingabe' ? <Ask data={m.data} /> : k === 'neu' ? <NewProject data={m.data} /> : k === 'einlesen' ? <Import /> : k === 'wordzurueck' ? <WordBack data={m.data} /> : k === 'vergleich' ? <Compare data={m.data} /> : k === 'sprint' ? <SprintDialog data={m.data} /> : k === 'suche' ? <Search data={m.data} /> : k === 'link' ? <LinkBox /> : k === 'diktat' ? <Dictate /> : k === 'einstellungen' ? <Settings data={m.data} /> : k === 'verbinden' ? <Join /> : k === 'springen' ? <Palette /> : k === 'zurueckholen' ? <Recover /> : k === 'bild' ? <Suspense fallback={null}><BildWahl data={m.data} /></Suspense> : k === 'ereignis' ? <EreignisDialog key={m.data?.id ?? m.data?.scene ?? 'neu'} data={m.data} /> : k === 'strang' ? <StrangDialog data={m.data} /> : k === 'modell' ? <ModellWahl /> : k === 'namen' ? <Names data={m.data} /> : k === 'verzeichnis' ? <Directory /> : k === 'kalender' ? <CalendarDialog /> : k === 'handy' ? <Phone /> : k === 'verschieben' ? <MoveTo data={m.data} /> : k === 'neues' ? <News /> : k === 'fuehrung' ? <Guide /> : k === 'papier' ? <Desk /> : k === 'reihe' ? <Series /> : k === 'hilfe' ? <Help data={m.data} /> : k === 'beschaedigt' ? <Damaged data={m.data} /> : k === 'felder' ? <FieldsDialog /> : null;
}
export { project };
