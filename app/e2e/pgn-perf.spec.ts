// PGN spec (S23): T08 and T-C-158 [P], in the web build and its wasm core.
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { loadCore } from '../src/lib/core';
import { event, open } from './event';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));

// Forty moves of a closed Ruy Lopez and some knight hops.
const MOVES = '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7 11. Nbd2 Bb7 12. Bc2 Re8 13. Nf1 Bf8 14. Ng3 g6 15. a4 c5 16. d5 c4 17. Bg5 h6 18. Be3 Nc5 19. Qd2 h5 20. Bg5 Bg7 '
  + Array.from({ length: 20 }, (_, i) => `${i + 21}. ${i % 2 ? 'Kg1 Kg8' : 'Kh2 Kh7'}`).join(' ');

test('T08: 10000 games are read and imported within 5 s', async ({ page }) => {
  test.setTimeout(180_000);
  // Ten rounds of 1000 boards, written straight into the saved event.
  const small = await event(1, 4);
  const [made] = small.saved() as [Record<string, unknown> & { players: object[] }];
  const player = made.players[0];
  made.players = Array.from({ length: 2000 }, (_, i) => ({ ...player, name: `Player ${i + 1}` }));
  const pair = (r: number, b: number) => [b + 1, 1001 + ((b + r) % 1000)];
  made.rounds = Array.from({ length: 10 }, (_, r) => ({
    boards: Array.from({ length: 1000 }, (_, b) => ({ white: pair(r, b)[0], black: pair(r, b)[1], result: null, manual: false })),
    byes: [],
  }));
  const games = Array.from({ length: 10_000 }, (_, i) => {
    const [r, b] = [Math.floor(i / 1000), i % 1000];
    const [white, black] = pair(r, b);
    return `[Round "${r + 1}.${b + 1}"]\n[White "Player ${white}"]\n[Black "Player ${black}"]\n[Result "1/2-1/2"]\n\n${MOVES} 1/2-1/2\n`;
  }).join('\n');

  await open(page, { ...small, saved: () => [made] });
  await page.getByRole('tab', { name: '设置' }).click();
  await page.getByRole('button', { name: '导入 PGN…' }).click();
  const dialog = page.getByRole('dialog', { name: '导入 PGN' });
  const started = Date.now();
  await dialog.locator('input[type=file]').setInputFiles({ name: 'games.pgn', mimeType: 'application/x-chess-pgn', buffer: Buffer.from(games) });
  await dialog.getByRole('button', { name: '导入 10000 局' }).click({ timeout: 30_000 });
  await expect(dialog).toBeHidden({ timeout: 30_000 });
  const taken = Date.now() - started;
  console.log(`10000 games: ${taken} ms`);
  expect(taken).toBeLessThanOrEqual(5000);
});

test('T-C-158: random input never crashes the reader or holds it for 1 s', async () => {
  test.setTimeout(180_000);
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = (name: string, args: object) => core({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system: 'swiss', rounds: 5 });
  send('add_players', { index: 0, text: 'Ann\nBea\nCid\nDee' });
  send('pair', { index: 0 });
  // Pieces of PGN thrown together, from a fixed seed; the Rust test runs 100 000.
  const PIECES = ['[', ']', '"', '{', '}', '(', ')', ';', '$', '\\', '\n', ' ', '.', '1-0', '*', 'e4', 'Nxe5', 'O-O', '=Q', '+', '#', '[Round "1.1"]\n', '[White "Ann"]\n', '[FEN "', '[SetUp "1"]\n', '8/8/', 'k', 'K', 'w', '-', '王', 'é', '\u0000', '999999999999'];
  let seed = 1;
  const next = (n: number) => { seed = (seed * 48271) % 0x7fffffff; return seed % n; };
  let slowest = 0;
  let refused = 0;
  for (let i = 0; i < 2000; i++) {
    const text = Array.from({ length: next(i % 100 ? 80 : 20_000) }, () => PIECES[next(PIECES.length)]).join('');
    const started = performance.now();
    try {
      send('pgn_preview', { index: 0, text, options: {} });
    } catch (reason) {
      // Only the answer for a file without a game; a crashed core says other things.
      expect(String(reason)).toContain('badFile');
      refused++;
    }
    slowest = Math.max(slowest, performance.now() - started);
  }
  console.log(`slowest input: ${slowest.toFixed(1)} ms, ${refused} refused`);
  expect(slowest).toBeLessThan(1000);
});
