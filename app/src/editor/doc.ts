import * as Y from 'yjs';
import { api, fromB64, toB64 } from '../api';
import { flushers, get, reloaders, run, set } from '../store';

/** Lebendes Szenendokument. Mehrere Editoren (geteilte Ansicht) teilen sich eines. */
export class SceneDoc {
  static all = new Map<string, SceneDoc>();
  static open(id: string) {
    let d = SceneDoc.all.get(id);
    if (!d) SceneDoc.all.set(id, (d = new SceneDoc(id)));
    d.refs++;
    return d;
  }
  y = new Y.Doc();
  ready: Promise<void>;
  refs = 0;
  words = 0;
  private queue: Uint8Array[] = [];
  private timer: number | undefined;
  private busy?: Promise<void>;
  private dirty = false;
  private constructor(readonly id: string) {
    this.ready = this.load();
    this.y.on('update', (u: Uint8Array, origin: unknown) => {
      if (origin === 'kern' || get().readOnly) return;
      this.queue.push(u);
      if (!this.dirty) {
        this.dirty = true;
        set({ saving: get().saving + 1 });
      }
      if (this.timer === undefined) this.timer = window.setTimeout(() => void run(this.flush), 200);
    });
    flushers.add(this.flush);
    if (!reloaders.has(id)) reloaders.set(id, new Set());
    reloaders.get(id)!.add(this.reload);
  }
  private load = async () => {
    const s = await api<string>('scene.state', { id: this.id });
    Y.applyUpdate(this.y, fromB64(s), 'kern');
  };
  reload = () => void run(this.load);
  flush = (): Promise<void> => {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (this.busy) return this.busy;
    if (!this.queue.length) return Promise.resolve();
    this.busy = this.drain().finally(() => { this.busy = undefined; });
    return this.busy;
  };
  private async drain() {
    try {
      while (this.queue.length) {
        const u = this.queue.length === 1 ? this.queue[0] : Y.mergeUpdates(this.queue);
        this.queue = [];
        try {
          const r: any = await api('scene.update', { id: this.id, data: toB64(u) });
          if (r) counts(this.id, r);
        } catch (e) {
          if (String(e).includes('Deine Rolle')) {
            this.queue = [];
            this.drop();
            SceneDoc.all.delete(this.id);
            dispatchEvent(new CustomEvent('verworfen', { detail: this.id }));
          } else {
            this.queue.unshift(u);
            this.timer ??= window.setTimeout(() => void run(this.flush), 2500);
          }
          throw e;
        }
      }
    } finally {
      if (!this.queue.length && this.dirty) {
        this.dirty = false;
        set({ saving: get().saving - 1 });
      }
    }
  }
  private drop() {
    flushers.delete(this.flush);
    reloaders.get(this.id)?.delete(this.reload);
  }
  close() {
    if (--this.refs > 0) return;
    // Kurz warten: beim Umschalten der Ansicht wird oft gleich wieder geöffnet
    setTimeout(async () => {
      if (this.refs > 0) return;
      await run(this.flush);
      if (this.refs > 0 || this.queue.length) return;
      if (SceneDoc.all.get(this.id) === this) SceneDoc.all.delete(this.id);
      this.drop();
      this.y.destroy();
    }, 1500);
  }
}
let pend: Record<string, any> = {};
let ct: number | undefined;
/** Wortzahlen gesammelt in den Binder übernehmen, damit Tippen nicht die ganze Oberfläche neu zeichnet. */
function counts(id: string, r: any) {
  pend[id] = r;
  ct ??= window.setTimeout(() => {
    ct = undefined;
    const p = pend;
    pend = {};
    const go = (n: any[]): any[] => {
      let ch = false;
      const o = n.map((x) => {
        const kids = go(x.children);
        const s = p[x.id];
        if (!s && kids === x.children) return x;
        ch = true;
        return { ...x, children: kids, ...(s ? { words: s.words, chars: s.chars, updated: Date.now() } : {}) };
      });
      return ch ? o : n;
    };
    set({ binder: go(get().binder) });
  }, 700);
}
