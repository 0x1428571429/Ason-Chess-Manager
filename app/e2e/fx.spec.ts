// The fixtures load into the app as they are.
import { expect, test } from '@playwright/test';
import { at, fx, openFx, type Fixture } from './fx';

test('every fixture loads into the core', async () => {
  for (const name of ['FX-01', 'FX-02', 'FX-03', 'FX-06', 'FX-06b', 'FX-08', 'FX-09'] satisfies Fixture[]) {
    const [t] = (await fx(name)).send('list');
    expect(t!.name).toBe(name);
  }
  const [played] = (await fx(at(5), { next: true })).send('list');
  expect(played!.rounds.map((r) => r.boards.filter((b) => !b.result).length)).toEqual([0, 0, 0, 0, 0, 20]);
});

test('FX-02@R5+ opens on round 6', async ({ page }) => {
  await openFx(page, at(5), { next: true });
  await expect(page.getByText('Player01').first()).toBeVisible();
});
