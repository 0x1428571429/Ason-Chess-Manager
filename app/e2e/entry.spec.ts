// Result entry spec (S01), section 12: the [W] cases.
import { expect, test, type Page } from '@playwright/test';
import { entry, event, f7, focused, key, now, open, progress, result, row, confirmPair, passChecks } from './event';

test('T01–T14: a round entered from the keyboard', async ({ page }) => {
  await open(page, await event());
  const press = (name: string) => page.keyboard.press(name);

  await test.step('T01 F7 opens the window on board 1', async () => {
    await press('F7');
    await expect(entry(page).getByRole('heading', { name: '第 1 轮' })).toBeVisible();
    await expect(progress(page)).toHaveText('已录 0 / 5');
    await expect(focused(page)).toHaveText('1');
  });
  await test.step('T02 1 enters a white win and moves down', async () => {
    await press('1');
    await now(page, 1, '1 – 0', 2);
    await expect(progress(page)).toHaveText('已录 1 / 5');
  });
  await test.step('T03 2 with a Chinese input method on', async () => {
    await page.evaluate(() => window.addEventListener('keydown', (e) => { (window as { kept?: boolean }).kept = !e.defaultPrevented; }));
    await key(page, 'Digit2', 'Process', 229);
    await now(page, 2, '½ – ½', 3);
    // Taken before the input method could: nothing to compose, nowhere to type.
    expect(await page.evaluate(() => (window as { kept?: boolean }).kept)).toBe(false);
  });
  await test.step('T04 3 on the number pad', async () => {
    await key(page, 'Numpad3', '3', 99);
    await now(page, 3, '0 – 1', 4);
  });
  await test.step('T05 0 skips', async () => {
    await press('0');
    await now(page, 4, '–', 5);
  });
  await test.step('T06 4 on the last board stays there', async () => {
    await press('4');
    await now(page, 5, '+ – −', 5);
  });
  await test.step('T07 6 completes the round', async () => {
    await press('ArrowUp');
    await press('6');
    await now(page, 4, '− – −', 5);
    await expect(entry(page).getByText('第 1 轮已全部录入。')).toBeVisible();
  });
  await test.step('T08 overwriting in the latest round asks nothing, and moves on', async () => {
    for (let i = 0; i < 3; i++) await press('ArrowUp');
    await press('3');
    await now(page, 2, '0 – 1', 3);
    await expect(page.getByRole('alertdialog')).toHaveCount(0);
  });
  await test.step('T09 undo goes back to the game', async () => {
    await press('Control+z');
    await now(page, 2, '½ – ½', 2);
  });
  await test.step('T10 the same result again is no new step', async () => {
    await press('2');
    await now(page, 2, '½ – ½', 3);
    // A new step would have thrown away what redo still holds.
    await press('Control+Shift+z');
    await expect(result(page, 2)).toHaveText('0 – 1');
    await press('Control+z');
    await now(page, 2, '½ – ½', 2);
  });
  await test.step('T11 Delete clears', async () => {
    await press('Delete');
    await expect(result(page, 2)).toHaveText('–');
    await expect(progress(page)).toHaveText('已录 4 / 5');
    await expect(entry(page).getByText('第 1 轮已全部录入。')).toHaveCount(0);
  });
  await test.step('T12 the missing view', async () => {
    await press('m');
    await expect(entry(page).locator('.game:not(.head):not(.bye)')).toHaveCount(1);
    await press('2');
    await expect(result(page, 2)).toHaveText('½ – ½');
    await press('ArrowDown');
    await expect(entry(page).getByText('本轮没有未录入的对局')).toBeVisible();
  });
  await test.step('T13 jumping to a board', async () => {
    await press('/');
    await page.keyboard.type('4');
    await press('Enter');
    await expect(entry(page).locator('.game:not(.head):not(.bye)')).toHaveCount(5);
    await expect(focused(page)).toHaveText('4');
  });
  await test.step('T14 a name nobody has', async () => {
    await press('/');
    await page.keyboard.type('zed');
    await press('Enter');
    await expect(entry(page).getByText('没有找到“zed”')).toBeVisible();
    await expect(entry(page).locator('.jump input')).toBeVisible();
  });
});

