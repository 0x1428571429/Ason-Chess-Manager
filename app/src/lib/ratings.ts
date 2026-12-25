// The rating lists as the screens use them.
import { configListUrl, refreshConfig } from './filingConfig';
import { invoke, type Tournament } from './api';

export type Kind = 'standard' | 'rapid' | 'blitz';

export interface Entry {
  fideId: number | null; nationalId: string; name: string; latinName: string; federation: string; sex: string; title: string;
  standard: number | null; rapid: number | null; blitz: number | null; k: number | null; rapidK: number | null; blitzK: number | null;
  birth: string; club: string; source: string;
}
export interface Version {
  id: number; source: string; url: string; date: string; month: string; sha256: string;
  count: number; skipped: number; etag: string; lastModified: string;
}
export interface State {
  meta: { versions: Version[]; current: Record<string, number>; order: string[] };
  sources: string[];
  /** The version ratings are taken from, "FIDE 2026-12". */
  label: string;
  /** The month of a list that is too old. */
  stale: string | null;
  excess: { source: string; count: number; oldest: string }[];
}
export type Field = 'nationalId' | 'fideId' | 'name' | 'latinName' | 'federation' | 'sex' | 'title' | 'standard' | 'rapid' | 'blitz' | 'birth' | 'club' | 'k';
export const FIELDS: Field[] = ['nationalId', 'fideId', 'name', 'latinName', 'federation', 'sex', 'title', 'standard', 'rapid', 'blitz', 'birth', 'club', 'k'];
export interface Preview { headings: string[]; rows: string[][]; mapping: Record<string, Field>; known: boolean }
export interface Filter { federation: string; club: string; min: number | null; max: number | null; sex: string; bornFrom: number | null; bornTo: number | null }
export interface Doubt {
  number: number; name: string; candidates: Entry[];
  kind: 'namesakes' | 'ambiguous' | 'nameOnly' | 'idConflict' | 'idGone' | 'notFound';
  count?: number; year?: number; own?: string; other?: string;
}
export interface Change { field: string; before: string; after: string }
export interface Refresh {
  updates: { number: number; name: string; changes: Change[] }[];
  confirm: Doubt[]; missing: Doubt[]; unchanged: number; version: string;
}
export interface Choice { fideId: number | null; nationalId: string }
export interface Similar { place: number; number: number; name: string; birth: string }

export const today = () => new Date().toLocaleDateString('sv-SE');

const query = <T>(query: object, index?: number) => invoke<T>('rating_query', { index: index ?? null, query });
export const state = () => query<State>({ kind: 'state', today: today() });
export const search = (text: string, rating: Kind) => query<Entry[]>({ kind: 'search', query: text, rating });
export const filtered = (filter: Filter, rating: Kind) => query<{ found: Entry[]; total: number }>({ kind: 'filtered', filter, rating });
export const byIds = (text: string) => query<{ found: Entry[]; unknown: string[] }>({ kind: 'byIds', text });
export const refreshPreview = (index: number) => query<Refresh>({ kind: 'refresh' }, index);
export const similar = (index: number, candidates: { name: string; birth: string }[], text = '') => query<Similar[]>({ kind: 'similar', candidates, text }, index);
export const without = (text: string, places: number[]) => query<string>({ kind: 'without', text, places });
export const serverState = (etag: string, lastModified: string) => query<{ same: boolean; month: string }>({ kind: 'server', etag, lastModified });

export const manage = (change: object) => invoke<void>('rating_manage', { change });
export const edit = (index: number, edit: object) => invoke<Tournament[]>('rating_edit', { index, edit });

/** A file the page has read. The desktop app takes the bytes as they are. */
export function importBytes<T = Version>(upload: object, bytes: Uint8Array): Promise<T> {
  if (!('__TAURI_INTERNALS__' in window)) return invoke<T>('rating_import', { upload, bytes });
  return invoke<T>('rating_import', bytes as never, { headers: { upload: encodeURIComponent(JSON.stringify(upload)) } } as never);
}
export const importFide = (bytes: Uint8Array) => importBytes({ kind: 'fide', origin: { date: today() } }, bytes);
export const importNational = (name: string, mapping: Record<string, Field>, bytes: Uint8Array) =>
  importBytes({ kind: 'national', name, mapping, origin: { date: today() } }, bytes);
export const previewFile = (bytes: Uint8Array) => importBytes<Preview>({ kind: 'preview' }, bytes);

const DEFAULT_URL = 'https://ratings.fide.com/download/players_list.zip';
export const listUrl = () => localStorage.getItem('ratingUrl') || configListUrl() || DEFAULT_URL;
export const setListUrl = (url: string) => (url.trim() && url.trim() !== DEFAULT_URL ? localStorage.setItem('ratingUrl', url.trim()) : localStorage.removeItem('ratingUrl'));
export const checkServer = (url: string) => invoke<{ etag: string; lastModified: string }>('rating_check', { url });
/** A download that fails is tried once more where a newer federations file says it now is (S22 T-F21). */
export const downloadList = async (url: string) => {
  const get = (from: string) => invoke<Version>('rating_download', { url: from, today: today() });
  try {
    return await get(url);
  } catch (reason) {
    if (reason === 'cancelled' || localStorage.getItem('ratingUrl') || !(await refreshConfig())) throw reason;
    const moved = configListUrl();
    if (!moved || moved === url) throw reason;
    return get(moved);
  }
};
export const downloadProgress = () => invoke<{ received: number; total: number } | null>('rating_progress');
export const cancelDownload = () => invoke<void>('rating_cancel');
