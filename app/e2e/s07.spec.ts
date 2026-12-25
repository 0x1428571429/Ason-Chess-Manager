// Starting numbers, late entries, the lock and checking in (S07).
import { zh as quality } from '../src/locales/quality/zh';
import { zh } from '../src/locales/zh';
import { expect, test, type Locator, type Page } from '@playwright/test';
import type { Numbering, Tournament } from '../src/lib/api';
import { event, open, confirmPair } from './event';
import { at, fx, openFx } from './fx';

const LOCKED = '第 4 轮编排后起始编号已锁定（C.04.2 2.3）。强制修改会记录在案。';
const RULES: Numbering = { source: 'fideThenNational', keys: ['rating', 'title', 'name'], seed: 0, lockedAfter: 4, insertLate: false, lastEntry: 0, checkIn: false };
const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true }).click();
const stored = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)[0] as Tournament);
const dialog = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name });
const press = (box: Locator, name: string) => box.getByRole('button', { name, exact: true }).click();
const player = (page: Page, number: number) => page.locator(`table.players tr[data-player="${number}"]`);
const enter = async (page: Page, text: string) => {
  await page.locator('.paste textarea').fill(text);
  await press(page.locator('.paste'), '添加');
};
/** Boards by the players' names, whatever their numbers. */
const games = (t: Tournament) => t.rounds.map((r) => r.boards.map((b) => [t.players[b.white - 1].name, t.players[b.black - 1].name, b.result]));
const swissOf = (players: number, here: (i: number) => boolean, checkIn: boolean) => fx({ ...at(0), numbering: { ...RULES, checkIn } }).then((made) => {
  const text = Array.from({ length: players }, (_, i) => `Player ${String(i + 1).padStart(3, '0')}, ${2400 - i}`).join('\n');
  made.send('create', { name: 'T', system: 'swiss', rounds: 5 });
  made.send('delete_tournament', { index: 0 });
  made.send('add_players', { index: 0, text });
  made.send('check_in', { index: 0, numbers: Array.from({ length: players }, (_, i) => i + 1).filter((n) => here(n - 1)), present: true });
  if (checkIn) made.send('set_numbering', { index: 0, rules: { ...RULES, checkIn } });
  return made;
});

