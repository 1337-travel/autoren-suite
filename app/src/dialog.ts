import { invoke } from '@tauri-apps/api/core';
import type { Filter } from './api';
type O = { title?: string; filters?: Filter[]; defaultPath?: string; directory?: boolean };
export const open = (o: O) => invoke<string | null>('plugin:dialog|open', { options: o });
export const save = (o: O) => invoke<string | null>('plugin:dialog|save', { options: o });
