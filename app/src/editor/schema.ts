import { Schema, type DOMOutputSpec, type MarkSpec, type NodeSpec } from 'prosemirror-model';

/** Keep names and attributes in sync with crates/core/src/doc.rs and ydoc.rs. */
const track = { mark_ins: { default: null }, mark_del: { default: null }, fmt_change: { default: null }, conflict: { default: null } };
/** Suggestions on images, footnotes and upheavals: Yjs knows brands only about text, therefore as an attribute. */
const leaf = { m_ins: { default: null }, m_del: { default: null } };
const align = { align: { default: null } };
const blockAttrs = (n: any, extra: Record<string, any> = {}) => {
  const a: Record<string, any> = { ...extra };
  if (n.attrs.align) a['data-align'] = n.attrs.align;
  if (n.attrs.mark_ins) a['data-ins'] = '1';
  if (n.attrs.mark_del) a['data-del'] = '1';
  if (n.attrs.fmt_change) a['data-fmt'] = '1';
  if (n.attrs.conflict) a['data-conflict'] = '1';
  return a;
};
const getAlign = (d: HTMLElement) => ({ align: ['center', 'right'].includes(d.style.textAlign) ? d.style.textAlign : d.dataset.align || null });
const cell = (tag: string): NodeSpec => ({
  attrs: { colspan: { default: 1 }, rowspan: { default: 1 }, colwidth: { default: null } },
  content: 'block+', isolating: true, tableRole: tag === 'th' ? 'header_cell' : 'cell',
  parseDOM: [{ tag, getAttrs: (d) => ({ colspan: +((d as HTMLElement).getAttribute('colspan') ?? 1), rowspan: +((d as HTMLElement).getAttribute('rowspan') ?? 1) }) }],
  toDOM: (n) => [tag, { ...(n.attrs.colspan > 1 ? { colspan: n.attrs.colspan } : {}), ...(n.attrs.rowspan > 1 ? { rowspan: n.attrs.rowspan } : {}) }, 0],
});
const nodes: Record<string, NodeSpec> = {
  doc: { content: 'block+' },
  paragraph: {
    group: 'block', content: 'inline*', attrs: { ...align, ...track },
    parseDOM: [{ tag: 'p', getAttrs: (d) => getAlign(d as HTMLElement) }],
    toDOM: (n) => ['p', blockAttrs(n), 0],
  },
  heading: {
    group: 'block', content: 'inline*', defining: true, attrs: { level: { default: 2 }, ...align, ...track },
    parseDOM: [1, 2, 3, 4, 5, 6].map((l) => ({ tag: `h${l}`, getAttrs: (d: any) => ({ level: Math.min(5, Math.max(2, l)), ...getAlign(d as HTMLElement) }) })),
    toDOM: (n) => [`h${n.attrs.level}`, blockAttrs(n), 0],
  },
  verse: { group: 'block', content: 'inline*', defining: true, attrs: { ...track }, parseDOM: [{ tag: 'p.vers', priority: 60 }], toDOM: (n) => ['p', blockAttrs(n, { class: 'vers' }), 0] },
  /** Chat or text message as speech bubble */
  message: {
    group: 'block', content: 'inline*', defining: true, attrs: { side: { default: 'l' }, name: { default: null }, ...track },
    parseDOM: [{ tag: 'p[data-nachricht]', priority: 60, getAttrs: (d) => ({ side: (d as HTMLElement).dataset.nachricht, name: (d as HTMLElement).dataset.name || null }) }],
    toDOM: (n) => ['p', blockAttrs(n, { 'data-nachricht': n.attrs.side, ...(n.attrs.name ? { 'data-name': n.attrs.name } : {}) }), 0],
  },
  code_block: { group: 'block', content: 'text*', marks: '', code: true, defining: true, attrs: { ...track }, parseDOM: [{ tag: 'pre', preserveWhitespace: 'full' }], toDOM: () => ['pre', ['code', 0]] },
  screenplay: {
    group: 'block', content: 'inline*', defining: true,
    attrs: { kind: { default: 'action' }, number: { default: null }, dual: { default: null }, forced: { default: null }, lyric: { default: null }, fdx: { default: null }, synopsis: { default: null }, ...align, ...track },
    parseDOM: [{ tag: 'p[data-sp]', priority: 60, getAttrs: (d) => ({ ...JSON.parse((d as HTMLElement).dataset.mehr || '{}'), kind: (d as HTMLElement).dataset.sp, ...getAlign(d as HTMLElement) }) }],
    toDOM: (n) => { const m = Object.fromEntries(['number', 'dual', 'forced', 'lyric', 'fdx', 'synopsis'].filter((k) => n.attrs[k] != null).map((k) => [k, n.attrs[k]])); return ['p', blockAttrs(n, { 'data-sp': n.attrs.kind, ...(Object.keys(m).length ? { 'data-mehr': JSON.stringify(m) } : {}) }), 0]; },
  },
  blockquote: { group: 'block', content: 'block+', defining: true, parseDOM: [{ tag: 'blockquote' }], toDOM: () => ['blockquote', 0] },
  callout: {
    group: 'block', content: 'block+', defining: true, attrs: { title: { default: '' }, art: { default: null } },
    parseDOM: [{ tag: 'aside', getAttrs: (d) => ({ title: (d as HTMLElement).dataset.title ?? '', art: (d as HTMLElement).dataset.art ?? null }) }], toDOM: (n) => ['aside', { 'data-title': n.attrs.title, ...(n.attrs.art ? { 'data-art': n.attrs.art } : {}) }, 0],
  },
  bullet_list: { group: 'block', content: 'list_item+', parseDOM: [{ tag: 'ul' }], toDOM: () => ['ul', 0] },
  ordered_list: {
    group: 'block', content: 'list_item+', attrs: { start: { default: 1 } },
    parseDOM: [{ tag: 'ol', getAttrs: (d) => ({ start: (d as HTMLOListElement).start || 1 }) }], toDOM: (n) => ['ol', n.attrs.start === 1 ? {} : { start: n.attrs.start }, 0],
  },
  list_item: { content: 'paragraph block*', defining: true, parseDOM: [{ tag: 'li' }], toDOM: () => ['li', 0] },
  table: { group: 'block', content: 'table_row+', tableRole: 'table', isolating: true, attrs: { parallel: { default: null } }, parseDOM: [{ tag: 'table', getAttrs: (d) => ({ parallel: (d as HTMLElement).dataset.parallel ? true : null }) }], toDOM: (n) => ['div', { class: n.attrs.parallel ? 'tab parallel' : 'tab' }, ['table', n.attrs.parallel ? { 'data-parallel': '1' } : {}, ['tbody', 0]]] as DOMOutputSpec },
  table_row: { content: '(table_cell | table_header)*', tableRole: 'row', attrs: { row_ins: { default: null }, row_del: { default: null } }, parseDOM: [{ tag: 'tr' }], toDOM: (n) => ['tr', n.attrs.row_ins ? { 'data-ins': '1' } : n.attrs.row_del ? { 'data-del': '1' } : {}, 0] },
  table_cell: cell('td'),
  table_header: cell('th'),
  image: {
    group: 'block', atom: true, draggable: true,
    attrs: { src: { default: '' }, alt: { default: '' }, decorative: { default: null }, caption: { default: null }, width: { default: 100 }, full: { default: null }, spread: { default: null }, overlay: { default: null }, pos: { default: null }, ink: { default: null }, ...leaf },
    parseDOM: [{ tag: 'img[data-sha]', getAttrs: (d) => ({ src: (d as HTMLElement).dataset.sha, alt: (d as HTMLElement).getAttribute('alt') ?? '', ...JSON.parse((d as HTMLElement).dataset.bild || '{}') }) }],
    toDOM: (n) => ['img', { 'data-sha': n.attrs.src, alt: n.attrs.alt, 'data-bild': JSON.stringify({ decorative: n.attrs.decorative, caption: n.attrs.caption, width: n.attrs.width, full: n.attrs.full, spread: n.attrs.spread, overlay: n.attrs.overlay, pos: n.attrs.pos, ink: n.attrs.ink }) }],
  },
  scene_break: { group: 'block', attrs: leaf, parseDOM: [{ tag: 'hr' }], toDOM: () => ['hr'] },
  page_break: { group: 'block', attrs: leaf, parseDOM: [{ tag: 'hr.seite', priority: 60 }], toDOM: () => ['hr', { class: 'seite' }] },
  text: { group: 'inline' },
  hard_break: { inline: true, group: 'inline', attrs: leaf, selectable: false, parseDOM: [{ tag: 'br' }], toDOM: () => ['br'], leafText: () => '\n' },
  footnote: {
    inline: true, group: 'inline', atom: true, attrs: { ...leaf, text: { default: '' }, kind: { default: null } },
    parseDOM: [{ tag: 'sup[data-note]', priority: 60, getAttrs: (d) => ({ text: (d as HTMLElement).dataset.note, kind: (d as HTMLElement).dataset.kind || null }) }],
    toDOM: (n) => ['sup', { class: 'fn', 'data-note': n.attrs.text, ...(n.attrs.kind ? { 'data-kind': n.attrs.kind } : {}) }],
  },
  citation: {
    inline: true, group: 'inline', atom: true, attrs: { ...leaf, keys: { default: '' }, locator: { default: null }, prefix: { default: null } },
    parseDOM: [{ tag: 'cite[data-keys]', getAttrs: (d) => ({ keys: (d as HTMLElement).dataset.keys, locator: (d as HTMLElement).dataset.loc || null, prefix: (d as HTMLElement).dataset.pre || null }) }],
    toDOM: (n) => ['cite', { 'data-keys': n.attrs.keys, 'data-loc': n.attrs.locator ?? '', 'data-pre': n.attrs.prefix ?? '' }, `[${n.attrs.prefix ? n.attrs.prefix + ' ' : ''}${n.attrs.keys}${n.attrs.locator ? ', ' + n.attrs.locator : ''}]`],
  },
  xref: {
    inline: true, group: 'inline', atom: true, attrs: { ...leaf, target: { default: '' }, text: { default: '' } },
    parseDOM: [{ tag: 'a[data-xref]', priority: 60, getAttrs: (d) => ({ target: (d as HTMLElement).dataset.xref, text: d.textContent }) }], toDOM: (n) => ['a', { 'data-xref': n.attrs.target, class: 'xref' }, n.attrs.text || '§'],
  },
  index_mark: {
    inline: true, group: 'inline', atom: true, attrs: { ...leaf, term: { default: '' }, sub: { default: null }, see: { default: null }, main: { default: null }, register: { default: 'sach' } },
    parseDOM: [{ tag: 'span[data-index]', getAttrs: (d) => { const x = (d as HTMLElement).dataset; return { term: x.index, sub: x.sub || null, see: x.see || null, main: x.main ? true : null, register: x.register || 'sach' }; } }],
    toDOM: (n) => ['span', { class: 'ix', 'data-index': n.attrs.term, ...(n.attrs.sub ? { 'data-sub': n.attrs.sub } : {}), ...(n.attrs.see ? { 'data-see': n.attrs.see } : {}), ...(n.attrs.main ? { 'data-main': '1' } : {}), 'data-register': n.attrs.register ?? 'sach', title: n.attrs.term + (n.attrs.sub ? ' › ' + n.attrs.sub : '') }],
  },
};
for (const k of ['image', 'scene_break', 'page_break', 'hard_break', 'footnote', 'citation', 'xref', 'index_mark']) {
  const plain = nodes[k].toDOM!;
  nodes[k].toDOM = (n) => {
    const [tag, a, ...rest] = plain(n) as [string, ...any[]];
    const own = a && typeof a === 'object' && !Array.isArray(a);
    const t = n.attrs.m_del ? { 'data-del': '1' } : n.attrs.m_ins ? { 'data-ins': '1' } : {};
    return [tag, { ...(own ? a : {}), ...t }, ...(own || a === undefined ? [] : [a]), ...rest] as unknown as DOMOutputSpec;
  };
}
const simple = (tag: string, ...more: any[]): MarkSpec => ({ parseDOM: [{ tag }, ...more], toDOM: () => [tag, 0] });
const change = (tag: string, cls: string): MarkSpec => ({
  attrs: { id: { default: '' }, author: { default: '' }, date: { default: '' } }, inclusive: false,
  parseDOM: [{ tag: `${tag}[data-id]`, getAttrs: (d) => ({ id: (d as HTMLElement).dataset.id, author: (d as HTMLElement).dataset.author ?? '', date: (d as HTMLElement).dataset.date ?? '' }) }],
  toDOM: (m) => [tag, { class: cls, 'data-id': m.attrs.id, 'data-author': m.attrs.author, 'data-date': m.attrs.date }, 0],
});
const marks: Record<string, MarkSpec> = {
  link: { attrs: { href: {} }, inclusive: false, parseDOM: [{ tag: 'a[href]', getAttrs: (d) => ({ href: (d as HTMLElement).getAttribute('href') }) }], toDOM: (m) => ['a', { href: m.attrs.href, title: m.attrs.href }, 0] },
  strong: simple('strong', { tag: 'b', getAttrs: (d: any) => d.style.fontWeight !== 'normal' && null }, { style: 'font-weight', getAttrs: (v: any) => /^(bold|[6-9]\d\d)$/.test(v) && null }),
  em: simple('em', { tag: 'i' }, { style: 'font-style=italic' }),
  underline: simple('u', { style: 'text-decoration=underline' }),
  strike: simple('s', { tag: 'strike' }),
  sup: { ...simple('sup'), excludes: 'sub sup' },
  sub: { ...simple('sub'), excludes: 'sub sup' },
  smallcaps: { parseDOM: [{ tag: 'span.kap' }, { style: 'font-variant=small-caps' }], toDOM: () => ['span', { class: 'kap' }, 0] },
  code: simple('code'),
  highlight: simple('mark'),
  lang: { attrs: { lang: { default: 'en' } }, parseDOM: [{ tag: 'span[lang]', getAttrs: (d) => ({ lang: (d as HTMLElement).lang }) }], toDOM: (m) => ['span', { lang: m.attrs.lang, class: 'lang' }, 0] },
  revision: { attrs: { level: { default: 1 }, at: { default: null } }, parseDOM: [{ tag: 'span[data-rev]', getAttrs: (d) => ({ level: +(d as HTMLElement).dataset.rev!, at: +((d as HTMLElement).dataset.at ?? 0) || null }) }], toDOM: (m) => ['span', { 'data-rev': m.attrs.level, ...(m.attrs.at ? { 'data-at': m.attrs.at } : {}) }, 0] },
  fmt: { attrs: { id: { default: '' }, author: { default: '' }, date: { default: '' }, old: { default: null } }, inclusive: false, toDOM: (m) => ['span', { class: 'fmt', 'data-id': m.attrs.id }, 0] },
  ins: change('ins', 'ins'),
  del: change('del', 'del'),
  comment: { attrs: { id: {} }, excludes: '', inclusive: false, parseDOM: [{ tag: 'span[data-comment]', getAttrs: (d) => ({ id: (d as HTMLElement).dataset.comment }) }], toDOM: (m) => ['span', { class: 'kom', 'data-comment': m.attrs.id }, 0] },
};
export const schema = new Schema({ nodes, marks });
export type S = typeof schema;
