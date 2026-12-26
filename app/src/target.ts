import { api, pick } from './api';
import { t } from './i18n';
/** Choose target for an issue named after the book. */
export const target = async (ext: string, name: string) => pick({ mode: 'save', title: t('Speichern unter'), name: `${await api<string>('export.name')}${name}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
