// S05: the report checked before it goes out, read before it comes in, and what
// is offered when the engine gives up. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Download, type Page } from '@playwright/test';
import { loadCore } from '../src/lib/core';
import { event, open, confirmPair, passChecks } from './event';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));

const toSettings = (page: Page) => page.getByRole('tab', { name: '设置' }).click();
const exportAs = async (page: Page, name: 'TRF16' | 'TRF26（草案）') => {
  await page.getByRole('button', { name, exact: true }).click();
  await passChecks(page);
};
const check = (page: Page) => page.getByRole('alertdialog', { name: '导出前检查' });
const read = async (download: Download) => ({ name: download.suggestedFilename(), text: readFileSync(await download.path(), 'utf8') });
/** The most round columns on any player's line. */
const rounds = (text: string) => Math.max(...text.split('\r\n').filter((line) => line.startsWith('001')).map((line) => Math.ceil((line.length - 89) / 10)));

/** An event made by the core from these names, saved as the app keeps it. */
async function made(names: string[], paired = 0, protect = false) {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system: 'swiss', rounds: 3 });
  send('add_players', { index: 0, text: names.map((n, i) => `${n}, ${2000 - i}`).join('\n') });
  let saved = send<Record<string, unknown>[]>('save');
  if (protect) {
    saved = saved.map((t) => ({ ...t, desk: { forbidden: [[1, 2]] } }));
    send('load', { all: saved });
  }
  for (let i = 0; i < paired; i++) send('pair', { index: 0 });
  return { saved: () => send<object[]>('save'), set: () => [] };
}

test('S05-T07: a round still being played is left out, or its recorded games taken along', async ({ page }) => {
  const played = await event(6);
  played.set(6, 1, 'draw');
  await open(page, played);
  await toSettings(page);
  await exportAs(page, 'TRF16');
  await expect(check(page)).toContainText('第 6 轮还有 4 局未录，导出只包含第 1–5 轮。');
  await expect(check(page)).toContainText('主裁判缺少 FIDE ID');
  await expect(check(page).getByRole('radio', { name: '只导出到第 5 轮' })).toBeChecked();
  const first = page.waitForEvent('download');
  await check(page).getByRole('button', { name: '导出' }).click();
  const short = await read(await first);
  expect(short.name).toBe('T_TRF16.txt');
  expect(rounds(short.text)).toBe(5);
  await exportAs(page, 'TRF26（草案）');
  await check(page).getByRole('radio', { name: '包含第 6 轮已录部分' }).check();
  await expect(check(page).getByText('! 第 6 轮还有 4 局未录。', { exact: true })).toBeVisible();
  const second = page.waitForEvent('download');
  await check(page).getByRole('button', { name: '导出' }).click();
  const long = await read(await second);
  expect(long.name).toBe('T_TRF26.txt');
  expect(long.text).toContain('\r\n142 6\r\n');
  expect(rounds(long.text)).toBe(6);
});

test('S05-T05: Chinese names hold the report back until spelt in pinyin', async ({ page }) => {
  await open(page, await made(['张伟明', '王小雨', 'Sample Ana', 'Sample Ben']));
  await toSettings(page);
  await exportAs(page, 'TRF16');
  await expect(check(page)).toContainText('2 名棋手缺少拉丁字母姓名：张伟明、王小雨');
  await expect(check(page).getByRole('button', { name: '导出' })).toBeDisabled();
  await expect(check(page).getByRole('button', { name: '自动生成拼音' })).toBeFocused();
  await check(page).getByRole('button', { name: '自动生成拼音' }).click();
  await expect(check(page)).toContainText('✓ 对局与结果一致');
  const saved = page.waitForEvent('download');
  await check(page).getByRole('button', { name: '导出' }).click();
  expect((await read(await saved)).text).toContain('Zhang, Weiming');
});

