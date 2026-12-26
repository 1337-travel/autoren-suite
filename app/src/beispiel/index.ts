/** Das Beispielbuch zum Rundgang: „Die Uhrmacherin“, eine eigene kleine Novelle. Jede Funktion findet darin etwas zu zeigen,
 *  auch ein paar absichtliche Fehler: zwei Augenfarben, ein falscher Wochentag, ein Schreibfehler und eine offene Stelle. */
import { api } from '../api';
import { newId } from '../editor/suggest';
import { getLang, t } from '../i18n';
import { find, get, opened, put, refresh, type BNode } from '../store';
import { MODELS } from '../structures';
import { AVATARE, type Farben } from '../bilder';
import { dateien, linie, meer, name, stein } from '../tafel';
import { alsBild } from '../ui/Bilder';
import { bauen, ENTWUERFE } from '../umschlag';

const BILD: Record<string, [string, Farben?]> = { greta: ['figur-frau-bob', { haar: '#5a3a28' }], jonas: ['figur-mann-bart', { haar: '#b04a25' }], paul: ['figur-seemann'], behrens: ['figur-priester'], vater: ['figur-opa'], clara: ['figur-maedchen', { haar: '#b04a25' }], thomsen: ['figur-oma'], werkstatt: ['ort-altstadt'], hof: ['ort-bauernhof'], deich: ['ort-meer'], kirche: ['ort-kirche'], steg: ['ort-hafen'], uhr: ['ding-taschenuhr'] };
/** Landkarte zum Beispielbuch, ganz aus den Bausteinen der Tafel gebaut. */
const marienhof = () => [
  meer(1300, 820),
  // Land mit Küste: viele kurze Stücke statt einer runden Linie, damit die Ecken sauber bleiben
  linie('wiese', 0, 0, [...Array.from({ length: 53 }, (_, i) => [i * 25, 235 + Math.sin(i / 5) * 22 + Math.sin(i / 1.7) * 6] as [number, number]), [1300, 820], [0, 820], [0, 235]], { roundness: null, backgroundColor: '#dfe9c4', strokeColor: '#8a7a5a', strokeWidth: 2, locked: true }),
  linie('strasse', 0, 0, [[0, 330], [210, 290], [480, 325], [760, 270], [1010, 315], [1300, 280]], { strokeColor: '#8a9a5a', strokeWidth: 14 }),
  linie('fluss', 0, 0, [[880, 280], [860, 400], [930, 520], [900, 660], [960, 820]], { strokeWidth: 16 }),
  linie('strasse', 0, 0, [[0, 620], [250, 590], [430, 520], [640, 560], [880, 590], [1100, 560], [1300, 600]], { strokeWidth: 9 }),
  linie('pfad', 0, 0, [[430, 520], [470, 430], [430, 330]]), linie('pfad', 0, 0, [[1100, 560], [1130, 430], [1120, 260]]),
  stein('karte-schiff', 250, 110, 130), stein('karte-wellen', 620, 90, 120), stein('karte-wellen', 960, 120, 120),
  stein('karte-haus', 400, 470, 130), stein('karte-haus', 640, 500, 110), stein('karte-kirche', 1080, 480, 150), stein('karte-bruecke', 903, 590, 100), stein('karte-leuchtturm', 60, 190, 110), stein('karte-dorf', 220, 520, 130),
  stein('karte-laubwald', 560, 710, 170), stein('karte-laubwald', 1160, 720, 160), stein('karte-laubbaum', 320, 470, 70), stein('karte-laubbaum', 760, 480, 70), stein('karte-nadel', 1120, 215, 70), stein('karte-kompass', 1210, 130, 140),
  ...[['Marienhof', 366, 378], ['Pauls Haus', 640, 412], ['Kirche', 1180, 480], ['Schleuse', 800, 330], ['Steg', 1172, 262], ['Deich', 300, 320], ['Haltestelle', 150, 632]].map(([n, x, y]) => name(t(n as string), x as number, y as number, 24)),
];
type Scene = { title: string; meta: Record<string, string>; text: string };
type Chapter = { title: string; scenes: Scene[] };
export function lies(src: string): Chapter[] {
  const o: Chapter[] = [];
  for (const c of src.split(/^# /m).slice(1)) {
    const [head, ...sc] = c.split(/^## /m);
    o.push({ title: head.trim(), scenes: sc.map((s) => { const [top, ...rest] = s.split(/\n\s*\n/); const [title, ...m] = top.split('\n'); return { title: title.trim(), meta: Object.fromEntries(m.map((x) => [x.slice(0, x.indexOf(':')), x.slice(x.indexOf(':') + 1).trim()])), text: rest.join('\n\n').trim() }; }) });
  }
  return o;
}
type Text = { titel: string; autor: string; codex: Record<string, any>; rel: [string, string, string, string?][]; strang: Record<string, [string, string]>; frage: string[]; events: [string, string, string, string][]; blurb: string; kurz: string; notiz: [string, string][]; etiketten: [string, string][]; lektorat: string; k1: [string, string, string]; k2: [string, string, string]; vor: [string, string, string, string]; alt: [string, string, string]; buch: string; feld: [string, string]; stichworte: string; aufgaben: string[]; stationen: Record<number, [string, string]>; wetter: string };
const DE: Text = {
  titel: 'Die Uhrmacherin', autor: 'Eva Lindt', wetter: 'Wetter', feld: ['Regen, Nebel, Sturm, klar', 'Regen'],
  codex: {
    greta: { kind: 'figur', name: 'Greta', aliases: 'Uhrmacherin, Greta Lorenzen', main: true, role: 'Hauptfigur', born: '1983-04-02', look: 'Grüne Augen, graue Strähne im braunen Haar, Lupe an der Schnur', want: 'In Ruhe gelassen werden', need: 'Vergeben, auch sich selbst', fear: 'Dass sie schuld war', voice: 'Kurze Sätze, trocken. Zählt, wenn sie nicht weinen will.', past: 'Hat ihren jüngeren Bruder am Deich verloren.', arc: 'Vom Aufziehen zum Anhalten', summary: 'Uhrmacherin auf dem Marienhof. Spricht lieber mit Uhren.', q: {} },
    jonas: { kind: 'figur', name: 'Jonas', main: true, role: 'Der verschwundene Bruder', born: '1991-02-14', look: 'Roter Bart, Narbe am Kinn, Vaters Hände', want: 'Verzeihung', fear: 'Dass Greta ohne ihn besser dran war', summary: 'Vor vierzehn Jahren verschwunden. Alle halten ihn für tot.', leser: 'Gretas jüngerer Bruder.' },
    paul: { kind: 'figur', name: 'Paul Harms', aliases: 'Paul, Harms', main: true, role: 'Nachbar', born: '1971-08-20', look: 'Grobe Hände, Latzhose, Mütze', want: 'Dass Greta bleibt', fear: 'Dass sein Schweigen herauskommt', summary: 'Bringt jeden Herbst Holz. Weiß mehr, als er sagt.', leser: 'Nachbar. Bringt jeden Herbst Holz.' },
    behrens: { kind: 'figur', name: 'Pastor Behrens', aliases: 'Behrens, Pastor', role: 'Pastor', voice: 'Hustet, wenn er nicht weiterweiß', summary: 'Hat vor vierzehn Jahren etwas ins Kirchenbuch geschrieben, das nicht stimmt.', leser: 'Pastor von Marienhof.' },
    vater: { kind: 'figur', name: 'Hinrich Lorenzen', aliases: 'Vater, der alte Lorenzen', role: 'Der Vater', born: '1948-01-19', died: '2010-07-27', summary: 'Uhrmacher. Hat in jedes Rad eine feine Rille gezogen.', say: '' },
    clara: { kind: 'figur', name: 'Clara', role: 'Jonas’ Tochter', born: '2015-03-12', look: 'Rote Zöpfe, Zahnlücke', summary: 'Will wissen, ob ihr Vater eine Schwester hat.' },
    thomsen: { kind: 'figur', name: 'Frau Thomsen', role: 'Kundin', summary: 'Ruft immer zweimal hintereinander an.' },
    werkstatt: { kind: 'ort', name: 'Werkstatt', look: 'Zweiundvierzig Uhren an drei Wänden', sound: 'Ticken, Ofen, Regen in der Rinne', summary: 'Gretas Werkstatt auf dem Marienhof.' },
    hof: { kind: 'ort', name: 'Marienhof', look: 'Backstein, Vordach, Holzstapel an der Südwand', summary: 'Ein Hof hinter dem Deich.' },
    deich: { kind: 'ort', name: 'Deich', past: 'Früher aus Gras, heute aus Stein', summary: 'Hier hat Greta ihren Bruder zuletzt gesehen.' },
    kirche: { kind: 'ort', name: 'Kirche', aliases: 'Kirche von Marienhof, Sakristei', sound: 'Wachs, nasse Mäntel, ein Tropfen im Eimer', summary: 'Hier liegen die Kirchenbücher.' },
    haltestelle: { kind: 'ort', name: 'Haltestelle', summary: 'Der letzte Bus fährt um sechs.' },
    steg: { kind: 'ort', name: 'Steg', summary: 'Endstation. Die Laterne ist seit Jahren kaputt.' },
    schleuse: { kind: 'ort', name: 'Schleuse', look: 'Eisernes Tor, Getriebekasten, alte Seilwinde', summary: 'Hält das Wasser vom Hof fern, solange das Tor schließt.' },
    uhr: { kind: 'gegenstand', name: 'Taschenuhr', look: 'Silber, zerkratzter Deckel, Buchstaben J. L.', owner: 'Jonas', meaning: 'Läuft rückwärts, bis Greta bereit ist.', summary: 'Liegt eines Morgens auf dem Arbeitstisch.' },
    feile: { kind: 'gegenstand', name: 'Feile', look: 'Klein, Griff aus Birnbaum', owner: 'Früher Vater, dann Paul, dann Greta', meaning: 'Pauls schlechtes Gewissen', summary: 'Lag vierzehn Jahre hinter dem Mehl.' },
    regulator: { kind: 'gegenstand', name: 'Regulator', aliases: 'Regulatoren, Meisteruhr, Präzisionspendeluhr', meaning: 'Der Preis für den Hof', summary: 'Die große Meisteruhr der Familie, im Oktober 2010 verkauft.' },
  },
  rel: [['greta', 'jonas', 'Geschwister', 'geschwister'], ['greta', 'paul', 'vertraut ihm, noch'], ['paul', 'jonas', 'kennt sein Geheimnis'], ['greta', 'behrens', 'misstraut ihm'], ['behrens', 'jonas', 'hat ihn für tot erklärt'], ['vater', 'greta', '', 'eltern'], ['vater', 'jonas', '', 'eltern'], ['jonas', 'clara', '', 'eltern']],
  strang: { aussen: ['Das Rätsel der Uhr', '#2b3fa8'], innen: ['Greta und ihre Schuld', '#b3212f'], paul: ['Paul und sein Versprechen', '#1b6e47'] },
  frage: ['Wer hat die Uhr gebracht, und warum läuft sie rückwärts?', 'Kann Greta sich den Abend am Deich verzeihen?', 'Wann sagt Paul die Wahrheit?'],
  events: [['Hinrich Lorenzen stirbt', '2010-07-27', 'An der Werkbank', 'vater'], ['Jonas verkauft den Regulator', '2010-10-04', 'Damit ist der Hof gerettet', 'jonas'], ['Clara wird geboren', '2015-03-12', 'In Rotterdam', 'clara']],
  blurb: 'Greta repariert Uhren und spricht mit niemandem mehr, als sie muss.\n\nBis eines Morgens eine fremde Taschenuhr auf ihrem Tisch liegt. Sie läuft rückwärts. Und im Deckel stehen die Buchstaben ihres Bruders, der seit vierzehn Jahren tot ist. Der Nachbar weicht aus, im Kirchenbuch fehlt eine Seite, und in der Uhr steckt ein Zettel mit einem Datum. In drei Tagen.\n\nWas, wenn Jonas nie im Wasser war?',
  kurz: 'Eine Uhr, die rückwärts läuft. Ein Bruder, der seit vierzehn Jahren tot ist. Und ein Datum in drei Tagen.',
  notiz: [['Taschenuhren, Aufbau', 'Unruh: das hin und her schwingende Rad. Es gibt den Takt an.\n\nHemmung: lässt das Räderwerk Zahn für Zahn weiter.\n\nZwischenrad: dreht die Richtung um. Ein zusätzliches Rad, und der Zeiger läuft rückwärts.\n\nFederhaus: hier steckt die Kraft.'], ['Sturm am Deich', 'Woran merkt man es zuerst? Der Wind dreht, das Wasser läuft zu früh auf, die Vögel sind weg.\n\nNoch klären: Wer schließt heute ein altes Schleusentor, und wie lange dauert das von Hand?']],
  etiketten: [['Gegenwart', '#2b3fa8'], ['Nebenhandlung', '#1b6e47'], ['Rückblende', '#a87500']],
  lektorat: 'Miriam, Lektorat', k1: ['Der Nachbar', 'Es dauerte zu lange.', 'Sehr schön. Hier weiß ich, dass er lügt, ohne dass du es sagst.'], k2: ['Pauls Küche', 'zwei Teller', 'Toller Einstieg. Kann die Suppe später noch einmal vorkommen?'],
  vor: ['Beim Pastor', 'fuhr mit dem Finger', 'fuhr', 'strich'], alt: ['Das Uhrwerk', 'Am nächsten Morgen blieb die Werkstatt geschlossen.', 'Erste Fassung'], buch: 'Eine Novelle über Schuld, Geduld und ein Rad mit achtzehn Zähnen.',
  stichworte: 'Uhrmacherin, Nordsee, Geschwister, Familiengeheimnis, Novelle, Sturm', aufgaben: ['Husten des Pastors noch einmal vorkommen lassen', 'Wie heißt die Straße vor der Kirche?'],
  stationen: { 0: ['Regen über Marienhof', 'Greta lebt mit ihren Uhren und will ihre Ruhe.'], 3: ['Pauls Küche', 'Paul gibt zu, dass Jonas gelebt hat.'], 5: ['Die Schleuse', 'Das Wasser steigt.'], 7: ['Achtzehn Zähne', 'Geschwister feilen im Sturm.'] },
};
const EN: Text = {
  ...DE, titel: 'The Watchmaker', autor: 'Eva Lindt', wetter: 'Weather', feld: ['Rain, Fog, Storm, Clear', 'Rain'],
  codex: {
    greta: { kind: 'figur', name: 'Greta', aliases: 'watchmaker', main: true, role: 'Main character', born: '1983-04-02', look: 'Green eyes, a grey streak in brown hair, loupe on a string', want: 'To be left in peace', need: 'To forgive, herself included', fear: 'That it was her fault', voice: 'Short, dry sentences. Counts when she does not want to cry.', summary: 'Watchmaker at Marienhof. Prefers talking to clocks.' },
    jonas: { kind: 'figur', name: 'Jonas', main: true, role: 'The lost brother', born: '1991-02-14', look: 'Red beard, scar on his chin', want: 'Forgiveness', summary: 'Vanished fourteen years ago. Everyone thinks he is dead.', leser: 'Greta’s younger brother.' },
    paul: { kind: 'figur', name: 'Paul Harms', aliases: 'Paul, Harms', main: true, role: 'Neighbour', born: '1971-08-20', look: 'Rough hands, dungarees', want: 'Greta to stay', summary: 'Brings wood every autumn. Knows more than he says.' },
    behrens: { kind: 'figur', name: 'Pastor Behrens', aliases: 'Behrens', role: 'Pastor', summary: 'Coughs when he lies.' },
    werkstatt: { kind: 'ort', name: 'Workshop', look: 'Forty-two clocks on three walls', sound: 'Ticking, stove, rain in the gutter', summary: 'Greta’s workshop at Marienhof.' },
    hof: { kind: 'ort', name: 'Marienhof', look: 'Brick, porch, wood pile', summary: 'A farm behind the dike.' }, deich: { kind: 'ort', name: 'Dike', summary: 'Once grass, now stone.' }, kirche: { kind: 'ort', name: 'Church', summary: 'Smells of wax and wet coats.' }, haltestelle: { kind: 'ort', name: 'Bus stop', summary: 'The last bus leaves at six.' }, steg: { kind: 'ort', name: 'Jetty', summary: 'The lantern has been broken for years.' },
    uhr: { kind: 'gegenstand', name: 'Pocket watch', look: 'Silver, scratched lid, letters J. L.', owner: 'Jonas', meaning: 'Runs backwards until Greta is ready.', summary: 'Lies on the table one morning.' },
  },
  rel: [['greta', 'jonas', 'siblings', 'geschwister'], ['greta', 'paul', 'trusts him, for now'], ['paul', 'jonas', 'knows his secret'], ['greta', 'behrens', 'distrusts him']],
  strang: { aussen: ['The riddle of the watch', '#2b3fa8'], innen: ['Greta and her guilt', '#b3212f'], paul: ['Paul and his promise', '#1b6e47'] },
  frage: ['Who brought the watch, and why does it run backwards?', 'Can Greta forgive herself for that evening on the dike?', 'When will Paul tell the truth?'],
  events: [['Father dies', '2010-07-27', 'At the workbench', 'greta']],
  blurb: 'Greta repairs clocks and talks to no one more than she has to.\n\nUntil one morning a strange pocket watch lies on her table. It runs backwards. And inside the lid are the letters of her brother, who has been dead for fourteen years. The neighbour dodges her questions, a page is missing from the parish register, and inside the watch is a note with a date. In three days.\n\nWhat if Jonas was never in the water?',
  kurz: 'A watch that runs backwards. A brother dead for fourteen years. And a date in three days.',
  notiz: [['Pocket watches, parts', 'Balance: the wheel that swings back and forth. It sets the beat.\n\nEscapement: lets the gears on tooth by tooth.\n\nIdler wheel: reverses the direction. One extra wheel, and the hand runs backwards.']],
  etiketten: [['Main plot', '#2b3fa8'], ['Subplot', '#1b6e47'], ['Flashback', '#a87500']],
  lektorat: 'Miriam, editor', k1: ['The Neighbour', 'It took too long.', 'Lovely. I know he is lying without you saying so.'], k2: ['Paul’s Kitchen', 'soup', 'Great opening. Could the soup come back later?'],
  vor: ['At the Vicarage', 'he said quietly', 'quietly', 'softly'], alt: ['The Movement', 'The next morning the workshop stayed closed.', 'First version'], buch: 'A novella about guilt and patience.', stichworte: 'watchmaker, North Sea, siblings, family secret', aufgaben: ['Let the pastor cough once more', 'What is the street by the church called?'],
  stationen: { 0: ['Rain over Marienhof', 'Greta lives with her clocks and wants peace.'], 3: ['Paul’s Kitchen', 'Paul admits that Jonas was alive.'] },
};
/** Eine Stelle im Dokument mit einer Auszeichnung versehen. */
function mark(d: any, needle: string, m: any, extra?: any): boolean {
  for (const [i, n] of (d.content ?? []).entries()) {
    if (n.text) {
      const at = n.text.indexOf(needle);
      if (at < 0) continue;
      const P = (s: string, more: any[] = []) => (s ? [{ ...n, text: s, marks: [...(n.marks ?? []), ...more] }] : []);
      d.content.splice(i, 1, ...P(n.text.slice(0, at)), ...P(needle, [m]), ...(extra ? [{ type: 'text', ...extra }] : []), ...P(n.text.slice(at + needle.length)));
      return true;
    }
    if (mark(n, needle, m, extra)) return true;
  }
  return false;
}
/** Stand des Beispielbuchs. Wächst mit, wenn der Rundgang etwas Neues zeigt. */
export const STAND = 2;
async function bild(i: string): Promise<Record<string, unknown>> {
  const [b, farben] = BILD[i] ?? [];
  const z = b && AVATARE.find((x) => x.id === b);
  const sha = z ? await alsBild(z, farben).catch(() => undefined) : undefined;
  return sha ? { image: sha, avatar: { id: b, farben: farben ?? {} } } : {};
}
const landkarte = async () => { const roh = marienhof(); await put('boards', 'karte', { name: t('Rund um den Marienhof'), created: Date.now(), neu: true, roh: true, art: 'karte', files: await dateien(roh), elements: JSON.stringify(roh) }); };
/** Ein Beispielbuch aus einer älteren Fassung ergänzen. Was schon da ist oder geändert wurde, bleibt. */
export async function nachruesten(): Promise<void> {
  const s = get();
  const T = s.settings.project?.lang === 'en' ? EN : DE;
  for (const i of Object.keys(BILD)) if (s.codex[i] && !s.codex[i].image) await put('codex', i, await bild(i));
  for (const [k, i] of Object.keys(T.strang).entries()) if (s.plot[i] && !s.plot[i].art) await put('plot', i, { art: ['haupt', 'innen', 'neben'][k], ...(s.plot[i].frage ? {} : { frage: T.frage[k] }) });
  for (const [k, e] of T.events.entries()) { const x = s.events[`e${k}`]; if (x && !x.wer?.length && s.codex[e[3]]) await put('events', `e${k}`, { wer: [e[3]] }); }
  if (!s.boards.karte) await landkarte();
  await put('settings', 'project', { beispiel: STAND });
}
const norm = (s: string) => s.replace(/’/g, "'");
export async function anlegen(): Promise<void> {
  const en = getLang() === 'en';
  const T = en ? EN : DE;
  const src = (en ? await import('./clockmaker.txt?raw') : await import('./uhrmacherin.txt?raw')).default;
  const K = lies(src);
  const LIST = ['lines', 'aussen', 'innen', 'paul', 'material'];
  const extra = (m: Record<string, string>) => Object.fromEntries(Object.entries(m).filter(([k]) => !LIST.includes(k)).map(([k, v]) => [k, ['tension', 'valence', 'target'].includes(k) ? +v : v]));
  opened(await api('project.create', { title: T.titel, author: T.autor, archetype: 'roman', lang: en ? 'en' : 'de', parent: get().prefs.ordner ?? get().info.home, template: K.map((c) => ({ kind: 'chapter', title: c.title, children: c.scenes.map((s) => ({ kind: 'scene', title: s.title, extra: extra(s.meta), text: s.text })) })) }));
  const all: BNode[] = [];
  const go = (l: BNode[]) => l.forEach((n) => { if (n.kind === 'scene' && !n.trashed) all.push(n); go(n.children); });
  await refresh();
  go(get().binder);
  const id = (title: string) => all.find((n) => norm(n.title) === norm(title))?.id ?? '';
  for (const [i, v] of Object.entries(T.codex)) await put('codex', i, { ...v, ...(await bild(i)) });
  for (const [k, [a, b, label, kin]] of T.rel.entries()) await put('relations', `r${k}`, { a, b, label, ...(kin ? { kin } : {}) });
  for (const [k, [i, [titel, color]]] of Object.entries(T.strang).entries()) await put('plot', i, { kind: 'strang', name: titel, color, order: k, art: ['haupt', 'innen', 'neben'][k], frage: T.frage[k] });
  for (const [k, [title, date, note, wer]] of T.events.entries()) await put('events', `e${k}`, { title, date, note, wer: [wer] });
  await landkarte();
  // Material für die Recherche
  const nid = (r: any): string => (typeof r === 'string' ? r : r.id);
  const P = (s: string) => ({ type: 'doc', content: s.split(/\n\s*\n/).map((x) => ({ type: 'paragraph', content: [{ type: 'text', text: x }] })) });
  const folder = nid(await api('node.create', { kind: 'folder', parent: null, title: t('Recherche') }));
  const note: Record<string, string> = {};
  for (const [title, text] of T.notiz) { note[title] = nid(await api('node.create', { kind: 'note', parent: folder, title })); await api('scene.set', { id: note[title], doc: P(text) }); }
  const wetter = 'wetter';
  for (const c of K) for (const s of c.scenes) {
    const i = id(s.title);
    const l = (s.meta.lines ?? '').split(',').map((x) => x.trim()).filter(Boolean);
    await api('node.update', { ids: [i], patch: { lines: l, ...(s.meta.material ? { material: [note[s.meta.material]] } : {}), [`f_${wetter}`]: /Schleuse|Zähne/.test(s.title) ? 'Sturm' : s.meta.date === '2024-10-07' ? T.feld[1] : null } });
    for (const k of Object.keys(T.strang)) if (s.meta[k]) await put('plot', `${i}:${k}`, { kind: 'zelle', text: s.meta[k] });
  }
  // Drei Akte mit ein paar zugeordneten Szenen
  const model = MODELS.find((m) => m.id === 'dreiakter')!;
  for (const [i, b] of model.beats.entries()) { const s = T.stationen[i]; await put('plot', `st${i}`, { kind: 'station', title: t(b.t), hint: t(b.d), at: b.at, order: i, ...(s ? { scene: id(s[0]), note: s[1] } : {}) }); }
  await put('settings', 'plot', { model: 'dreiakter' });
  // Lektorat: zwei Anmerkungen und eine vorgeschlagene Änderung
  const doc = async (title: string) => ({ i: id(title), d: await api<any>('scene.node', { id: id(title) }) });
  const now = Date.now();
  for (const [title, needle, text] of [T.k1, T.k2]) { const { i, d } = await doc(title); const c = newId(); if (mark(d, needle, { type: 'comment', attrs: { id: c } })) { await api('scene.set', { id: i, doc: d }); await put('comments', c, { author: T.lektorat, date: new Date(now - 864e5).toISOString(), text, scene: i }); } }
  { const [title, near, weg, neu] = T.vor; const { i, d } = await doc(title); const a = { author: T.lektorat, date: new Date(now - 864e5).toISOString().slice(0, 19) + 'Z' };
    // Nur die Fundstelle vor dem Vergleichswort streichen
    const cut = (n: any): boolean => { for (const [k, x] of (n.content ?? []).entries()) { if (x.text) { const p = x.text.indexOf(near); if (p < 0) continue; const q = x.text.indexOf(weg, p); const M = (s: string, m: any[] = []) => (s ? [{ ...x, text: s, marks: [...(x.marks ?? []), ...m] }] : []); n.content.splice(k, 1, ...M(x.text.slice(0, q)), ...M(weg, [{ type: 'del', attrs: { id: newId(), ...a } }]), ...(neu ? M(neu, [{ type: 'ins', attrs: { id: newId(), ...a } }]) : []), ...M(x.text.slice(q + weg.length))); return true; } if (cut(x)) return true; } return false; };
    if (cut(d)) await api('scene.set', { id: i, doc: d }); }
  // Eine ältere Fassung zum Vergleichen
  { const [title, first, name] = T.alt; const { i, d } = await doc(title); const old = structuredClone(d); old.content[0] = { type: 'paragraph', content: [{ type: 'text', text: first }] }; old.content.splice(5, 1); await api('scene.set', { id: i, doc: old }); await api('snap.create', { scene: i, name }); await api('scene.set', { id: i, doc: d }); }
  // Einstellungen des Buchs
  await put('settings', 'project', { beispiel: STAND, description: T.blurb, copyright: `© 2026 ${T.autor}`, genre: 'roman' });
  await put('settings', 'labels', { list: T.etiketten.map(([name, color]) => ({ name, color })) }, true);
  await put('settings', 'felder', { list: [{ id: wetter, name: T.wetter, type: 'liste', options: T.feld[0] }] }, true);
  await put('settings', 'ziele', { words: en ? 3000 : 8000, date: new Date(now + 60 * 864e5).toISOString().slice(0, 10), mode: 'frist', free: [6] });
  await put('settings', 'klappentext', { fassungen: [{ id: 'a', name: t('Mit Frage am Ende'), text: T.blurb, ts: now }, { id: 'b', name: t('Kurz'), text: T.kurz, ts: now }], aktiv: 'a' });
  const v = ENTWUERFE.find((x) => x.id === 'meer') ?? ENTWUERFE[0];
  await put('settings', 'umschlag', { entwurf: bauen(v) });
  await put('settings', 'meldung', { keywords: T.stichworte, short: T.kurz, price_print: '12.99', price_ebook: '4.99' });
  await put('settings', 'expose', { premise: T.buch, state: t('Rohfassung fertig') });
  const m = get().binder.find((n) => n.kind === 'manuscript');
  if (m) await api('node.update', { ids: [m.id], patch: { aufgaben: T.aufgaben.map((x, k) => ({ id: `a${k}`, t: x })) } });
  await refresh();
  if (find(all[0].id)) { const { set } = await import('../store'); set({ view: 'schreiben', sel: [all[0].id], focus: all[0].id, inspector: 'karte' }); }
}