test('T06: with the option on, the last board goes back to the one left', async ({ page }) => {
  const made = await event();
  for (const board of [1, 2, 3]) made.set(1, board, 'draw');
  await open(page, made, { jumpToMissing: '1' });
  await f7(page);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('4');
  await now(page, 5, '+ – −', 4);
});

test('T15–T16: a past round asks once, and Esc leaves it alone', async ({ page }) => {
  await open(page, await event(2));
  await f7(page);
  await page.keyboard.press('PageUp');
  await page.keyboard.press('Home');
  await page.keyboard.press('3');
  await expect(page.getByRole('alertdialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await now(page, 1, '1 – 0', 1);
  await page.keyboard.press('3');
  await page.keyboard.press('Enter');
  await now(page, 1, '0 – 1', 2);
  await page.keyboard.press('3');
  await expect(result(page, 2)).toHaveText('0 – 1');
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
});

test('T17, T24: an adjourned game lets the next round be paired, not the one after', async ({ page }) => {
  await open(page, await event(2));
  const pairAnyway = () => page.getByRole('alertdialog').getByRole('button', { name: '直接编排' }).click();
  const fill = async () => {
    for (let i = 0; i < 5; i++) await page.keyboard.press('1');
  };
  await f7(page);
  for (const digit of ['1', '1', '7', '1', '1']) await page.keyboard.press(digit);
  await page.keyboard.press('F6');
  await confirmPair(page);
  // The checks say how the adjourned game counts (S06).
  await page.getByRole('alertdialog').getByRole('button', { name: '继续编排' }).click();
  await pairAnyway();
  await expect(page.getByRole('button', { name: '第 3 轮', exact: true })).toBeVisible();
  await f7(page);
  await fill();
  await expect(progress(page)).toHaveText('已录 5 / 5');
  await page.keyboard.press('F6');
  await expect(page.getByRole('alertdialog')).toContainText('第 2 轮第 3 台还是续赛');
  // T24: no report while the game is open, and it says which game.
  await page.getByRole('alertdialog').getByRole('button', { name: '关闭' }).click();
  await page.getByRole('tab', { name: '设置' }).click();
  await page.getByRole('button', { name: 'TRF16' }).click();
  await passChecks(page);
  await expect(page.getByRole('alert')).toHaveText('第 2 轮第 3 台还是续赛，请先录入最终结果再导出。');
});

test('T18: a game without a result holds the pairing back and leads to it', async ({ page }) => {
  const made = await event(2);
  for (const board of [1, 2, 4, 5]) made.set(2, board, 'draw');
  await open(page, made);
  await page.keyboard.press('F6');
  await page.getByRole('alertdialog').getByRole('button', { name: '去录入' }).click();
  await expect(entry(page).getByRole('heading', { name: '第 2 轮' })).toBeVisible();
  await expect(entry(page).locator('.game:not(.head):not(.bye)')).toHaveCount(1);
  await expect(focused(page)).toHaveText('3');
});

test('T21: Shift+2 is a draw that is not rated', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  await page.keyboard.press('Shift+Digit2');
  await now(page, 1, '½ – ½ ⁿ', 2);
});

test('T25: AZERTY, by the place of the key', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  await key(page, 'Digit1', '&', 49);
  await now(page, 1, '1 – 0', 2);
  await key(page, 'Digit2', '2', 50, true);
  await now(page, 2, '½ – ½ ⁿ', 3);
});

test('T26: 8 then 1 is ½-0', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  await page.keyboard.press('8');
  await page.keyboard.press('1');
  await now(page, 1, '½-0', 2);
});

