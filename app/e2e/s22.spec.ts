// S22, reporting to a federation and the federation edition. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { zh } from '../src/locales/filing/zh';
import { zh as office } from '../src/locales/office/zh';
import type { Tournament } from '../src/lib/api';
import { confirmPair, event, open, passChecks } from './event';

const fill = (text: string, ...values: unknown[]) => values.reduce<string>((s, v) => s.replace(/\{\w\}/, String(v)), text);
const day = (back: number) => new Date(Date.now() - back * 86_400_000).toLocaleDateString('sv-SE');

/** An event with `rounds` paired, the last one open, and every player complete. */
async function made(rounds: number, players: number, change: (t: Tournament) => void = () => {}, played = false) {
  const built = await event(rounds, players, Math.max(rounds, 7));
  if (played) for (let board = 1; board <= players / 2; board++) built.set(rounds, board, 'draw');
  const all = built.saved() as unknown as Tournament[];
  all[0]!.players.forEach((p, i) => Object.assign(p, { birth: '1990', sex: 'm', nationalId: `0000${1000 + i}` }));
  change(all[0]!);
  return { set: built.set, saved: () => all };
}

async function filing(page: Page, federation?: string) {
  await page.getByRole('button', { name: office.ofReports, exact: true }).click();
  await passChecks(page);
  await page.getByRole('button', { name: zh.flReportButton, exact: true }).click();
  const dialog = page.getByRole('dialog', { name: zh.flReportButton });
  if (federation) await dialog.getByLabel(zh.flTitle).selectOption(federation);
  return dialog;
}

const close = (page: Page) => page.getByRole('button', { name: zh.flClose, exact: true }).click();

async function exported(page: Page) {
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: zh.flExport, exact: true }).click();
  return (await download).suggestedFilename();
}

test('S22 T-C-12 three missing birth years are marked and can be seen alone', async ({ page }) => {
  await open(page, await made(1, 8, (t) => { for (const i of [1, 3, 4]) t.players[i]!.birth = ''; }));
  await filing(page, 'FIDE');
  await close(page);
  await page.getByRole('tab', { name: '棋手' }).click();
  await expect(page.locator('td.lacking')).toHaveCount(3);
  await page.getByRole('button', { name: '上报 FIDE 还缺 3 人的出生日期 [只看这些人]' }).click();
  await expect(page.locator('table.players tbody tr')).toHaveCount(3);
});

test('S22 T-C-13 accented letters stop the file until the one-click conversion is confirmed', async ({ page }) => {
  await open(page, await made(2, 8, (t) => { t.players[0]!.name = 'Zoë Test'; }));
  const dialog = await filing(page, 'FRA');
  await dialog.getByRole('button', { name: zh.flExport, exact: true }).click();
  await expect(dialog).toContainText(fill(zh.flBlocked, 1));
  await expect(dialog).toContainText(fill(zh.flLetters, 1, 'Zoë Test'));
  await dialog.getByRole('button', { name: zh.flConvert }).click();
  await expect(dialog).toContainText(zh.flConvertNote);
  await expect(dialog).toContainText('Zoë Test → Zoe Test');
  await dialog.getByRole('button', { name: zh.flApply }).click();
  expect(await exported(page)).toContain('FRA_R1-1.zip');
});

test('S22 T-C-106 S22 T-R2-26 packs follow the submitted rounds; S22-E01 none is sent twice', async ({ page }) => {
  await open(page, await made(5, 16));
  const dialog = await filing(page, 'FIDE');
  await expect(dialog).toContainText(zh.flNotChecked);
  await expect(dialog).toContainText(fill(zh.flLeftOut, 1, 4));
  expect(await exported(page)).toContain('FIDE_R1-4.zip');
  await dialog.getByRole('button', { name: zh.flMark }).click();
  await expect(dialog.getByRole('table', { name: zh.flLog })).toContainText(fill(zh.flSubmittedOn, day(0)));
  await dialog.getByLabel(zh.flFrom).fill('3');
  await dialog.getByRole('button', { name: zh.flExport, exact: true }).click();
  const [year, month] = (await dialog.getByLabel(zh.flPeriod, { exact: true }).inputValue()).split('-');
  await expect(dialog.locator('p.overdue')).toHaveText(fill(zh.flAlready, 1, 4, day(0).slice(5), year, Number(month)));
  await expect(dialog.getByRole('table', { name: zh.flLog }).locator('tbody tr')).toHaveCount(1);
  await dialog.getByLabel(zh.flFrom).fill('5');
  await dialog.getByRole('button', { name: zh.flExport, exact: true }).click();
  await expect(dialog).toContainText(zh.flNothing);
});

