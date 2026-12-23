// Stands in for @tauri-apps/api/core in the web demo: the same commands, run by
// the real Rust core compiled to WebAssembly. Nothing leaves the page.
import { loadCore } from './core';
import { samples } from './samples';
import { resolveLanguage } from './i18n';
import url from '../demo/op_web.wasm?url';

// The website passes its own language, so that the sample event matches it.
const query = new URLSearchParams(location.search);
const asked = query.get('lang');
if (asked) localStorage.setItem('language', asked);
const chinese = resolveLanguage(asked ?? navigator.language).startsWith('zh');
const KEY = `open-pairing-demo-${chinese ? 'zh' : 'en'}`;

const core = (async () => {
  const call = await loadCore(await (await fetch(url)).arrayBuffer());
  // A reload, or the big screen in its own tab, carries on where this left off.
  const saved = sessionStorage.getItem(KEY);
  const seed = samples(chinese ? 'zh' : 'en');
  call({ load: { all: saved ? JSON.parse(saved) : seed } });
  return call;
})();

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
    case 'save_card':
      return download(new Blob([new Uint8Array(args.bytes as Uint8Array)]), `${args.name}.${args.extension === 'json' ? 'template' : 'card'}.${args.extension}`) as T;
    case 'set_sharing':
      if (args.index === null) return null as T;
      throw 'webDemo';
    case 'open_screen':
      window.open(`?screen=${args.index}`);
      return undefined as T;
  }
  const call = await core;
  if (command === 'qr_code') return call<T>({ qr_code: args });
  const value = call<unknown>({ [command]: args });
  if (command === 'export') {
    const { name, text } = value as { name: string; text: string };
    return download(new Blob([text]), name) as T;
  }
  // A recorded result is stored with the `list` that follows it shortly.
  if (command !== 'record_result') sessionStorage.setItem(KEY, JSON.stringify(call({ save: {} })));
  return value as T;
}
