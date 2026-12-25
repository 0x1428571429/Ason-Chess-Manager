// Results from phones and their review queue (spec S28). Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { confirmPair, f7, open, result } from './event';
import { AT, CODE, published, report, serve, state, type Made } from './phone';

const queue = (page: Page) => page.locator('.phone-queue');
const line = (page: Page, board: number) => queue(page).locator(`tbody[data-board="${board}"]`);

async function review(page: Page, made: Made) {
  await open(page, made);
  await f7(page);
  await expect(queue(page).locator('.phone-body')).toBeVisible();
}

test('S28 T02 both sides agree: Enter takes the result, and undo gives it back', async ({ page }) => {
  const made = await published();
  report(made, 1, 'whiteWins');
  report(made, 1, 'whiteWins', { side: 'black' });
  await review(page, made);
  await expect(line(page, 1)).toContainText('双方一致');
  await expect(result(page, 1)).not.toHaveText('1 – 0');
  await line(page, 1).locator('td').first().click();
  await page.keyboard.press('Enter');
  await expect(result(page, 1)).toHaveText('1 – 0');
  await expect(line(page, 1)).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.keyboard.press('ControlOrMeta+z');
  await f7(page);
  await expect(result(page, 1)).not.toHaveText('1 – 0');
});

test('S28 T03 a disagreement is red and is left by "accept all agreed"', async ({ page }) => {
  const made = await published();
  report(made, 1, 'whiteWins');
  report(made, 1, 'blackWins', { side: 'black' });
  report(made, 2, 'draw');
  report(made, 2, 'draw', { side: 'black' });
  await review(page, made);
  await expect(line(page, 1)).toContainText('双方不一致');
  await expect(line(page, 1)).toHaveClass(/clash/);
  await queue(page).getByRole('button', { name: '接受全部双方一致的 1 条' }).click();
  await expect(result(page, 2)).toHaveText('½ – ½');
  await expect(line(page, 1)).toHaveCount(1);
  await expect(result(page, 1)).not.toHaveText(/1 – 0|0 – 1/);
});

test('S28 E02 a conflict shows both entries with who and when', async ({ page }) => {
  const made = await published(10);
  report(made, 4, 'draw', { now: AT + 300_000 });
  made.set(1, 4, 'whiteWins');
  await review(page, made);
  await expect(line(page, 4)).toContainText(/本地：1 – 0（裁判.*）｜手机：½ – ½（选手 Player \d+，14:0\d）/);
  await expect(line(page, 4).getByRole('button', { name: '用本地' })).toBeVisible();
  await expect(line(page, 4).getByRole('button', { name: '用手机' })).toBeVisible();
});

test('S28 T-R2-14 conflicts are not taken all at once; "use the phone" is one step to undo', async ({ page }) => {
  const made = await published();
  report(made, 1, 'draw');
  made.set(1, 1, 'whiteWins');
  report(made, 2, 'blackWins');
  await review(page, made);
  await queue(page).getByRole('button', { name: '全部采纳无冲突的 1 条' }).click();
  await expect(result(page, 2)).toHaveText('0 – 1');
  await expect(result(page, 1)).toHaveText('1 – 0');
  await line(page, 1).getByRole('button', { name: '用手机' }).click();
  await expect(result(page, 1)).toHaveText('½ – ½');
  await page.keyboard.press('Escape');
  await page.keyboard.press('ControlOrMeta+z');
  await f7(page);
  await expect(result(page, 1)).toHaveText('1 – 0');
  await expect(result(page, 2)).toHaveText('0 – 1');
});

test('S28 T-R2-13 held reports are mentioned before the next round, which can still be paired', async ({ page }) => {
  const made = await published(4);
  report(made, 1, 'draw');
  report(made, 2, 'draw');
  made.send('phone_act', { index: 0, action: { do: 'hold', round: 1, board: 0, held: true } });
  made.send('phone_act', { index: 0, action: { do: 'hold', round: 1, board: 1, held: true } });
  made.set(1, 1, 'whiteWins');
  made.set(1, 2, 'whiteWins');
  await open(page, made);
  await page.keyboard.press('F6');
  await expect(page.getByText('还有 2 条暂缓的结果')).toBeVisible();
  await confirmPair(page);
  await expect(page.getByText(/第 2 轮/).first()).toBeVisible();
});

