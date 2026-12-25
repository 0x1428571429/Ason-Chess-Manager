// Stands in for @tauri-apps/api/core in the web demo: the same commands, run by
// the real Rust core compiled to WebAssembly. Nothing leaves the page.
import type { FromCore, ToCore } from './web.worker';
import { samples } from './samples';
import { resolveLanguage } from './i18n';
import { answer } from './webShared';
import url from '../demo/op_web.wasm?url';

// The website passes its own language, so that the sample event matches it.
const query = new URLSearchParams(location.search);
const asked = query.get('lang');
if (asked) localStorage.setItem('language', asked);
const chinese = resolveLanguage(asked ?? navigator.language).startsWith('zh');
const KEY = `open-pairing-demo-${chinese ? 'zh' : 'en'}`;

let worker: Worker;
const waiting = new Map<number, (reply: FromCore) => void>();
function start() {
  worker = new Worker(new URL('./web.worker.ts', import.meta.url), { type: 'module' });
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
}
start();

/** The engine cannot be told to stop, so the worker it runs in is ended. */
function cancel() {
  worker.terminate();
  for (const [id, reply] of waiting) reply({ id, error: 'pairingStopped' });
  waiting.clear();
  start();
}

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

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  // Stands in, in tests, for a file that cannot be written.
  if ((command === 'record_result' || command === 'set_absences') && '__WRITE_ERROR__' in window) throw window.__WRITE_ERROR__;
  if (command === 'cancel_pair') return cancel() as T;
  return answer<T>(command, args, (name, rest) => {
    // The demo has no file of its own, and no second copy of it.
    if (name === 'save_status') return Promise.resolve({ readOnly: false, unsaved: false, damaged: null, backup: null, backupFailed: false, savedAt: 0, backupAt: 0 } as never);
    if (name === 'qr_code') return ask({ qr_code: rest });
    if (name === 'export') return ask({ export: rest });
    // A recorded result is stored with the `list` that follows it shortly.
    return ask({ [name]: rest }, !['record_result', 'entered_names', 'number_changes', 'report', 'pgn_preview', 'pgn_view', 'check_adjust', 'verify_round',
      'rating_query', 'rating_manage', 'rating_import', 'shelf_read', 'organize_read', 'team_view', 'category_view', 'pair_preview', 'pair_conflicts', 'pairing_explain', 'pairing_why_not', 'pairing_candidates', 'online_read', 'deviations', 'post_report', 'checker_read', 'federation', 'filing_view', 'filing_pack'].includes(name));
  });
}
