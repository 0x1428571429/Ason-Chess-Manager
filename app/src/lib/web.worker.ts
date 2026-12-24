// The web demo's core lives here, off the thread that draws: working out the
// standings of a big event never delays the next key.
import { loadCore } from './core';
import { rating } from './ratingWorker';

export type ToCore = { id: number; request: object; save?: boolean } | { start: { wasm: string; all: object[] } };
export type FromCore = { id: number; value?: unknown; saved?: unknown; error?: string };

let core: ReturnType<typeof loadCore>;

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
    const value = command.startsWith('rating_') ? await rating(call, command, args, 'demo-ratings') : call<unknown>(request);
    self.postMessage({ id, value, saved: save ? call({ save: {} }) : undefined } satisfies FromCore);
  } catch (error) {
    self.postMessage({ id, error: String(error) } satisfies FromCore);
  }
};