test('S28 E01 offline, the queue says when the reports will come', async ({ page, context }) => {
  const made = await published();
  await review(page, made);
  await expect(queue(page).getByRole('button', { name: '待审（0）' })).toBeVisible();
  await queue(page).getByRole('button', { name: '待审（0）' }).click();
  await context.setOffline(true);
  await expect(queue(page)).toContainText('未联网，手机上报会在联网后出现');
});

test('S28 T-C-16 a result sent from a scanned code waits in the queue', async ({ page, context }) => {
  const made = await published();
  const phone = await context.newPage();
  await serve(phone, made);
  await phone.goto('/r?lang=zh#t=table-1-1');
  await expect(phone.getByRole('heading')).toContainText('第 1 轮 第 1 台');
  await phone.getByRole('button', { name: '和棋' }).click();
  await phone.getByRole('button', { name: /^白 ·/ }).click();
  await expect(phone.getByRole('status')).toHaveText('已提交，等裁判确认。');
  expect(state(made).rounds[0].boards[0].result).toBeNull();
  await review(page, made);
  await expect(line(page, 1)).toContainText('单方（白方）');
});

test('S28 T-R2-15 once the next round is paired the code says the round is over', async ({ page }) => {
  const made = await published(4);
  await serve(page, made);
  made.set(1, 1, 'draw');
  made.set(1, 2, 'draw');
  made.send('pair', { index: 0 });
  await page.goto('/r?lang=zh#t=table-1-1');
  await expect(page.getByRole('status')).toHaveText('本轮已结束');
});

test('S28 B01 the third report of a side replaces the earlier ones; a fourth is refused', async ({ page, context }) => {
  const made = await published();
  const phone = await context.newPage();
  await serve(phone, made);
  await phone.goto('/r?lang=zh#t=table-1-1');
  const send = async (name: string) => {
    await phone.getByRole('button', { name, exact: true }).click();
    await phone.getByRole('button', { name: /^白 ·/ }).click();
  };
  for (const name of ['白胜', '黑胜', '和棋']) {
    await send(name);
    await expect(phone.getByRole('status')).toHaveText('已提交，等裁判确认。');
  }
  await send('白胜');
  await expect(phone.getByRole('status')).toContainText('提交次数已用完');
  await review(page, made);
  await expect(line(page, 1).locator('tr').first()).toContainText('½ – ½');
});

test('S28 B02 an assistant sees boards 1 to 30 only, and 31 is refused', async ({ page }) => {
  const made = await published(64, { deputies: [{ name: 'Dee', from: 1, to: 30, code: CODE }] });
  await serve(page, made);
  await page.goto('/r?lang=zh');
  await page.getByLabel('登录码').fill(CODE);
  await page.getByRole('button', { name: '登录' }).click();
  await expect(page.locator('section[data-board]')).toHaveCount(30);
  await expect(page.locator('section[data-board="31"]')).toHaveCount(0);
  expect(report(made, 31, 'draw', { source: 'deputy', code: CODE, side: undefined }).refused).toBe('notAllowed');
  expect(state(made).rounds[0].boards[30].result).toBeNull();
});

test('S28 T08 entries made offline arrive on reconnect, in the order made', async ({ page }) => {
  const made = await published(10, { deputyReview: true, deputies: [{ name: 'Dee', from: 1, to: 5, code: CODE }] });
  let down = false;
  await serve(page, made, () => down);
  await page.goto('/r?lang=zh');
  await page.getByLabel('登录码').fill(CODE);
  await page.getByRole('button', { name: '登录' }).click();
  await expect(page.locator('section[data-board]')).toHaveCount(5);
  down = true;
  for (const board of [3, 1, 2]) {
    await page.locator(`section[data-board="${board}"] .row`).click();
    await page.locator(`section[data-board="${board}"] [data-result="draw"]`).click();
  }
  await expect(page.getByRole('status')).toHaveText('3 条待上传');
  down = false;
  await expect(page.getByRole('status')).toHaveCount(0, { timeout: 10_000 });
  const sent = (state(made).phone!.reports as { board: number }[]).map((r) => r.board + 1);
  expect(sent).toEqual([3, 1, 2]);
});

