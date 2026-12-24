// S08: the two refusals the screens do not let anyone run into: a second
// download while one runs, and an update with a doubt left open.
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { loadCore } from '../src/lib/core';
import { cancelDownload, download } from '../src/lib/webDownload';
import { zh } from '../src/locales/zh';

test('S08-E02: a second download is refused while one runs', async () => {
  const real = globalThis.fetch;
  globalThis.fetch = ((_: unknown, init?: RequestInit) => new Promise((_done, fail) => {
    init?.signal?.addEventListener('abort', () => fail(new Error('stopped')));
  })) as typeof fetch;
  try {
    const first = download('https://lists.invalid/a', '2026-12-10', async () => null);
    await expect(download('https://lists.invalid/a', '2026-12-10', async () => null)).rejects.toBe('downloading');
    cancelDownload();
    await expect(first).rejects.toBe('cancelled');
  } finally {
    globalThis.fetch = real;
  }
  expect(zh.downloading).toBe('正在下载，请稍候。');
});

test('S08-E05: an update with a doubt not decided is refused', async () => {
  const core = await loadCore(new Uint8Array(readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url))).buffer);
  core({ load: { all: [] } });
  core({ create: { name: 'T', system: 'swiss', rounds: 5 } });
  core({ add_players: { index: 0, text: '王伟' } });
  const row = (id: number, rating: number) => [String(id).padEnd(15), 'Wang, Wei'.padEnd(61), 'CHN '.padEnd(4), 'M   ', ' '.repeat(10), String(rating).padEnd(6), '2014'].join('');
  const head = ['ID Number'.padEnd(15), 'Name'.padEnd(61), 'Fed '.padEnd(4), 'Sex '.padEnd(4), 'Tit  WTit ', 'SRtng '.padEnd(6), 'B-day'].join('');
  core.stage(new TextEncoder().encode(`${head}\n${row(9100001, 1500)}\n${row(9100002, 1600)}\n`));
  core({ rating_import: { upload: { kind: 'fide', origin: { date: '2026-12-10', month: '2026-12' } } } });
  const refresh = { kind: 'refresh', choices: {}, fields: ['rating'], resort: false, at: '' };
  expect(() => core({ rating_edit: { index: 0, edit: refresh } })).toThrow('undecided');
  expect(zh.undecided).toBe('还有需要确认的棋手没有选。');
});
