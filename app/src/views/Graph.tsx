import '@xyflow/react/dist/style.css';
import { Background, BaseEdge, Controls, EdgeLabelRenderer, getStraightPath, Handle, Position, ReactFlow, ReactFlowProvider, useInternalNode, useNodesInitialized, useNodesState, useReactFlow, type EdgeProps, type NodeProps } from '@xyflow/react';
import { createContext, useContext, useEffect, useMemo, useState } from 'react';
import { newId } from '../editor/suggest';
import { t } from '../i18n';
import { del, put, useStore } from '../store';
import { KIND, Pic } from './Codex';
import { kinText } from './Family';
import { Check, confirm, Edit, Sel } from '../ui/kit';

function Card({ data }: NodeProps) {
  const e = data.e as any;
  const K = KIND[e.kind ?? 'figur'] ?? KIND.figur;
  return <div style={{ display: 'flex', gap: 8, alignItems: 'center', padding: '8px 14px', background: 'var(--blatt)', border: `${e.main ? 2 : 1}px solid ${e.main ? 'var(--tinte)' : 'var(--linie)'}`, borderRadius: 6, boxShadow: 'var(--schatten)' }}><Handle type="target" position={Position.Top} style={{ width: 10, height: 10, background: 'var(--tinte)' }} />{e.image ? <Pic sha={e.image} alt="" size={32} /> : <K.icon size={17} />}<b style={{ fontFamily: 'var(--titel)' }}>{e.name}</b><Handle type="source" position={Position.Bottom} style={{ width: 10, height: 10, background: 'var(--tinte)' }} /></div>;
}
const Near = createContext(true);
/** Linie von Mitte zu Mitte: bleibt kurz, egal wie die Karten liegen. */
function Line({ id, source, target, data }: EdgeProps) {
  const a = useInternalNode(source);
  const b = useInternalNode(target);
  // Weit herausgezoomt sind Beschriftungen nur Rauschen
  const near = useContext(Near);
  if (!a || !b) return null;
  const c = (n: typeof a) => [n.internals.positionAbsolute.x + (n.measured.width ?? 0) / 2, n.internals.positionAbsolute.y + (n.measured.height ?? 0) / 2];
  const [x1, y1] = c(a);
  const [x2, y2] = c(b);
  const [p] = getStraightPath({ sourceX: x1, sourceY: y1, targetX: x2, targetY: y2 });
  const k = (data as any).k ?? 0.5;
  const [x, y] = [x1 + (x2 - x1) * k, y1 + (y2 - y1) * k];
  if (!near) return <BaseEdge id={id} path={p} style={{ stroke: 'var(--leise)', strokeWidth: 2, opacity: 0.55 }} />;
  return <><BaseEdge id={id} path={p} style={{ stroke: 'var(--leise)', strokeWidth: 1.5 }} /><EdgeLabelRenderer><div className="nodrag nopan" style={{ position: 'absolute', transform: `translate(-50%,-50%) translate(${x}px,${y}px)`, pointerEvents: 'all' }}><Edit value={(data as any).label} placeholder={kinText(data) || t('Beziehung')} aria-label={t('Beziehung')} className="kantenwort" onSave={(v) => (v ? put('relations', id, { label: v }) : undefined)} /></div></EdgeLabelRenderer></>;
}
/** Verteilt Einträge nach ihren Beziehungen: Verbundenes zieht sich an, alles andere hält Abstand. Feste Plätze bleiben. */
export function arrange(ids: string[], links: [string, string][], fixed: (id: string) => [number, number] | null): Map<string, [number, number]> {
  const n = ids.length;
  const at = new Map(ids.map((id, i) => [id, i]));
  const L = 250;
  const X = new Float64Array(n);
  const Y = new Float64Array(n);
  const pin = new Uint8Array(n);
  ids.forEach((id, i) => {
    const f = fixed(id);
    // Sonnenblumenmuster als ruhiger Anfang
    const r = L * 0.75 * Math.sqrt(i + 0.5);
    X[i] = f ? f[0] : Math.cos(i * 2.39996) * r * 1.3;
    Y[i] = f ? f[1] : Math.sin(i * 2.39996) * r;
    pin[i] = f ? 1 : 0;
  });
  const E = links.map(([a, b]) => [at.get(a)!, at.get(b)!]).filter(([a, b]) => a !== b && a != null && b != null);
  if (n < 2 || pin.every((p) => p)) return new Map(ids.map((id, i) => [id, [Math.round(X[i]), Math.round(Y[i])]]));
  const rounds = n > 600 ? 90 : 220;
  for (let k = 0; k < rounds; k++) {
    const dx = new Float64Array(n);
    const dy = new Float64Array(n);
    // Abstoßung nur in der Nähe, über ein Gitter gesucht
    const grid = new Map<string, number[]>();
    const R = L * 2;
    for (let i = 0; i < n; i++) { const g = `${Math.floor(X[i] / R)},${Math.floor(Y[i] / R)}`; const l = grid.get(g); if (l) l.push(i); else grid.set(g, [i]); }
    for (let i = 0; i < n; i++) {
      const gx = Math.floor(X[i] / R);
      const gy = Math.floor(Y[i] / R);
      for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (const j of grid.get(`${gx + a},${gy + b}`) ?? []) {
        if (j === i) continue;
        // Karten sind breiter als hoch
        const x = (X[i] - X[j]) / 1.5 || (i - j) * 0.01;
        const y = Y[i] - Y[j] || 0.01;
        const d = Math.max(20, Math.hypot(x, y));
        const f = (L * L) / d / d;
        if (d < R) { dx[i] += (x / d) * f * 40; dy[i] += (y / d) * f * 28; }
      }
      dx[i] -= X[i] * 0.004;
      dy[i] -= Y[i] * 0.006;
    }
    for (const [a, b] of E) { const x = X[b] - X[a]; const y = Y[b] - Y[a]; const d = Math.hypot(x, y) || 1; const f = ((d - L) / d) * 0.12; dx[a] += x * f; dy[a] += y * f; dx[b] -= x * f; dy[b] -= y * f; }
    const step = L * (1 - k / rounds) + 4;
    for (let i = 0; i < n; i++) { if (pin[i]) continue; const d = Math.hypot(dx[i], dy[i]) || 1; const m = Math.min(d, step) / d; X[i] += dx[i] * m; Y[i] += dy[i] * m; }
  }
  return new Map(ids.map((id, i) => [id, [Math.round(X[i]), Math.round(Y[i])]]));
}
const nodeTypes = { karte: Card };
const edgeTypes = { linie: Line };
function Inner({ open }: { open: (id: string) => void }) {
  const codex = useStore((s) => s.codex);
  const rel = useStore((s) => s.relations);
  const [mid, setMid] = useState('');
  const [far, setFar] = useState(1);
  const flow = useReactFlow();
  const [near, setNear] = useState(true);
  const links = useMemo(() => Object.values(rel).filter((r: any) => codex[r.a] && codex[r.b]).map((r: any) => [r.a, r.b] as [string, string]), [rel, codex]);
  const [lose, setLose] = useState(false);
  // „Umfeld von“: nur Einträge, die höchstens so viele Schritte entfernt sind
  const shown = useMemo(() => {
    // Wer noch mit niemandem verbunden ist, steht nur im Weg. Ohne Linien gibt es dagegen nichts zu verbergen
    if (!mid || !codex[mid]) return lose || !links.length ? null : new Set(links.flat());
    const set = new Set([mid]);
    for (let i = 0; i < far; i++) { const now = new Set(set); for (const [a, b] of links) { if (now.has(a)) set.add(b); if (now.has(b)) set.add(a); } }
    return set;
  }, [mid, far, links, codex, lose]);
  const single = links.length ? Object.keys(codex).filter((i) => !links.some((l) => l.includes(i))).length : 0;
  const place = useMemo(() => arrange(Object.keys(codex).filter((i) => !shown || shown.has(i)), links.filter(([a, b]) => !shown || (shown.has(a) && shown.has(b))), (i) => (codex[i].x != null ? [codex[i].x, codex[i].y] : null)), [Object.keys(codex).join(), links, shown]); // eslint-disable-line
  const make = useMemo(() => Object.entries(codex).filter(([i]) => !shown || shown.has(i)).map(([i, e]) => ({ id: i, type: 'karte', position: { x: e.x ?? place.get(i)![0], y: e.y ?? place.get(i)![1] }, data: { e } })), [codex, place, shown]);
  // Erst einpassen, wenn die Karten ihre Größe kennen, sonst ragen sie am Rand hinaus
  const ready = useNodesInitialized();
  useEffect(() => { if (!ready) return; const h = setTimeout(() => void flow.fitView({ maxZoom: 1.15, padding: '48px' }), 60); return () => clearTimeout(h); }, [shown, ready, make.length]); // eslint-disable-line
  const names = Object.entries(codex).map(([i, e]) => [i, String(e.name ?? '')] as [string, string]).sort((a, b) => a[1].localeCompare(b[1]));
  const again = async () => { const p = arrange(Object.keys(codex), links, () => null); for (const [i, [x, y]] of p) if (codex[i].x != null) void put('codex', i, { x, y }); };
  const [nodes, setNodes, change] = useNodesState(make as any);
  useEffect(() => setNodes(make as any), [make]); // eslint-disable-line
  const edges = Object.entries(rel).filter(([, r]) => codex[r.a] && codex[r.b] && (!shown || (shown.has(r.a) && shown.has(r.b)))).map(([i, r]) => ({ id: i, source: r.a, target: r.b, type: 'linie', data: { ...r, k: 0.5 } }));
  // Beschriftungen, die sich verdecken würden, auf ihrer Linie verschieben
  const pos = new Map(nodes.map((n: any) => [n.id, [n.position.x + 60, n.position.y + 20]]));
  const put2: number[][] = [];
  if (edges.length < 400) for (const e of edges) { const [a, b] = [pos.get(e.source), pos.get(e.target)]; if (!a || !b) continue; const w = 40 + kinText(e.data).length * 7; const at = (k: number) => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, w]; const free = (q: number[]) => put2.every((o) => Math.abs(o[0] - q[0]) > (o[2] + q[2]) / 2 || Math.abs(o[1] - q[1]) > 30); const k = [0.5, 0.4, 0.6, 0.32, 0.68].find((x) => free(at(x))) ?? 0.5; e.data.k = k; put2.push(at(k)); }
  if (!make.length) return <div className="leer"><h2>{t('Wer hängt mit wem zusammen?')}</h2><p>{t('Leg zuerst Figuren an. Dann kannst du hier Linien zwischen ihnen ziehen und beschriften.')}</p></div>;
  return <div style={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }}>
    <div className="zeile" style={{ padding: '6px 14px' }}><Sel v={mid} on={setMid} aria-label={t('Umfeld von')} style={{ width: 230 }} o={[['', t('Alle zeigen')], ...names.map(([i, n]) => [i, t('Umfeld von {0}', n)] as [string, string])]} />{mid && <Sel v={String(far)} on={(v) => setFar(+v)} aria-label={t('Schritte')} style={{ width: 150 }} o={[['1', t('direkt')], ['2', t('zwei Schritte')], ['3', t('drei Schritte')]]} />}{!mid && single > 0 && <Check l={single === 1 ? t('Auch 1 Eintrag ohne Beziehung zeigen') : t('Auch {0} Einträge ohne Beziehung zeigen', single)} v={lose} on={setLose} />}<span className="fuell" /><button className="btn leicht" onClick={() => confirm(t('Neu anordnen?'), t('Alle Einträge werden nach ihren Beziehungen neu verteilt. Deine eigene Anordnung geht verloren.'), t('Neu anordnen'), again)}>{t('Neu anordnen')}</button></div>
    <div style={{ flex: 1, minHeight: 0 }}><Near.Provider value={near}><ReactFlow onMove={(_e, v) => setNear(v.zoom > 0.55)} onlyRenderVisibleElements={make.length > 150} minZoom={0.04} nodes={nodes} edges={edges as any} nodeTypes={nodeTypes} edgeTypes={edgeTypes} onNodesChange={change} fitView fitViewOptions={{ maxZoom: 1.15, padding: '48px' }} proOptions={{ hideAttribution: false }}
    onNodeDragStop={(_e, n) => put('codex', n.id, { x: Math.round(n.position.x), y: Math.round(n.position.y) })} onNodeDoubleClick={(_e, n) => open(n.id)} onConnect={(c) => { if (c.source !== c.target) void put('relations', newId(), { a: c.source, b: c.target, label: '' }); }} onEdgesDelete={(e) => del('relations', e.map((x) => x.id))} deleteKeyCode="Delete" onNodesDelete={() => {}} onBeforeDelete={async (x) => ({ nodes: [], edges: x.edges })}>
    <Background color="var(--linie)" gap={22} /><Controls showInteractive={false} /></ReactFlow></Near.Provider></div></div>;
}
export const Graph = (p: { open: (id: string) => void }) => <ReactFlowProvider><Inner {...p} /></ReactFlowProvider>;
