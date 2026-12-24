// The web app's core. A change is answered only after it is stored, as the
// desktop app does with its file.
import { read, write } from './browserStore';
import { loadCore, type Core } from './core';
import { rating } from './ratingWorker';

export type ToApp = { start: { wasm: string; readOnly: boolean } } | { id: number; command: string; args: object };
export type FromApp = { id: number; value?: unknown; error?: string };

/** Commands that leave the data as it was. */
const READS = new Set(['list', 'changes', 'qr_code', 'preview_trf', 'trf_check', 'engine_says', 'check_adjust',
  'verify_round', 'checks', 'checklist', 'pgn_preview', 'pgn_view', 'standings_after', 'explain', 'player_card',
  'statistics', 'report', 'export', 'entered_names', 'number_changes', 'rating_query']);

let core: Promise<Core>;
/** The big screen never writes; it reads what the other tab stored. */
let readOnly = false;

let writing: Promise<void> = Promise.resolve();
let waiting: Promise<void> | undefined;
/** Changes made while a write runs share the next one. */
function store(call: Core): Promise<void> {
  waiting ??= writing.catch(() => {}).then(() => {
    waiting = undefined;
    writing = write(call({ save: {} }));
    return writing;
  });
  return waiting;
}

self.onmessage = async ({ data }: MessageEvent<ToApp>) => {
  if ('start' in data) {
    readOnly = data.start.readOnly;
    core = (async () => {
      const call = await loadCore(await (await fetch(data.start.wasm)).arrayBuffer());
      // A load that fails rejects every later command: nothing is written over.
      call({ load: { all: await read() } });
      return call;
    })();
    return;
  }
  const { id, command, args } = data;
  try {
    const call = await core;
    if (readOnly) {
      if (!READS.has(command)) throw 'alreadyOpen';
      call({ load: { all: await read() } });
    }
    const lists = command.startsWith('rating_');
    const value = lists ? await rating(call, command, args as Record<string, unknown>, 'ratings') : call<unknown>({ [command]: args });
    // The lists are stored apart from the events.
    if (!READS.has(command) && command !== 'rating_manage' && command !== 'rating_import') {
      await store(call).catch(() => { throw 'notStored'; });
    }
    self.postMessage({ id, value } satisfies FromApp);
  } catch (error) {
    self.postMessage({ id, error: String(error) } satisfies FromApp);
  }
};
