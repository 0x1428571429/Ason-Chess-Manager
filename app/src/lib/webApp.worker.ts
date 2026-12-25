// The web app's core. A change is answered only after it is stored, as the
// desktop app does with its file.
import { commit, read, readAt, readCopy, readLog, savedAt, write as put, type Out } from './browserStore';
import { loadCore, type Core } from './core';
import { load as loadLists, rating, wantsLists } from './ratingWorker';
import { stamp, withCopy } from './shelfWorker';

export type ToApp = { start: { wasm: string; readOnly: boolean } } | { id: number; command: string; args: object };
export type FromApp = { id: number; value?: unknown; error?: string };

/** Commands that leave the data as it was. */
const READS = new Set(['team_view', 'online_read', 'checker_read', 'post_report', 'list', 'changes', 'qr_code', 'preview_trf', 'trf_check', 'engine_says', 'check_adjust',
  'verify_round', 'checks', 'checklist', 'pgn_preview', 'pgn_view', 'standings_after', 'explain', 'player_card',
  'statistics', 'federation', 'filing_view', 'filing_pack', 'deviations', 'report', 'export', 'entered_names', 'number_changes', 'rating_query', 'shelf_read', 'organize_read', 'category_view', 'pair_preview', 'pair_conflicts',
  'pairing_explain', 'pairing_why_not', 'pairing_candidates',
  'quality', 'quality_draft', 'quality_hub']);
/** How soon a write that failed is tried again. */
const RETRY = 5000;

let core: Promise<Core>;
/** The big screen and a second tab never write; they read what the other stored. */
let readOnly = false;
let journalFailed = false;
/** The stored events cannot be read; when the newest snapshot was taken. */
let damaged: number | null = null;
let backupFailed = false;
let unsaved = false;

/** Taken from the core and not yet committed. */
const pending: Out = { lines: [], copies: [], blobs: [], dropped: [] };
let writing: Promise<void> = Promise.resolve();
let waiting: Promise<void> | undefined;
let again: ReturnType<typeof setTimeout> | undefined;

/** Changes made while a write runs share the next one. */
function store(call: Core): Promise<void> {
  waiting ??= writing.catch(() => {}).then(() => {
    waiting = undefined;
    writing = write(call);
    return writing;
  });
  return waiting;
}

async function write(call: Core) {
  const out = call<Out>({ out: {} });
  for (const key of ['lines', 'copies', 'blobs', 'dropped'] as const) pending[key].push(...(out[key] as never[]));
  const sent = { lines: pending.lines.length, copies: pending.copies.length, blobs: pending.blobs.length, dropped: pending.dropped.length };
  const all = call<object[]>({ save: {} });
  const copied = pending.blobs.length > 0;
  clearTimeout(again);
  try {
    await commit(all, pending);
  } catch (error) {
    unsaved = true;
    again = setTimeout(() => void store(call).catch(() => {}), RETRY);
    throw error;
  }
  unsaved = false;
  for (const key of ['lines', 'copies', 'blobs', 'dropped'] as const) pending[key].splice(0, sent[key]);
  if (copied) await backUp(all);
}

/** The second copy, in a folder the user picked. */
async function backUp(all: object[]) {
  const folder = await readAt('backup') as FileSystemDirectoryHandle | undefined;
  if (!folder) return;
  try {
    const file = await folder.getFileHandle(`ason-backup-${Date.now()}.json`, { create: true });
    const out = await file.createWritable();
    await out.write(JSON.stringify(all, null, 2));
    await out.close();
    await put(Date.now(), 'backupAt');
    backupFailed = false;
  } catch {
    backupFailed = true;
  }
}

async function load(call: Core) {
  stamp(call);
  const all = await read();
  const copies = await readLog('index').catch(() => []);
  // A journal that cannot be read is marked so by a line none holds.
  const journal = await readLog('journal').then((lines) => { journalFailed = false; return lines; },
    () => { journalFailed = true; return ['?']; });
  try {
    call({ load: { all, journal, copies, upgrade: !readOnly } });
    damaged = null;
  } catch (error) {
    const { ids, at } = call<{ ids: string[]; at: number }>({ newest: { copies } });
    if (!ids.length) throw error;
    call({ load: { all: [], journal, copies } });
    damaged = at;
  }
}

async function recover(call: Core) {
  const copies = await readLog('index');
  const { ids } = call<{ ids: string[] }>({ newest: { copies } });
  const all = [];
  for (const id of ids) {
    const data = await readCopy(id);
    if (data) all.push(JSON.parse(data) as object);
  }
  if (!all.length) throw 'badFile';
  call({ load: { all, journal: await readLog('journal').catch(() => []), copies, upgrade: true } });
  damaged = null;
  await store(call).catch(() => { throw 'notStored'; });
  return call({ list: {} });
}

self.onmessage = async ({ data }: MessageEvent<ToApp>) => {
  if ('start' in data) {
    readOnly = data.start.readOnly;
    core = (async () => {
      const call = await loadCore(await (await fetch(data.start.wasm)).arrayBuffer());
      // A load that fails rejects every later command: nothing is written over.
      await load(call);
      if (!readOnly && damaged === null) {
        call({ shelf: { call: 'purge' } });
        await store(call).catch(() => {});
      }
      return call;
    })();
    return;
  }
  const { id, command } = data;
  let args = data.args as Record<string, unknown>;
  try {
    const call = await core;
    const reads = READS.has(command);
    let value: unknown;
    if (command === 'save_status') {
      value = { readOnly, unsaved, damaged, backup: (await readAt('backup') as { name: string } | undefined)?.name ?? null, backupFailed, savedAt: await savedAt(), backupAt: (await readAt('backupAt') as number | undefined) ?? 0 };
    } else if (command === 'set_backup') {
      // The folder itself: the page has asked for it, only its handle keeps.
      if (readOnly) throw 'alreadyOpen';
      await put(args.folder ?? '', 'backup');
      // Another folder has no backup in it yet.
      await put(0, 'backupAt');
      backupFailed = false;
    } else {
      if (readOnly) {
        if (!reads) throw 'alreadyOpen';
        await load(call);
        call({ out: {} });
      } else if (journalFailed && command === 'shelf_read') {
        await load(call);
      }
      stamp(call);
      if (command === 'recover') {
        value = await recover(call);
      } else {
        if (damaged !== null && !reads) throw 'badFile';
        if (command.startsWith('shelf')) args = await withCopy(args, async (copy) => pending.blobs.find(([of]) => of === copy)?.[1] ?? readCopy(copy));
        if (wantsLists(command, args)) await loadLists(call, 'ratings');
        value = command.startsWith('rating_') ? await rating(call, command, args, 'ratings') : call<unknown>({ [command]: args });
        // The lists are stored apart from the events.
        if (!reads && command !== 'rating_manage' && command !== 'rating_import') {
          await store(call).catch(() => { throw 'notStored'; });
        }
      }
    }
    self.postMessage({ id, value } satisfies FromApp);
  } catch (error) {
    self.postMessage({ id, error: String(error) } satisfies FromApp);
  }
};
