import { BookMarked, BookOpen, Coffee, Download, FolderOpen, Keyboard, LifeBuoy, LibraryBig, Palette, PenLine, Search, ShieldCheck, SlidersHorizontal, SpellCheck, Tags, Target, Type, UsersRound, Archive } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, openExternal, pick, showInFolder } from '../api';
import { dt, groesse, komma, t, tempoWort } from '../i18n';
import { get, put, run, setPrefs, toast, useStore } from '../store';
import { SETTINGS } from '../commands';
import { rescan } from '../editor/layers';
import { regrammar } from '../editor/grammar';
import { QUOTES } from '../editor/typo';
import { click } from '../editor/klang';
import { allow, allowed, ensure, fail, loadLib, useLib } from '../laeden';
import { loadShelf, useShelf } from '../lernen';
import { MOODS, openDesk, wear } from '../papier';
import { VIEWS } from '../views';
import { Backup, BrowserLink, Goals, Lists, Move, Polish, SpellSettings, Sync, VoicePick } from './Dialogs';
import { openBooks } from './BookShop';
import { Mine, openFonts } from './FontShop';
import { Keys } from './Keys';
import { score } from './Palette';
import { Privacy } from './Privacy';
import { UpdateSettings } from './Update';
import { Check, confirm, Edit, F, Modal, Sel, Weekdays } from './kit';

const BOOK_LANGS = ['fr', 'es', 'it', 'pt', 'nl', 'da', 'sv', 'nb', 'fi', 'pl', 'cs', 'sk', 'hu', 'ro', 'hr', 'sl', 'tr', 'el', 'ru', 'uk', 'bg', 'ar', 'he'];
/** Vorlieben je Abschnitt: Sie lassen sich zurücksetzen, und ein Punkt zeigt, wo etwas geändert ist. */
const KEYS: Record<string, string[]> = {
  aussehen: ['theme', 'papier', 'papierStark', 'papierHell', 'tisch', 'tinte', 'lampe', 'stapel', 'font', 'size', 'leading', 'width'],
  schreiben: ['typo', 'indent', 'schreibmaschine', 'codexZeigen', 'klang', 'pause', 'schreibzeit'], hilfen: ['zoom', 'glas', 'abstand', 'ruhig', 'erklaeren'], tasten: ['kuerzel'],
  pruefung: ['grammatik', 'grammatikAus', 'lt_url', 'tempo', 'stimme'], neu: ['neuVerlag', 'neuAnschrift', 'neuSprache'], sicherung: ['backup', 'backup_minutes', 'backup_dir'], bibliothek: ['downloadsAus', 'downloads'],
};
const DEF: Record<string, unknown> = { theme: 'loeschblatt', papier: 'werk', papierStark: 100, papierHell: false, tisch: 'glas', tinte: 'schwarz', lampe: false, stapel: true, font: 'Literata', size: 18, leading: 1.6, width: 38, indent: true, schreibmaschine: false, codexZeigen: true, klang: '', pause: 0, zoom: 100, glas: true, abstand: 0, ruhig: false, erklaeren: true, grammatik: true, tempo: 1, backup: true, backup_minutes: 30, downloadsAus: false };
export const changed = (tab: string, p: Record<string, any>) => (KEYS[tab] ?? []).some((k) => { const v = p[k]; return v !== undefined && v !== null && v !== '' && v !== DEF[k] && !(typeof v === 'object' && !Object.keys(v).length); });
/** Frühere Namen der Abschnitte, auf die Hilfe und Suche noch zeigen. */
const OLD: Record<string, string> = { typo: 'schreiben', browser: 'daten', update: 'programm' };

