import { api, pick } from './api';
import { t } from './i18n';
/** Ziel für eine Ausgabe wählen, benannt nach dem Buch. */
export const target = async (ext: string, name: string) => pick({ mode: 'save', title: t('Speichern unter'), name: `${await api<string>('export.name')}${name}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
