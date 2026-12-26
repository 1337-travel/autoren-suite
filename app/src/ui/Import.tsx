import { useState } from 'react';
import { api, pick } from '../api';
import { num, t } from '../i18n';
import { te } from '../messages';
import { tick, act, run, set, toast } from '../store';
import { Check, closeModal, F, Modal, Sel } from './kit';

const EXT = ['docx', 'docm', 'odt', 'scrivx', 'md', 'markdown', 'txt', 'rtf', 'html', 'htm', 'epub', 'fountain', 'fdx', 'pltr', 'yw7', 'zip', 'textpack'];
/** Where the text comes from, what you store there and what comes with it. */
const FROM: { id: string; name: string; steps: string; ext?: string[]; folder?: boolean }[] = [
  { id: 'word', name: 'Word oder LibreOffice', steps: 'Wähle die Datei. Überschriften werden Kapitel, * * * trennt Szenen. Kommentare und Änderungen kommen mit.', ext: ['docx', 'docm', 'odt', 'rtf'] },
  { id: 'papyrus', name: 'Papyrus', steps: 'Speichere das Buch in Papyrus über „Datei, Speichern unter“ als Word-Datei (.docx) oder RTF und wähle sie hier aus.', ext: ['docx', 'rtf'] },
  { id: 'scrivener', name: 'Scrivener', steps: 'Öffne den Ordner, der auf .scriv endet, und wähle darin die Datei .scrivx. Gliederung, Texte, Zusammenfassungen, Notizen, Etiketten und Recherche kommen mit.', ext: ['scrivx'] },
  { id: 'obsidian', name: 'Obsidian oder Longform', steps: 'Wähle den Ordner deines Buchs. Jeder Unterordner wird ein Kapitel, jede Notiz eine Szene. Ordner wie „Figuren“ oder „Orte“ landen im Codex.', folder: true },
  { id: 'ulysses', name: 'Ulysses', steps: 'Gib die Gruppe in Ulysses als Markdown oder TextBundle aus und wähle hier den Ordner oder die Datei .textpack.', folder: true, ext: ['textpack', 'md', 'docx'] },
  { id: 'novelcrafter', name: 'Novelcrafter', steps: 'Lade in Novelcrafter unter „Export“ das ganze Projekt als ZIP mit Markdown herunter. Kapitel, Szenen und Codex kommen mit.', ext: ['zip'] },
  { id: 'plottr', name: 'Plottr', steps: 'Wähle deine Datei .pltr. Kapitel, Karten mit Beschreibung, Stränge, Figuren, Orte und Notizen kommen mit.', ext: ['pltr'] },
  { id: 'dabble', name: 'Dabble', steps: 'Gib das Manuskript in Dabble als Word-Datei aus und wähle sie hier. Notizen und Plot-Raster gibt Dabble nicht mit heraus.', ext: ['docx', 'txt'] },
  { id: 'atticus', name: 'Atticus oder Vellum', steps: 'Gib das Buch dort als Word-Datei oder E-Book (.epub) aus. Mit Word bleibt mehr erhalten.', ext: ['docx', 'epub', 'rtf'] },
  { id: 'campfire', name: 'Campfire oder World Anvil', steps: 'Gib die Seiten dort als HTML, Word oder Text aus. Mehrere Textdateien legst du in einen Ordner namens „Figuren“ oder „Orte“ und wählst den Ordner darüber.', folder: true, ext: ['html', 'htm', 'docx', 'txt'] },
  { id: 'ywriter', name: 'yWriter', steps: 'Wähle die Datei .yw7. Kapitel, Szenen, Ziele, Figuren und Orte kommen mit.', ext: ['yw7'] },
  { id: 'drehbuch', name: 'Final Draft oder Fountain', steps: 'Wähle die Datei .fdx oder .fountain.', ext: ['fdx', 'fountain'] },
  { id: 'docs', name: 'Google Docs', steps: 'Wähle dort „Datei, Herunterladen, Microsoft Word“ und nimm hier die Word-Datei.', ext: ['docx'] },
  { id: 'andere', name: 'Etwas anderes', steps: 'Word, OpenDocument, RTF, Markdown, Text, HTML und E-Books werden gelesen. Oder wähle einen ganzen Ordner mit Textdateien.', ext: EXT, folder: true },
];
export function Import() {
  const [src, setSrc] = useState('');
  const [path, setPath] = useState('');
  const [p, setP] = useState<any>(null);
  const [level, setLevel] = useState(2);
  const [split, setSplit] = useState(true);
  const [busy, setBusy] = useState(false);
  const f = FROM.find((x) => x.id === src);
  const scriv = /\.scrivx?$/i.test(path);
  const look = async (file = path, l = level, s = split) => {
    if (!file) return;
    setPath(file);
    if (/\.scrivx?$/i.test(file)) return setP({ scriv: true });
    setBusy(true);
    const r = await run(() => api('import.file', { path: file, preview: true, level: l, scenes: s }));
    setBusy(false);
    if (r?.word_return) return set({ modal: { name: 'wordzurueck', data: { path: file } } });
    setP(r ?? null);
  };
  const go = async () => {
    setBusy(true);
    const r = await act('import.file', { path, level, scenes: split, fresh: true });
    setBusy(false);
    if (!r) return;
    closeModal();
    if (r.first) set({ sel: [r.first], focus: r.first, view: 'schreiben' });
    void tick(); // Exclude imports from today's word count.
    toast(`${t('{0} Szenen mit {1} Wörtern eingelesen', r.scenes, num(r.words))}${r.codex ? `, ${t('{0} Einträge im Codex', r.codex)}` : ''}`);
  };
  const file = async () => { const x = await pick({ mode: 'open', title: t('Datei einlesen'), filters: [{ name: t('Manuskripte'), extensions: f?.ext ?? EXT }] }); if (x) await look(x); };
  const dir = async () => { const x = await pick({ mode: 'folder', title: t('Ordner einlesen') }); if (x) await look(x); };
  return (
    <Modal wide title={t('Datei einlesen')} foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" disabled={!p || busy} onClick={go}>{t('Einlesen')}</button></>}>
      <div style={{ display: 'grid', gridTemplateColumns: '240px minmax(0,1fr)', gap: 28, minHeight: 380 }}>
        <nav className="liste" style={{ alignContent: 'start' }} aria-label={t('Woher kommt dein Text?')}>{FROM.map((x) => <button key={x.id} className={x.id === src ? 'an' : ''} aria-current={x.id === src} onClick={() => { setSrc(x.id); setPath(''); setP(null); }}>{t(x.name)}</button>)}</nav>
        <div className="stapel">
          <h3>{f ? t(f.name) : t('Woher kommt dein Text?')}</h3>
          <p>{f ? t(f.steps) : t('Wähle links dein bisheriges Programm. Dann steht hier, welche Datei du brauchst. Oder wähle gleich eine Datei.')}</p>
          <div className="zeile" style={{ flexWrap: 'wrap' }}>{(!f || f.ext) && <button className={`btn${p ? '' : ' haupt'}`} onClick={() => void file()}>{t('Datei wählen')}</button>}{(!f || f.folder) && <button className={`btn${f && !f.ext && !p ? ' haupt' : ''}`} onClick={() => void dir()}>{t('Ordner wählen')}</button>}{path && <span className="klein leise kurz fuell" title={path}>{path.split(/[\\/]/).pop()}</span>}</div>
          {path && !scriv && !p?.moved && <div className="zeile"><F l={t('Neues Kapitel bei')}><Sel v={String(level)} on={(v) => { setLevel(+v); void look(path, +v); }} o={[['1', t('Überschrift 1')], ['2', t('Überschrift 1 und 2')], ['3', t('Überschrift 1 bis 3')], ['0', t('nie')]]} /></F><Check l={t('Bei * * * neue Szene')} v={split} on={(v) => { setSplit(v); void look(path, level, v); }} /></div>}
          {busy && <p className="leise" role="status">{t('Lese …')}</p>}
          {p?.scriv && <p>{t('Gliederung, Texte, Zusammenfassungen, Notizen, Etiketten, Status und Recherche-Dateien werden übernommen.')}</p>}
          {p && !p.scriv && <><p><b>{t('{0} Kapitel, {1} Szenen, {2} Wörter', p.chapters, p.scenes, num(p.words))}</b>{p.comments ? `, ${p.comments} ${t('Kommentare')}` : ''}{p.codex ? `, ${t('{0} Einträge für den Codex', p.codex)}` : ''}{p.notes ? `, ${t('{0} Notizen', p.notes)}` : ''}</p>
            <div style={{ maxHeight: 240, overflow: 'auto', border: '1px solid var(--linie)', borderRadius: 10, padding: 10 }} className="klein" tabIndex={0} role="group" aria-label={t('Gliederung')}>{p.outline.map((o: any, i: number) => <div key={i} className="kurz" style={{ paddingLeft: o.kind === 'scene' ? 28 : o.kind === 'chapter' ? 12 : 0, fontWeight: o.kind === 'scene' ? 400 : 600 }}>{o.title}</div>)}</div>
            {p.warnings?.map((w: string, i: number) => <p key={i} className="klein leise">{te(w)}</p>)}</>}
          <p className="klein leise">{t('Das Original bleibt unverändert. Mit „Gliederung: rückgängig“ im Buchmenü nimmst du das Einlesen zurück.')}</p>
        </div>
      </div>
    </Modal>
  );
}
