import { ArrowLeft, ArrowRight, ChevronDown, House, LayoutPanelLeft, Maximize2, Palette as PaletteI, PanelRight, Search as SearchI, Settings as SettingsI } from 'lucide-react';
import { Rundgang } from './ui/Rundgang';
import { openTour } from './tour';
import { Component, lazy, Suspense, useEffect, useMemo, useRef, type ReactNode } from 'react';
import { addComment, Write } from './views/Write';
import { Start } from './views/Start';
import { Cards } from './views/Cards';
import { Outline } from './views/Outline';
import { Plot } from './views/Plot';
import { Time } from './views/Time';
import { Codex } from './views/Codex';
import { Check } from './views/Check';
import { Contra, Plan } from './views/Plan';
import { Publish } from './views/Publish';
import { Binder } from './ui/Binder';
import { Inspector } from './ui/Inspector';
import { CodexCard } from './ui/CodexCard';
import { Atoms } from './ui/Atoms';
import { Dialogs, syncNow } from './ui/Dialogs';
import { useBuchseiten, type Stand } from './buchseiten';
import { seitenText } from './ui/Umfang';
import { IB, initials, tone, menuAt, MenuHost, Toasts } from './ui/kit';
import { SceneDoc } from './editor/doc';
import { rescan } from './editor/layers';
import { dt, num, t } from './i18n';
import { api, inApp, invokeApp } from './api';
import { logError } from './report';
import { openDesk, useDeskTheme } from './papier';
import { guest, ROLES, act, canGo, closeProject, confirmBackupFailure, find, flushAll, get, go, manuscript, project, run, set, setPrefs, sumWords, tick, toast, undoStructure, useStore, walk, type View } from './store';
import { useShown } from './views/Write';
import { STEPS, stepOf, VIEWS } from './views';
import { Logo } from './ui/Logo';
import { HintHost } from './ui/Hint';
import { runKey } from './commands';
import { PublishNav } from './views/Ways';
import { noteShelf } from './shelf';
import { dayGoal } from './ziele';
import { UpdateNote, watchUpdates } from './ui/Update';
import { listen, reminders } from './editor/klang';
import { markOpen, OpenStyle } from './ui/Seite';
import { SprintPill } from './ui/Sprint';

const Board = lazy(() => import('./views/Board').then((m) => ({ default: m.Board })));
const Progress = lazy(() => import('./views/Progress').then((m) => ({ default: m.Progress })));
const Story = lazy(() => import('./views/Story').then((m) => ({ default: m.Story })));
const Gang = lazy(() => import('./views/Gang').then((m) => ({ default: m.Gang })));
const Stil = lazy(() => import('./views/Stil').then((m) => ({ default: m.Stil })));
const Compare = lazy(() => import('./views/Vergleich').then((m) => ({ default: m.Compare })));
const Hear = lazy(() => import('./views/Gang').then((m) => ({ default: m.Hear })));
const Eyes = lazy(() => import('./views/Eyes').then((m) => ({ default: m.Eyes })));
const Research = lazy(() => import('./views/Research').then((m) => ({ default: m.Research })));

