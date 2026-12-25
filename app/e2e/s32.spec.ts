// First-run guidance and the sample event (spec S32). Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { confirmPair, entry, event, f7, open } from './event';

const welcome = (page: Page) => page.getByRole('dialog', { name: '欢迎使用 Ason Chess Manager' });
const guide = (page: Page) => page.locator('.guide');

test.describe('a first start', () => {
  test.use({ storageState: { cookies: [], origins: [] } });

  async function start(page: Page, choice: string) {
    await page.goto('/?lang=zh');
    await welcome(page).getByRole('radio', { name: choice }).check();
    await welcome(page).getByRole('button', { name: '开始' }).click();
    await expect(welcome(page)).toBeHidden();
  }

  test('S32-N02 T01 the welcome is asked once, and Swiss-Manager users see no guide', async ({ page }) => {
    await start(page, 'Swiss-Manager');
    await expect(guide(page)).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole('tab', { name: '对阵' })).toBeVisible();
    await expect(welcome(page)).toHaveCount(0);
  });

  /** As far as step 3 of the guide. */
  async function twoSteps(page: Page) {
    await start(page, '第一次做编排');
    await expect(guide(page)).toContainText('按 F7 录入第 4 轮成绩：1 = 白胜，2 = 和，3 = 黑胜。');
    await f7(page);
    await expect(guide(page)).toHaveAttribute('data-step', '1');
    for (const key of ['1', '2', '3']) await page.keyboard.press(key);
    await expect(guide(page)).toContainText('按 F5 看排名。');
    await page.keyboard.press('Escape');
    await expect(entry(page)).toBeHidden();
    await page.keyboard.press('F5');
    await expect(guide(page)).toContainText('把剩下的结果录完，然后按 F6 编排第 5 轮。');
  }

  test('S32-N01 T02 T03 the five steps go on as each thing is done', async ({ page }) => {
    await twoSteps(page);
    await f7(page);
    for (let board = 3; board < 12; board++) await page.keyboard.press('1');
    await page.keyboard.press('Escape');
    await expect(entry(page)).toBeHidden();
    await page.keyboard.press('F6');
    await confirmPair(page);
    await page.getByRole('button', { name: '直接编排' }).click();
    await expect(guide(page)).toContainText('按 Ctrl+P 打印或导出对阵表。');
    await page.keyboard.press('ControlOrMeta+p');
    await expect(guide(page)).toContainText('在「棋手」里试试按姓名搜索添加棋手。');
    await page.keyboard.press('Escape');
    await page.getByRole('tab', { name: '棋手' }).click();
    await page.getByRole('button', { name: '粘贴名单' }).click();
    const list = page.getByRole('dialog', { name: '粘贴名单' });
    await list.getByRole('textbox').fill('新来的人, 1500');
    await list.getByRole('button', { name: '加入 1 人' }).click();
    await expect(guide(page)).toHaveCount(0);
  });

  test('S32-B01 F6 before the results are in does not move the guide on', async ({ page }) => {
    await twoSteps(page);
    await page.keyboard.press('F6');
    await expect(page.getByRole('alertdialog').first().locator('p')).toHaveText('第 4 轮还有 9 局没有录入成绩，不能编排第 5 轮。');
    await expect(guide(page)).toHaveAttribute('data-step', '3');
  });

  test('S32-E01 Esc leaves the guide, and the menu starts it again', async ({ page }) => {
    await start(page, '第一次做编排');
    await expect(guide(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(guide(page)).toHaveCount(0);
    await expect(page.getByText('个人公开赛（示例）').first()).toBeVisible();
    await page.getByRole('button', { name: '其他' }).click();
    await page.getByRole('menuitem', { name: '重新开始引导' }).click();
    await expect(guide(page)).toHaveAttribute('data-step', '1');
  });
});

test('S32 T04 an event of one’s own has no guide', async ({ page }) => {
  await open(page, await event(), { 'guide.step': '1' });
  await expect(page.getByRole('tab', { name: '对阵' })).toBeVisible();
  await expect(guide(page)).toHaveCount(0);
});

test('S32 T-R2-30 a pasted list is previewed, added, and taken back in one step', async ({ page }) => {
  await open(page, await event(0, 2));
  await page.getByRole('tab', { name: '棋手' }).click();
  const lines = Array.from({ length: 30 }, (_, i) => `新人${i}`);
  lines[3] = 'Player 1';
  lines[4] = 'Player 2';
  lines[5] = '新人, x';
  await page.getByRole('button', { name: '粘贴名单' }).click();
  const list = page.getByRole('dialog', { name: '粘贴名单' });
  await list.getByRole('textbox').fill(lines.join('\n'));
  await expect(list.locator('li[data-state="duplicate"]')).toHaveCount(2);
  await expect(list.locator('li[data-state="bad"]')).toContainText('第 6 行');
  await list.getByRole('button', { name: '加入 27 人' }).click();
  await expect(page.getByText('29 名棋手').or(page.getByText('29 人'))).toBeVisible();
  await page.keyboard.press('ControlOrMeta+z');
  await expect(page.getByText('2 名棋手').or(page.getByText('2 人')).first()).toBeVisible();
});
