// The web demo's core lives here, off the thread that draws: working out the
// standings of a big event never delays the next key.
import { loadCore } from './core';
import { load, rating, wantsLists } from './ratingWorker';
import { stamp, withCopy } from './shelfWorker';
import type { Out } from './browserStore';

export type ToCore = { id: number; request: object; save?: boolean } | { start: { wasm: string; all: object[] } };
export type FromCore = { id: number; value?: unknown; saved?: unknown; error?: string };

let core: ReturnType<typeof loadCore>;
/** The demo keeps its snapshots only as long as the page is open. */
const copies = new Map<string, string>();

// Messages are taken in the order they were sent: each waits for the same promise.
self.onmessage = async ({ data }: MessageEvent<ToCore>) => {
  if ('start' in data) {
    core = (async () => {
      const call = await loadCore(await (await fetch(data.start.wasm)).arrayBuffer());
      call({ load: { all: data.start.all } });
      return call;
    })();
    return;
  }
  const { id, request, save } = data;
  try {
    const call = await core;
    const [command, args] = Object.entries(request)[0] as [string, Record<string, unknown>];
    stamp(call);
    if (command.startsWith('shelf')) await withCopy(args, async (copy) => copies.get(copy));
    if (wantsLists(command, args)) await load(call, 'demo-ratings');
    const value = command.startsWith('rating_') ? await rating(call, command, args, 'demo-ratings') : call<unknown>(request);
    const out = call<Out>({ out: {} });
    for (const [copy, made] of out.blobs) copies.set(copy, made);
    for (const copy of out.dropped) copies.delete(copy);
    self.postMessage({ id, value, saved: save ? call({ save: {} }) : undefined } satisfies FromCore);
  } catch (error) {
    self.postMessage({ id, error: String(error) } satisfies FromCore);
  }
};
