// S34 4.3: results, seats and what may be published. Invented players only.
import { expect, test } from 'bun:test';
import { zh as words } from '../src/locales/quality/zh'; import { bench, list, zh } from './s34';
import { guarding, sentence } from '../src/lib/quality';

async function played(rounds: number, players = 8, planned = 9) {
  const b = await bench();
  b.make({ players: list(players), rounds: planned, info: { startDate: '2026-12-20', endDate: '2026-12-28' } });
  for (let i = 0; i < rounds; i++) b.round(0);
  return b;
}

/** The same event with one player put at a second board, as only a file edited by hand can. */
async function seatedTwice(bye: boolean) {
  const b = await played(1, bye ? 7 : 8);
  const all = structuredClone(b.all);
  const round = all[0]!.rounds[0]!;
  if (bye) round.byes[0]!.player = round.boards[0]!.white;
  else round.boards[1]!.white = round.boards[0]!.white;
  b.change('load', { all });
  return b;
}

test('S34 T-Q-P38-N a player on two boards of a round bars publication', async () => {
  const b = await seatedTwice(false);
  expect(b.says(0, 'p38')).toContain('第 1 台和第 2 台');
  expect(b.one(0, 'p38')!.level).toBe('must');
  expect(b.publish(0).refused).toBe('quality');
  // Entered by hand, the same is refused outright.
  const clean = await played(0);
  expect(() => clean.change('pair_by_hand', { index: 0, boards: [[1, 2], [1, 3]], byes: [] })).toThrow();
});

test('S34 T-Q-P38-B a game and a bye in one round are caught the same way', async () => {
  const b = await seatedTwice(true);
  expect(b.says(0, 'p38')).toContain('轮空');
  expect(b.publish(0).refused).toBe('quality');
});

test('S34 T-Q-P38-E one seat each says nothing', async () => {
  const b = await played(2, 7);
  expect(b.ids(0)).not.toContain('p38');
});

test('S34 T-Q-P39-B boards numbered on end say nothing', async () => {
  const b = await played(1, 40);
  expect(b.all[0]!.rounds[0]!.boards).toHaveLength(20);
  expect(b.ids(0)).not.toContain('p39');
});

test('S34 T-Q-P39-E a gap in the numbering is no repeat', async () => {
  const b = await played(0);
  b.change('pair', { index: 0 });
  b.change('adjust', { index: 0, round: 1, op: { op: 'unpair', board: 1 }, consent: { force: true, reason: 'x', at: '2026-12-24' } });
  expect(b.ids(0)).not.toContain('p39');
});

/** Player `number` loses the last `rounds` by forfeit. */
async function forfeits(rounds: number, played_ = 3) {
  const b = await played(0);
  for (let r = 0; r < played_; r++) {
    b.change('pair', { index: 0 });
    b.all[0]!.rounds[r]!.boards.forEach((board, at) => {
      const late = r >= played_ - rounds && (board.white === 1 || board.black === 1);
      b.change('set_result', { index: 0, round: r, board: at, result: late ? (board.white === 1 ? 'blackForfeitWin' : 'whiteForfeitWin') : 'draw' });
    });
  }
  return b;
}

test('S34 T-Q-P41-N two forfeits running without withdrawal are asked about before pairing', async () => {
  const b = await forfeits(2);
  expect(b.says(0, 'p41')).toContain('连续 2 轮弃权');
  expect(guarding(b.find(0), 'pairing').map((f) => f.id)).toContain('p41');
});

test('S34 T-Q-P41-B one forfeit is not yet two', async () => {
  expect((await forfeits(1)).ids(0)).not.toContain('p41');
});

test('S34 T-Q-P41-E a withdrawn player is not asked about', async () => {
  const b = await forfeits(2);
  b.change('withdraw', { index: 0, number: 1, from: 4, counts: true });
  expect(b.ids(0)).not.toContain('p41');
});

test('S34 T-Q-P43-N games without a result are counted before publication', async () => {
  const b = await played(5);
  b.round(0, 2);
  expect(b.says(0, 'p43')).toBe(zh('qcP43', 6, 2));
  expect(guarding(b.find(0), 'publish').map((f) => f.id)).toContain('p43');
});

test('S34 T-Q-P43-B a finished round is said to go out with its standings', async () => {
  const b = await played(6);
  expect(b.says(0, 'p43')).toBe(zh('qcP43Done', 6));
  b.publish(0);
  const data = b.online<{ standings: { afterRound: number }[] }>(0, { op: 'data', number: b.all[0]!.office!.online!.number });
  expect(data.standings.at(-1)!.afterRound).toBe(6);
});

test('S34 T-Q-P43-E the data never shows pairings of round 6 beside standings without round 5', async () => {
  const b = await played(5);
  b.round(0, 1);
  b.publish(0);
  const data = b.online<{ rounds: { round: number; status: string }[]; standings: { afterRound: number }[] }>(0, { op: 'data', number: b.all[0]!.office!.online!.number });
  expect(data.rounds.at(-1)).toMatchObject({ round: 6, status: 'in_progress' });
  expect(data.standings.at(-1)!.afterRound).toBe(5);
});

test('S34 T-Q-P46-N results missing before a report say how far it reaches', async () => {
  const b = await played(2);
  b.round(0, 2);
  const f = b.one(0, 'p46')!;
  expect(sentence(zh, f, b.all[0]!)).toBe(zh('qcP46', 2, 2));
  expect(guarding(b.find(0), 'export').map((x) => x.id)).toContain('p46');
});

test('S34 T-Q-P46-B every result in says nothing', async () => {
  expect((await played(3)).ids(0)).not.toContain('p46');
});

test('S34 T-Q-P46-E a round not yet paired is not missing', async () => {
  expect((await played(5, 16)).ids(0)).not.toContain('p46');
});

test('S34 T-Q-P52-N a practice event cannot be published', async () => {
  const b = await played(1);
  b.act(0, { do: 'kind', kind: 'practice' });
  expect(b.says(0, 'p52')).toBe(zh('qcP52', zh('qcKindPractice')));
  expect(b.publish(0).refused).toBe('quality');
});

test('S34 T-Q-P52-B made a real event it can be published', async () => {
  const b = await played(1);
  b.act(0, { do: 'kind', kind: 'practice' });
  b.act(0, { do: 'kind', kind: '' });
  expect(b.publish(0).refused).toBeUndefined();
});

test('S34 T-Q-P52-E a test event is barred with its own word', async () => {
  const b = await played(1);
  b.act(0, { do: 'kind', kind: 'test' });
  expect(b.says(0, 'p52')).toContain('测试');
  expect(b.publish(0).refused).toBe('quality');
});

test('the words for two boards of one number, which no event can be brought to hold', () => {
  const finding = { id: 'p39', level: 'must' as const, when: [], params: { round: 2, board: 3 }, players: [], keys: [] };
  const t = (key: string, ...values: (string | number)[]) => values.reduce<string>((out, v, i) => out.replace(`{${'nmk'[i]}}`, String(v)), words[key as keyof typeof words]);
  expect(sentence(t, finding, { players: [] } as unknown as Parameters<typeof sentence>[2])).toBe('第 2 轮有两个第 3 台。');
});