/** A network stood in for the desktop's: three adapters, and phones that arrive when the test says. */
async function network(page: Page, firewall: string) {
  await page.addInitScript((wall) => {
    const lan = window as unknown as { __LAN__: unknown; phones: number };
    let served: string | null = null;
    lan.phones = 0;
    lan.__LAN__ = (command: string, args: { index: number | null; address?: string }) => {
      if (command === 'lan_check') {
        const adapters = [{ name: 'en1', address: '10.0.0.5', link: 'wired' }, { name: 'en0', address: '192.168.1.23', link: 'wifi' }, { name: 'bridge100', address: '192.168.64.1', link: 'virtual' }];
        return { adapters, preferred: '192.168.1.23', firewall: wall, port: 8737 };
      }
      if (command === 'set_lan') served = args.index === null ? null : `http://${args.address}:8737/`;
      return served ? { url: served, devices: lan.phones } : null;
    };
  }, firewall);
}

async function selfCheck(page: Page) {
  const made = await published();
  await open(page, made);
  await page.getByRole('tab', { name: '设置' }).click();
  await page.getByRole('button', { name: '局域网模式' }).click();
  return page.locator('.lan-check');
}

test('S28 T-C-113 the Wi-Fi address is chosen first, the code follows the choice, a firewall is named', async ({ page }) => {
  await network(page, 'blocked');
  const check = await selfCheck(page);
  await expect(check.getByRole('radio', { name: /192\.168\.1\.23/ })).toBeChecked();
  await expect(check).toContainText('防火墙挡住了端口 8737');
  await expect(check).toContainText('接收传入连接');
  await check.getByRole('button', { name: '开始局域网录分' }).click();
  await expect(check.locator('code').first()).toHaveText('http://192.168.1.23:8737/r#test');
  const code = check.locator('.shared img');
  await expect(code).toBeVisible();
  const before = await code.getAttribute('src');
  await check.getByRole('radio', { name: /10\.0\.0\.5/ }).check();
  await expect(check.locator('code').first()).toHaveText('http://10.0.0.5:8737/r#test');
  await expect(code).not.toHaveAttribute('src', before!);
});

test('S28 T-C-114 a phone on the test page is counted within a second', async ({ page }) => {
  await network(page, 'open');
  const check = await selfCheck(page);
  await check.getByRole('button', { name: '开始局域网录分' }).click();
  await expect(check).toContainText('已连接 0 台');
  await page.evaluate(() => { (window as unknown as { phones: number }).phones = 1; });
  await expect(check).toContainText('已连接 1 台', { timeout: 1000 });
});

test('S28 E03 with no phone after ten seconds the network is suspected', async ({ page }) => {
  await page.clock.install();
  await network(page, 'open');
  const check = await selfCheck(page);
  await check.getByRole('button', { name: '开始局域网录分' }).click();
  await expect(check).toContainText('已连接 0 台');
  await page.clock.runFor(9000);
  await expect(check.getByRole('alert')).toHaveCount(0);
  await page.clock.runFor(2000);
  await expect(check.getByRole('alert')).toContainText('AP 隔离');
});

test('S28 E03 a phone within nine seconds keeps the hint away', async ({ page }) => {
  await page.clock.install();
  await network(page, 'open');
  const check = await selfCheck(page);
  await check.getByRole('button', { name: '开始局域网录分' }).click();
  await page.clock.runFor(8000);
  await page.evaluate(() => { (window as unknown as { phones: number }).phones = 1; });
  await page.clock.runFor(5000);
  await expect(check).toContainText('已连接 1 台');
  await expect(check.getByRole('alert')).toHaveCount(0);
});
