import { expect, test } from 'bun:test';
import { DEFAULTS, playlistOf, presetFor, remaining, screens, type ShowData } from '../src/lib/show';

const data = (more: Partial<ShowData>): ShowData => ({ event: '', round: null, coming: null, finished: false, games: [], sitting: [], seats: [], standings: [], ...more });
const game = (result: string | null) => ({ board: 1, white: { name: 'A', rating: null, unit: null, id: null }, black: { name: 'B', rating: null, unit: null, id: null }, points: [0, 0] as [number, number], result });

test('S29 T04 the preset follows the round: publication starts the one before the round', () => {
  expect(presetFor(data({ coming: 1 }))).toBe('checkin');
  const published = data({ round: 1, games: [game(null)] });
  expect(presetFor(published)).toBe('before');
  expect(presetFor(data({ round: 1, games: [game('draw')] }))).toBe('during');
  expect(playlistOf(DEFAULTS, published).map((s) => s.page)).toEqual(['pairings', 'finder', 'countdown']);
});

test('S29 T02 every screenful of a long list gets the time of its page', () => {
  const list = screens([{ page: 'pairings', seconds: 10 }], () => 200, 9);
  expect(list).toHaveLength(Math.ceil(200 / 9));
  expect(list.every((s) => s.seconds === 10)).toBe(true);
});

test('S29-N01 S29-B01 the time left, and nothing once the start has come', () => {
  expect(remaining('14:30', new Date('2026-05-02T14:17:55'))).toBe('12:05');
  expect(remaining('14:30', new Date('2026-05-02T14:30:00'))).toBeNull();
  expect(remaining('14:30', new Date('2026-05-02T14:31:00'))).toBeNull();
});
