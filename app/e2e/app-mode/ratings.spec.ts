// S08 in the web app: a chosen list is kept beside the events, both still
// there after a reload.
import { expect, test } from '@playwright/test';

/** One line of the combined file's fixed columns. */
const row = (c: string[]) => [15, 61, 4, 4, 5, 5, 6, 7].map((width, i) => c[i].padEnd(width)).join('');
const LIST = [
  row(['ID Number', 'Name', 'Fed', 'Sex', 'Tit', 'WTit', 'SRtng', 'B-day']),
  row(['9100001', 'Quell, Hanna', 'CHN', 'F', '', '', '1650', '2014']),
  '',
].join('\n');

test('S08-N01: web app: a chosen list and the player taken from it are still there after a reload', async ({ page }) => {
  await page.route('https://ratings.fide.com/**', (route) => route.abort());
  await page.goto('/');
  await page.getByRole('button', { name: /new tournament/i }).first().click();
  await page.getByRole('textbox').first().fill('Autumn Open');
  await page.keyboard.press('Enter');
  await page.getByRole('tab', { name: 'Players' }).click();
  await page.getByRole('button', { name: 'Rating database', exact: true }).click();
  const library = page.getByRole('dialog', { name: 'Rating database' });
  await library.getByLabel('Choose a local file').first().setInputFiles({ name: 'list.txt', mimeType: 'text/plain', buffer: Buffer.from(LIST) });
  await expect(library.getByText('1 players imported')).toBeVisible();
  await library.getByRole('button', { name: 'Close', exact: true }).click();
  const box = page.getByRole('combobox', { name: 'Find a player (name, pinyin or ID)' });
  await box.fill('Quell');
  await expect(page.getByRole('option')).toContainText(['1650']);
  await box.press('Enter');
  await expect(page.getByRole('textbox', { name: /^Club / })).toBeFocused();

  await page.reload();
  await expect(page.getByText('Autumn Open').first()).toBeVisible();
  await page.getByRole('tab', { name: 'Players' }).click();
  await expect(page.getByRole('cell', { name: 'Quell, Hanna' }).first()).toBeVisible();
  await box.fill('Quell');
  await expect(page.getByRole('option')).toContainText(['1650']);
});
