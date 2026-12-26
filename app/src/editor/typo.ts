import { InputRule, inputRules } from 'prosemirror-inputrules';
import { schema } from './schema';
import { get, project } from '../store';

/** Anführungszeichen: [öffnend, schließend, einfach öffnend, einfach schließend] */
export const QUOTES: Record<string, [string, string, string, string]> = {
  de: ['„', '“', '‚', '‘'], buch: ['»', '«', '›', '‹'], ch: ['«', '»', '‹', '›'], en: ['“', '”', '‘', '’'], uk: ['‘', '’', '“', '”'], fr: ['«\u202F', '\u202F»', '‹\u202F', '\u202F›'], pl: ['„', '”', '«', '»'], sv: ['”', '”', '’', '’'], nl: ['“', '”', '‘', '’'],
};
/** Übliche Zeichen je Buchsprache */
const BY_LANG: Record<string, string> = { fr: 'fr', es: 'ch', it: 'ch', pt: 'ch', el: 'ch', ru: 'ch', uk: 'ch', nb: 'ch', ar: 'ch', nl: 'nl', tr: 'en', he: 'en', pl: 'pl', ro: 'pl', hu: 'pl', hr: 'pl', sv: 'sv', fi: 'sv', da: 'buch' };
export const typo = () => {
  const p = get().prefs.typo ?? {};
  const l: string = project().lang ?? 'de';
  return { on: p.on !== false, quotes: project().quotes ?? p.quotes ?? (l.startsWith('en') ? 'en' : l === 'de-CH' ? 'ch' : BY_LANG[l.slice(0, 2)] ?? 'de'), dashes: p.dashes !== false, ellipsis: p.ellipsis !== false, nbsp: p.nbsp !== false };
};
const opens = (before: string) => /(^|[\s(\[{–—„»«›‹‚‘“"'/\u00A0\u202F-])$/.test(before);
const rule = (re: RegExp, f: (m: RegExpMatchArray) => string | null) =>
  new InputRule(re, (st, m, a, b) => {
    if (!typo().on || st.doc.resolve(a).parent.type.spec.code) return null;
    const r = f(m);
    return r === null ? null : st.tr.insertText(r, a, b);
  });
const wrap = (re: RegExp, f: (st: any, a: number, b: number, m: RegExpMatchArray) => any) => new InputRule(re, (st, m, a, b) => f(st, a, b, m));
const N = schema.nodes;

export const rules = inputRules({
  rules: [
    rule(/(^|[\s\S])"$/, (m) => m[1] + QUOTES[typo().quotes][opens(m[1]) ? 0 : 1]),
    rule(/(^|[\s\S])'$/, (m) => {
      const q = QUOTES[typo().quotes];
      // Offenes einfaches Zeichen im Absatz: schließen, sonst Apostroph
      const s = (m.input ?? '').slice(0, -1);
      const open = q[2] !== q[3] && s.lastIndexOf(q[2]) > s.lastIndexOf(q[3]);
      if (/[\p{L}\p{N}]/u.test(m[1])) return m[1] + (open && q[3] !== '’' ? q[3] : '’');
      return m[1] + q[opens(m[1]) ? 2 : 3];
    }),
    // „Geht’s“: war doch ein Apostroph
    rule(/([\p{L}])[‘›‹](\p{Ll})$/u, (m) => `${m[1]}’${m[2]}`),
    rule(/ß$/, () => (project().lang === 'de-CH' ? 'ss' : null)),
    rule(/(^|[^-])---$/, (m) => (typo().dashes ? m[1] + '—' : null)),
    rule(/–-$/, () => (typo().dashes ? '—' : null)),
    rule(/([^-\s]|\s)--$/, (m) => (typo().dashes ? m[1] + '–' : null)),
    rule(/(^|[^.])\.\.\.$/, (m) => (typo().ellipsis ? m[1] + '…' : null)),
    // Geschütztes, schmales Leerzeichen in Abkürzungen und vor Einheiten
    rule(/\b(z|d|u|i|o|v|s) ?\. ?(B|h|a|d|A|R|T|E|ä|o|u|U)\.$/, (m) => (typo().nbsp && (project().lang ?? 'de').startsWith('de') ? `${m[1]}.\u202F${m[2]}.` : null)),
    rule(/(\d) (€|%|km|cm|mm|kg|m|g|°C|Uhr) $/, (m) => (typo().nbsp ? `${m[1]}\u202F${m[2]} ` : null)),
    // Kurzbefehle am Zeilenanfang
    wrap(/^(\*\*\*|###|\* \* \*)$/, (st, a) => {
      const $p = st.doc.resolve(a);
      if ($p.parent.type !== N.paragraph) return null;
      const tr = st.tr.replaceWith($p.before(), $p.after(), [N.scene_break.create(), N.paragraph.create()]);
      return tr.setSelection((st.selection.constructor as any).near(tr.doc.resolve($p.before() + 2)));
    }),
    wrap(/^(#{1,4}) $/, (st, a, b, m) => st.tr.delete(a, b).setBlockType(a, a, N.heading, { level: Math.min(5, m[1].length + 1) })),
    wrap(/^> $/, (st, a, b) => {
      const tr = st.tr.delete(a, b);
      const r = tr.doc.resolve(a).blockRange();
      return r ? tr.wrap(r, [{ type: N.blockquote }]) : null;
    }),
    wrap(/^[-*•] $/, (st, a, b) => list(st, a, b, N.bullet_list)),
    wrap(/^(\d+)[.)] $/, (st, a, b, m) => list(st, a, b, N.ordered_list, { start: +m[1] })),
  ],
});
function list(st: any, a: number, b: number, type: any, attrs: any = null) {
  const $p = st.doc.resolve(a);
  if ($p.parent.type !== N.paragraph || $p.node(-1)?.type === N.list_item) return null;
  const tr = st.tr.delete(a, b);
  const r = tr.doc.resolve(a).blockRange();
  return r ? tr.wrap(r, [{ type, attrs }, { type: N.list_item }]) : null;
}

/** Ganzen Text auf die gewählte Typografie bringen. */
export function polish(text: string, prev = ''): string {
  const q = QUOTES[typo().quotes];
  let o = '';
  if (project().lang === 'de-CH') text = text.replace(/ß/g, 'ss');
  const all = text.replace(/(^|[^.])\.\.\.(?!\.)/g, '$1…').replace(/(\s)--?(\s)/g, '$1–$2').replace(/([\p{L}])--([\p{L}])/gu, '$1–$2').replace(/ {2,}/g, ' ');
  for (const c of all) {
    const before = (prev + o).slice(-1);
    if (/["„“”»«]/.test(c)) o += q[opens(before) ? 0 : 1];
    else if (/['‚‘’]/.test(c)) o += /[\p{L}\p{N}]/u.test(before) ? '’' : opens(before) ? q[2] : q[3];
    else o += c;
  }
  return o;
}
