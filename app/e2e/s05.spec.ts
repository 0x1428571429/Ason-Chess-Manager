// S05 「测试明细（12-24 自查补全）」: the [W] half of each case. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { open, confirmPair, passChecks } from './event';
import { at, fx, json, openFx, text } from './fx';

const toSettings = (page: Page) => page.getByRole('tab', { name: '设置' }).click();
const check = (page: Page) => page.getByRole('alertdialog', { name: '导出前检查' });
const ask = async (page: Page) => {
  await toSettings(page);
  await page.getByRole('button', { name: 'TRF16', exact: true }).click();
  await passChecks(page);
};
const save = async (page: Page) => {
  const download = page.waitForEvent('download');
  await check(page).getByRole('button', { name: '导出' }).click();
  return readFileSync(await (await download).path(), 'utf8');
};
const give = (page: Page, name: string, buffer: Buffer) =>
  page.locator('input[accept=".trf,.trfx,.txt"]').setInputFiles({ name, mimeType: 'text/plain', buffer });

test('S05-B01: 17 of 20 games of round 6 leave a report of rounds 1 to 5', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  for (let board = 1; board <= 17; board++) made.set(6, board, 'draw');
  await open(page, made);
  await ask(page);
  await expect(check(page).getByText('! 第 6 轮还有 3 局未录，导出只包含第 1–5 轮。', { exact: true })).toBeVisible();
  const lines = (await save(page)).split('\r\n').filter((line) => line.startsWith('001'));
  expect(Math.max(...lines.map((line) => Math.ceil((line.length - 89) / 10)))).toBe(5);
});

test('S05-E01: three names without Latin letters are listed and no file is made until spelt', async ({ page }) => {
  const event = json('FX-08');
  event.players = event.players.map((p, i) => (i < 3 ? { ...p, latinName: '' } : p));
  await openFx(page, event);
  await ask(page);
  await expect(check(page)).toContainText('3 名棋手缺少拉丁字母姓名：张三、李四、王五');
  await expect(check(page).getByRole('button', { name: '去修改' })).toBeVisible();
  await expect(check(page).getByRole('button', { name: '导出' })).toBeDisabled();
  await check(page).getByRole('button', { name: '自动生成拼音' }).click();
  const report = await save(page);
  for (const name of ['Zhang, San', 'Li, Si', 'Wang, Wu']) expect(report).toContain(name);
});

test('S05-E02: a chief arbiter without a FIDE ID is warned about, and the report still goes out', async ({ page }) => {
  await openFx(page, at(5));
  await ask(page);
  await expect(check(page)).toContainText('主裁判缺少 FIDE ID，FIDE 可能不接受上报。');
  expect(await save(page)).toContain('Player01');
});

test('S05-E03: five players without a federation are counted', async ({ page }) => {
  const event = at(5);
  event.players = event.players.map((p, i) => (i < 5 ? { ...p, federation: '' } : p));
  await openFx(page, event);
  await ask(page);
  await expect(check(page)).toContainText('5 名棋手缺少协会代码。');
});

test('S05-E04: two sides of a game that disagree stop the import', async ({ page }) => {
  // As in crates/core/tests/s05_detail.rs: player 12 on line 37; in round 4, 12
  // names 30, 30 names 15, and 1, who played 12, sat out.
  const lines = text('FX-02@R9.trf').split(/\r?\n/);
  const first = lines.findIndex((line) => line.startsWith('001'));
  for (const [player, cell] of [[1, '0000 - Z'], [12, '  30 w ='], [30, '  15 b =']] as const) {
    const line = lines[first + player - 1]!;
    lines[first + player - 1] = line.slice(0, 121) + cell + line.slice(129);
  }
  lines.splice(first, 0, ...Array<string>(36 - 11 - first).fill('### padding'));
  await openFx(page, at(1));
  await toSettings(page);
  await give(page, 'bad.trf', Buffer.from(lines.join('\r\n')));
  await expect(page.getByRole('alert')).toContainText('第 37 行第 4 轮：12 号的对手是 30 号，但 30 号本轮对手是 15 号。');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('aside nav button')).toHaveCount(1);
});

test('S05-E05: a Windows-1252 report is read, and said to be', async ({ page }) => {
  await openFx(page, at(1));
  await toSettings(page);
  await give(page, 'latin.trf', Buffer.from(text('FX-02@R9.trf').replace('Player01', 'M\u00fcller  '), 'latin1'));
  const preview = page.getByRole('dialog');
  await preview.getByText('警告').click();
  await expect(preview).toContainText('文件不是 UTF-8，已按 Windows-1252 读取，请核对姓名。');
  await expect(preview).toContainText('Müller');
});

test('S05-E06: an engine that gives up is quoted, and round 6 is not paired', async ({ page }) => {
  // The engine is stood in for where the page hands it its work.
  await page.addInitScript(() => {
    const send = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, message: { id: number; request?: object }, ...rest: never[]) {
      const request = message?.request ?? {};
      const answer = 'pair' in request ? { error: 'noValidPairing' } : 'engine_says' in request ? { value: 'no valid pairing' } : null;
      if (answer) queueMicrotask(() => this.dispatchEvent(new MessageEvent('message', { data: { id: message.id, ...answer } })));
      else send.call(this, message, ...rest);
    } as typeof send;
  });
  await openFx(page, at(5));
  await page.keyboard.press('F6');
  await confirmPair(page);
  await page.getByRole('button', { name: '直接编排' }).click();
  const failed = page.getByRole('alertdialog', { name: '引擎没能生成本轮配对' });
  await expect(failed.getByText('引擎没能生成本轮配对：no valid pairing。可以检查缺席名单后重试，或转入手工配对。', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: '第 6 轮', exact: true })).toHaveCount(0);
  await failed.getByRole('button', { name: '手工配对' }).click();
  await expect(failed).toHaveCount(0);
});
