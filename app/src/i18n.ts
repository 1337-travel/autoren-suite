import { EN } from './en';
let lang = 'de';
export const setLang = (l: string) => { lang = l; };
export const getLang = () => lang;
/** German strings serve as keys. Use {0} for substitutions. */
export function t(de: string, ...a: (string | number)[]): string {
  const s = lang === 'en' ? (EN[de] ?? de) : de;
  if (lang === 'en' && !(de in EN)) (globalThis as { __fehlt?: Set<string> }).__fehlt?.add(de); // only in tests
  return a.length ? s.replace(/\{(\d)\}((?: \p{L}+){0,3})/gu, (_, i, w: string) => String(a[+i]) + (w && String(a[+i]) === '1' ? einzahl(w) : w)) : s;
}
const EINS: Record<string, string> = Object.fromEntries('Wörter Wort,Wörtern Wort,Seiten Seite,Szenen Szene,Stränge Strang,Stationen Station,Stellen Stelle,Merkstellen Merkstelle,Fundstellen Fundstelle,Hinweise Hinweis,Dateien Datei,Hördateien Hördatei,Überschneidungen Überschneidung,Stunden Stunde,Minuten Minute,Kapiteln Kapitel,Verbindungen Verbindung,Tage Tag,Tagen Tag,Wochen Woche,Monate Monat,Monaten Monat,Jahre Jahr,Jahren Jahr,Figuren Figur,Personen Person,Drehorte Drehort,Orte Ort,Schriften Schrift,Rückmeldungen Rückmeldung,Quellen Quelle,Notizen Notiz,Namen Name,Löschungen Löschung,Kommentare Kommentar,Vorschläge Vorschlag,Änderungen Änderung,Formatänderungen Formatänderung,Warnungen Warnung,Einträge Eintrag,Einträgen Eintrag,Bilder Bild,Bildern Bild,Fassungen Fassung,Punkte Punkt,Bücher Buch,Büchern Buch,Fragen Frage,Aufgaben Aufgabe,Antworten Antwort,Sätze Satz,Sätzen Satz,Absätze Absatz,Bände Band,Bänden Band,Blätter Blatt,Ereignisse Ereignis,Geräte Gerät,Stände Stand,sind ist,haben hat,liegen liegt,passen passt,werden wird,stehen steht,fehlen fehlt,fehlten fehlte,brauchen braucht'.split(',').map((x) => x.split(' ') as [string, string]));
/** "1 scenes are" becomes "1 scene is" so that texts with numbers also vote for one. */
function einzahl(w: string): string {
  if (lang !== 'en') return w.replace(/\p{L}+/gu, (x) => EINS[x] ?? x);
  let done = false;
  return w.replace(/\p{L}+/gu, (x) => {
    if (x === 'are') return 'is'; if (x === 'have') return 'has'; if (x === 'were') return 'was';
    if (done || !/[a-z]{2}s$/.test(x) || /ss$|^(this|always|has|was)$/.test(x)) return x;
    done = true;
    return x.replace(/ies$/, 'y').replace(/(ch|sh|x|ss)es$/, '$1').replace(/([^y])s$/, '$1');
  });
}
export const num = (n: number) => n.toLocaleString(lang === 'en' ? 'en-GB' : 'de-DE');
/** Decimal characters of the selected language */
/** "normal", "1.2 times as fast" */
export const tempoWort = (v?: number) => (!v || Math.abs(v - 1) < 0.01 ? t('normal') : t('{0}-fach', v.toFixed(1).replace('.', komma())));
export const komma = () => (lang === 'en' ? '.' : ',');
/** File size readable: small files in KB */
export const groesse = (b: number) => (b < 1e6 ? `${num(Math.max(1, Math.round(b / 1000)))} KB` : `${(b / 1e6).toFixed(1).replace('.', komma())} MB`);
export const dt = (ts: number, time = true) => new Date(ts).toLocaleString(lang === 'en' ? 'en-GB' : 'de-DE', time ? { dateStyle: 'medium', timeStyle: 'short' } : { dateStyle: 'medium' });
