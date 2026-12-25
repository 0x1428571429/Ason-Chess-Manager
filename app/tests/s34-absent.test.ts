// S34 P40 and P42: an absence nobody entered, and points, which are only ever
// worked out. Invented players only.
import { expect, test } from 'bun:test';
import { bench, list } from './s34';

type Check = { id: string; players: number[] };

/** Two rounds of eight, player 1 losing the last by forfeit; what the pairing checks (S06) say. */
async function forfeited(absent: boolean) {
  const b = await bench();
  b.make({ players: list(8) });
  b.round(0);
  b.change('pair', { index: 0 });
  b.all[0]!.rounds[1]!.boards.forEach((board, at) => {
    b.change('set_result', { index: 0, round: 1, board: at, result: board.white === 1 ? 'blackForfeitWin' : board.black === 1 ? 'whiteForfeitWin' : 'draw' });
  });
  if (absent) b.change('set_absences', { index: 0, number: 1, changes: [[3, 'zero']], note: '', overrule: false });
  return b;
}
const checks = async (b: Awaited<ReturnType<typeof bench>>) => {
  const { loadCore } = await import('../src/lib/core');
  const { readFileSync } = await import('node:fs');
  const core = await loadCore(new Uint8Array(readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url))).buffer);
  core({ load: { all: b.all } });
  return core<Check[]>({ checks: { index: 0, known: {} } });
};

test('S34 T-Q-P40-N a forfeit with no absence entered is asked about before pairing', async () => {
  expect((await checks(await forfeited(false))).find((c) => c.id === 'unknown_absence')?.players).toEqual([1]);
});

test('S34 T-Q-P40-B one forfeit is enough to be asked, though not yet P41', async () => {
  const b = await forfeited(false);
  expect(b.ids(0)).not.toContain('p41');
  expect((await checks(b)).map((c) => c.id)).toContain('unknown_absence');
});

test('S34 T-Q-P40-E an absence already entered is not asked about', async () => {
  expect((await checks(await forfeited(true))).map((c) => c.id)).not.toContain('unknown_absence');
});

const ties = (b: Awaited<ReturnType<typeof bench>>, codes: string[]) => {
  const t = b.all[0]!;
  b.change('set_options', {
    index: 0, info: t.info, rounds: t.roundsPlanned, cycles: t.cycles, protectClub: t.protectClub, accelerated: t.accelerated, rateSpecial: t.rateSpecial,
    tieBreaks: codes.map((code) => ({ code, modifier: 'NONE' })),
  });
};

test('S34 T-Q-P42-N a column of points typed by hand does not exist', async () => {
  const b = await forfeited(false);
  expect(() => ties(b, ['PTS'])).toThrow();
});

test('S34 T-Q-P42-B real tie-breaks are saved', async () => {
  const b = await forfeited(false);
  ties(b, ['BH', 'SB']);
  expect(b.all[0]!.tieBreaks.map((x) => x.code)).toEqual(['BH', 'SB']);
});

test('S34 T-Q-P42-E points added among the tie-breaks cannot be saved', async () => {
  const b = await forfeited(false);
  const before = b.all[0]!.tieBreaks;
  expect(() => ties(b, [...before.map((x) => x.code), 'PTS'])).toThrow();
  expect(b.all[0]!.tieBreaks).toEqual(before);
});
