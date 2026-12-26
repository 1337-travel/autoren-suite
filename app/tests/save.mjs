import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';
import assert from 'node:assert/strict';
import test from 'node:test';

test('a failed scene write blocks handoff and retries in order', async () => {
  const state = { saving: 0 };
  let failing = true;
  const updates = [];
  const ctx = {
    Y: { Doc: class { on(_, fn) { this.edit = fn } }, applyUpdate() {}, mergeUpdates: u => u.flat() },
    get: () => state, set: v => Object.assign(state, v), run: fn => fn().catch(() => {}),
    toB64: x => x, fromB64: x => x, flushers: new Set(), reloaders: new Map(),
    window: { setTimeout: () => 1 }, clearTimeout() {},
    api: async (cmd, a) => {
      if (cmd !== 'scene.update') return;
      if (failing) throw Error('disk full');
      updates.push(a.data.join(''));
    }
  };
  const source = readFileSync(new URL('../src/editor/doc.ts', import.meta.url), 'utf8');
  const doc = runInNewContext(stripTypeScriptTypes(source.replace(/^import .*$/gm, '').replace('export class', 'class'), {mode:'transform'}) + '\nSceneDoc.open("a")', ctx);
  await doc.ready;
  doc.y.edit(['A']);
  assert.equal(state.saving, 1);
  await assert.rejects(doc.flush(), /disk full/);
  assert.equal(state.saving, 1);
  doc.y.edit(['B']);
  failing = false;
  await doc.flush();
  assert.equal(state.saving, 0);
  assert.deepEqual(updates, ['AB']);
});

test('closing without a backup requires consent for the same project', () => {
  const state = { path: '/first' };
  const ctx = { get: () => state, set: v => Object.assign(state, v), t: s => s };
  const source = readFileSync(new URL('../src/store.ts', import.meta.url), 'utf8');
  const fragment = source.slice(source.indexOf('export function confirmBackupFailure'), source.indexOf('export function closeProject'));
  const prompt = runInNewContext(stripTypeScriptTypes(fragment.replace('export function', 'function'), { mode: 'transform' }) + '\nconfirmBackupFailure', ctx);
  let proceeds = 0;
  const proceed = () => { proceeds++; };
  assert.throws(() => prompt(new Error('save failed'), proceed), /save failed/);
  assert.equal(state.modal, undefined);
  prompt(new Error('BACKUP_FAILED: disk full'), proceed);
  assert.equal(state.modal.name, 'frage');
  assert.match(state.modal.data.text, /disk full/);
  assert.equal(proceeds, 0);
  state.path = '/other';
  state.modal.data.run();
  assert.equal(proceeds, 0);
  prompt(new Error('BACKUP_FAILED: disk full'), proceed);
  state.modal.data.run();
  assert.equal(proceeds, 1);
});