test('S05: with nothing to say the report is saved at once', async ({ page }) => {
  const clean = await event(1);
  const saved = clean.saved() as { info: object; players: object[] }[];
  saved[0].info = { ...saved[0].info, arbiterFideId: '8600999' };
  saved[0].players = saved[0].players.map((p) => ({ ...p, federation: 'CHN' }));
  for (let board = 1; board <= 5; board++) clean.set(1, board, 'draw');
  const results = (clean.saved() as { rounds: object[] }[])[0].rounds;
  await open(page, { ...clean, saved: () => [{ ...saved[0], rounds: results }] });
  await toSettings(page);
  const download = page.waitForEvent('download');
  await exportAs(page, 'TRF16');
  expect((await read(await download)).name).toBe('T_TRF16.txt');
  await expect(check(page)).toHaveCount(0);
});

test('S05 §4: a report is shown before it is taken in, then carried on', async ({ page }) => {
  const source = await event(3);
  await open(page, source);
  await toSettings(page);
  await exportAs(page, 'TRF16');
  const download = page.waitForEvent('download');
  await check(page).getByRole('button', { name: '导出' }).click();
  const report = (await read(await download)).text;
  const give = (name: string, text: string | Buffer) => page.locator('input[accept=".trf,.trfx,.txt"]')
    .setInputFiles({ name, mimeType: 'text/plain', buffer: Buffer.from(text) });

  await give('t.txt', report);
  const preview = page.getByRole('dialog', { name: '导入 T' });
  await expect(preview).toContainText('TRF16');
  await expect(preview).toContainText('棋手 10 人 · 2 轮');
  await expect(preview.locator('tbody tr')).toHaveCount(10);
  // The round not yet played stays behind, as the check offered.
  await preview.getByRole('button', { name: '导入' }).click();
  await expect(preview).toHaveCount(0);
  await expect(page.locator('aside nav button')).toHaveCount(2);

  // Two sides that disagree: refused, with the line and the round.
  await toSettings(page);
  const lines = report.split('\r\n');
  const at = lines.findIndex((line) => line.startsWith('001    1'));
  const other = lines[at].slice(91, 95).trim() === '2' ? '   3' : '   2';
  lines[at] = lines[at].slice(0, 91) + other + lines[at].slice(95);
  await give('bad.txt', lines.join('\r\n'));
  await expect(page.getByRole('alert')).toContainText(new RegExp(`第 ${at + 1} 行第 1 轮`));

  // Windows-1252 is read, and said to be.
  await give('latin.txt', Buffer.from(report.replace('Player 1 ', 'Ren\u00e9 A   '), 'latin1'));
  await preview.getByText('警告').click();
  await expect(preview).toContainText('Windows-1252');
  await expect(preview).toContainText('René A');
});

test('S05-T08: when the engine finds no pairing, try again, pair by hand or keep its input', async ({ page }) => {
  // Two players who are not to meet: a club alone is let go when nothing else pairs (S10 2.1).
  await open(page, await made(['Sample Ana', 'Sample Ben'], 0, true));
  await page.keyboard.press('F6');
  await confirmPair(page);
  await page.getByRole('alertdialog').getByRole('button', { name: '继续编排' }).click();
  const failed = page.getByRole('alertdialog', { name: '引擎没能生成本轮配对' });
  // The engine's own sentence, not the app's words for a failure it cannot quote.
  await expect(failed).toContainText('引擎没能生成本轮配对：The players could not be simultaneously matched while satisfying all absolute criteria。可以检查缺席名单后重试');
  await expect(failed).toContainText('按现有规则找不到合法编排。可能原因：禁止配对过多。');
  await expect(failed).not.toContainText('没有符合规则的对阵');
  const download = page.waitForEvent('download');
  await failed.getByRole('button', { name: '导出诊断文件' }).click();
  const file = await read(await download);
  expect(file.name).toBe('T_diagnostics.txt');
  expect(file.text).toContain('### engine:');
  expect(file.text).not.toContain('Sample');
  await failed.getByRole('button', { name: '重试' }).click();
  await failed.getByRole('button', { name: '手工配对' }).click();
  await expect(failed).toHaveCount(0);
  await expect(page.locator('textarea')).toBeVisible();
});
