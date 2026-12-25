// The federation edition keeps its whole state in one record of its own, apart
// from the events (S22).
import { invoke } from './api';

const DATABASE = 'ason-federation';
const STORE = 'book';

function done<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function use<T>(mode: IDBTransactionMode, ask: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const open = indexedDB.open(DATABASE, 1);
  open.onupgradeneeded = () => { open.result.createObjectStore(STORE); };
  const database = await done(open);
  try {
    return await done(ask(database.transaction(STORE, mode).objectStore(STORE)));
  } finally {
    database.close();
  }
}

export interface Unmatched { number: number; name: string }
export interface Report { id: number; name: string; startDate: string; endDate: string; players: number; unmatched: Unmatched[]; status: 'pending' | 'accepted' | 'rejected' | 'rated'; note: string }
export interface Change { nationalId: string; name: string; before: number | null; after: number | null; games: number }
export interface Overview {
  reports: Report[]; twice: { submission: number; round: number; white: string; black: string }[];
  pending: number; accepted: number; rejected: number; locked: string | null; changes: Change[] | null;
}
export interface Book { code: string; name: string; quarterly: boolean; [key: string]: unknown }

export const loadBook = () => use<Book | undefined>('readonly', (s) => s.get('book')).catch(() => undefined);

/** One request to the core; what it changed is kept. */
export async function ask<T>(request: Record<string, unknown>): Promise<T> {
  const state = (await loadBook()) ?? null;
  const answer = await invoke<{ state?: Book; reply?: T; error?: string }>('federation', { state, request });
  if (answer.error) throw answer.error;
  await use('readwrite', (s) => s.put(answer.state, 'book'));
  return answer.reply as T;
}
