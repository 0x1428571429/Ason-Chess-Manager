// S08: bringing the event's players up to date from the list.
import { expect, test } from '@playwright/test';
import { json } from './fx';
import { install, installMonth, list, saved, start, window_ } from './s08';

const update = async (page: import('@playwright/test').Page) => {
  await page.getByRole('button', { name: '更新本赛事棋手等级分' }).click();
  return window_(page, '更新本赛事棋手等级分');
};

test('S08-N01: every change is shown first, then applied and the list renumbered', async ({ page }) => {
  const event = json('FX-02');
  event.players[9] = { ...event.players[9], name: 'Elsewhere, Person', fideId: 9999999 };
  await start(page, [], { tournament: event });
  await installMonth(page, '2026-12');
  const window_ = await update(page);
  const changes = window_.getByRole('table', { name: '更改列表' });
  await expect(changes.getByRole('row').filter({ hasText: '→' }).filter({ hasText: '等级分' })).toHaveCount(3);
  await expect(changes.getByRole('row').filter({ hasText: 'Player04, Renamed' })).toHaveCount(1);
  await expect(window_.getByRole('region', { name: '找不到' }).getByRole('listitem')).toHaveCount(1);
  await expect(window_.getByLabel('同时重排起始序号')).toBeChecked();
  await window_.getByRole('button', { name: '更新', exact: true }).click();
  await expect(window_).toBeHidden();
  const players = (await saved(page)).players;
  const ratings = players.map((p) => p.rating!);
  expect(ratings).toEqual([...ratings].sort((a, b) => b - a));
  expect(ratings[0]).toBe(2410);
  expect(players.find((p) => p.fideId === 9999999)!.rating).toBe(event.players[9].rating);
});

const DOUBTED = [
  { id: 9100031, name: 'Wang, Wei', rating: 1700 },
  { id: 9100032, name: 'Wang, Wei', rating: 1800 },
  { id: 8609876, name: 'Clash, Nora', rating: 1900, born: '2010' },
  { id: 9100040, name: 'Fine, Person', rating: 1600, born: '2009' },
];
const PLAYERS = [
  { name: '王伟', birth: '2014' },
  { name: 'Clash, Nora', birth: '2010', fideId: 8601234, rating: 1000 },
  { name: 'Lost, Person', birth: '2008', fideId: 8600777, rating: 1000 },
  { name: 'Fine, Person', birth: '2009', fideId: 9100040, rating: 1000 },
];

test('S08-E05 E06 T-C-146: doubts are grouped, wait for a choice, and one undo takes all back', async ({ page }) => {
  await start(page, PLAYERS);
  await install(page, list(DOUBTED), 4);
  const before = (await saved(page)).players;
  const window_ = await update(page);
  await expect(window_.getByText('将更新 1 人 · 需要确认 1 人 · 不变 2 人')).toBeVisible();
  const doubts = window_.getByRole('region', { name: '需要确认' });
  await expect(doubts.getByText('需要确认：库里有 2 个 王伟（2014）')).toBeVisible();
  await expect(doubts.getByRole('radio')).toHaveCount(3);
  await expect(window_.getByText('ID 冲突：本赛事 ID 8601234，库里同名者 ID 8609876')).toBeVisible();
  await expect(window_.getByText('库中没有这个 ID（可能已注销或换了协会）')).toBeVisible();
  await expect(window_.getByText('还有 1 人没选')).toBeVisible();
  await expect(window_.getByRole('button', { name: '更新', exact: true })).toBeDisabled();
  await doubts.getByRole('radio').nth(1).check();
  await window_.getByRole('button', { name: '更新', exact: true }).click();
  await expect(window_).toBeHidden();
  const after = (await saved(page)).players;
  const one = (name: string) => after.find((p) => p.name === name)!;
  expect(one('王伟')).toMatchObject({ fideId: 9100032, rating: 1800 });
  expect(one('Clash, Nora')).toMatchObject({ fideId: 8601234, rating: 1000 });
  expect(one('Lost, Person').rating).toBe(1000);
  expect(one('Fine, Person').rating).toBe(1600);
  await page.keyboard.press('ControlOrMeta+z');
  await expect.poll(async () => (await saved(page)).players).toEqual(before);
});