export function Settings({ data }: { data?: any }) {
  const p = useStore((s) => s.prefs);
  const open = useStore((s) => !!s.path);
  const [tab, setTab_] = useState<string>(OLD[data?.tab] ?? data?.tab ?? (open ? 'buch' : 'aussehen'));
  const setTab = (k: string) => setTab_(OLD[k] ?? k);
  const pr = useStore((s) => s.settings.project) ?? {};
  // Offenes Buch: eigene Auswahl. Sonst die Vorgabe für alle Bücher
  const away: string[] = (open ? pr.aus : undefined) ?? p.aus ?? [];
  const hide = (l: string[]) => void (open ? put('settings', 'project', { aus: l }) : setPrefs({ aus: l }));
  const P = (k: string, l: string, area = false, ph = '') => <F l={l}><Edit area={area} rows={3} value={pr[k]} placeholder={ph} onSave={(v) => put('settings', 'project', { [k]: v })} /></F>;
  const ty = p.typo ?? {};
  const G: [string, [string, string, any][]][] = [
    ...(open ? [[t('Dieses Buch'), [['buch', t('Angaben zum Buch'), BookMarked], ['listen', t('Etiketten und Status'), Tags], ['ziele', t('Ziele'), Target], ['abgleich', t('Abgleich und Zusammenarbeit'), UsersRound]]] as [string, [string, string, any][]]] : []),
    [t('Schreiben'), [['aussehen', t('Aussehen'), Palette], ['schreiben', t('Beim Schreiben'), PenLine], ['pruefung', t('Rechtschreibung und Vorlesen'), SpellCheck], ['hilfen', t('Bedienhilfen'), LifeBuoy], ['tasten', t('Tastenkürzel'), Keyboard]]],
    [t('Deine Sammlung'), [['schriften', t('Schriften'), Type], ['bibliothek', t('Bücher zum Vergleichen'), LibraryBig]]],
    [t('Programm'), [['neu', t('Neue Bücher'), BookOpen], ['sicherung', t('Sicherung und Ablage'), Archive], ['daten', t('Internet und Datenschutz'), ShieldCheck], ['programm', t('Programm und Updates'), SlidersHorizontal]]],
  ];
  const T = G.flatMap((x) => x[1]);
  useEffect(() => { const f = (e: Event) => setTab((e as CustomEvent).detail); addEventListener('reiter', f); return () => removeEventListener('reiter', f); }, []);
  const [find, setFind] = useState('');
  const found = find.trim() ? SETTINGS.map(([l, k, a]) => ({ l, k: OLD[k] ?? k, v: score(find, t(l), a ? t(a) : '') })).filter((x) => x.v > 0 && T.some((y) => y[0] === x.k)).sort((a, b) => b.v - a.v).slice(0, 12) : null;
  const reset = KEYS[tab];
  const cur = T.find((x) => x[0] === tab);
  return <Modal wide title={t('Einstellungen')}><div className="einstellen">
    <nav aria-label={t('Abschnitte')}><label className="suche-feld"><Search size={15} aria-hidden /><input type="search" value={find} placeholder={t('Einstellung suchen')} aria-label={t('Einstellung suchen')} onChange={(e) => setFind(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && found?.[0]) { setTab(found[0].k); setFind(''); } }} /></label>
      {found ? <div className="liste">{found.length ? found.map((x) => <button key={x.l + x.k} onClick={() => { setTab(x.k); setFind(''); }}><span className="fuell">{t(x.l)}<span className="klein leise" style={{ display: 'block' }}>{T.find((y) => y[0] === x.k)?.[1]}</span></span></button>) : <p className="leise klein" style={{ padding: 8 }}>{t('Nichts gefunden.')}</p>}</div>
        : G.map(([g, l]) => <div key={g} className="gruppe"><h3>{g}</h3><div className="liste">{l.map(([k, n, I]) => <button key={k} className={tab === k ? 'an' : ''} aria-current={tab === k} onClick={(e) => { e.currentTarget.scrollIntoView({ block: 'nearest' }); setTab(k); }}><I size={16} aria-hidden /><span className="fuell">{n}</span>{changed(k, p) && <i className="geaendert" title={t('Hier hast du etwas geändert')} />}</button>)}</div></div>)}</nav>
    <div className="stapel seite-e" key={tab}><h2>{cur?.[1]}</h2>
      {tab === 'buch' && <>{P('title', t('Titel'))}{P('subtitle', t('Untertitel'))}{P('author', t('Autorin oder Autor'))}<div className="zeile">{P('publisher', t('Verlag'))}{P('isbn', 'ISBN', false, '978-…')}</div>{P('copyright', t('Impressum'), true)}{P('description', t('Beschreibung (Klappentext, E-Book)'), true)}{P('contact', t('Anschrift für Normseite und Exposé'), true)}<F l={t('Sprache des Buchs')}><Sel v={pr.lang ?? 'de'} on={(v) => put('settings', 'project', { lang: v })} o={bookLangs()} /></F>{!/^(de|en)/.test(pr.lang ?? 'de') && <p className="klein leise">{t('Für diese Sprache stimmen Silbentrennung, Anführungszeichen, Rechtschreibung und alle Ausgaben. Stil- und Grammatikprüfung gibt es für Deutsch und Englisch, sonst über LanguageTool.')}</p>}</>}
      {tab === 'listen' && <Lists />}
      {tab === 'ziele' && <Goals />}
      {tab === 'abgleich' && <Sync />}
      {tab === 'aussehen' && <>
        <Sample />
        <div className="feld"><span className="etikett">{t('Stimmungen')}</span><Moods /></div>
        <div className="feld"><span className="etikett">{t('Farben')}</span><div className="farben" role="radiogroup" aria-label={t('Farben')}>{([['loeschblatt', t('Hell')], ['grau', t('Grau')], ['sepia', t('Sepia')], ['nacht', t('Nacht')], ['kontrast', t('Hoher Kontrast')], ['system', t('Wie das Betriebssystem')]] as [string, string][]).map(([k, l]) => <button key={k} role="radio" aria-checked={(p.theme ?? 'loeschblatt') === k} onClick={() => setPrefs({ theme: k })}><span className="probe" data-theme={k === 'system' ? 'loeschblatt' : k}><i /><b /></span>{l}</button>)}</div></div>
        <F l={t('Schrift beim Schreiben')}><div className="zeile" style={{ flexWrap: 'wrap' }}><b style={{ font: `600 18px "${p.font ?? 'Literata'}", serif`, alignSelf: 'center' }}>{p.font ?? 'Literata'}</b><span className="fuell" /><button className="btn" onClick={openDesk}>{t('Papier und Schrift wählen …')}</button><button className="btn" onClick={() => openFonts()}>{t('Schriften holen …')}</button></div></F>
        <F l={`${t('Größe')}: ${p.size ?? 18} px`}><input type="range" min={13} max={32} value={p.size ?? 18} onChange={(e) => setPrefs({ size: +e.target.value })} /></F>
        <F l={`${t('Zeilenabstand')}: ${String(p.leading ?? 1.6).replace('.', komma())}`}><input type="range" min={1.2} max={2.4} step={0.05} value={p.leading ?? 1.6} onChange={(e) => setPrefs({ leading: +e.target.value })} /></F>
        <F l={`${t('Zeilenlänge')}: ${t('rund {0} Zeichen', Math.round((p.width ?? 38) * 1.9))}`}><input type="range" min={24} max={70} value={p.width ?? 38} onChange={(e) => setPrefs({ width: +e.target.value })} /></F>
        <F l={t('Sprache der Oberfläche')}><Sel v={p.lang ?? 'de'} on={(v) => setPrefs({ lang: v })} o={[['de', 'Deutsch'], ['en', 'English']]} /></F>
        <div className="stapel" style={{ gap: 6 }} role="group" aria-label={t('Sichtbare Ansichten')}><h3>{t('Sichtbare Ansichten')}</h3><div style={{ display: 'flex', flexWrap: 'wrap', gap: '4px 18px' }}>{VIEWS.filter(([k]) => k !== 'schreiben' && k !== 'ausgabe').map(([k, l]) => <Check key={k} l={t(l)} v={!away.includes(k)} on={(v) => hide(v ? away.filter((x: string) => x !== k) : [...away, k])} />)}</div><p className="klein leise">{open ? t('Gilt für dieses Buch. Die Art des Buchs hat eine Auswahl getroffen, du kannst alles zuschalten. Ausgeblendetes bleibt erhalten.') : t('Ausgeblendetes bleibt erhalten und lässt sich hier wieder einschalten.')}</p></div></>}
      {tab === 'schreiben' && <>
        <h3>{t('Die Seite')}</h3>
        <Check l={t('Absätze einrücken statt mit Abstand trennen')} v={p.indent !== false} on={(v) => setPrefs({ indent: v })} /><Check l={t('Schreibmaschine: die Zeile bleibt auf halber Höhe')} v={!!p.schreibmaschine} on={(v) => setPrefs({ schreibmaschine: v })} /><Check l={t('Namen aus dem Codex im Text unterstreichen')} v={p.codexZeigen !== false} on={async (v) => { await setPrefs({ codexZeigen: v }); rescan(); }} />
        <F l={t('Tippgeräusch')}><Sel v={p.klang ?? ''} on={(v) => { void setPrefs({ klang: v || null }); if (v) click(v, false); }} o={[['', t('Aus')], ['leise', t('Leise Tasten')], ['maschine', t('Alte Schreibmaschine')]]} /></F>
        <h3>{t('Zeichen automatisch setzen')}</h3>
        <Check l={t('Beim Tippen automatisch setzen')} v={ty.on !== false} on={(v) => setPrefs({ typo: { ...ty, on: v } })} />
        <F l={t('Anführungszeichen')}><Sel v={ty.quotes ?? ''} on={(v) => setPrefs({ typo: { ...ty, quotes: v || undefined } })} o={[['', t('Passend zur Buchsprache')], ...Object.entries(QUOTES).map(([k, q]) => [k, `${q[0]}${t('Beispiel')}${q[1]}  ${q[2]}${t('innen')}${q[3]}`] as [string, string])]} /></F>
        <Check l={t('-- wird Gedankenstrich –, --- wird —')} v={ty.dashes !== false} on={(v) => setPrefs({ typo: { ...ty, dashes: v } })} /><Check l={t('Drei getippte Punkte werden ein Auslassungszeichen')} v={ty.ellipsis !== false} on={(v) => setPrefs({ typo: { ...ty, ellipsis: v } })} /><Check l={t('Festes, schmales Leerzeichen in z. B. und vor Einheiten')} v={ty.nbsp !== false} on={(v) => setPrefs({ typo: { ...ty, nbsp: v } })} />
        <p className="klein leise">{t('Mit der Rücktaste direkt danach bekommst du das Getippte zurück.')}</p>
        {open && <Polish />}
        <h3>{t('Erinnerungen')}</h3>
        <F l={t('Bildschirmpause')}><Sel v={String(p.pause ?? 0)} on={(v) => setPrefs({ pause: +v || null })} o={[['0', t('Aus')], ...[25, 45, 60, 90].map((n) => [String(n), t('Nach {0} Minuten Schreiben', n)] as [string, string])]} /></F>
        <Check l={t('An die Schreibzeit erinnern')} v={!!p.schreibzeit?.an} on={(v) => setPrefs({ schreibzeit: { zeit: '19:00', tage: [], ...p.schreibzeit, an: v } })} />
        {p.schreibzeit?.an && <div className="zeile" style={{ flexWrap: 'wrap', alignItems: 'end' }}><F l={t('Uhrzeit')}><input type="time" value={p.schreibzeit.zeit ?? '19:00'} onChange={(e) => setPrefs({ schreibzeit: { ...p.schreibzeit, zeit: e.target.value } })} /></F><div className="feld"><span className="etikett">{t('Nicht an diesen Tagen')}</span><Weekdays v={p.schreibzeit.tage ?? []} on={(v) => setPrefs({ schreibzeit: { ...p.schreibzeit, tage: v } })} /></div></div>}
        <p className="klein leise">{t('Erinnerungen erscheinen im Programm, solange es offen ist.')}</p></>}
      {tab === 'pruefung' && <>
        <SpellSettings />
        <Check l={t('Grammatik und Kommas beim Schreiben prüfen')} v={p.grammatik !== false} on={async (v) => { await setPrefs({ grammatik: v }); regrammar(); }} />
        <p className="klein leise">{t('Für Deutsch und Englisch, ohne Internet. Blau unterstrichen, Rechtsklick zeigt Vorschläge.')}{(p.grammatikAus ?? []).length > 0 && <> <button className="btn leicht" onClick={async () => { await setPrefs({ grammatikAus: null }); regrammar(); }}>{t('{0} abgeschaltete Regeln wieder einschalten', p.grammatikAus.length)}</button></>}</p>
        <h3>{t('Vorlesen')}</h3>
        <VoicePick />
        <F l={`${t('Tempo')}: ${tempoWort(p.tempo)}`}><input type="range" min={0.5} max={2} step={0.1} value={p.tempo ?? 1} onChange={(e) => setPrefs({ tempo: +e.target.value })} /></F>
        {p.stimme === 'eigen' && <><F l={t('Programmdatei')} hint={t('Zum Beispiel piper.exe. Das Programm läuft auf deinem Rechner, der Text verlässt ihn nicht.')}><div className="zeile"><input readOnly value={p.stimme_programm ?? ''} /><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: t('Programmdatei') }); if (f) await setPrefs({ stimme_programm: f }); }}>{t('Wählen')}</button></div></F>
          <F l={t('Stimmdatei')} hint={t('Bei Piper die Datei mit der Endung .onnx.')}><div className="zeile"><input readOnly value={p.stimme_modell ?? ''} /><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: t('Stimmdatei') }); if (f) await setPrefs({ stimme_modell: f }); }}>{t('Wählen')}</button></div></F>
          <F l={t('Angaben beim Start')} hint={t('Nur ändern, wenn du ein anderes Programm benutzt. {modell}, {ziel}, {laenge} und {tempo} werden ersetzt. Der Text kommt über die Standardeingabe.')}><Edit value={p.stimme_angaben} placeholder="--model {modell} --output_file {ziel} --length_scale {laenge}" onSave={(v) => setPrefs({ stimme_angaben: v || null })} /></F></>}
        <details><summary>{t('Für Fortgeschrittene: LanguageTool und eigene Synonyme')}</summary><div className="stapel" style={{ paddingTop: 10 }}>
          <F l={t('LanguageTool-Adresse')} hint={t('Leer lassen, um LanguageTool nicht zu benutzen. Mit einem eigenen Server (http://localhost:8081) bleibt der Text auf deinem Rechner. Bei jeder anderen Adresse wird der geprüfte Text dorthin gesendet.')}><Edit value={p.lt_url} placeholder="http://localhost:8081" onSave={(v) => setPrefs({ lt_url: v || null })} /></F>
          <F l={t('Synonyme')} hint={t('Für Deutsch und Englisch schon dabei, du findest sie rechts in der Seitenleiste. Willst du den neuesten Stand für Deutsch, lade die Textversion von OpenThesaurus und wähle sie hier.')}><div className="zeile"><button className="btn" onClick={() => openExternal('https://www.openthesaurus.de/about/download')}>{t('Download-Seite öffnen')}</button><button className="btn" onClick={async () => { const f = await pick({ mode: 'open', title: t('Datei wählen'), filters: [{ name: 'Text', extensions: ['txt'] }] }); const r = f && (await run(() => api('thes.set', { path: f }))); if (r) toast(t('Synonyme sind eingerichtet')); }}>{t('Datei wählen')}</button></div></F></div></details></>}
      {tab === 'hilfen' && <>
        <p className="leise">{t('Damit du das Programm gut sehen und bedienen kannst.')}</p>
        <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn" onClick={() => setPrefs({ theme: 'kontrast', glas: false, papier: 'glatt', papierStark: 0, zoom: Math.max(120, p.zoom ?? 100), font: 'Atkinson Hyperlegible' })}>{t('Bei Sehschwäche: alles auf einmal einstellen')}</button><button className="btn" onClick={() => setPrefs({ font: 'OpenDyslexic', abstand: 5, leading: 1.9, indent: false, papierStark: 0 })}>{t('Bei Leseschwäche: alles auf einmal einstellen')}</button></div>
        <F l={`${t('Größe der Oberfläche')}: ${p.zoom ?? 100} %`}><input type="range" min={80} max={200} step={10} value={p.zoom ?? 100} onChange={(e) => setPrefs({ zoom: +e.target.value })} /></F>
        <F l={`${t('Abstand der Buchstaben')}: ${p.abstand ? `+${p.abstand} %` : t('normal')}`} hint={t('Mehr Abstand hilft vielen Menschen mit Leseschwäche. Dazu passt die Schrift OpenDyslexic oder Atkinson Hyperlegible.')}><input type="range" min={0} max={15} value={p.abstand ?? 0} onChange={(e) => setPrefs({ abstand: +e.target.value })} /></F>
        <Check l={t('Durchscheinende Flächen')} v={p.glas !== false} on={(v) => setPrefs({ glas: v })} />
        <Check l={t('Bewegungen abschalten')} v={!!p.ruhig} on={(v) => setPrefs({ ruhig: v })} />
        <Check l={t('Erklärungen beim Überfahren zeigen')} v={p.erklaeren !== false} on={(v) => setPrefs({ erklaeren: v })} /></>}
      {tab === 'tasten' && <Keys />}
      {tab === 'schriften' && <FontsPage open={open} />}
      {tab === 'bibliothek' && <BooksPage />}
      {tab === 'neu' && <><p className="leise">{t('Das steht schon drin, wenn du ein neues Buch anlegst. Bestehende Bücher ändern sich nicht.')}</p>
        <F l={t('Autorin oder Autor')}><Edit value={p.author} onSave={(v) => setPrefs({ author: v || null })} /></F><F l={t('Verlag')}><Edit value={p.neuVerlag} onSave={(v) => setPrefs({ neuVerlag: v || null })} /></F><F l={t('Anschrift für Normseite und Exposé')}><Edit area rows={3} value={p.neuAnschrift} onSave={(v) => setPrefs({ neuAnschrift: v || null })} /></F>
        <F l={t('Sprache')}><Sel v={p.neuSprache ?? 'de'} on={(v) => setPrefs({ neuSprache: v })} o={bookLangs()} /></F>
        <F l={t('Ordner für deine Bücher')}><div className="zeile"><input readOnly value={p.ordner ?? get().info.home ?? ''} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Ordner für deine Bücher') }); if (d) await setPrefs({ ordner: d }); }}>{t('Ändern')}</button></div></F></>}
      {tab === 'sicherung' && <><Backup open={open} />{open && <Move />}<Storage /></>}
      {tab === 'daten' && <><Privacy /><Contacts /><h3>{t('Browser-Erweiterung')}</h3><BrowserLink /></>}
      {tab === 'programm' && <><UpdateSettings /><Transfer />
        <h3>{t('Autoren-Suite unterstützen')}</h3>
        <p className="klein">{t('Die Autoren-Suite bleibt kostenlos. Wenn du möchtest, kannst du mir über PayPal einen Kaffee spendieren.')}</p>
        <div className="zeile"><button type="button" className="btn" title={t('Öffnet PayPal im Browser')} onClick={() => void run(() => openExternal('https://www.paypal.me/BenjaminHassenpflug'))}><Coffee size={16} aria-hidden="true" />{t('Einen Kaffee spendieren')}</button></div>
        <details style={{ marginTop: 10 }}>
          <summary style={{ cursor: 'pointer' }}>{t('Mit dem Handy scannen')}</summary>
          <img src="./paypal-qr.png" width={280} style={{ maxWidth: '100%', display: 'block', marginTop: 8, background: '#111', borderRadius: 16, paddingBottom: 12 }} alt={t('PayPal-QR-Code für Benjamin Hassenpflug')} />
        </details>
      </>}
      {reset && changed(tab, p) && <button className="btn leicht" style={{ justifySelf: 'start', marginTop: 10 }} onClick={() => confirm(t('Auf Standard zurücksetzen?'), t('Nur dieser Abschnitt der Einstellungen. Deine Bücher ändern sich nicht.'), t('Zurücksetzen'), () => void setPrefs(Object.fromEntries(reset.map((k) => [k, null]))))}>{t('Diesen Abschnitt auf Standard zurücksetzen')}</button>}
    </div></div></Modal>;
}
const bookLangs = (): [string, string][] => [['de', t('Deutsch')], ['de-AT', t('Deutsch (Österreich)')], ['de-CH', t('Deutsch (Schweiz)')], ['en', t('Englisch (USA)')], ['en-GB', t('Englisch (Großbritannien)')], ...BOOK_LANGS.map((l) => [l, new Intl.DisplayNames([get().prefs.lang ?? 'de'], { type: 'language' }).of(l) ?? l] as [string, string])];
/** Ein Stück Seite, das jede Änderung sofort zeigt. */
function Sample() {
  const p = useStore((s) => s.prefs);
  return <div className="vorschau-blatt" aria-label={t('Vorschau')} role="img"><p style={{ fontSize: p.size ?? 18, lineHeight: p.leading ?? 1.6, letterSpacing: `${(p.abstand ?? 0) / 100}em` }}>{t('Der Regen hatte aufgehört, als Greta die Brücke erreichte. „Wer ist da?“, rief sie. Niemand antwortete, nur das Wasser.')}</p></div>;
}
/** Fertige und eigene Stimmungen. Die eigenen speichern Farben, Papier, Unterlage, Licht, Tinte und Schrift. */
export const MOOD_KEYS = ['theme', 'papier', 'papierStark', 'papierHell', 'tisch', 'tinte', 'lampe', 'font', 'size', 'leading'];
export function Moods() {
  const own = (useStore((s) => s.prefs.stimmungen) ?? []) as { name: string; p: Record<string, unknown> }[];
  const [name, setName] = useState<string | null>(null);
  const save = () => { const n = name?.trim(); if (!n) return; const p = get().prefs; void setPrefs({ stimmungen: [...own.filter((x) => x.name !== n), { name: n, p: Object.fromEntries(MOOD_KEYS.map((k) => [k, p[k] ?? DEF[k] ?? null])) }] }); setName(null); toast(t('Stimmung gespeichert: {0}', n)); };
  return <div className="chips">{MOODS.map((m) => <button key={m.id} className="chip" onClick={() => wear(m.id)}>{t(m.name)}</button>)}{own.map((m) => <span key={m.name} className="chip eigen"><button onClick={() => { void ensure(String(m.p.font)).catch(() => {}); void setPrefs(m.p); }}>{m.name}</button><button aria-label={t('Stimmung löschen: {0}', m.name)} title={t('Stimmung löschen: {0}', m.name)} onClick={() => void setPrefs({ stimmungen: own.filter((x) => x !== m) })}>×</button></span>)}
    {name === null ? <button className="btn leicht" onClick={() => setName('')}>{t('Jetzige Stimmung speichern …')}</button> : <span className="zeile"><input autoFocus value={name} maxLength={30} placeholder={t('Name')} aria-label={t('Name der Stimmung')} style={{ width: 170 }} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') save(); if (e.key === 'Escape') { e.stopPropagation(); setName(null); } }} /><button className="btn haupt" disabled={!name.trim()} onClick={save}>{t('Speichern')}</button></span>}</div>;
}
function FontsPage({ open }: { open: boolean }) {
  const mine = useLib();
  useEffect(() => { void loadLib().catch(fail); }, []);
  return <><p className="leise">{t('21 Schriften sind immer dabei. Hier siehst du, was du dazugeholt hast.')}</p>{Object.keys(mine).length > 0 && <div><button className="btn haupt" onClick={() => openFonts()}><Download size={15} />{t('Schriften holen …')}</button></div>}<Mine text={t('Der Regen hatte aufgehört, als Greta die Brücke erreichte.')} open={open} more={() => openFonts()} /></>;
}
function BooksPage() {
  const shelf = useShelf();
  const p = useStore((s) => s.prefs);
  const [dir, setDir] = useState('');
  const n = Object.keys(shelf).length;
  useEffect(() => { void loadShelf().catch(fail); void api('netz.ordner').then((d) => setDir(d ?? '')).catch(() => {}); }, [p.downloads]);
  return <><p>{n ? (n === 1 ? t('Ein Buch steht in deinem Regal.') : t('{0} Bücher stehen in deinem Regal.', n)) : t('Dein Regal ist noch leer.')} {t('Es gehört zu diesem Rechner und wird nie abgeglichen oder verschickt.')}</p><div className="zeile"><button className="btn haupt" onClick={() => openBooks({ tab: 'regal' })}>{t('Regal öffnen')}</button><button className="btn" onClick={() => openBooks()}>{t('Bücher holen')}</button></div>
    <h3>{t('Download-Ordner')}</h3><Check l={t('Neue Schriften und E-Books im Download-Ordner erkennen')} v={!p.downloadsAus} on={(v) => setPrefs({ downloadsAus: v ? null : true })} /><p className="klein leise">{t('Nur, solange das Fenster zum Holen offen ist. Übernommen wird erst, wenn du zustimmst.')}</p>
    <F l={t('Ordner')}><div className="zeile"><input readOnly value={dir} placeholder={t('Nicht gefunden')} /><button className="btn" onClick={async () => { const d = await pick({ mode: 'folder', title: t('Download-Ordner') }); if (d) await setPrefs({ downloads: d }); }}>{t('Ändern')}</button></div></F></>;
}
function Storage() {
  const [s, setS] = useState<{ ort: string; schriften: number; buecher: number } | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => { void api('einstellungen.lager').then(setS).catch(fail); }, []);
  if (!s) return null;
  return <section className="stapel" style={{ gap: 6 }}><h3>{t('Ablage für geholte Schriften und Bücher')}</h3><span className="klein leise" style={{ overflowWrap: 'anywhere' }}>{s.ort}</span><span className="klein">{t('Schriften {0}, Bücher {1}', groesse(s.schriften), groesse(s.buecher))}</span><div className="zeile"><button className="btn" disabled={busy} onClick={async () => { const d = await pick({ mode: 'folder', title: t('Ablage für geholte Schriften und Bücher') }); if (!d) return; setBusy(true); const r = await run(() => api('einstellungen.umziehen', { dir: d })); if (r) { setS(r); await setPrefs({ lager: r.ort }); toast(t('Umgezogen')); } setBusy(false); }}><FolderOpen size={15} />{busy ? t('Kopiere …') : t('An einen anderen Ort legen …')}</button><button className="btn leicht" onClick={() => void showInFolder(s.ort)}>{t('Im Ordner zeigen')}</button></div></section>;
}
/** Mit wem hat das Programm wirklich gesprochen? */
function Contacts() {
  const p = useStore((s) => s.prefs);
  const [l, setL] = useState<Record<string, { n: number; ts: number; zweck: string }>>({});
  const load = () => void api('netz.liste').then(setL).catch(() => {});
  useEffect(load, []);
  const e = Object.entries(l).sort((a, b) => b[1].ts - a[1].ts);
  return <section className="stapel" style={{ gap: 8 }}><h3>{t('Schriften und Bücher holen')}</h3><Check l={t('Schriften aus dem Internet holen dürfen')} v={allowed('schriften')} on={(v) => void allow('schriften', v)} /><Check l={t('Bücher aus dem Internet holen dürfen')} v={allowed('buecher')} on={(v) => void allow('buecher', v)} />
    {e.length > 0 && <><p className="klein leise">{t('Mit diesen Rechnern hat das Programm dafür gesprochen:')}</p><table className="tabelle"><thead><tr><th>{t('Rechner')}</th><th>{t('Wofür')}</th><th>{t('Zuletzt')}</th><th>{t('Anzahl')}</th></tr></thead><tbody>{e.map(([h, x]) => <tr key={h}><td>{h}</td><td>{t(x.zweck)}</td><td>{dt(x.ts)}</td><td>{x.n}</td></tr>)}</tbody></table><div><button className="btn leicht" onClick={() => void api('netz.leeren').then(load)}>{t('Liste leeren')}</button></div></>}{!!p && <span hidden />}</section>;
}
/** Alles Persönliche in einer Datei auf den nächsten Rechner mitnehmen. */
function Transfer() {
  const [miss, setMiss] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const save = async () => { const f = await pick({ mode: 'save', title: t('Einstellungen mitnehmen'), name: t('Autoren-Suite Einstellungen.json'), filters: [{ name: t('Einstellungen'), extensions: ['json'] }] }); if (f && (await run(() => api('einstellungen.mitnehmen', { path: f })))) toast(t('Gespeichert: {0}', f.split(/[\\/]/).pop()!)); };
  const load = async () => { const f = await pick({ mode: 'open', title: t('Einstellungen holen'), filters: [{ name: t('Einstellungen'), extensions: ['json'] }] }); if (!f) return; const r = await run(() => api('einstellungen.holen', { path: f })); if (r) { await setPrefs(r.prefs); setMiss(r.fehlt); toast(t('Deine Einstellungen sind da.')); } };
  const fonts = async () => { if (!allowed('schriften')) await allow('schriften'); setBusy(true); for (const id of miss) await api('schriften.holen', { id }).catch(fail); await loadLib(); setMiss([]); setBusy(false); if (get().prefs.font) await ensure(get().prefs.font).catch(() => {}); };
  return <section className="stapel" style={{ gap: 8 }}><h3>{t('Auf einen anderen Rechner mitnehmen')}</h3><p className="klein leise">{t('Aussehen, eigene Stimmungen, Tastenkürzel, eigene Wörter und die Liste deiner Schriften in einer Datei. Deine Bücher sind nicht dabei, dafür gibt es Sicherung und Abgleich.')}</p><div className="zeile"><button className="btn" onClick={() => void save()}>{t('In Datei speichern …')}</button><button className="btn" onClick={() => void load()}>{t('Aus Datei holen …')}</button></div>
    {miss.length > 0 && <div className="zeile"><span className="fuell">{miss.length === 1 ? t('Eine deiner Schriften fehlt hier noch.') : t('{0} deiner Schriften fehlen hier noch.', miss.length)}</span><button className="btn haupt" disabled={busy} onClick={() => void fonts()}>{busy ? t('Moment …') : t('Aus dem Internet holen')}</button></div>}</section>;
}
