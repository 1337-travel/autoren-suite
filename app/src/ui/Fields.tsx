import { Trash2 } from 'lucide-react';
import { newId } from '../editor/suggest';
import { t } from '../i18n';
import { get, patch, put, useStore, type BNode } from '../store';
import { Edit, IB, Modal, Num, Sel } from './kit';

/** Eigene Felder je Szene, als Spalte in der Gliederung und in der Karteikarte. */
export type Field = { id: string; name: string; type: 'text' | 'haken' | 'liste' | 'zahl' | 'datum' | 'codex'; options?: string };
export const fields = (): Field[] => get().settings.felder?.list ?? [];
export const useFields = () => { useStore((s) => s.settings.felder); return fields(); };
export function FieldCell({ f, n }: { f: Field; n: BNode }) {
  const k = `f_${f.id}`;
  const v = n[k] as any;
  const S = (x: unknown) => patch(n.id, { [k]: x === '' ? null : x });
  switch (f.type) {
    case 'haken': return <input type="checkbox" aria-label={f.name} checked={!!v} onChange={(e) => S(e.target.checked || null)} />;
    case 'zahl': return <Num l={f.name} v={v ?? 0} on={(x) => S(x || null)} />;
    case 'datum': return <Edit type="date" aria-label={f.name} value={v} onSave={S} />;
    case 'liste': return <Sel v={v ?? ''} aria-label={f.name} on={S} o={[['', ''], ...(f.options ?? '').split(',').map((x) => x.trim()).filter(Boolean).map((x) => [x, x] as [string, string])]} />;
    case 'codex': return <Sel v={v ?? ''} aria-label={f.name} on={S} o={[['', ''], ...Object.entries(get().codex).map(([i, e]) => [i, e.name] as [string, string])]} />;
    default: return <Edit aria-label={f.name} value={v} onSave={S} />;
  }
}
export function FieldsDialog() {
  const l = useFields();
  const save = (v: Field[]) => put('settings', 'felder', { list: v }, true);
  const S = (i: number, p: Partial<Field>) => save(l.map((x, k) => (k === i ? { ...x, ...p } : x)));
  return <Modal title={t('Eigene Felder')} foot={<button className="btn haupt" onClick={() => save([...l, { id: newId().slice(0, 8), name: t('Neues Feld'), type: 'text' }])}>{t('Feld hinzufügen')}</button>}>
    <div className="stapel"><p className="leise">{t('Eigene Felder erscheinen als Spalten in der Gliederung und in der Karteikarte jeder Szene, zum Beispiel Wetter, Mondphase oder „Recherche nötig“.')}</p>
      {l.map((f, i) => <div key={f.id} className="zeile"><Edit value={f.name} aria-label={t('Name')} onSave={(v) => S(i, { name: v })} /><Sel v={f.type} aria-label={t('Art')} on={(v) => S(i, { type: v as Field['type'] })} style={{ width: 150, flex: 'none' }} o={[['text', t('Text')], ['haken', t('Ja oder nein')], ['liste', t('Auswahl')], ['zahl', t('Zahl')], ['datum', t('Datum')], ['codex', t('Codex-Eintrag')]]} />{f.type === 'liste' && <Edit value={f.options} aria-label={t('Auswahlwerte')} placeholder={t('Regen, Sonne, Schnee')} onSave={(v) => S(i, { options: v })} />}<IB title={t('Feld entfernen')} onClick={() => save(l.filter((_, k) => k !== i))}><Trash2 size={15} /></IB></div>)}</div></Modal>;
}
