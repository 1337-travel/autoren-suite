import { AudioLines, BookOpen, Boxes, Coins, FileType2, Files, Glasses, Image, Library, Quote, Receipt, Send, Signpost, TabletSmartphone } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { api, pick, showInFolder } from '../api';
import { num, t } from '../i18n';
import { find, flushAll, guest, manuscript, project, run, set, sumWords, toast, useStore } from '../store';
import { Check, Head } from '../ui/kit';

/** Seiten des Schritts „Veröffentlichen“, gruppiert nach dem, was daraus wird. */
export const PAGES: [string, [string, string, any][]][] = [
  ['', [['ueberblick', 'Überblick', Signpost]]],
  ['Gedruckt', [['druck', 'Gedrucktes Buch', BookOpen], ['umschlag', 'Umschlag', Image]]],
  ['Zum Lesen und Hören', [['ebook', 'E-Book', TabletSmartphone], ['hoeren', 'Zum Anhören', AudioLines]]],
  ['Weitergeben', [['word', 'Word und Normseite', FileType2], ['leser', 'Testleser', Glasses], ['text', 'Andere Formate', Files]]],
  ['Verkaufen', [['klappentext', 'Klappentext', Quote], ['preis', 'Preis und Gewinn', Coins], ['meta', 'Metadaten', Receipt], ['mehr', 'Weitere Bücher', Library], ['katalog', 'Alle Bände ausgeben', Boxes]]],
];
export const show = (seite: string) => set({ view: 'ausgabe', seite });
export function PublishNav() {
  const cur = useStore((s) => s.seite);
  const role = useStore((s) => s.role);
  if (guest(role)) return null;
  return <nav className="werkzeuge" role="tablist" aria-orientation="vertical" aria-label={t('Veröffentlichen')} style={{ borderBottom: 0, overflow: 'auto', flex: 1, alignContent: 'start' }}>{PAGES.map(([g, l]) => <div key={g} role="presentation" style={{ display: 'grid', gap: 1 }}>{g && <div className="gruppe" role="presentation">{t(g)}</div>}{l.map(([k, n, I]) => <button key={k} role="tab" aria-selected={cur === k} onClick={() => set({ seite: k })}><I size={17} aria-hidden />{t(n)}</button>)}</div>)}</nav>;
}
type Step = [ok: boolean, text: string, seite: string | (() => void), must?: boolean];
function Way({ icon: I, title, text, steps, main, run: go }: { icon: any; title: string; text: string; steps: Step[]; main: string; run: () => void }) {
  const open = steps.filter((s) => !s[0]).length;
  return <section className="weg"><I size={26} aria-hidden style={{ color: 'var(--tinte)' }} /><h2>{title}</h2><p className="leise">{text}</p>
    <ul>{steps.map(([ok, l, s]) => <li key={l}><span className="marke" role="img" data-ok={ok} aria-label={ok ? t('erledigt') : t('offen')}>{ok ? '✓' : ''}</span><button onClick={typeof s === 'string' ? () => show(s) : s}>{l}</button></li>)}</ul>
    <button className={`btn ${open ? '' : 'haupt'}`} style={{ marginTop: 'auto' }} onClick={go}>{main}</button></section>;
}
/** „Was soll aus deinem Buch werden?“: drei Wege mit dem, was noch fehlt. */
export function Ways() {
  const s = useStore((x) => x.settings);
  const binder = useStore((x) => x.binder);
  const comments = useStore((x) => x.comments);
  const p = project();
  const e = s.ebook ?? {};
  const l = s.layout ?? {};
  const m = useMemo(() => manuscript(binder), [binder]);
  const words = m ? sumWords(m) : 0;
  const open = Object.values(comments).filter((c: any) => !c.parent && !c.resolved && (!c.scene || find(c.scene))).length;
  const [ch, setCh] = useState(0);
  useEffect(() => { void run(async () => { await flushAll(); const r = await api<Record<string, number>>('scene.changes'); setCh(Object.values(r).reduce((a, b) => a + b, 0)); }); }, []);
  const book = () => set({ modal: { name: 'einstellungen', data: { tab: 'buch' } } });
  const u = s.umschlag ?? {};
  const basis: Step[] = [[!!p.title && !!p.author, t('Titel und Name'), book], [!!p.copyright, t('Impressum'), book], [words > 0 && !open && !ch, open || ch ? t('{0} Kommentare und Vorschläge sind offen', open + ch) : t('Keine offenen Kommentare'), () => set({ view: 'augen' })]];
  return (
    <div className="ansicht stapel" style={{ gap: 24 }}>
      <div><h1>{t('Was soll aus deinem Buch werden?')}</h1><p className="leise" style={{ marginTop: 6 }}>{num(words)} {t('Wörter')}. {t('Du kannst alle drei Wege gehen, der Text ist für alle derselbe.')}</p></div>
      <div className="wege3">
        <Way icon={BookOpen} title={t('Ein gedrucktes Buch')} text={t('Als Taschenbuch oder Hardcover, bei Amazon, BoD, epubli oder deiner Druckerei.')} main={t('Buch gestalten')} run={() => show('druck')} steps={[...basis, [!!l.vorlage || Object.keys(l.eigene ?? {}).length > 0, l.vorlage || Object.keys(l.eigene ?? {}).length > 0 ? t('Gestaltet: {0} Seiten', num(l.seiten ?? 0)) : t('Gestaltung wählen'), 'druck'], [Object.keys(u).length > 0, t('Umschlag'), 'umschlag'], [!!p.isbn, t('ISBN, wenn es in den Buchhandel soll'), book]]} />
        <Way icon={TabletSmartphone} title={t('Ein E-Book')} text={t('Eine Datei für Kindle, tolino, Apple und Kobo, geprüft und barrierefrei.')} main={t('E-Book ansehen')} run={() => show('ebook')} steps={[...basis, [!!e.cover, t('Titelbild'), 'ebook'], [!!p.description, t('Beschreibung für die Händler'), book]]} />
        <Way icon={AudioLines} title={t('Etwas zum Hören')} text={t('Kapitel als MP3, vorgelesen von einer Stimme auf deinem Rechner. Für dich und deine Testleser.')} main={t('Stimme wählen')} run={() => show('hoeren')} steps={[[words > 0, t('Text'), () => set({ view: 'schreiben' })], basis[2]]} />
      </div>
      <div className="stapel" style={{ gap: 10 }}><h3>{t('Oder erst einmal jemandem geben')}</h3><div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn" onClick={() => show('word')}><FileType2 size={16} />{t('Manuskript für Verlag oder Lektorat')}</button><button className="btn" onClick={() => show('leser')}><Glasses size={16} />{t('Datei für Testleser')}</button><button className="btn" onClick={() => show('meta')}><Send size={16} />{t('Angaben für den Buchhandel')}</button></div></div>
    </div>
  );
}
const KIND: [string, string][] = [['epub', 'E-Book für alle Händler'], ['kindle', 'E-Book für Amazon'], ['tolino', 'E-Book für tolino'], ['apple', 'E-Book für Apple Books'], ['kobo', 'E-Book für Kobo'], ['pdf', 'Druck-PDF'], ['lesen', 'PDF zum Lesen'], ['docx', 'Word, Normseite'], ['md', 'Markdown']];
/** Alle Bände einer Reihe nacheinander ausgeben, jeder mit seinen eigenen Einstellungen. */
export function Catalogue() {
  const [l, setL] = useState<any[] | null>(null);
  const [on, setOn] = useState<string[]>([]);
  const [kinds, setKinds] = useState<string[]>(['epub']);
  const [log, setLog] = useState<{ name: string; ok: boolean | null; text: string }[]>([]);
  const [busy, setBusy] = useState(false);
  const recent = useStore((s) => s.prefs.recent) ?? [];
  const path = useStore((s) => s.path);
  useEffect(() => { void run(async () => { const s = (await api<any[]>('series.list')).filter((x) => !x.error); setL(s); setOn(s.map((x) => x.path)); }); }, []);
  const extra = (recent as any[]).filter((r) => r.path !== path && !(l ?? []).some((x) => x.path === r.path));
  const all = [...(l ?? []), ...extra];
  const go = () => run(async () => {
    const to = await pick({ mode: 'folder', title: t('Ordner für alle Dateien') });
    if (!to) return;
    setBusy(true);
    setLog([]);
    await flushAll();
    let bad = 0;
    for (const b of all.filter((x) => on.includes(x.path))) for (const k of KIND.filter((x) => kinds.includes(x[0]))) {
      const name = `${b.title}: ${t(k[1])}`;
      setLog((o) => [...o, { name, ok: null, text: t('Läuft …') }]);
      const r = await api('katalog.one', { dir: b.path, kind: k[0], to }).then((x) => ({ ok: !x.errors, text: x.errors ? t('Gespeichert, aber die Prüfung nennt {0} Punkte. Öffne das Buch und sieh dort nach.', x.errors) : t('Gespeichert') }), (e: Error) => ({ ok: false, text: e.message }));
      if (!r.ok) bad++;
      setLog((o) => [...o.slice(0, -1), { name, ...r }]);
    }
    setBusy(false);
    toast(bad ? t('Fertig. {0} Dateien brauchen noch deine Aufmerksamkeit.', bad) : t('Alles ausgegeben'), bad ? 'fehler' : 'ok', { label: t('Im Ordner zeigen'), run: () => void showInFolder(to) });
  });
  const more = () => run(async () => { const r = await api('katalog.more'); toast(r.open.length ? t('In {0} Bände übernommen. Gerade geöffnet und deshalb ausgelassen: {1}', r.written, r.open.join(', ')) : t('In {0} Bände übernommen', r.written)); });
  const T = (v: string[], k: string, f: (x: string[]) => void) => (x: boolean) => f(x ? [...v, k] : v.filter((y) => y !== k));
  if (!l) return <div className="leer">{t('Lade …')}</div>;
  return <div className="ansicht stapel" style={{ gap: 20 }}><Head h={t('Alle Bände ausgeben')} p={t('Neue Fassung, neues Nachwort oder ein Fehler im Impressum: Hier gibst du mehrere Bücher auf einmal neu aus. Jedes behält seine eigene Gestaltung und wird dabei nur gelesen.')} />
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 30, maxWidth: 900 }}>
      <div className="stapel" style={{ gap: 2 }}><h3>{l.length > 1 ? t('Bände dieser Reihe') : t('Bücher')}</h3>{l.map((x) => <Check key={x.path} l={x.title} v={on.includes(x.path)} on={T(on, x.path, setOn)} />)}{extra.length > 0 && <><div className="gruppe" style={{ paddingLeft: 0 }}>{t('Andere Bücher')}</div>{extra.map((x) => <Check key={x.path} l={x.title} v={on.includes(x.path)} on={T(on, x.path, setOn)} />)}</>}</div>
      <div className="stapel" style={{ gap: 2 }}><h3>{t('Formate')}</h3>{KIND.map(([k, n]) => <Check key={k} l={t(n)} v={kinds.includes(k)} on={T(kinds, k, setKinds)} />)}</div></div>
    <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn haupt" disabled={busy || !on.length || !kinds.length} onClick={() => void go()}>{busy ? t('Läuft …') : (() => { const n = all.filter((x) => on.includes(x.path)).length * kinds.length; return n === 1 ? t('1 Datei ausgeben') : t('{0} Dateien ausgeben', n); })()}</button>{l.length > 1 && <button className="btn" disabled={busy} onClick={() => void more()}>{t('„Weitere Bücher“ in alle Bände übernehmen')}</button>}</div>
    {log.length > 0 && <div className="liste" role="log" style={{ maxWidth: 900 }}>{log.map((x) => <div key={x.name} className="eintrag" style={{ cursor: 'default' }}><b style={{ width: 16, color: x.ok ? 'var(--gruen)' : x.ok === null ? 'var(--leise)' : 'var(--rot)' }}>{x.ok ? '✓' : x.ok === null ? '…' : '!'}</b><span className="fuell">{x.name}</span><span className="klein leise">{x.text}</span></div>)}</div>}
  </div>;
}
