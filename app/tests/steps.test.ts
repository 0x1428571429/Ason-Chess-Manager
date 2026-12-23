import { expect, test } from 'bun:test';
import { samples } from '../src/lib/samples';
import { done, next, STEPS } from '../src/lib/steps';

const [registering, running, finished, large] = samples('zh');

test('each sample stands at its own step', () => {
  expect(next(registering).text).toBe('nextReview');
  expect(next(running).text).toBe('nextResults');
  expect(next(finished).text).toBe('nextPublish');
  expect(next(large).text).toBe('nextCheckIn');
  expect(STEPS.every((step) => done(finished, step))).toBeTrue();
  expect(done(large, 'players')).toBeFalse();
});

test('the next step follows the event as it goes', () => {
  const fresh = { ...large, registrations: [], players: [], info: { ...large.info, startDate: '' } };
  expect(next(fresh).goto).toBe('settings');
  expect(next({ ...fresh, info: large.info }).goto).toBe('invite');
  expect(next({ ...large, players: large.players.map((p) => ({ ...p, present: true })) })).toEqual({ text: 'nextFirstRound', pair: true });
  expect(next({ ...finished, roundsPlanned: finished.rounds.length + 1 })).toEqual({ text: 'nextPair', n: finished.rounds.length + 1, pair: true });
  expect(next({ ...finished, cancelled: true }).text).toBe('nextRestore');
});
