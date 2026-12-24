import { expect, test } from '@playwright/test';
import { zh } from '../src/locales/zh';
import { event, open } from './event';

/** A merge that keeps one side of a screen drops the other side's buttons without any other test noticing. */
test('every screen keeps its print, export and round buttons', async ({ page }) => {
  await open(page, await event(1));
  const has = async (...names: string[]) => {
    for (const name of names) await expect(page.locator('main').getByRole('button', { name, exact: true }).first(), name).toBeVisible();
  };
  await has(zh.print, zh.printByName, zh.printSlips, zh.pgnImport, zh.pgnExport, zh.pairAgain, zh.deleteRound);
  await page.getByRole('tab', { name: zh.standings }).click();
  await has(zh.print, zh.exportCsv);
  await page.getByRole('tab', { name: zh.settings }).click();
  await has(zh.pgnImport, zh.pgnExport);
  await expect(page.locator('main label', { hasText: zh.trfImport })).toBeVisible();
});

test('a player list saved by Windows as Windows-1252 keeps its accents', async ({ page }) => {
  await open(page, await event(0));
  await page.getByRole('tab', { name: zh.players }).click();
  await page.locator('input[type=file][accept=".csv,.txt"]').setInputFiles({ name: 'p.csv', mimeType: 'text/csv', buffer: Buffer.from('Jürgen Müller, 1900\r\n', 'latin1') });
  await expect(page.getByText('Jürgen Müller')).toBeVisible();
});
