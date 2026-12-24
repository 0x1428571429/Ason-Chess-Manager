// S11 in the web app: events made by splitting, copying and importing are stored.
import { expect, test, type Page } from '@playwright/test';

async function events(page: Page) {
  return page.evaluate(() => new Promise<{ name: string; players: unknown[] }[]>((resolve, reject) => {
    const request = indexedDB.open('ason-chess-manager');
    request.onupgradeneeded = () => request.transaction!.abort();
    request.onsuccess = () => {
      const got = request.result.transaction('state').objectStore('state').get('all');
      got.onsuccess = () => resolve((got.result as { name: string; players: unknown[] }[] | undefined) ?? []);
      got.onerror = () => reject(got.error);
    };
    request.onerror = () => (request.error?.name === 'AbortError' ? resolve([]) : reject(request.error));
  }));
}
const sizes = async (page: Page) => (await events(page)).map((t) => t.players.length).sort((a, b) => a - b);

test.use({ locale: 'zh-CN' });

test('S11 web app: imported players, split groups and a copy are still there after a reload', async ({ page }) => {
  // An empty app opens on the window for a new event.
  await page.goto('/');
  const creating = page.getByRole('dialog', { name: '新建比赛' });
  await creating.getByRole('textbox').first().fill('Autumn Open');
  await creating.getByRole('button', { name: '创建' }).click();
  await expect.poll(async () => (await events(page)).length).toBe(1);
  await page.getByRole('tab', { name: '棋手', exact: true }).click();
  await page.getByRole('button', { name: '导入…' }).click();
  const importing = page.getByRole('dialog', { name: '导入棋手' });
  await importing.locator('input[type=file]').setInputFiles({ name: 'p.csv', mimeType: 'text/csv', buffer: Buffer.from('name,rating\nAna Test,2200\nBo Test,2100\nCy Test,1800\nDi Test,1700\n') });
  await importing.getByRole('button', { name: '导入', exact: true }).click();
  await expect(importing).toBeHidden();
  await expect.poll(() => sizes(page)).toEqual([4]);
  await page.getByRole('button', { name: '分组', exact: true }).click();
  const splitting = page.getByRole('dialog', { name: '拆分赛事' });
  await splitting.getByRole('button', { name: '拆分', exact: true }).click();
  await expect(splitting).toBeHidden();
  await expect.poll(() => sizes(page)).toEqual([2, 2, 4]);
  await page.getByRole('button', { name: '赛事文件' }).click();
  await page.getByRole('button', { name: '复制赛事' }).click();
  await page.getByRole('dialog', { name: '复制赛事' }).getByRole('button', { name: '创建' }).click();
  await expect.poll(async () => (await events(page)).length).toBe(4);
  const before = await events(page);
  await page.reload();
  await expect(page.getByText('Autumn Open').first()).toBeVisible();
  expect(await events(page)).toEqual(before);
});
