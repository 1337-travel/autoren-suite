import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { api, mediaFile } from '../api';
import { t } from '../i18n';
import { create, guest, manuscript, reloadScenes, run, set, toast, useStore } from '../store';
import { Sel } from '../ui/kit';

/** Verwandtschaft als feste Art einer Beziehung. „eltern“: a ist Vater oder Mutter von b. */
export const KIN: Record<string, string> = { '': 'Beziehung', eltern: 'Elternteil von', kind: 'Kind von', paar: 'Paar', geschwister: 'Geschwister' };
/** Wie zwei zusammenhängen, in einem Wort: die eigene Beschriftung, sonst die Verwandtschaft. */
export const kinText = (r: any): string => r.label || (r.kin === 'eltern' || r.kin === 'kind' ? t('Eltern und Kind') : r.kin && KIN[r.kin] ? t(KIN[r.kin]) : '');
type Rel = { a: string; b: string; kin?: string };
const [W, H, GX, GY] = [164, 56, 26, 78];
export type Tree = { at: Map<string, [number, number]>; pairs: [string, string][]; families: { parents: string[]; children: string[] }[]; w: number; h: number };

/** Anordnung in Reihen: jede Generation eine Zeile, Paare nebeneinander, Kinder unter ihren Eltern. */
export function family(rels: Rel[], only?: string): Tree {
  const kin = rels.filter((r) => ['eltern', 'paar', 'geschwister'].includes(r.kin ?? '') && r.a !== r.b);
  let ids = [...new Set(kin.flatMap((r) => [r.a, r.b]))];
  if (only) {
    const seen = new Set([only]);
    for (let grow = true; grow;) { grow = false; for (const r of kin) if (seen.has(r.a) !== seen.has(r.b)) { seen.add(r.a); seen.add(r.b); grow = true; } }
    ids = ids.filter((i) => seen.has(i));
  }
  const has = new Set(ids);
  const use = kin.filter((r) => has.has(r.a) && has.has(r.b));
  const gen = new Map(ids.map((i) => [i, 0]));
  // Widersprüche (jemand ist sein eigener Großvater) dürfen nicht endlos laufen
  for (let k = 0, go = true; go && k <= ids.length + 1; k++) {
    go = false;
    for (const r of use) {
      const [x, y] = [gen.get(r.a)!, gen.get(r.b)!];
      if (r.kin === 'eltern') { if (y < x + 1) { gen.set(r.b, x + 1); go = true; } } else if (x !== y) { gen.set(r.a, Math.max(x, y)); gen.set(r.b, Math.max(x, y)); go = true; }
    }
  }
  // Eltern rücken direkt über ihre Kinder
  for (let k = 0; k < ids.length; k++) for (const i of ids) {
    const kids = use.filter((r) => r.kin === 'eltern' && r.a === i).map((r) => gen.get(r.b)!);
    const mates = use.filter((r) => r.kin !== 'eltern' && (r.a === i || r.b === i));
    const up = use.some((r) => r.kin === 'eltern' && r.b === i);
    if (kids.length && !mates.length && !up) gen.set(i, Math.min(...kids) - 1);
  }
  const least = Math.min(0, ...gen.values());
  gen.forEach((v, i) => gen.set(i, v - least));
  const pairs = use.filter((r) => r.kin === 'paar').map((r) => [r.a, r.b] as [string, string]);
  const parents = (i: string) => use.filter((r) => r.kin === 'eltern' && r.b === i).map((r) => r.a).sort();
  const fam = new Map<string, { parents: string[]; children: string[] }>();
  for (const i of ids) { const p = parents(i); if (p.length) { const f = fam.get(p.join()) ?? { parents: p, children: [] }; f.children.push(i); fam.set(p.join(), f); } }
  // Geschwister ohne eingetragene Eltern hängen an einer gemeinsamen Klammer
  for (const r of use) if (r.kin === 'geschwister' && !(parents(r.a).length && parents(r.b).length)) {
    const own = [...fam.values()].find((f) => f.children.includes(r.a) || f.children.includes(r.b));
    if (own) { for (const x of [r.a, r.b]) if (!own.children.includes(x)) own.children.push(x); } else fam.set(`g${r.a}`, { parents: [], children: [r.a, r.b] });
  }
  const families = [...fam.values()];
  // Einheiten: Paare (auch mehrere Ehen) stehen nebeneinander
  const unit = new Map<string, string[]>();
  for (const i of ids) unit.set(i, [i]);
  for (const [a, b] of [...pairs, ...families.filter((f) => f.parents.length === 2).map((f) => f.parents as [string, string])]) {
    const [x, y] = [unit.get(a)!, unit.get(b)!];
    if (x === y || gen.get(a) !== gen.get(b)) continue;
    const l = x.at(-1) === a ? [...x, ...(y[0] === b ? y : [...y].reverse())] : [...(y.at(-1) === b ? y : [...y].reverse()), ...x];
    l.forEach((i) => unit.set(i, l));
  }
  const units = [...new Set(unit.values())];
  const wide = (u: string[]) => u.length * W + (u.length - 1) * GX;
  const x = new Map<string[], number>();
  const rows = [...new Set(gen.values())].sort((a, b) => a - b).map((g) => units.filter((u) => gen.get(u[0]) === g));
  const mid = (i: string) => { const u = unit.get(i)!; return (x.get(u) ?? 0) - wide(u) / 2 + u.indexOf(i) * (W + GX) + W / 2; };
  const mean = (l: number[]) => l.reduce((a, b) => a + b, 0) / l.length;
  rows.forEach((r) => { let p = 0; r.forEach((u) => { x.set(u, p + wide(u) / 2); p += wide(u) + GX * 1.6; }); });
  /** Zielplätze so wenig wie möglich verschieben, bis sich nichts überdeckt. */
  const settle = (row: string[][], want: Map<string[], number>) => {
    const off: number[] = [];
    row.forEach((u, i) => { off.push(i ? off[i - 1] + (wide(row[i - 1]) + wide(u)) / 2 + GX * 1.6 : 0); });
    const pool: { s: number; n: number }[] = [];
    row.forEach((u, i) => { pool.push({ s: want.get(u)! - off[i], n: 1 }); while (pool.length > 1 && pool.at(-2)!.s / pool.at(-2)!.n > pool.at(-1)!.s / pool.at(-1)!.n) { const l = pool.pop()!; pool.at(-1)!.s += l.s; pool.at(-1)!.n += l.n; } });
    let i = 0;
    for (const p of pool) for (let k = 0; k < p.n; k++, i++) x.set(row[i], p.s / p.n + off[i]);
  };
  for (let k = 0; k < 24; k++) {
    const down = k % 2 === 0;
    for (const row of down ? rows : [...rows].reverse()) {
      const want = new Map<string[], number>();
      for (const u of row) {
        const l: number[] = [];
        for (const f of families) {
          if (down) f.children.filter((c) => u.includes(c)).forEach((c) => { const pull = f.parents.length ? mean(f.parents.map(mid)) : mean(f.children.map(mid)); const kids = f.children.map(mid); l.push(x.get(u)! + pull - mean(kids) + (f.children.length > 1 ? 0 : 0) + (f.parents.length ? 0 : (mean(kids) - mid(c)) * 0.3)); });
          else if (f.parents.some((p) => u.includes(p))) l.push(x.get(u)! + mean(f.children.map(mid)) - mean(f.parents.map(mid)));
        }
        want.set(u, l.length ? mean(l) : x.get(u)!);
      }
      // Wessen Eltern weiter links stehen, der steht auch im Paar links
      if (down) for (const u of row) if (u.length === 2) {
        const up = u.map((i) => { const f = families.find((q) => q.children.includes(i) && q.parents.length); return f ? mean(f.parents.map(mid)) : null; });
        if (up[0] !== null && up[1] !== null && up[0] > up[1]) u.reverse();
      }
      // Geschwister bleiben beisammen: Reihenfolge nach der Mitte ihrer Eltern
      if (down) {
        const home = new Map(row.map((u) => {
          const l = u.flatMap((i) => { const f = families.find((q) => q.children.includes(i)); return f ? [f.parents.length ? mean(f.parents.map(mid)) : mean(f.children.map(mid))] : []; });
          return [u, l.length ? mean(l) : x.get(u)!];
        }));
        row.sort((a, b) => home.get(a)! - home.get(b)! || x.get(a)! - x.get(b)!);
      }
      settle(row, want);
    }
  }
  const left = Math.min(...units.map((u) => x.get(u)! - wide(u) / 2), Infinity);
  const at = new Map(ids.map((i) => [i, [mid(i) - W / 2 - left + 24, gen.get(i)! * (H + GY) + 24] as [number, number]]));
  return { at, pairs, families, w: Math.max(0, ...[...at.values()].map((p) => p[0] + W)) + 24, h: Math.max(0, ...[...at.values()].map((p) => p[1] + H)) + 24 };
}
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);
/** Linien: Paar waagrecht, von der Mitte eine Sammellinie zu den Kindern. Senkrechte überbrücken fremde Waagrechte. */
function lines(tr: Tree): { flat: string[]; up: [number, number, number][] } {
  const flat: string[] = [];
  const up: [number, number, number][] = [];
  const c = (i: string) => { const p = tr.at.get(i)!; return [p[0] + W / 2, p[1]] as const; };
  const joined = new Set<string>();
  const link = (a: string, b: string) => { const k = [a, b].sort().join(); if (joined.has(k)) return; joined.add(k); const [p, q] = [tr.at.get(a)!, tr.at.get(b)!].sort((x, y) => x[0] - y[0]); if (p[1] === q[1]) flat.push(q[0] - p[0] < W + GX * 1.5 ? `M${p[0] + W} ${p[1] + H / 2}H${q[0]}` : `M${p[0] + W / 2} ${p[1] + H}v9H${q[0] + W / 2}v-9`); else flat.push(`M${p[0] + W / 2} ${p[1] + H / 2}L${q[0] + W / 2} ${q[1] + H / 2}`); };
  tr.pairs.forEach(([a, b]) => link(a, b));
  const lanes = new Map<number, [number, number, number][]>();
  for (const f of tr.families) {
    if (f.parents.length === 2) link(f.parents[0], f.parents[1]);
    const top = Math.min(...f.children.map((x) => c(x)[1]));
    let px = f.parents.length ? f.parents.reduce((a, x) => a + c(x)[0], 0) / f.parents.length : 0;
    if (f.children.length === 1 && Math.abs(px - c(f.children[0])[0]) < 12) px = c(f.children[0])[0];
    const ps = f.parents.map((x) => tr.at.get(x)!);
    const near = ps.length === 2 && ps[0][1] === ps[1][1];
    const py = f.parents.length ? Math.max(...ps.map((p) => p[1])) + (near ? (Math.abs(ps[0][0] - ps[1][0]) < W + GX * 1.5 ? H / 2 : H + 9) : H) : 0;
    const xs = [...f.children.map((x) => c(x)[0]), ...(f.parents.length ? [px] : [])];
    const [l, r] = [Math.min(...xs), Math.max(...xs)];
    if (r - l < 1) { up.push([px, py, c(f.children[0])[1]]); continue; }
    // Sammellinien, die sich überdecken würden, bekommen eigene Höhen
    const used = lanes.get(top) ?? [];
    let k = 0;
    while (used.some((u) => u[2] === k && u[0] < r + 6 && u[1] > l - 6) && k < 5) k++;
    lanes.set(top, [...used, [l, r, k]]);
    const y = top - 20 - k * 9;
    if (f.parents.length) up.push([px, py, y]);
    flat.push(`M${l} ${y}H${r}`);
    f.children.forEach((x) => up.push([c(x)[0], y, c(x)[1]]));
  }
  return { flat, up };
}
const cut = (s: string, n: number) => ([...s].length > n ? `${[...s].slice(0, n - 1).join('')}…` : s);
export function drawing(tr: Tree, codex: Record<string, any>, ink = '#1c1b22', paper = '#ffffff', main = '#2b3ea8'): string {
  const l = lines(tr);
  const p = [...tr.at].map(([i, [x, y]]) => { const e = codex[i] ?? {}; const sub = e.life || e.age || e.role || ''; return `<rect x="${x}" y="${y}" width="${W}" height="${H}" rx="6" fill="${paper}" stroke="${e.main ? main : ink}" stroke-width="${e.main ? 2 : 1}"/><text x="${x + W / 2}" y="${y + (sub ? 25 : 33)}" text-anchor="middle" font-size="16" font-weight="600" fill="${ink}">${esc(cut(String(e.name ?? ''), 18))}</text>${sub ? `<text x="${x + W / 2}" y="${y + 43}" text-anchor="middle" font-size="12.5" fill="${ink}" opacity=".72">${esc(cut(String(sub), 24))}</text>` : ''}`; });
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${tr.w} ${tr.h}" width="${tr.w}" height="${tr.h}" font-family="Vollkorn, Georgia, serif"><rect width="100%" height="100%" fill="${paper}"/><g fill="none" stroke-width="1.4"><path d="${l.flat.join('')}" stroke="${ink}"/><path d="${l.up.filter((u) => u[2] - u[1] > 12).map((u) => `M${u[0]} ${u[1] + 3}V${u[2] - 3}`).join('')}" stroke="${paper}" stroke-width="9"/><path d="${l.up.map((u) => `M${u[0]} ${u[1]}V${u[2]}`).join('')}" stroke="${ink}"/></g>${p.join('')}</svg>`;
}
/** Dasselbe in Worten, als Bildbeschreibung für das Buch. */
export const told = (tr: Tree, codex: Record<string, any>) => {
  const n = (i: string) => codex[i]?.name ?? '';
  const by = (l: string[]) => [...l].sort((a, b) => tr.at.get(a)![0] - tr.at.get(b)![0]);
  return [...tr.families.filter((f) => f.parents.length).map((f) => t('{0}: Kinder {1}', by(f.parents).map(n).join(' & '), by(f.children).map(n).join(', '))), ...tr.pairs.filter((p) => !tr.families.some((f) => p.every((x) => f.parents.includes(x)))).map((p) => t('{0} und {1} sind ein Paar', n(p[0]), n(p[1])))].join('; ') + '.';
};
export function Family({ open }: { open: (id: string) => void }) {
  const codex = useStore((s) => s.codex);
  const rel = useStore((s) => s.relations);
  const role = useStore((s) => s.role);
  const [who, setWho] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const [wide, setWide] = useState(1000);
  useLayoutEffect(() => { if (box.current) setWide(box.current.clientWidth - 24); });
  const rels = Object.values(rel).filter((r: any) => codex[r.a] && codex[r.b]) as Rel[];
  const all = useMemo(() => family(rels), [rel, codex]); // eslint-disable-line
  const tr = useMemo(() => (who ? family(rels, who) : all), [all, who]); // eslint-disable-line
  if (!all.at.size) return <div className="leer"><h3>{t('Noch kein Stammbaum')}</h3><p style={{ maxWidth: '46ch' }}>{t('Öffne eine Figur, füge eine Beziehung hinzu und wähle dort „Elternteil von“, „Kind von“, „Paar“ oder „Geschwister“. Daraus entsteht der Stammbaum von selbst.')}</p></div>;
  const book = () => run(async () => {
    const img = new Image();
    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(drawing(tr, codex))}`;
    await img.decode();
    const k = Math.min(4, 3000 / tr.w);
    const cv = document.createElement('canvas');
    cv.width = Math.round(tr.w * k);
    cv.height = Math.round(tr.h * k);
    cv.getContext('2d')!.drawImage(img, 0, 0, cv.width, cv.height);
    const b = await new Promise<Blob>((ok, no) => cv.toBlob((x) => (x ? ok(x) : no(new Error('Bild')))));
    const m = await mediaFile(new File([b], 'Stammbaum.png', { type: 'image/png' }));
    const id = await create('front', manuscript()!.id, t('Stammbaum'), 0);
    if (!id) return;
    await api('scene.set', { id, doc: { type: 'doc', content: [{ type: 'image', attrs: { src: m.sha, alt: told(tr, codex), width: 100 } }] } });
    reloadScenes([id]);
    set({ view: 'schreiben', sel: [id], focus: id });
    toast(t('Der Stammbaum steht jetzt vorn im Buch.'));
  });
  return <div style={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }}>
    <div className="zeile" style={{ padding: '6px 14px' }}><Sel v={who} on={setWho} aria-label={t('Familie von')} style={{ width: 230 }} o={[['', t('Alle Familien')], ...[...all.at.keys()].map((i) => [i, t('Familie von {0}', codex[i].name)] as [string, string])]} /><span className="fuell" />{!guest(role) && <button className="btn" onClick={book}>{t('Ins Buch einsetzen')}</button>}</div>
    <div ref={box} style={{ flex: 1, minHeight: 0, overflow: 'auto', padding: 10 }}><div role="group" aria-label={told(tr, codex)} className="stammbaum" style={{ position: 'relative', width: tr.w, height: tr.h, zoom: Math.max(0.45, Math.min(1, wide / tr.w)), margin: '0 auto' }}>
      <div aria-hidden dangerouslySetInnerHTML={{ __html: drawing(tr, codex, 'var(--schrift)', 'var(--blatt)', 'var(--tinte)') }} />
      {[...tr.at].map(([i, [x, y]]) => <button key={i} title={t('{0} öffnen', codex[i].name)} aria-label={t('{0} öffnen', codex[i].name)} onClick={() => open(i)} style={{ position: 'absolute', left: x, top: y, width: W, height: H, background: 'none', border: 0, cursor: 'pointer', borderRadius: 6 }} />)}
    </div></div>
  </div>;
}
