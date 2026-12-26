import { BookPlus, CircleHelp, Compass, FolderOpen, HardDriveDownload, Languages, LibraryBig, Plus, RefreshCw, Settings } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, inApp, pick, showInFolder } from '../api';
import { dt, num, t } from '../i18n';
import { flushAll, get, opened, put, refresh, reloadScenes, run, toast, set, setPrefs, useStore } from '../store';
import { KINDS } from '../structures';
import { te } from '../meldungen';
import { models } from './Plot';
import { openDemo, openTour } from '../tour';
import { Check, closeModal, confirm, F, menu, Modal, Num, Sel, Weekdays } from '../ui/kit';
import { Logo } from '../ui/Logo';
import { GENRES } from '../genres';
import { seitenEtwa } from '../buchseiten';
import { useDeskTheme } from '../papier';
import { cloth, height, leather, type Book } from '../shelf';
import { dayGoal, iso, writingDays, type Goal } from '../ziele';
import { spellOn } from '../editor/spell';

export const openDir = (dir: string, how?: 'trotzdem' | 'lesen') => run(async () => {
  if (!how) {
    const k = await api('project.peek', { dir });
    if (k.away) throw new Error(t('Dieses Projekt liegt noch in der Cloud{0} und ist nicht vollständig auf diesem Rechner. Wähle im Dateimanager „Immer auf diesem Gerät behalten“ und warte, bis es geladen ist.', k.cloud ? ` (${k.cloud})` : ''));
    if (k.busy || k.left) return set({ modal: { name: 'besetzt', data: { dir, ...k } } });
  }
  try {
    const v = await api('project.open', { dir, view: how === 'lesen' });
    opened(v);
    if (v.conflicts) set({ modal: { name: 'konflikte' } });
  } catch (e: any) {
    // Beschädigte Datei: gleich die passenden Sicherungen anbieten
    const text = String(e?.message ?? e);
    if (!text.includes('ist beschädigt') && !text.includes('is damaged')) throw e;
    set({ modal: { name: 'beschaedigt', data: { dir, text, list: await api('backup.find', { dir }) } } });
  }
});
/** Das Projekt ist woanders offen oder wurde dort nicht geschlossen. */
export function Busy({ data }: { data: { dir: string; cloud?: string; busy?: { host: string; here: boolean; ts: number }; left?: { host: string; ts: number } } }) {
  const b = data.busy;
  const go = (how: 'trotzdem' | 'lesen') => { closeModal(); void openDir(data.dir, how); };
  return <Modal title={b ? t('Das Projekt ist gerade woanders geöffnet') : t('Auf dem anderen Rechner nicht geschlossen')} foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn" onClick={() => go('trotzdem')}>{b ? t('Trotzdem öffnen') : t('Öffnen')}</button><button className={b ? 'btn haupt' : 'btn'} onClick={() => go('lesen')}>{t('Nur lesen')}</button></>}>
    <div className="stapel"><p>{b ? b.here ? t('Ein anderes Fenster auf diesem Rechner arbeitet daran.') : t('„{0}“ hat das Projekt offen, zuletzt gemeldet {1}.', b.host, dt(b.ts)) : t('„{0}“ hat das Projekt zuletzt {1} benutzt und nicht geschlossen. Vielleicht sind dort Änderungen, die hier noch nicht angekommen sind.', data.left!.host, dt(data.left!.ts))}</p>
      <p>{b ? t('Schreiben beide gleichzeitig in derselben Datei, legt der Cloud-Dienst eine Konfliktkopie an. Schließ das Projekt besser zuerst dort.') : t('Warte, bis der Cloud-Dienst fertig abgeglichen hat, und öffne es dann.')}</p>
      <p className="klein leise">{t('Willst du auf zwei Geräten zugleich schreiben, richte unter „Einstellungen, Abgleich“ den Abgleich ein. Er führt die Texte zusammen.')}</p></div>
  </Modal>;
}
/** Konfliktkopien im Projektordner: zusammenführen, abtrennen oder weglegen. */
export function Conflicts() {
  const [l, setL] = useState<any[] | null>(null);
  const [busy, setBusy] = useState(false);
  const load = () => run(async () => { const x = await api<any[]>('conflict.list'); setL(x); if (!x.length) closeModal(); });
  useEffect(() => { void load(); }, []);
  const go = async (cmd: string, name: string, say: (r: any) => string) => { setBusy(true); await run(async () => { await flushAll(); const r = await api(`conflict.${cmd}`, { name }); await refresh(); reloadScenes(); toast(say(r)); await load(); }); setBusy(false); };
  return <Modal title={t('Es gibt Konfliktkopien dieses Projekts')} foot={<button className="btn" onClick={closeModal}>{t('Später entscheiden')}</button>}>
    <div className="stapel"><p>{t('Der Cloud-Dienst hat neben deinem Projekt eine zweite Fassung abgelegt, weil es auf zwei Geräten zugleich geändert wurde. Beim Zusammenführen bleiben die Änderungen beider Seiten erhalten. Vorher wird der jetzige Stand gesichert.')}</p>
      {!l ? <p className="leise">{t('Prüfe …')}</p> : l.map((x) => <div key={x.name} className="stapel" style={{ gap: 8, border: '1px solid var(--linie)', borderRadius: 6, padding: '10px 12px' }}><div><b>{x.name}</b><div className="klein leise">{x.ts ? dt(x.ts) : ''}{x.words != null ? `, ${num(x.words)} ${t('Wörter')}` : ''}{x.error ? ` ${te(x.error)}` : ''}</div></div>
        <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn haupt" disabled={busy || !x.same} onClick={() => go('merge', x.name, (r) => t('Zusammengeführt. Geänderte Szenen: {0}', r.length))}>{t('Zusammenführen')}</button><button className="btn" disabled={busy || !!x.error} onClick={() => go('split', x.name, (r) => t('Als eigenes Projekt gespeichert: {0}', String(r).split(/[\\/]/).pop()!))}>{t('Als eigenes Projekt')}</button><button className="btn" disabled={busy} onClick={() => go('aside', x.name, () => t('In den Ordner „konflikte“ gelegt'))}>{t('Weglegen')}</button></div></div>)}
    </div></Modal>;
}
const restore = (file: string, parent: string) => run(async () => { opened(await api('backup.restore', { file, parent })); closeModal(); });
export function Damaged({ data }: { data: { dir: string; text: string; list: any[] } }) {
  const parent = data.dir.replace(/[\\/][^\\/]*$/, '') || get().info.home;
  return (
    <Modal title={t('Das Projekt lässt sich nicht öffnen')} foot={<button className="btn" onClick={closeModal}>{t('Schließen')}</button>}>
      <div className="stapel">
        <p>{t('Die Projektdatei ist beschädigt, zum Beispiel durch einen Stromausfall oder einen Fehler auf dem Laufwerk. Öffne die neueste Sicherung. Sie kommt in einen eigenen Ordner daneben, der alte Ordner bleibt unverändert liegen.')}</p>
        {data.list.length ? <div className="liste" style={{ maxHeight: 300, overflow: 'auto' }}>{data.list.map((b) => <button key={b.path} onClick={() => restore(b.path, parent)}><span className="fuell kurz">{b.name}</span><span className="klein leise">{dt(b.ts)}</span></button>)}</div> : <p>{t('Auf diesem Rechner liegt keine Sicherung. Hast du eine woanders, wähle „Sicherung zurückholen“.')}</p>}
        <p className="klein leise">{te(data.text)}</p>
      </div>
    </Modal>
  );
}
export const chooseProject = async () => { const d = await pick({ mode: 'folder', title: t('Projektordner wählen') }); if (d) await openDir(d); };
export const restoreBackup = async () => {
  const f = await pick({ mode: 'open', title: t('Sicherung wählen'), filters: [{ name: 'ZIP', extensions: ['zip'] }] });
  if (f) await run(async () => opened(await api('backup.restore', { file: f, parent: get().prefs.ordner ?? get().info.home })));
};
/** Ein Buch im Regal: mit Titelbild oder als Leineneinband in fester Farbe. */
function Volume({ b }: { b: Book }) {
  const part = b.goal ? Math.min(1, (b.words ?? 0) / b.goal) : 0;
  const drop = async () => { await run(() => api('shelf.drop', { path: b.path })); set({ prefs: (await api('app.info')).prefs }); };
  return <button className="buch" title={b.path} onClick={() => openDir(b.path)} onContextMenu={(e) => menu(e, [{ label: t('Öffnen'), run: () => openDir(b.path) }, ...(inApp ? [{ label: t('Im Ordner zeigen'), run: () => void run(() => showInFolder(b.path)) }] : []), { label: t('Aus dem Regal nehmen'), run: () => confirm(t('Aus dem Regal nehmen?'), t('Die Dateien bleiben, wo sie sind. Über „Projekt öffnen“ kommt das Buch zurück.'), t('Herausnehmen'), () => void drop()) }])}>
    <span className={`deckel${b.cover ? ' bild' : leather(b.title) ? ' leder' : ''}`} style={{ height: height(b.title), background: b.cover ? undefined : cloth(b.title) }}>{b.cover ? <img src={b.cover} alt="" /> : <><span className="t">{b.title}</span><span className="a">{b.author}</span></>}</span>
    <span className="schild"><b className="kurz">{b.title}</b><span className="klein leise kurz">{b.words == null ? dt(b.ts) : b.goal ? `${num(b.words)} ${t('Wörter')}, ${Math.round(part * 100)} %` : `${num(b.words)} ${t('Wörter')}`}</span>{!!b.goal && <span className="balken"><i style={{ width: `${part * 100}%` }} /></span>}</span>
  </button>;
}
export function Start() {
  const recent: Book[] = useStore((s) => s.prefs.recent) ?? [];
  const lang = useStore((s) => s.prefs.lang) ?? 'de';
  const now = recent[0];
  // Der letzte Satz, davor einer als Anlauf, wenn beides zusammen kurz genug ist
  const all = now?.last?.text.split('\u2028') ?? [];
  const end = (x: string) => (x.length > 210 ? `… ${x.slice(-190).replace(/^\S*\s/, '')}` : x);
  const say = all.length > 1 && all.join('').length > 230 ? [end(all.at(-1)!)] : all.map(end);
  const day = now && iso(new Date(now.ts)) === iso(new Date());
  const left = day && now.plan ? Math.max(0, now.plan - (now.today ?? 0)) : 0;
  const news = () => set({ modal: { name: 'neu' } });
  const desk = useDeskTheme();
  return (
    <div className="start" data-theme={desk}>
      <header><Logo size={28} /><b>{t('Autoren-Suite')}</b><span className="fuell" />
        <button className="btn leicht" onClick={() => set({ modal: { name: 'hilfe' } })}><CircleHelp size={17} />{t('Hilfe')}</button>
        <button className="btn leicht" onClick={() => setPrefs({ lang: lang === 'de' ? 'en' : 'de' })}><Languages size={17} />{lang === 'de' ? 'English' : 'Deutsch'}</button>
        <button className="btn leicht" onClick={() => set({ modal: { name: 'einstellungen' } })}><Settings size={17} />{t('Einstellungen')}</button></header>
      <main>
        {now ? <section className="weiter">
          <p className="leise">{now.last ? t('Hier hast du zuletzt aufgehört, in „{0}“:', now.last.title || now.title) : t('Dein letztes Buch:')}</p>
          {say.length ? <blockquote lang={lang}>{say.length > 1 && <span>{say[0]} </span>}{say.at(-1)}<i aria-hidden /></blockquote> : <h1>{now.title}</h1>}
          <div className="zeile" style={{ gap: 20 }}><button className="btn haupt gross" autoFocus onClick={() => openDir(now.path)}>{t('Weiterschreiben')}</button><span className="leise">{left > 0 ? t('Noch {0} Wörter bis zu deinem Tagesziel', num(left)) : <>{now.title}, {dt(now.ts)}</>}</span></div>
        </section> : <section className="weiter"><h1>{t('Womit fängt dein Buch an?')}</h1><p style={{ maxWidth: '58ch', fontSize: 17 }}>{t('Schreib von der ersten Notiz bis zum gedruckten Buch in einem Programm. Alles bleibt auf deinem Rechner.')}</p>
          <div className="zeile" style={{ gap: 12, marginTop: 10, flexWrap: 'wrap' }}><button className="btn haupt gross" onClick={news}><BookPlus size={19} />{t('Neues Buch')}</button><button className="btn gross" onClick={openTour}><Compass size={19} />{t('Rundgang mit Beispielbuch')}</button></div></section>}
        <section className="regal" aria-label={t('Deine Bücher')}>
          <div className="buecher">
            {recent.map((b) => <Volume key={b.path} b={b} />)}
            {!recent.length && KINDS.map((k) => <button key={k.id} className="buch" onClick={() => set({ modal: { name: 'neu', data: { kind: k.id } } })}><span className="deckel leer-band" style={{ height: height(k.name) }}><span className="t">{t(k.name)}</span></span><span className="schild"><span className="klein leise">{t(k.hint)}</span></span></button>)}
            {!!recent.length && <button className="buch" onClick={news}><span className="deckel leer-band" style={{ height: 200 }}><Plus size={26} /><span className="t">{t('Neues Buch')}</span></span><span className="schild"><b>{t('Anfangen')}</b><span className="klein leise">{t('Leer, mit Vorlage oder aus Word')}</span></span></button>}
          </div>
        </section>
        <nav className="wege" aria-label={t('Mehr')}>
          <button className="btn leicht" onClick={chooseProject}><FolderOpen size={17} />{t('Projekt öffnen')}</button>
          {!!now && <button className="btn leicht" onClick={openTour}><Compass size={17} />{t('Rundgang mit Beispielbuch')}</button>}
          <button className="btn leicht" onClick={openDemo} title={t('Goethes „Wilhelm Meisters Lehrjahre“ als ganzes Projekt: zum Ausprobieren von Suche, Figuren, Satz und Ausgabe')}><LibraryBig size={17} />{t('Übungsbuch mit 600 Seiten')}</button>
          <button className="btn leicht" onClick={restoreBackup}><HardDriveDownload size={17} />{t('Sicherung zurückholen')}</button>
          <button className="btn leicht" onClick={() => set({ modal: { name: 'verbinden' } })}><RefreshCw size={17} />{t('Von anderem Gerät holen')}</button>
        </nav>
      </main>
    </div>
  );
}
/** Neues Buch in drei Fragen: Was wird es, wie heißt es, wie willst du arbeiten? */
export function NewProject({ data }: { data?: any }) {
  const [step, setStep] = useState(data?.kind ? 1 : 0);
  const [title, setTitle] = useState('');
  const [author, setAuthor] = useState(get().prefs.author ?? '');
  const [kind, setKind] = useState(data?.kind ?? 'roman');
  const [genre, setGenre] = useState('');
  const [lang, setLang] = useState<string>(get().prefs.neuSprache ?? 'de');
  const [parent, setParent] = useState<string>(get().prefs.ordner ?? get().info.home ?? '');
  const [model, setModel] = useState('');
  const [words, setWords] = useState(0);
  const [date, setDate] = useState('');
  const [free, setFree] = useState<number[]>([]);
  const [seed, setSeed] = useState(true);
  const p0 = get().prefs;
  const ask = p0.spell !== false && !p0.woerterbuch;
  const [spell, setSpell] = useState(true);
  const g = GENRES.find((x) => x.id === genre);
  const k = KINDS.find((x) => x.id === kind)!;
  const goal: Goal = { words, date, mode: 'frist', free };
  const per = words && date ? dayGoal(goal, 0, 0) || Math.ceil(words / Math.max(1, writingDays(goal)) / 10) * 10 : 0;
  const choose = (id: string, kd: string) => { const x = GENRES.find((y) => y.id === id); setGenre(id); setKind(kd); setModel(x?.model ?? ''); setWords(x ? Math.round((x.words[0] + x.words[1]) / 2000) * 1000 : 0); setStep(1); };
  const go = () => run(async () => {
    const v = await api('project.create', { title, author, archetype: kind, lang, parent, template: k.make() });
    await setPrefs({ author, ordner: parent });
    opened(v);
    const vor = { ...(p0.neuVerlag ? { publisher: p0.neuVerlag } : {}), ...(p0.neuAnschrift ? { contact: p0.neuAnschrift } : {}) };
    if (Object.keys(vor).length) await put('settings', 'project', vor);
    if (k.hide?.length) await put('settings', 'project', { aus: k.hide });
    if (model) { const { applyModel } = await import('./Plot'); await applyModel(model); }
    if (g?.stil) await put('settings', 'stil', { genre: g.stil });
    if (g && seed) for (const [kd, name, summary] of g.codex) await put('codex', '', { kind: kd, name: t(name), summary: t(summary), main: kd === 'figur' ? true : null, vorlage: true });
    if (words) await put('settings', 'ziele', date ? { words, date, mode: 'frist', free } : { words });
    closeModal();
    if (g) toast(t(g.tipps[0]));
    // Im Hintergrund, damit man sofort schreiben kann
    if (ask) { if (spell) void spellOn().then((ok) => ok && toast(t('Rechtschreibung ist eingeschaltet'))); else await setPrefs({ woerterbuchNein: true }); }
  });
  const steps = [t('Was wird es?'), t('Wie heißt es?'), t('Ziel und Arbeitsweise')];
  const ready = !!title.trim() && !!parent;
  return (
    <Modal wide title={t('Neues Buch')} foot={<>{step > 0 && <button className="btn leicht" onClick={() => setStep(step - 1)}>{t('Zurück')}</button>}<span className="fuell" /><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button>{step === 1 && <button className="btn" disabled={!ready} onClick={() => setStep(2)}>{t('Ziel festlegen')}</button>}{step > 0 && <button className="btn haupt" disabled={!ready} onClick={go}>{t('Buch anlegen')}</button>}</>}>
      <ol className="stufen">{steps.map((x, i) => <li key={i} aria-current={i === step ? 'step' : undefined} className={i < step ? 'fertig' : ''}><button disabled={i > step && (i === 2 ? !ready : false)} onClick={() => setStep(i)}><span className="nr">{i + 1}</span>{x}</button></li>)}</ol>
      {step === 0 && <div className="stapel" style={{ gap: 20 }}>
        <div className="wahl">{GENRES.map((x) => <button key={x.id} className={genre === x.id ? 'an' : ''} onClick={() => choose(x.id, x.kind)}><b>{t(x.name)}</b><span className="klein leise">{t(x.hint)}</span></button>)}</div>
        <div><h3 style={{ marginBottom: 8 }}>{t('Oder ohne Vorlage')}</h3><div className="wahl schmal">{KINDS.map((x) => <button key={x.id} onClick={() => choose('', x.id)}><b>{t(x.name)}</b><span className="klein leise">{t(x.hint)}</span></button>)}</div></div>
        <p className="leise">{t('Du hast schon einen Text? Leg das Buch an und wähle dann oben im Buchmenü „Datei einlesen“. Es liest Word, Scrivener, Papyrus, Markdown und vieles mehr.')}</p>
      </div>}
      {step === 1 && <form className="stapel" style={{ maxWidth: 620 }} onSubmit={(e) => { e.preventDefault(); if (ready) void go(); }}>
        <F l={t('Titel')} hint={t('Ein Arbeitstitel genügt, du kannst ihn jederzeit ändern.')}><input autoFocus value={title} onChange={(e) => setTitle(e.target.value)} style={{ font: '600 19px var(--buch)', minHeight: 44 }} /></F>
        <F l={t('Autorin oder Autor')}><input value={author} onChange={(e) => setAuthor(e.target.value)} /></F>
        <div className="zeile"><F l={t('Art')}><Sel v={kind} on={(v) => { setKind(v); setModel(''); setGenre(''); }} o={KINDS.map((x) => [x.id, t(x.name)])} /></F><F l={t('Sprache des Buchs')}><Sel v={lang} on={setLang} o={[['de', t('Deutsch')], ['de-AT', t('Deutsch (Österreich)')], ['de-CH', t('Deutsch (Schweiz)')], ['en', t('Englisch (USA)')], ['en-GB', t('Englisch (Großbritannien)')]]} /></F></div>
        <F l={t('Speichern in')}><div className="zeile"><input value={parent} onChange={(e) => setParent(e.target.value)} /><button type="button" className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Speichern in') }); if (d) setParent(d); }}>{t('Ändern')}</button></div></F>
        {ask && <div><Check l={t('Rechtschreibung beim Schreiben prüfen')} v={spell} on={setSpell} /><p className="klein leise">{t('Lädt einmal ein freies Wörterbuch (rund 5 MB). Danach läuft alles ohne Internet.')}</p></div>}
        <button hidden />
      </form>}
      {step === 2 && <div className="stapel" style={{ maxWidth: 620 }}>
        {g && <p className="leise">{t('{0}: üblich sind {1} bis {2} Wörter.', t(g.name), num(g.words[0]), num(g.words[1]))}</p>}
        <div className="zeile"><F l={t('Wie lang soll es werden? (Wörter)')}><Num v={words} leer={t('z. B. {0}', g ? g.words[0] : 80000)} min={0} step={1000} on={setWords} /></F><F l={t('Bis wann?')}><input type="date" value={date} onChange={(e) => setDate(e.target.value)} /></F></div>
        <fieldset className="feld" style={{ border: 0, padding: 0, margin: 0 }}><span className="etikett">{t('An diesen Tagen schreibst du nicht')}</span><Weekdays v={free} on={setFree} /></fieldset>
        {words > 0 && <p className="klein leise">{seitenEtwa(words)}</p>}
        {per > 0 && <p><b>{t('Das sind {0} Wörter an jedem Schreibtag.', num(per))}</b> {t('Schaffst du mal mehr oder weniger, rechnet das Programm neu.')}</p>}
        <F l={t('Plotmodell (freiwillig)')}><Sel v={model} on={setModel} o={[['', t('Keins')], ...models().map((m) => [m.id, t(m.name)] as [string, string])]} /></F>
        {!!g?.codex.length && <Check l={t('Leere Einträge mit Fragen anlegen: {0}', g.codex.map((x) => t(x[1])).join(', '))} v={seed} on={setSeed} />}
      </div>}
    </Modal>
  );
}
