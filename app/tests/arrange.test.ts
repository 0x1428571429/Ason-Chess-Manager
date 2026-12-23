import { expect, test } from 'bun:test';
import type { Player } from '../src/lib/api';
import { arrange } from '../src/lib/arrange';

const player = (name: string, rating: number | null, club = '') =>
  ({ name, rating, club, federation: '', reference: '', fideId: null }) as Player;
const list = [player('Zhang', 1500, 'B'), player('Émile', 2000, 'A'), player('Abbot', null, 'B')];
const names = (find: string, sort: Parameters<typeof arrange>[2]) => arrange(list, find, sort, 'fr').map((r) => r.player.name);

test('sorting keeps each player’s starting number', () => {
  expect(names('', 'number')).toEqual(['Zhang', 'Émile', 'Abbot']);
  expect(names('', 'name')).toEqual(['Abbot', 'Émile', 'Zhang']);
  expect(names('', 'rating')).toEqual(['Émile', 'Zhang', 'Abbot']);
  expect(names('', 'club')).toEqual(['Émile', 'Zhang', 'Abbot']);
  expect(arrange(list, '', 'name', 'fr')[0].number).toBe(3);
});

test('a player is found by name, club or number', () => {
  expect(names(' émi', 'number')).toEqual(['Émile']);
  expect(names('b', 'number')).toEqual(['Zhang', 'Abbot']);
  expect(names('2', 'number')).toEqual(['Émile']);
});

test('ten thousand players sort while the arbiter waits', () => {
  const many = Array.from({ length: 10000 }, (_, i) => player(`P${(i * 7919) % 10000}`, i % 2800));
  const start = performance.now();
  for (const sort of ['name', 'rating', 'club'] as const) arrange(many, '', sort, 'en');
  expect(performance.now() - start).toBeLessThan(1000);
});
