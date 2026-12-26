/** Connection to the core of the program: in the window via Tauri, when testing over HTTP. */
type Tauri = { invoke: (c: string, a?: unknown) => Promise<unknown> };
const tauri = (window as unknown as { __TAURI_INTERNALS__?: Tauri }).__TAURI_INTERNALS__;
export const inApp = !!tauri;

export async function api<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (tauri) {
    try {
      return (await tauri.invoke('api', { cmd, args })) as T;
    } catch (e) {
      throw new Error(String(e));
    }
  }
  const r = await fetch('/api', { method: 'POST', body: JSON.stringify({ cmd, args }) });
  const j = await r.json();
  if (!r.ok) throw new Error(j.error ?? 'Fehler');
  return j as T;
}

/** Commands that only the window knows (update, restart). */
export async function invokeApp<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!tauri) throw new Error('Nur im Programm möglich.');
  try { return (await tauri.invoke(cmd, args)) as T; } catch (e) { throw new Error(String(e)); }
}

export type Filter = { name: string; extensions: string[] };
export type PickOpts = { mode: 'open' | 'save' | 'folder'; title?: string; filters?: Filter[]; name?: string };
/** File selection uses window.__pick in browser tests. */
export async function pick(o: PickOpts): Promise<string | null> {
  if (tauri) {
    const { open, save } = await import('./dialog');
    if (o.mode === 'save') return save({ title: o.title, filters: o.filters, defaultPath: o.name });
    return open({ title: o.title, filters: o.filters, directory: o.mode === 'folder' });
  }
  const f = (window as any).__pick as ((o: PickOpts) => string | null) | undefined;
  return f ? f(o) : window.prompt(o.title ?? 'Pfad', o.name ?? '');
}
export async function openExternal(target: string) {
  if (tauri) await tauri.invoke('open_external', { target });
  else window.open(target, '_blank', 'noopener');
}
export async function showInFolder(path: string) {
  if (tauri) await tauri.invoke('show_in_folder', { path });
}

export const toB64 = (u: Uint8Array) => {
  let s = '';
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000));
  return btoa(s);
};
export const fromB64 = (s: string) => {
  const b = atob(s);
  const u = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i);
  return u;
};

const blobs = new Map<string, Promise<string>>();
/** Media file as blob address. */
export function mediaUrl(sha: string): Promise<string> {
  let p = blobs.get(sha);
  if (!p) {
    p = api('media.get', { sha }).then((m: any) => URL.createObjectURL(new Blob([fromB64(m.data)], { type: m.mime })));
    p.catch(() => blobs.delete(sha));
    blobs.set(sha, p);
  }
  return p;
}
export async function mediaFile(f: File) {
  const u = new Uint8Array(await f.arrayBuffer());
  return api<{ sha: string; name: string; mime: string }>('media.add', { name: f.name || 'bild.png', mime: f.type, data: toB64(u) });
}