test('S22 T-C-107 eight days after the event, day five shows three left here and in the status bar', async ({ page }) => {
  await open(page, await made(2, 8, (t) => { t.info.endDate = day(5); }));
  const dialog = await filing(page, 'FIDE');
  await expect(dialog).toContainText(zh.flNoRule);
  await dialog.getByLabel(zh.flRule).selectOption('daysAfter');
  await dialog.getByLabel(zh.flNumber).fill('8');
  await dialog.getByLabel(zh.flPeriod, { exact: true }).focus();
  await expect(dialog).toContainText(fill(zh.flDue, 3));
  await close(page);
  await expect(page.locator('footer.statusbar')).toContainText(fill(zh.flDue, 3));
});

test('S22 S22-E02 four things the KNSB asks for are listed and may be overridden', async ({ page }) => {
  await open(page, await made(2, 16, (t) => { for (const i of [2, 5, 8, 11]) delete t.players[i]!.nationalId; }));
  const dialog = await filing(page, 'KNSB');
  await expect(dialog.getByRole('button', { name: fill(zh.flMissingKnsb, 12, 'Player 12') })).toBeVisible();
  await dialog.getByRole('button', { name: zh.flExport, exact: true }).click();
  const ask = page.getByRole('alertdialog');
  await expect(ask).toContainText('还有 4 处不符合荷兰 KNSB 的要求，导出的文件可能被退回。仍然导出吗？');
  const download = page.waitForEvent('download');
  await ask.getByRole('button', { name: zh.flAnyway }).click();
  await download;
});

test('S22 T-R2-27 an expired membership is marked in orange with its date', async ({ page }) => {
  await open(page, await made(1, 8, () => {}, true));
  const dialog = await filing(page);
  await dialog.getByLabel(zh.flExpiryLoad).setInputFiles({ name: 'members.csv', mimeType: 'text/csv', buffer: Buffer.from('ID;Expires\n00001000;2020-01-31\n') });
  await close(page);
  await page.getByRole('tab', { name: '棋手' }).click();
  await expect(page.getByText(zh.flExpired, { exact: true })).toHaveAttribute('title', fill(zh.flExpiredOn, '2020-01-31'));
  // The checklist before the next pairing names the member, and pairing goes on.
  await page.getByRole('tab', { name: '对阵' }).click();
  await page.getByRole('button', { name: '编排核对表', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: zh.flExpired })).toContainText('(2020-01-31)');
  await page.getByRole('button', { name: '‹' }).click();
  await page.getByRole('button', { name: '编排第 2 轮', exact: true }).click();
  await confirmPair(page);
  await expect(page.getByText('第 2 轮').first()).toBeVisible();
});

async function office_(page: Page) {
  await page.getByRole('button', { name: office.ofReports, exact: true }).click();
  await passChecks(page);
  await page.getByRole('button', { name: zh.fdTitle, exact: true }).click();
  return page.getByRole('dialog', { name: zh.fdTitle });
}

test('S22 S22-N02 a period with nothing reported says so', async ({ page }) => {
  await open(page, await made(1, 8));
  const dialog = await office_(page);
  await expect(dialog).toContainText('本期还没有赛事上报。');
});

test('S22 S22-N01 publishing asks first and then locks the period; S22 T05 not while one waits', async ({ page }) => {
  await open(page, await made(3, 8));
  const sent = await filing(page, 'CHN');
  const download = page.waitForEvent('download');
  await sent.getByRole('button', { name: zh.flSendFile }).click();
  const report = (await (await download).path())!;
  await close(page);
  const dialog = await office_(page);
  await dialog.getByLabel(zh.fdPeriod).fill('2027-01');
  await dialog.getByLabel(zh.fdUpload).setInputFiles({ name: 'report.json', mimeType: 'application/json', buffer: (await import('node:fs')).readFileSync(report) });
  await expect(dialog).toContainText(fill(zh.fdWaiting, 1));
  await expect(dialog.getByRole('button', { name: zh.fdPublish, exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: zh.fdView }).click();
  await dialog.getByRole('button', { name: zh.fdAccept, exact: true }).click();
  await dialog.getByRole('button', { name: zh.fdPublish, exact: true }).click();
  const ask = page.getByRole('alertdialog');
  await expect(ask).toContainText('发布后 2027-01 期等级分表将公开，本期锁定。');
  await ask.getByRole('button', { name: zh.fdOk }).click();
  await expect(dialog).toContainText(zh.fdLocked);
  await expect(dialog.getByRole('button', { name: zh.fdPublish, exact: true })).toBeDisabled();
  await expect(dialog.getByRole('button', { name: zh.fdCompute })).toBeDisabled();
});