test('T27: the button opens the round on screen, F7 the latest', async ({ page }) => {
  await open(page, await event(5));
  await page.getByRole('button', { name: '第 3 轮', exact: true }).click();
  await page.getByRole('button', { name: '录成绩' }).click();
  await expect(entry(page).getByRole('heading', { name: '第 3 轮', exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  // The window writes the tables out before it closes.
  await expect(entry(page)).toHaveCount(0);
  await f7(page);
  await expect(entry(page).getByRole('heading', { name: '第 5 轮' })).toBeVisible();
});

test('T28: by default the next row, even one already entered', async ({ page }) => {
  const made = await event();
  made.set(1, 2, 'draw');
  await open(page, made);
  await f7(page);
  await page.keyboard.press('Home');
  await page.keyboard.press('1');
  await expect(focused(page)).toHaveText('2');
  await expect(row(page, 2).locator('.result > button')).toHaveText('½ – ½');
});

/** Opens round `from` of `latest` and changes its first board. */
async function changePast(page: Page, from: number, latest: number) {
  await f7(page);
  for (let i = latest; i > from; i--) await page.keyboard.press('PageUp');
  await expect(entry(page).getByRole('heading', { name: `第 ${from} 轮`, exact: true })).toBeVisible();
  await page.keyboard.press('Home');
  await page.keyboard.press('3');
}

const WARNINGS = {
  next: (n: number, l: number) => `第 ${n} 轮之后已编排第 ${l} 轮。修改会进入排名；第 ${l} 轮对阵不会自动重排，是否重排由你决定。确定修改吗？`,
  feeds: (l: number) => `按 FIDE C.04.2 4.3，这个修改影响积分和排名，并用于第 ${l + 1} 轮编排；已编排的对阵不变。确定修改吗？`,
  late: '按 FIDE C.04.2 4.3，这么晚发现的错误只在赛后为等级分上报修正。修改会改变当前积分和排名，已编排的对阵不变。确定修改吗？',
};

for (const [name, latest, from, begun, body] of [
  ['T30: the next round not begun', 6, 5, false, WARNINGS.next(5, 6)],
  ['T31: the next round begun', 6, 5, true, WARNINGS.feeds(6)],
  ['T31: two rounds on, the latest not begun', 7, 5, false, WARNINGS.feeds(7)],
  ['T32: long after', 8, 3, false, WARNINGS.late],
] as const) {
  test(name, async ({ page }) => {
    const made = await event(latest, 16);
    if (begun) made.set(latest, 1, 'draw');
    await open(page, made);
    await changePast(page, from, latest);
    const ask = page.getByRole('alertdialog');
    await expect(ask.getByRole('heading')).toHaveText(`修改第 ${from} 轮成绩`);
    await expect(ask.locator('p')).toHaveText(body);
    await page.keyboard.press('Enter');
    await expect(result(page, 1)).toHaveText('0 – 1');
  });
}

test('T-F1: C trades the colors of a game already entered, and undo brings them back', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  await page.keyboard.press('1');
  const names = () => row(page, 1).locator('.clip').allInnerTexts();
  const [white, black] = await names();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('c');
  await expect(result(page, 1)).toHaveText('0 – 1');
  expect(await names()).toEqual([black, white]);
  await page.keyboard.press('Control+z');
  await expect(result(page, 1)).toHaveText('1 – 0');
  expect(await names()).toEqual([white, black]);
  await row(page, 1).click({ button: 'right' });
  await page.getByRole('button', { name: '实际执色相反' }).click();
  await expect(result(page, 1)).toHaveText('0 – 1');
});

const verify = (page: Page) => page.keyboard.press('Control+Shift+V');
const shownRows = (page: Page, count: number) => Promise.all(Array.from({ length: count }, (_, i) => result(page, i + 1).innerText()));

test('T33: the check starts only with every game in, and hides what was entered', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  await page.keyboard.press('1');
  await verify(page);
  await expect(result(page, 1)).toHaveText('1 – 0');
  for (const key of ['2', '3', '1', '2']) await page.keyboard.press(key);
  await verify(page);
  expect(await shownRows(page, 5)).toEqual(['?', '?', '?', '?', '?']);
  await expect(row(page, 1)).toHaveAttribute('aria-current', 'true');
});

test('T34, T35: match, mismatch, one step back, and the checks stay', async ({ page }) => {
  await open(page, await event());
  await f7(page);
  for (const key of ['1', '1', '1', '1', '1']) await page.keyboard.press(key);
  await verify(page);
  const ask = page.getByRole('alertdialog');
  await page.keyboard.press('1');
  await now(page, 1, '✓ 1 – 0', 2);
  await page.keyboard.press('2');
  await expect(ask.locator('p')).toHaveText('第 2 台：原录 1 – 0，复核 ½ – ½。以哪个为准？');
  // The keyboard is the question's: a result typed now goes nowhere.
  await page.keyboard.press('3');
  await ask.getByRole('button', { name: '改为复核值' }).click();
  await now(page, 2, '✓ ½ – ½', 3);
  await page.keyboard.press('Control+z');
  await expect(result(page, 2)).toHaveText('?');
  await expect(result(page, 1)).toHaveText('✓ 1 – 0');
  await page.keyboard.press('1');
  await now(page, 2, '✓ 1 – 0', 3);
  await page.keyboard.press('3');
  await ask.getByRole('button', { name: '稍后处理' }).click();
  await expect(row(page, 3)).toHaveClass(/held/);
  await page.keyboard.press('1');
  await page.keyboard.press('2');
  await ask.getByRole('button', { name: '保留原录' }).click();
  await expect(entry(page).getByRole('status').filter({ hasText: '复核完成' })).toHaveText('复核完成：4 台一致，1 台待处理。');
  await page.keyboard.press('Escape');
  await expect(entry(page)).toBeHidden();
  await f7(page);
  await expect(row(page, 3)).toHaveClass(/held/);
  await verify(page);
  expect(await shownRows(page, 5)).toEqual(['✓ 1 – 0', '✓ 1 – 0', '?', '✓ 1 – 0', '✓ 1 – 0']);
});

test('T35: asked for, a missing check is pointed out before pairing, and can be passed', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('requireCheck', '1'));
  await open(page, await event());
  await f7(page);
  for (const key of ['1', '1', '1', '1', '1']) await page.keyboard.press(key);
  await page.keyboard.press('Escape');
  await expect(entry(page)).toBeHidden();
  await page.keyboard.press('F6');
  await confirmPair(page);
  const ask = page.getByRole('alertdialog');
  await expect(ask.locator('p')).toHaveText('第 1 轮还有 5 台未复核。');
  await ask.getByRole('button', { name: '直接编排' }).click();
  // The next question is the usual one, about printing.
  await expect(ask.locator('p')).not.toHaveText('第 1 轮还有 5 台未复核。');
});

