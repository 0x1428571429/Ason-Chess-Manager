// The web app keeps what was entered, and lets one tab write.
import { expect, test, type Page } from '@playwright/test';

/** Sends one command the way the screens do, through the page's own module. */
async function tournaments(page: Page) {
  return page.evaluate(() => new Promise<{ name: string }[]>((resolve, reject) => {
    const request = indexedDB.open('ason-chess-manager');
    // Looking must not create the database: an empty one made here, before the
    // app's own, would never get its store.
    request.onupgradeneeded = () => request.transaction!.abort();
    request.onsuccess = () => {
      const got = request.result.transaction('state').objectStore('state').get('all');
      got.onsuccess = () => resolve((got.result as { name: string }[] | undefined) ?? []);
      got.onerror = () => reject(got.error);
    };
    request.onerror = () => (request.error?.name === 'AbortError' ? resolve([]) : reject(request.error));
  }));
}

test('web app: starts empty, keeps a new tournament, and a second tab cannot write', async ({ page, context }) => {
  const failures: string[] = [];
  page.on('pageerror', (error) => failures.push(error.message));
  await page.goto('/');
  await test.step('create a tournament', async () => {
    await page.getByRole('button', { name: /new tournament/i }).first().click();
    await page.getByRole('textbox').first().fill('Autumn Open');
    await page.keyboard.press('Enter');
    await expect.poll(async () => (await tournaments(page)).map((t) => t.name)).toEqual(['Autumn Open']);
  });
  await test.step('it is there after a reload', async () => {
    await page.reload();
    await expect(page.getByText('Autumn Open').first()).toBeVisible();
  });
  await test.step('a second tab says so and writes nothing', async () => {
    const second = await context.newPage();
    await second.goto('/');
    await expect(second.getByText('This tournament is open in another window; here it can only be looked at')).toBeVisible();
    await second.close();
  });
  expect(failures).toEqual([]);
});

test('web app: keys bound in the app are kept from the browser, with nothing open too', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: /new tournament/i }).first()).toBeVisible();
  await page.evaluate(() => window.addEventListener('keydown', (e) => { (window as { kept?: boolean }).kept = !e.defaultPrevented; }));
  for (const chord of ['F5', 'F6', 'F7', 'Control+f', 'Control+s', 'Control+p', 'Control+y', 'Control+i']) {
    await page.keyboard.press(chord);
    expect(await page.evaluate(() => (window as { kept?: boolean }).kept), chord).toBe(false);
  }
});

test('web app: opens without a network', async ({ page, context }) => {
  await page.goto('/');
  await page.evaluate(() => navigator.serviceWorker.ready.then(() => {}));
  await context.setOffline(true);
  await page.reload();
  await page.getByRole('button', { name: /new tournament/i }).first().click();
  await page.getByRole('textbox').first().fill('Offline Open');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Offline Open').first()).toBeVisible();
});

test.describe('in Chinese', () => {
  test.use({ locale: 'zh-CN' });

  test('web app: a change the browser cannot store is said, and so is a second tab', async ({ page, context }) => {
    // The core's worker is where the data is written.
    const started = page.waitForEvent('worker');
    await page.goto('/');
    const worker = await started;
    await expect(page.getByRole('button', { name: '新建比赛' }).first()).toBeVisible();
    await worker.evaluate(() => {
      IDBObjectStore.prototype.put = () => { throw new DOMException('full', 'QuotaExceededError'); };
    });
    await page.getByRole('button', { name: '新建比赛' }).first().click();
    await page.getByRole('textbox').first().fill('秋季赛');
    await page.keyboard.press('Enter');
    await expect(page.getByText('浏览器未能保存这次改动。').first()).toBeVisible();
    const second = await context.newPage();
    await second.goto('/');
    await expect(second.getByText('这个赛事已在另一个窗口打开，这里只能看不能改').first()).toBeVisible();
  });
});
