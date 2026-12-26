import type { Node as PM } from 'prosemirror-model';
/** Textblöcke in derselben Reihenfolge und Zählweise wie `Node::textblocks` im Kern. */
export type Block = { pos: number; node: PM };
export function blocks(doc: PM): Block[] {
  const o: Block[] = [];
  doc.descendants((n, pos) => {
    if (n.isTextblock) {
      o.push({ pos, node: n });
      return false;
    }
    return true;
  });
  return o;
}
export function blockText(n: PM): string {
  let s = '';
  n.forEach((c) => { s += c.isText ? c.text : c.type.name === 'hard_break' ? '\n' : ''; });
  return s;
}
/** Zeichenposition im Block → Dokumentposition. */
export function at(b: Block, off: number, end = false): number {
  let seen = 0;
  let r = b.pos + 1 + b.node.content.size;
  let done = false;
  b.node.forEach((c, o) => {
    if (done) return;
    const l = c.isText ? c.text!.length : c.type.name === 'hard_break' ? 1 : 0;
    if (l && (end ? off <= seen + l : off < seen + l)) {
      r = b.pos + 1 + o + (off - seen);
      done = true;
    }
    seen += l;
  });
  return r;
}
