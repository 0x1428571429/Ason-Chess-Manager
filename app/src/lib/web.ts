// Stands in for @tauri-apps/api/core in the web demo: the same commands, run by
// the real Rust core compiled to WebAssembly. Nothing leaves the page.
import type { FromCore, ToCore } from './web.worker';
import { samples } from './samples';
import { resolveLanguage } from './i18n';
import url from '../demo/op_web.wasm?url';

// The website passes its own language, so that the sample event matches it.
const query = new URLSearchParams(location.search);
const asked = query.get('lang');
if (asked) localStorage.setItem('language', asked);
const chinese = resolveLanguage(asked ?? navigator.language).startsWith('zh');
const KEY = `open-pairing-demo-${chinese ? 'zh' : 'en'}`;

const worker = new Worker(new URL('./web.worker.ts', import.meta.url), { type: 'module' });
const waiting = new Map<number, (reply: FromCore) => void>();
worker.onmessage = ({ data }: MessageEvent<FromCore>) => {
  waiting.get(data.id)?.(data);
  waiting.delete(data.id);
};
// A reload, or the big screen in its own tab, carries on where this left off.
const saved = sessionStorage.getItem(KEY);
worker.postMessage({ start: {
  wasm: new URL(url, location.href).href,
  all: saved ? JSON.parse(saved) : samples(chinese ? 'zh' : 'en'),
} } satisfies ToCore);

/** Game scores can outgrow what the tab may store; then all but them is kept. */
function keep(saved: unknown) {
  try {
    sessionStorage.setItem(KEY, JSON.stringify(saved));
  } catch {
    sessionStorage.setItem(KEY, JSON.stringify(saved, (name, value: unknown) => (name === 'games' ? undefined : value)));
  }
}

let asks = 0;
/** One command to the core; `save` also keeps what the core holds afterwards. */
function ask<T>(request: object, save = false): Promise<T> {
  const id = ++asks;
  return new Promise((done, failed) => {
    waiting.set(id, (reply) => {
      if (reply.error !== undefined) return failed(reply.error);
      if (reply.saved) keep(reply.saved);
      done(reply.value as T);
    });
    worker.postMessage({ id, request, save } satisfies ToCore);
  });
}

const screen = query.get('screen');
if (screen !== null) Object.assign(window, { __SCREEN__: Number(screen) });

function download(blob: Blob, name: string) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  return name;
}

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  switch (command) {
    case 'sharing': return null as T;
    // Needs the desktop app, so it is not offered here.
    case 'event_code': return null as T;
    case 'online': return null as T;
    case 'withdrawn': case 'set_withdrawn': return null as T;
    case 'hidden_players': case 'set_hidden': return [] as T;
    case 'relay': return null as T;
    case 'set_relay': throw 'webDemo';
    case 'save_card':
      return download(new Blob([new Uint8Array(args.bytes as Uint8Array)]), `${args.name}.${args.extension === 'json' ? 'template' : 'card'}.${args.extension}`) as T;
    case 'set_sharing':
      if (args.index === null) return null as T;
      throw 'webDemo';
    case 'save_file':
      return download(new Blob([new Uint8Array(args.bytes as number[])]), `${args.name}.${args.extension === 'json' ? 'print.json' : args.extension}`) as T;
    case 'has_printer': return !('__NO_PRINTER__' in window) as T;
    case 'open_screen':
      window.open(`?screen=${args.index}`);
      return undefined as T;
  }
  if (command === 'qr_code') return ask<T>({ qr_code: args });
  if (command === 'export') {
    const { name, text } = await ask<{ name: string; text: string }>({ export: args });
    return download(new Blob([text]), name) as T;
  }
  // A recorded result is stored with the `list` that follows it shortly.
  return ask<T>({ [command]: args }, !['record_result', 'report', 'pgn_preview', 'pgn_view'].includes(command));
}
