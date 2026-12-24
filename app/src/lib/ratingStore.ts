// What is shown about the rating lists, shared by the screens that show it.
import { useEffect, useSyncExternalStore } from 'react';
import * as lists from './ratings';

export interface Snapshot {
  state?: lists.State;
  /** A download under way; `percent` is null once the bytes are in. */
  busy: { percent: number | null } | null;
  /** Why the last download did not finish: an error code of `rating_download`. */
  failed: string;
  /** The month of a newer list the server holds. */
  offered: string;
  /** Said after a check, an import or a cancel: a key and what goes in it. */
  said: { key: 'ratingNoNew' | 'ratingKept' | 'ratingCancelled' | 'ratingImported'; n?: string | number; date?: string } | null;
}

let snapshot: Snapshot = { busy: null, failed: '', offered: '', said: null };
const watching = new Set<() => void>();
const set = (change: Partial<Snapshot>) => {
  snapshot = { ...snapshot, ...change };
  watching.forEach((tell) => tell());
};

export const reload = () => lists.state().then((state) => set({ state }), (error) => set({ failed: String(error) }));

const fide = () => {
  const meta = snapshot.state?.meta;
  return meta?.versions.find((v) => v.id === meta.current.FIDE);
};

export async function download() {
  if (snapshot.busy) return;
  set({ busy: { percent: 0 }, failed: '', said: null, offered: '' });
  const timer = setInterval(() => void lists.downloadProgress().then((p) => {
    if (!p || !snapshot.busy) return;
    set({ busy: { percent: p.total ? (p.received >= p.total ? null : Math.floor((p.received * 100) / p.total)) : 0 } });
  }), 150);
  try {
    const version = await lists.downloadList(lists.listUrl());
    await reload();
    set({ said: { key: 'ratingImported', n: version.count } });
  } catch (error) {
    const kept = fide();
    if (String(error) === 'cancelled') set({ said: kept ? { key: 'ratingKept', n: kept.month } : { key: 'ratingCancelled' } });
    else set({ failed: String(error) });
  } finally {
    clearInterval(timer);
    set({ busy: null });
  }
}
export const cancel = () => void lists.cancelDownload();

export async function chooseFile(file: File) {
  set({ busy: { percent: null }, said: null });
  try {
    const version = await lists.importFide(new Uint8Array(await file.arrayBuffer()));
    set({ failed: '', offered: '' });
    await reload();
    set({ said: { key: 'ratingImported', n: version.count } });
  } catch (error) {
    set({ failed: String(error) });
  } finally {
    set({ busy: null });
  }
}

/** Asks the server whether it has a newer list, without fetching it. */
export async function check() {
  set({ failed: '', said: null, offered: '' });
  try {
    const { etag, lastModified } = await lists.checkServer(lists.listUrl());
    const server = await lists.serverState(etag, lastModified);
    const kept = fide();
    if (server.same && kept) set({ said: { key: 'ratingNoNew', n: kept.month, date: kept.date } });
    else set({ offered: server.month || lists.today().slice(0, 7) });
  } catch (error) {
    set({ failed: String(error) });
  }
}

export const reminds = () => localStorage.getItem('ratingRemind') !== 'off';
export const setReminds = (on: boolean) => (on ? localStorage.removeItem('ratingRemind') : localStorage.setItem('ratingRemind', 'off'));
export const notNow = () => {
  localStorage.setItem('ratingDismissed', snapshot.offered);
  set({ offered: '' });
};

let looked = false;
/** Once a run, from the first of a month on: is there a newer list? */
async function lookForNew() {
  if (looked) return;
  looked = true;
  const kept = fide();
  if (!kept || !reminds() || kept.month >= lists.today().slice(0, 7)) return;
  try {
    const { etag, lastModified } = await lists.checkServer(lists.listUrl());
    const server = await lists.serverState(etag, lastModified);
    if (!server.same && server.month > kept.month && localStorage.getItem('ratingDismissed') !== server.month) set({ offered: server.month });
  } catch {
    // Without a network nothing is said: nobody asked.
  }
}

export function useRatings() {
  const value = useSyncExternalStore((tell) => { watching.add(tell); return () => watching.delete(tell); }, () => snapshot);
  useEffect(() => { void reload().then(lookForNew); }, []);
  return value;
}