test('S07 the list is sorted by rules put in order with the keyboard', async ({ page }) => {
  // "Player 1" to "Player 10": by name, 10 comes right after 1.
  await open(page, await event(0));
  await tab(page, '棋手');
  await page.getByRole('button', { name: '排序起始编号' }).click();
  const box = dialog(page, '排序起始编号');
  await expect(box.getByLabel('等级分来源')).toBeFocused();
  await expect(box.getByRole('status')).toHaveText('顺序没有变化。');
  await page.keyboard.press('Tab');
  await expect(box.getByRole('listbox')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Alt+ArrowUp');
  await page.keyboard.press('Alt+ArrowUp');
  await expect(box.locator('li')).toHaveText([/1\. 姓名/, /2\. 等级分（高→低）/, /3\. 称号/]);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Delete');
  await expect(box.locator('li')).toHaveText([/1\. 姓名/, /2\. 称号/]);
  await expect(box.getByRole('status')).toHaveText('预览：Player 2 2→3，Player 3 3→4，Player 4 4→5，Player 5 5→6，Player 6 6→7 …（共 9 人变动）');
  await box.getByLabel('+ 添加依据').selectOption({ label: '随机（抽签）' });
  await box.getByLabel('抽签种子').fill('7');
  await expect(box.getByLabel('原因')).toHaveCount(0);
  await press(box, '排序');
  await expect(box).toHaveCount(0);
  const t = await stored(page);
  expect(t.players.slice(0, 3).map((p) => p.name)).toEqual(['Player 1', 'Player 10', 'Player 2']);
  expect(t.numbering).toMatchObject({ keys: ['name', 'title', 'random'], seed: 7 });
});

test('S07 a number typed in the list shows who moves, and Enter confirms', async ({ page }) => {
  await openFx(page, 'FX-02');
  const before = await stored(page);
  await tab(page, '棋手');
  await player(page, 7).getByTitle('起始编号').click();
  await page.keyboard.type('5');
  await page.keyboard.press('Enter');
  const box = dialog(page, `起始编号: ${before.players[6].name}`);
  await expect(box.getByRole('status')).toHaveText(`预览：${before.players[4].name} 5→6，${before.players[5].name} 6→7，${before.players[6].name} 7→5（共 3 人变动）`);
  await page.keyboard.press('Enter');
  await expect(box).toHaveCount(0);
  await expect(player(page, 5)).toContainText(before.players[6].name);
  // It stays there when the list is sorted, unless that is turned off.
  await page.getByRole('button', { name: '排序起始编号' }).click();
  const sorting = dialog(page, '排序起始编号');
  await expect(sorting.getByRole('status')).toHaveText('顺序没有变化。');
  await sorting.getByLabel('保留手工指定的顺序（1 人）').uncheck();
  await expect(sorting.getByRole('status')).toContainText('（共 3 人变动）');
  await page.keyboard.press('Escape');
  await expect(sorting).toHaveCount(0);
});

test('S07 without players there is nothing to sort', async ({ page }) => {
  await openFx(page, { ...at(0), players: [] });
  await tab(page, '棋手');
  await expect(page.getByRole('button', { name: '排序起始编号' })).toBeDisabled();
  await expect(page.getByTitle('先添加棋手')).toBeVisible();
});

test('S07-N01 the settings say whether the numbers are fixed', async ({ page }) => {
  await openFx(page, at(4));
  await tab(page, '设置');
  const row = page.locator('.initial-order');
  await expect(row).toContainText('初始排序方式');
  await expect(row.locator('.hint')).toHaveText(LOCKED);
  await expect(row.locator('.hint svg')).toHaveCount(1);
});

test('S07-N01 before the first pairing there is no lock', async ({ page }) => {
  await openFx(page, 'FX-02');
  await tab(page, '设置');
  const row = page.locator('.initial-order');
  await expect(row.locator('.hint')).toHaveText('第 1 轮编排前可以自由排序和改号。');
  await expect(row.locator('svg')).toHaveCount(0);
  await expect(row.getByRole('button')).toHaveText('先 FIDE，再国家 · 等级分（高→低） · 称号 · 姓名');
  await page.getByLabel('起始编号在第几轮编排后锁定').fill('3');
  await page.getByLabel('迟到最晚到第几轮').fill('5');
  await expect(page.getByText('0 表示不限制')).toBeVisible();
  await expect(page.getByText('没签到的人本轮记 0 分，签到后从下一轮起编排。')).toBeVisible();
  await page.getByLabel('迟到报名自动按排序规则插入序号').check();
  await page.locator('form.settings > button[type="submit"]').click();
  await expect.poll(async () => (await stored(page)).numbering).toMatchObject({ lockedAfter: 3, lastEntry: 5, insertLate: true, checkIn: false });
});

test('S07-N02 sorting after round 1 needs a reason and counts from round 2', async ({ page }) => {
  await openFx(page, at(1));
  const before = await stored(page);
  await tab(page, '设置');
  await page.locator('.initial-order').getByRole('button').click();
  const box = dialog(page, '排序起始编号');
  await expect(box.getByText('已编排过的轮次不会改变，新编号从第 2 轮起生效。')).toBeVisible();
  await box.getByLabel('+ 添加依据').selectOption({ label: '随机（抽签）' });
  await box.getByRole('listbox').focus();
  for (let i = 0; i < 3; i++) await page.keyboard.press('Alt+ArrowUp');
  await expect(box.getByRole('button', { name: '排序', exact: true })).toBeDisabled();
  await box.getByLabel('原因').fill('等级分录错');
  await press(box, '排序');
  await expect(box).toHaveCount(0);
  const after = await stored(page);
  expect(after.players.map((p) => p.name)).not.toEqual(before.players.map((p) => p.name));
  expect(games(after)).toEqual(games(before));
  expect(after.desk.log.filter((c) => c.action === 'renumber').map((c) => c.reason)).toEqual(['等级分录错']);
});

test('S07-T05 S07-E01 after round 4 a number changes only with a reason', async ({ page }) => {
  await openFx(page, at(4));
  const before = await stored(page);
  await tab(page, '棋手');
  await expect(player(page, 3).getByTitle('起始编号').locator('svg')).toBeVisible();
  await player(page, 3).getByTitle('起始编号').dblclick();
  const box = dialog(page, /^起始编号/);
  await expect(box.getByText(LOCKED)).toBeVisible();
  await box.getByLabel('新编号').fill('5');
  await expect(box.getByRole('button', { name: '确定' })).toBeDisabled();
  await box.getByLabel('新编号').press('Enter');
  await expect(box).toBeVisible();
  await box.getByLabel('原因').fill('录错了');
  await press(box, '确定');
  await expect(player(page, 5)).toContainText(before.players[2].name);
  expect(games(await stored(page))).toEqual(games(before));
});

test('S07-N03 a late entry is asked from which round and with what score', async ({ page }) => {
  await openFx(page, at(2));
  await tab(page, '棋手');
  await expect(page.getByRole('columnheader', { name: '从第几轮' })).toHaveCount(0);
  await enter(page, '李四');
  const box = dialog(page, '李四从第几轮开始参赛？');
  await expect(box.locator('select option:checked')).toHaveText('第 3 轮');
  await expect(box.getByRole('group', { name: '未赛轮次得分' }).getByLabel('0 分')).toBeChecked();
  await box.locator('select').selectOption({ label: '第 4 轮' });
  await box.getByLabel('各半分').check();
  await press(box, '添加');
  await expect(player(page, 41)).toContainText('李四');
  await expect(page.getByRole('columnheader', { name: '从第几轮' })).toBeVisible();
  const t = await stored(page);
  expect(t.players[40]).toMatchObject({ enteredAtRound: 4, requested: { 3: 'half' } });
  expect(t.rounds.map((r) => r.byes.find((b) => b.player === 41)?.kind)).toEqual(['half', 'half']);
  await enter(page, '王五\n赵六');
  await expect(dialog(page, '这 2 名棋手从第几轮开始参赛？')).toBeVisible();
});

test('S07 the offered half points stop at the round the event sets', async ({ page }) => {
  const made = at(3);
  await openFx(page, { ...made, byeRules: { ...made.byeRules, lateHalf: true, lateHalfMax: 1 } });
  await tab(page, '棋手');
  await enter(page, '李四');
  const box = dialog(page, '李四从第几轮开始参赛？');
  await expect(box.getByLabel('各半分')).toBeChecked();
  await press(box, '添加');
  await expect(player(page, 41)).toContainText('李四');
  expect((await stored(page)).rounds.map((r) => r.byes.find((b) => b.player === 41)?.kind)).toEqual(['half', 'zero', 'zero']);
});

test('S07 the sorting rules can be set before anyone has entered', async ({ page }) => {
  await openFx(page, 'FX-01');
  await tab(page, '设置');
  await page.locator('.initial-order').getByRole('button').click();
  const box = dialog(page, '排序起始编号');
  await box.getByLabel('等级分来源').selectOption({ label: '只用 FIDE' });
  await press(box, '排序');
  await expect(box).toHaveCount(0);
  expect((await stored(page)).numbering?.source).toBe('fide');
});

test('S07 entries can close after a round', async ({ page }) => {
  await openFx(page, { ...at(2), numbering: { ...RULES, lastEntry: 2 } });
  await tab(page, '棋手');
  await enter(page, '李四');
  await expect(page.getByText('已过迟到报名的最晚轮次。')).toBeVisible();
  expect((await stored(page)).players).toHaveLength(40);
});

test('S07-B01 with all rounds paired a new player joins none of them', async ({ page }) => {
  await openFx(page, at(9));
  await tab(page, '棋手');
  await enter(page, '李四');
  await expect(page.getByText('全部轮次都已编排，新棋手不能参加已编排的轮次。')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const t = await stored(page);
  expect(t.rounds.map((r) => r.byes.find((b) => b.player === 41)?.kind)).toEqual(Array(9).fill('zero'));
});

for (const insertLate of [true, false]) {
  test(`S07-N05 T-C-72 two late entries ${insertLate ? 'take their places' : 'come last'}`, async ({ page }) => {
    await openFx(page, { ...at(2), numbering: { ...RULES, insertLate } });
    const before = await stored(page);
    await tab(page, '棋手');
    await enter(page, '李四, 2310\n王五, 2305');
    await press(dialog(page, /从第几轮/), '添加');
    await expect(player(page, insertLate ? 6 : 41)).toContainText('李四');
    await expect(player(page, insertLate ? 7 : 42)).toContainText('王五');
    expect(games(await stored(page))).toEqual(games(before));
    await page.keyboard.press('F6');
    await confirmPair(page);
    const panel = page.getByRole('alertdialog', { name: /^编排第 3 轮前检查$/ });
    const said = page.getByText('第 3 轮前有 2 人新加入，序号已重排');
    if (insertLate) await expect(panel.getByText('第 3 轮前有 2 人新加入，序号已重排')).toBeVisible();
    else {
      await expect(page.locator('.ask')).toBeVisible();
      await expect(said).toHaveCount(0);
    }
  });
}

test('T-F7 only the 182 of 210 who are here are paired', async ({ page }) => {
  const made = await swissOf(210, (i) => i < 181, true);
  await open(page, made);
  await tab(page, '棋手');
  await expect(page.getByText('已到 181 / 报名 210')).toBeVisible();
  await page.getByRole('searchbox').fill('Player 182');
  await page.getByLabel('已签到 Player 182').focus();
  await page.keyboard.press('Space');
  await expect(page.getByText('已到 182 / 报名 210')).toBeVisible();
  await page.keyboard.press('F6');
  await confirmPair(page);
  // Since S21 those missing are asked about before round 1.
  await page.getByRole('alertdialog', { name: '28 人未签到。' }).getByRole('button', { name: '全部标为第 1 轮不来' }).click();
  await expect.poll(async () => (await stored(page)).rounds.length).toBe(1);
  const [round] = (await stored(page)).rounds;
  expect(round.boards).toHaveLength(91);
  expect(round.boards.flatMap((b) => [b.white, b.black]).toSorted((a, b) => a - b)).toEqual(Array.from({ length: 182 }, (_, i) => i + 1));
  expect(round.byes.filter((b) => b.kind === 'zero')).toHaveLength(28);
});

test('T-C-73 the check-in column goes by the keyboard', async ({ page }) => {
  const made = await swissOf(50, () => false, true);
  await open(page, made);
  await tab(page, '棋手');
  const here = async () => (await stored(page)).players.flatMap((p, i) => (p.present ? [i + 1] : []));
  await page.getByLabel('已签到 Player 001').focus();
  for (const step of ['Space', 'ArrowDown', 'Space', 'ArrowDown', 'ArrowDown', 'Space']) await page.keyboard.press(step);
  await expect.poll(here).toEqual([1, 2, 4]);
  // Three are here: one game and a bye, the others at zero.
  made.send('load', { all: [await stored(page)] });
  const [round] = made.send('pair', { index: 0 })[0].rounds;
  expect([round.boards.length, round.byes.filter((b) => b.kind === 'pairing').length, round.byes.filter((b) => b.kind === 'zero').length]).toEqual([1, 1, 47]);
  await page.keyboard.press('ControlOrMeta+a');
  await page.keyboard.press('Space');
  await expect.poll(async () => (await here()).length).toBe(50);
  await page.keyboard.press('ControlOrMeta+a');
  await page.keyboard.press('Space');
  await expect.poll(async () => (await here()).length).toBe(0);
  // Without checking in, everyone is paired.
  const all = await swissOf(50, () => false, false);
  expect(all.send('pair', { index: 0 })[0].rounds[0].boards).toHaveLength(25);
});

test('T-F8 every field of a player says what it is for', async ({ page }) => {
  await openFx(page, 'FX-02');
  await tab(page, '棋手');
  await press(player(page, 1), '编辑');
  const help: Record<string, string> = {
    name: '在对阵表和名次表上显示的姓名，例如：张三。',
    rating: 'FIDE 等级分，用于排起始编号和计算表现分，例如 1850。没有就留空。',
    nationalRating: '本国棋协的等级分。没有 FIDE 等级分时可以代替它排编号。',
    fideId: 'FIDE 给每位棋手的编号，上报成绩时靠它认人，例如 8600000。',
    federation: '代表的棋协，用三个字母，例如 CHN。',
    club: '俱乐部、学校或队伍。可以设置同一俱乐部的人不相遇。',
    birth: '出生日期，例如 2012-05-31。用于年龄组和上报。',
    sex: 'm 为男，f 为女。用于女子奖项和上报。',
    latinName: '姓名的拉丁字母写法，例如 Zhang, San。国际报表要用。',
    tags: '有相同标签的人可以设为不相遇，例如同一家庭。多个标签用逗号隔开。',
    fixedBoard: '不管积分多少，始终坐这一台，例如行动不便的棋手。',
    rankCorrection: '裁判手动调整名次用的数值，只在排名依据里选了“手动”时起作用。',
    playoffPoints: '加赛得分，只在排名依据里选了“加赛”时起作用。',
    type: '如 U14；留空时按出生年自动生成',
    group: '自定的分组，分类条件可以用',
    chineseName: zh.helpChineseName,
    level: zh.helpLevel,
    grade: zh.helpGrade,
    mark: quality.qcMarkHelp,
    region: quality.qcRegionHelp,
  };
  // The title is picked from a list (S34 T-Q-16), and says the same about itself.
  await expect(page.locator('form.editor select[name="title"]')).toHaveAttribute('aria-description', '棋衔，例如 GM、IM、FM。学位（Dr.、Prof.）不填在这里。');
  const inputs = page.locator('form.editor input');
  await expect(inputs).toHaveCount(Object.keys(help).length);
  for (const [field, text] of Object.entries(help)) {
    await expect(page.locator(`form.editor input[name="${field}"]`)).toHaveAttribute('aria-description', text);
    await expect(page.locator('form.editor label', { has: page.locator(`input[name="${field}"]`) }).locator('.help')).toHaveAttribute('title', text);
  }
});
