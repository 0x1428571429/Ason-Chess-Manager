// Stands in for @tauri-apps/api/core in the web app: the desktop app's screens,
// the same Rust core as WebAssembly, and the data kept in this browser.
import type { FromApp, ToApp } from './webApp.worker';
import { answer } from './webShared';
import { actionOf, chordOf, loadBindings } from './shortcuts';
import url from '../demo/op_web.wasm?url';

const screen = new URLSearchParams(location.search).get('screen') !== null;

// F5 reloads, Mod+P prints the page, Mod+S saves it: a key bound in the app is
// the app's, also where it has nothing to do, as in the desktop window.
window.addEventListener('keydown', (event) => {
  const chord = chordOf(event);
  const action = actionOf(loadBindings(), chord);
  if (!chord || !action || !/^(Mod|Alt)\+|^F\d/.test(chord)) return;
  const typing = event.target instanceof Element && event.target.matches('textarea, input:not([type=checkbox]):not([type=radio])');
  // A field keeps its own undo.
  if (!(typing && (action === 'undo' || action === 'redo'))) event.preventDefault();
});

// Keeps the app's files for when there is no network.
// A browser that refuses still runs the app, only not without a network.
if (import.meta.env.PROD) void navigator.serviceWorker?.register('./sw.js').catch(() => {});

// One tab writes. A second one would silently undo the first one's changes.
const owner = screen ? Promise.resolve(false) : new Promise<boolean>((resolve) => {
  void navigator.locks.request('ason-chess-manager', { ifAvailable: true }, (lock) => {
    resolve(lock !== null);
    // Held until the tab closes.
    return lock ? new Promise(() => {}) : undefined;
  });
});

let worker: Worker;
const waiting = new Map<number, (reply: FromApp) => void>();
const start = () => owner.then((mine) => {
  // Asks the browser not to clear the data when space runs short.
  if (mine) void navigator.storage?.persist?.();
  worker = new Worker(new URL('./webApp.worker.ts', import.meta.url), { type: 'module' });
  worker.onmessage = ({ data }: MessageEvent<FromApp>) => {
    waiting.get(data.id)?.(data);
    waiting.delete(data.id);
  };
  worker.postMessage({ start: { wasm: new URL(url, location.href).href, readOnly: !mine } } satisfies ToApp);
});
let started = start();

/** The engine cannot be told to stop, so the worker it runs in is ended; the
 *  next one reads what is stored. */
function cancel() {
  worker.terminate();
  for (const [id, reply] of waiting) reply({ id, error: 'pairingStopped' });
  waiting.clear();
  started = start();
}

// The tab that writes tells the others, and comes forward when one asks.
const others = new BroadcastChannel('ason-chess-manager');
others.onmessage = ({ data }: MessageEvent<'saved' | 'focus'>) => {
  if (data === 'saved') window.dispatchEvent(new Event('other-saved'));
  else void owner.then((mine) => { if (mine) window.focus(); });
};

let asks = 0;
async function ask<T>(command: string, args: Record<string, unknown>): Promise<T> {
  await started;
  if (command === 'focus_other') return others.postMessage('focus') as T;
  // Only the page may ask for a folder; 'pick' stands for asking.
  if (command === 'set_backup' && args.folder === 'pick') {
    args = { folder: await (window as unknown as { showDirectoryPicker: (o: object) => Promise<unknown> }).showDirectoryPicker({ mode: 'readwrite' }) };
  }
  const id = ++asks;
  return new Promise((done, failed) => {
    waiting.set(id, (reply) => {
      // A read by the writing tab changes nothing the others would have to read.
      if (!screen && !/^(list|save_status|shelf_read|organize_read)$/.test(command)) void owner.then((mine) => { if (mine) others.postMessage('saved'); });
      if (reply.error !== undefined) return failed(reply.error);
      done(reply.value as T);
    });
    worker.postMessage({ id, command, args } satisfies ToApp);
  });
}

export function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (command === 'cancel_pair') return Promise.resolve(cancel() as T);
  return answer<T>(command, args, ask);
}