test('T36: as it comes, a key writes over a result without asking', async ({ page }) => {
  const made = await event();
  made.set(1, 1, 'whiteWins');
  await open(page, made);
  await f7(page);
  await page.keyboard.press('Home');
  await page.keyboard.press('3');
  await expect(result(page, 1)).toHaveText('0 – 1');
  await expect(entry(page).getByRole('status').filter({ hasText: 'Esc' })).toHaveCount(0);
});

test('T37: asked to confirm, only the same key writes', async ({ page }) => {
  const made = await event();
  made.set(1, 1, 'whiteWins');
  await open(page, made, { confirmOverwrite: '1' });
  await f7(page);
  await page.keyboard.press('Home');
  const asked = entry(page).getByText('再按一次 3 确认改为 0 – 1，Esc 取消');
  await page.keyboard.press('3');
  await expect(asked).toBeVisible();
  await expect(result(page, 1)).toHaveText('1 – 0');
  // Esc leaves it, and neither moves nor closes anything.
  await page.keyboard.press('Escape');
  await expect(asked).toBeHidden();
  await now(page, 1, '1 – 0', 1);
  // Another key only takes the question back.
  await page.keyboard.press('3');
  await page.keyboard.press('2');
  await expect(asked).toBeHidden();
  await now(page, 1, '1 – 0', 1);
  await page.keyboard.press('3');
  await page.keyboard.press('3');
  await now(page, 1, '0 – 1', 2);
});

test('T38: the button for games still to enter does what M does, and follows it', async ({ page }) => {
  const made = await event();
  made.set(1, 1, 'whiteWins');
  await open(page, made);
  await f7(page);
  const button = entry(page).getByRole('button', { name: '只看未录 (M)' });
  const rows = entry(page).locator('.game:not(.head):not(.bye)');
  await button.click();
  await expect(rows).toHaveCount(4);
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('m');
  await expect(rows).toHaveCount(5);
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('m');
  await expect(button).toHaveAttribute('aria-pressed', 'true');
});