/** Arbeitsplatz: Ansicht, geteiltes Fenster, Seitenleiste und Breiten unter einem Namen merken. */
type Place = { name: string; view: View; inspector: any; prefs: Record<string, any> };
const PLACE = ['geteilt', 'drittes', 'untereinander', 'binder', 'inspektor', 'fokusSatz', 'fokusAbsatz', 'schreibmaschine', 'theme', 'kartenAlle', 'kartenNach', 'plotAnsicht'];
function layouts(at: HTMLElement) {
  const l: Place[] = get().prefs.plaetze ?? [];
  const now = (name: string): Place => ({ name, view: get().view, inspector: get().inspector, prefs: Object.fromEntries(PLACE.map((k) => [k, get().prefs[k] ?? null])) });
  menuAt(at, [...l.map((p) => ({ label: p.name, run: () => { void setPrefs(p.prefs); set({ view: p.view, inspector: p.inspector }); } })), ...(l.length ? [null] : []),
    { label: t('Jetzigen Arbeitsplatz merken …'), run: () => set({ modal: { name: 'eingabe', data: { title: t('Arbeitsplatz merken'), label: t('Name'), value: '', ok: t('Merken'), run: (n: string) => setPrefs({ plaetze: [...l.filter((x) => x.name !== n), now(n)] }) } } }) },
    ...l.map((p) => ({ label: t('„{0}“ vergessen', p.name), run: () => setPrefs({ plaetze: l.filter((x) => x !== p) }) }))]);
}
/** Zuletzt in jedem Schritt benutzte Ansicht, damit der Wechsel dorthin zurückführt. */
const lastIn: Record<string, View> = {};
/** Ansichten, die dieses Projekt gerade anbietet. */
const offered = (v: View, hidden: string[], role: string) => !hidden.includes(v) && !(guest(role as any) && ['ausgabe', 'plot', 'tafel', 'recherche', 'fortschritt'].includes(v));
/** Werkzeuge des Schritts, in der Seitenleiste über der Gliederung. */
function Tools({ list, view, nummern }: { list: View[]; view: View; nummern?: boolean }) {
  if (list.length < 2) return null;
  let n = 0;
  return <nav className="werkzeuge" role="tablist" aria-orientation="vertical" aria-label={t('Werkzeuge')}>{list.map((k) => { const [, l, I] = VIEWS.find((x) => x[0] === k)!; const nr = nummern && k !== 'pruefen' ? ++n : 0; return <button key={k} role="tab" aria-selected={view === k} onClick={() => { set({ view: k }); if (view === k) dispatchEvent(new Event('uebersicht')); }}>{nr ? <span className="nr">{nr}</span> : <I size={17} aria-hidden />}{t(l)}</button>; })}</nav>;
}
/** Ein Fehler in einer Ansicht darf das Schreiben nicht mitreißen. */
class Guard extends Component<{ children: ReactNode; k: string }, { e: Error | null }> {
  state = { e: null as Error | null };
  static getDerivedStateFromError(e: Error) { return { e }; }
  componentDidCatch(e: Error) { logError(e); }
  componentDidUpdate(p: { k: string }) { if (p.k !== this.props.k && this.state.e) this.setState({ e: null }); }
  render() {
    return this.state.e ? <div className="leer"><h2>{t('Diese Ansicht konnte nicht gezeigt werden')}</h2><p>{t('Dein Text ist gespeichert.')} {this.state.e.message}</p><button className="btn" onClick={() => this.setState({ e: null })}>{t('Noch einmal versuchen')}</button><button className="btn leicht" onClick={() => set({ modal: { name: 'hilfe', data: { report: true } } })}>{t('Fehlerbericht ansehen')}</button></div> : this.props.children;
  }
}
function Grip({ k, side }: { k: string; side: 1 | -1 }) {
  const ref = useRef<HTMLDivElement>(null);
  const down = (e: React.PointerEvent) => {
    e.preventDefault();
    const el = ref.current!;
    const w0 = get().prefs[k] ?? 270;
    let w = w0;
    el.setPointerCapture(e.pointerId);
    el.classList.add('zieht');
    const mv = (x: PointerEvent) => { w = Math.max(180, Math.min(560, w0 + (x.clientX - e.clientX) * side)); document.documentElement.style.setProperty(`--${k}`, `${w}px`); };
    el.addEventListener('pointermove', mv);
    el.addEventListener('pointerup', () => { el.removeEventListener('pointermove', mv); el.classList.remove('zieht'); void setPrefs({ [k]: w }); }, { once: true });
  };
  return <div ref={ref} className="griff" onPointerDown={down} aria-hidden />;
}
const ago = (ts: number) => { const m = Math.round((Date.now() - ts) / 6e4); return m < 1 ? t('gerade eben') : m === 1 ? t('vor einer Minute') : m < 60 ? t('vor {0} Minuten', m) : m < 90 ? t('vor einer Stunde') : m < 1440 ? t('vor {0} Stunden', Math.round(m / 60)) : dt(ts, false); };
function Foot() {
  const binder = useStore((s) => s.binder);
  const days = useStore((s) => s.days);
  const saving = useStore((s) => s.saving);
  const ro = useStore((s) => s.readOnly);
  const cloud = useStore((s) => s.cloud);
  const role = useStore((s) => s.role);
  const person = useStore((s) => s.person);
  const elsewhere = useStore((s) => s.elsewhere);
  const tour = useStore((s) => s.tour);
  const conflicts = useStore((s) => s.conflicts);
  const goal = useStore((s) => s.settings.ziele) ?? {};
  const list = useShown();
  const m = useMemo(() => manuscript(binder), [binder]);
  const total = m ? sumWords(m) : 0;
  const shown = list.reduce((a, n) => a + n.words, 0);
  const chars = list.reduce((a, n) => a + n.chars, 0);
  // Notizen aus der Recherche stehen auf keiner Buchseite
  const imBuch = useMemo(() => { const w = new Set<string>(); if (m) walk([m], (x) => { w.add(x.id); }); return list.every((n) => w.has(n.id)); }, [m, list]);
  const lay = useStore((s) => s.settings.layout) ?? {};
  const focus = useStore((s) => s.focus);
  useBuchseiten();
  const st = useStore((s) => s.stand) as Stand | undefined;
  // Gesetzt wird in den Schreibpausen, dazwischen wächst die Zahl mit dem Text mit
  const pages = st && total ? Math.max(1, Math.round((st.seiten * total) / Math.max(1, st.woerter))) : 0;
  const over = !!lay.max && pages > lay.max && !(lay.eigene?.bands?.length > 1);
  const at = useMemo(() => { let n = 0; let hit: number | null = null; if (m && focus && total) walk([m], (x) => { if (x.trashed) return false; if (x.id === focus) hit = Math.round((n / total) * 100); n += x.words; }); return hit; }, [m, focus, total]);
  // Wörter von heute = jetzt minus Stand heute früh. Eingelesene Texte rechnet der Kern aus dem Stand heraus
  const today = days ? total - (days.total - (days.days[0]?.words ?? 0)) : 0;
  const plan = dayGoal(goal, total, today);
  const backed = useStore((s) => s.backed);
  // Startseite: den Stand merken, sobald eine Weile nichts getippt wurde
  const updated = focus ? find(focus, binder)?.updated : 0;
  useEffect(() => { const h = setTimeout(() => void (get().modal ? Promise.resolve() : noteShelf(today, plan)).catch(() => {}), 1500); return () => clearTimeout(h); }, [focus, updated, total, plan]);
  return (
    <div className="fuss" data-theme={useDeskTheme()}>
      <button onClick={() => set({ view: 'fortschritt' })} title={t('Ziele und Verlauf')} className="zeile zahl">{plan > 0 ? t('Heute {0} von {1} Wörtern', num(Math.max(0, today)), num(plan)) : t('Heute {0} Wörter', num(Math.max(0, today)))}{plan > 0 && <span className="balken"><i style={{ width: `${Math.max(0, Math.min(100, (today / plan) * 100))}%`, background: today >= plan ? 'var(--gruen)' : undefined }} /></span>}</button>
      {shown > 0 && shown < total && <span className="zahl" title={`${num(chars)} ${t('Zeichen')}`}>{list.length === 1 ? (imBuch ? t('Szene') : t('Notiz')) : t('Auswahl')}: {num(shown)} {t('Wörter')}{st && shown > 0 && imBuch ? `, ${seitenText(st, list.map((n) => n.id), chars)}` : ''}</span>}
      <button className="zahl" style={over ? { color: 'var(--rot)', fontWeight: 600 } : undefined} title={over ? t('Mehr als {0} Seiten druckt die gewählte Druckerei nicht. Unter „Veröffentlichen“ kannst du das Buch in Bände teilen.', num(lay.max)) : at !== null ? `${t('Diese Szene beginnt bei {0} % des Buchs', at)}. ${t('Klick zeigt, wie dick dein Buch wird.')}` : t('Klick zeigt, wie dick dein Buch wird.')} onClick={() => set({ modal: { name: 'umfang' } })}>{t('Buch')}: {num(total)}{goal.words ? ` / ${num(goal.words)}` : ''} {t('Wörter')}{pages > 0 ? `, ${pages === 1 ? t('1 Seite') : t('{0} Seiten', num(pages))}` : ''}</button>
      <SprintPill total={total} />
      {project().beispiel && tour == null && <button onClick={() => void openTour()}>{get().prefs.rundgang ? t('Rundgang fortsetzen') : t('Rundgang starten')}</button>}
      <span className="fuell" />
      {elsewhere && <b style={{ color: 'var(--rot)' }} title={t('Schließ das Projekt auf einem der beiden Geräte.')}>{t('Auch offen auf {0}', elsewhere)}</b>}
      {conflicts > 0 && <button style={{ color: 'var(--rot)' }} onClick={() => set({ modal: { name: 'konflikte' } })}>{t('Konfliktkopien: {0}', conflicts)}</button>}
      {cloud && <button style={{ color: 'var(--rot)' }} title={t('Das Projekt liegt in einem Cloud-Ordner. Öffne es immer nur auf einem Gerät.')} onClick={() => set({ modal: { name: 'einstellungen', data: { tab: 'sicherung' } } })}>{t('Liegt in {0}', cloud)}</button>}
      <UpdateNote />
      {role && <span title={t('Deine Rolle in diesem Projekt')}>{t(ROLES[role])}{person ? `: ${person}` : ''}</span>}
      {ro && <b style={{ color: 'var(--rot)' }}>{t('Nur lesbar')}</b>}
      <button className="zeile" style={{ gap: 7 }} title={backed > 0 ? t('Letzte Sicherung: {0}. Klick zeigt frühere Fassungen.', ago(backed)) : t('Frühere Fassungen')} onClick={() => set({ modal: { name: 'zurueckholen' } })}><span role="status">{saving > 0 ? t('Speichert …') : t('Gespeichert')}</span><span className="punkt" style={{ background: saving > 0 ? 'var(--p3)' : 'var(--gruen)', width: 8, height: 8 }} /></button>
    </div>
  );
}
export function App() {
  const s = useStore((x) => x);
  const { ready, path, view, inspector, zen, prefs } = s;
  const desk = useDeskTheme();
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      // Neu laden und Drucken des Fensters haben hier nichts zu suchen
      if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && ['r', 'p'].includes(e.key.toLowerCase()))) e.preventDefault();
      if (!get().modal && runKey(e)) { e.preventDefault(); return; }
      if (e.key === 'F1') { e.preventDefault(); set({ modal: { name: 'hilfe' } }); return; }
      if (!get().path) { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && !get().modal) { e.preventDefault(); set({ modal: { name: 'springen' } }); } return; }
      const c = e.ctrlKey || e.metaKey;
      const q = e.key.toLowerCase();
      const m = get().modal;
      if (e.altKey && !c && (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !m) go(e.key === 'ArrowLeft' ? -1 : 1);
      else if (e.key === 'F11') set({ zen: !get().zen });
      else if (e.key === 'Escape' && get().zen) set({ zen: false });
      else if (m) return;
      else if (c && e.altKey && q === 'k') addComment();
      else if (c && e.altKey && q === 'o') markOpen();
      else if (c && e.altKey && q === 'z') void undoStructure();
      else if (c && e.shiftKey && q === 's') void run(async () => { const f = get().focus; if (!f) return; await SceneDoc.all.get(f)?.flush(); await api('snap.create', { scene: f, name: t('Stand vom {0}', dt(Date.now())) }); toast(t('Stand gespeichert')); });
      else if (c && !e.altKey && !e.shiftKey && q === 's') void run(async () => { await flushAll(); toast(t('Alles wird laufend von selbst gespeichert.')); });
      else if (c && !e.altKey && (q === 'p' || q === 'k')) set({ modal: { name: 'springen' } });
      else if (c && !e.altKey && q === 'f') set({ modal: { name: 'suche' } });
      else if (c && !e.altKey && !e.shiftKey && q === 'h') set({ modal: { name: 'suche', data: { replace: true } } });
      else if (c && e.shiftKey && (e.key === '/' || e.key === '7')) set({ modal: { name: 'einstellungen', data: { tab: 'tasten' } } });
      else if (c && !e.altKey && !e.shiftKey && /^[0-9]$/.test(e.key)) set({ view: VIEWS[(+e.key + 9) % 10][0] });
      else return;
      e.preventDefault();
    };
    addEventListener('keydown', k);
    // Seitentasten der Maus
    const side = (e: MouseEvent) => { if ((e.button === 3 || e.button === 4) && get().path && !get().modal) { e.preventDefault(); go(e.button === 3 ? -1 : 1); } };
    addEventListener('mouseup', side);
    const min = setInterval(() => void tick(), 60_000);
    void run(() => api('bridge.resume'));
    const up = watchUpdates();
    const ton = listen(); const wecker = reminders((m) => toast(m), t);
    let taking = false;
    const br = setInterval(async () => {
      if (taking || !get().path || !get().prefs.bruecke) return;
      taking = true;
      try { const l = await api<{ url: string; html: string }[]>('bridge.take'); if (l.length) { const { storePage } = await import('./views/Research'); for (const x of l) await storePage({ ...x, full: get().prefs.webVoll !== false }, true); } } catch { /* beim nächsten Mal */ } finally { taking = false; }
    }, 2000);
    // Sind andere gerade dabei, wird öfter abgeglichen
    let last = 0;
    const sy = setInterval(() => { if (get().path && get().sync && Date.now() - last >= (get().present.length ? 2_000 : 45_000)) { last = Date.now(); void syncNow(); } }, 1_000);
    const bye = () => void run(flushAll);
    let closing = false;
    const finish = (skipBackup: boolean) => void run(async () => {
      if (closing) return;
      closing = true;
      document.body.inert = true;
      try {
        await flushAll();
        if (get().saving) throw new Error(t('Noch nicht gespeichert. Bitte erneut versuchen.'));
        try { await invokeApp('finish_close', { skipBackup }); }
        catch (error) { confirmBackupFailure(error, () => finish(true)); }
      } finally {
        document.body.inert = false;
        closing = false;
      }
    });
    const close = () => finish(false);
    addEventListener('suite-close', close);
    addEventListener('beforeunload', bye);
    addEventListener('blur', bye);
    return () => { removeEventListener('keydown', k); removeEventListener('mouseup', side); clearInterval(min); clearInterval(sy); clearInterval(br); up(); ton(); wecker(); removeEventListener('beforeunload', bye); removeEventListener('blur', bye); removeEventListener('suite-close', close); };
  }, []);
  useEffect(() => { if (inApp) void invokeApp('fullscreen', { on: !!path && zen }).catch(() => {}); }, [zen, path]);
  useEffect(rescan, [s.codex]);
  useEffect(() => { document.title = path ? `${project().title ?? ''} – Autoren-Suite` : 'Autoren-Suite'; }, [path, s.settings]);
  if (!ready) return null;
  const hidden: string[] = s.settings.project?.aus ?? prefs.aus ?? [];
  const tail = <><Dialogs /><MenuHost /><OpenStyle /><Rundgang /><Toasts /><HintHost /></>;
  if (!path) return <><Start />{tail}</>;
  const step = stepOf(view);
  lastIn[step.id] = view;
  const wide = view === 'ausgabe';
  const side = inspector && ['schreiben', 'karten', 'gliederung'].includes(view);
  return (
    <div className={`app${zen ? ' zen' : ''}`}>
      <header className="kopf" data-theme={desk}>
        <div>
          <IB title={t('Zur Startseite mit allen Büchern')} onClick={() => void closeProject()}><House size={18} /></IB>
          <button className="name" title={t('Projekt')} aria-label={`${t('Projekt')}: ${project().title ?? ''}`} aria-haspopup="menu" onClick={(e) => menuAt(e.currentTarget, [
            { label: t('Datei einlesen …'), run: () => set({ modal: { name: 'einlesen' } }) },
            { label: t('Word-Datei aus dem Lektorat …'), run: async () => { const { pick } = await import('./api'); const f = await pick({ mode: 'open', filters: [{ name: 'Word', extensions: ['docx'] }] }); if (f) set({ modal: { name: 'wordzurueck', data: { path: f } } }); } }, null,
            { label: t('Gliederung: rückgängig'), keys: 'Strg+Alt+Z', run: () => undoStructure() }, { label: t('Gliederung: wiederholen'), run: () => undoStructure(true) }, null,
            { label: t('Jetzt sichern'), run: async () => { if (await act('backup.now', {})) toast(t('Gesichert und geprüft')); } },
            { label: t('Stand des ganzen Projekts sichern'), run: async () => { if (await act('snap.create', { name: t('Stand vom {0}', dt(Date.now())) })) toast(t('Stand gespeichert')); } },
            { label: t('Frühere Fassungen …'), run: () => set({ modal: { name: 'zurueckholen' } }) }, null,
            { label: t('Handy verbinden …'), run: () => set({ modal: { name: 'handy' } }) }, { label: t('Buchreihe …'), run: () => set({ modal: { name: 'reihe' } }) }, { label: t('Hilfe'), keys: 'F1', run: () => set({ modal: { name: 'hilfe' } }) }, { label: t('Einstellungen …'), run: () => set({ modal: { name: 'einstellungen' } }) }, null,
            { label: t('Zur Startseite mit allen Büchern'), icon: <House size={15} />, run: closeProject },
          ])}><Logo size={24} /><span className="kurz">{project().title}</span><ChevronDown size={15} style={{ flex: 'none', color: 'var(--leise)' }} /></button>
          <IB title={t('Zurück (Alt+Links)')} disabled={!canGo(-1)} onClick={() => go(-1)}><ArrowLeft size={17} /></IB><IB title={t('Vor (Alt+Rechts)')} disabled={!canGo(1)} onClick={() => go(1)}><ArrowRight size={17} /></IB>
        </div>
        <nav className="reiter schritte" role="tablist" aria-label={t('Schritte')}>{STEPS.map((x) => ({ ...x, l: x.show.filter((v) => offered(v, hidden, s.role)) })).filter((x) => x.l.length || x.id === step.id).map((x) => <button key={x.id} role="tab" aria-selected={x.id === step.id} onClick={() => set({ view: lastIn[x.id] && x.l.includes(lastIn[x.id]) ? lastIn[x.id] : x.l[0] })}>{t(x.name)}</button>)}</nav>
        <div className="rechts">
          {s.present.length > 0 && <span className="dabei" role="status" aria-label={t('Gerade dabei')}>{s.present.map((p, i) => <button key={i} title={`${p.name || t('Unbekannt')}${p.role ? `, ${t(ROLES[p.role] ?? p.role)}` : ''}${find(p.scene) ? `: ${find(p.scene)!.title}` : ''}`} style={{ background: tone(p.name) }} onClick={() => { if (find(p.scene)) set({ view: 'schreiben', sel: [p.scene!], focus: p.scene }); }}>{initials(p.name)}</button>)}</span>}
          <button className="suchfeld" title={t('Suchen oder Befehl (Strg+K)')} onClick={() => set({ modal: { name: 'springen' } })}><SearchI size={16} style={{ flex: 'none' }} /><span className="fuell kurz">{t('Suchen oder Befehl')}</span><kbd>{t('Strg')} K</kbd></button>
          <IB title={t('Papier und Schrift')} on={s.modal?.name === 'papier'} onClick={() => (get().modal?.name === 'papier' ? set({ modal: null }) : openDesk())}><PaletteI size={17} /></IB>
          <IB title={t('Arbeitsplätze')} onClick={(e: any) => layouts(e.currentTarget)}><LayoutPanelLeft size={17} /></IB>
          <IB title={t('Einstellungen')} onClick={() => set({ modal: { name: 'einstellungen' } })}><SettingsI size={17} /></IB>
          <IB title={t('Seitenleiste')} on={!!inspector} onClick={() => set({ inspector: inspector ? null : 'karte' })}><PanelRight size={17} /></IB>
        </div>
      </header>
      {wide && guest(s.role) ? <div /> : <div style={{ display: 'flex', minHeight: 0 }}><aside className="seite" aria-label={wide ? t('Veröffentlichen') : t('Gliederung')} style={{ width: `var(--binder, ${prefs.binder ?? 270}px)` }}>{wide ? <PublishNav /> : <><Tools list={step.show.filter((v) => v === view || offered(v, hidden, s.role))} view={view} nummern={step.nummern} /><Binder /></>}</aside><Grip k="binder" side={1} /></div>}
      <main className="haupt-feld" data-ansicht={view === 'schreiben' ? 'schreiben' : view}>
        <Guard k={view}><Suspense fallback={<div className="leer">{t('Lade …')}</div>}>
          {view === 'schreiben' ? <Write /> : view === 'karten' ? <Cards /> : view === 'gliederung' ? <Outline /> : view === 'plot' ? <Plot /> : view === 'zeit' ? <Time /> : view === 'codex' ? <Codex /> : view === 'tafel' ? <Board /> : view === 'recherche' ? <Research /> : view === 'pruefen' ? <Check /> : view === 'fortschritt' ? <Progress /> : view === 'handlung' ? <Story /> : view === 'stilgang' || view === 'fehler' ? <Gang key={view} kind={view} /> : view === 'anhoeren' ? <Hear /> : view === 'augen' ? <Eyes /> : view === 'plan' ? <Plan /> : view === 'stil' ? <Stil /> : view === 'widerspruch' ? <Contra /> : view === 'vergleich' ? <Compare /> : <Publish />}
        </Suspense></Guard>
        {zen && <button className="ib" style={{ position: 'fixed', top: 10, right: 10, opacity: .5 }} title={t('Zurück (Esc)')} onClick={() => set({ zen: false })}><Maximize2 size={16} /></button>}
      </main>
      {side && !zen ? <div style={{ display: 'flex', minHeight: 0 }}><Grip k="inspektor" side={-1} /><aside className="seite inspektor" aria-label={t('Seitenleiste')} style={{ width: `var(--inspektor, ${prefs.inspektor ?? 300}px)` }}><Inspector /></aside></div> : <div />}
      <Foot />
      <Atoms />
      <CodexCard />
      {tail}
    </div>
  );
}
