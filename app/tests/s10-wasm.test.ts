// T-C-135: the WebAssembly build against what the native build recorded
// (crates/core/tests/s10_wasm.rs).
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import type { GameResult, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';

const file = (name: string) => readFileSync(new URL(name, import.meta.url));

test('T-C-135: 100 events pair and break ties the same in the browser', async () => {
  const core = await loadCore(new Uint8Array(file('../src/demo/op_web.wasm')).buffer);
  const send = (name: string, args: object = {}) => core<Tournament[]>({ [name]: args });
  const made = Array.from({ length: 100 }, (_, n) => {
    send('load', { all: [] });
    send('create', { name: 'Sample Open', system: 'swiss', rounds: 4 });
    let all = send('add_players', { index: 0, text: Array.from({ length: 6 + (n % 9) }, (_, i) => `Player ${i + 1}, ${2399 - i}`).join('\n') });
    for (let round = 0; round < 4; round++) {
      all = send('pair', { index: 0 });
      all[0].rounds[round].boards.forEach((_, board) => {
        const result = (['whiteWins', 'draw', 'blackWins'] satisfies GameResult[])[(n + round * 7 + board * 3 + board * board) % 3];
        all = send('set_result', { index: 0, round, board, result });
      });
    }
    return { pairs: all[0].rounds.map((r) => r.boards.map((g) => [g.white, g.black])), standings: all[0].standings };
  });
  expect(made).toEqual(JSON.parse(file('../../fixtures/s10-wasm.json').toString('utf8')));
});
