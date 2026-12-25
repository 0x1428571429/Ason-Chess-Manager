// S34 T-Q-11: what the checks cost on the largest events. Invented players only.
import { expect, test } from '@playwright/test';
import { event } from './event';

test('S34 T-Q-11 2000 players, 9 rounds: publish checks within 200 ms, one entry within 5 ms', async () => {
  test.setTimeout(300_000);
  const made = await event(9, 2000, 9);
  for (let board = 1; board <= 1000; board++) made.set(9, board, 'draw');
  const took = (run: () => unknown) => {
    const times = [0, 1, 2].map(() => { const at = performance.now(); run(); return performance.now() - at; });
    return times.sort((a, b) => a - b)[1]!;
  };
  const all = took(() => made.send('quality', { index: 0, today: '2026-12-24', account: 'Org' }));
  const one = took(() => made.send('quality_draft', { players: [], text: 'Sample, Anna, 1500' }));
  console.log(`publish checks ${all.toFixed(1)} ms, one entry ${one.toFixed(2)} ms`);
  expect(all).toBeLessThanOrEqual(200);
  expect(one).toBeLessThanOrEqual(5);
});
