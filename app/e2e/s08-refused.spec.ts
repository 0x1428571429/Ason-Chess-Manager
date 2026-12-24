// S08: what a list or a download is refused for, each said in words.
import { expect, test } from '@playwright/test';
import { LIST, start, window_ } from './s08';

const download = (page: import('@playwright/test').Page) => page.getByRole('button', { name: '下载 FIDE 表' }).first().click();
const table = { name: 'CCA.csv', mimeType: 'text/csv', buffer: Buffer.from('编号,姓名,等级分\nN001,张三,1550\n') };

test('S08-E01: a server that fails gives its number', async ({ page }) => {
  await start(page);
  await page.route('https://lists.invalid/**', (route) => route.fulfill({ status: 500, headers: { 'access-control-allow-origin': '*' } }));
  await download(page);
  await expect(page.getByText('下载失败：服务器返回 500。')).toBeVisible();
});

test('S08-E02: a first download cancelled only says it did not finish', async ({ page }) => {
  await page.addInitScript(([url]) => {
    const real = window.fetch;
    window.fetch = (input, init) => (String(input) !== url ? real(input, init) : Promise.resolve(new Response(new ReadableStream({
      start: (stream) => init?.signal?.addEventListener('abort', () => stream.error(new DOMException('stopped', 'AbortError'))),
    }), { headers: { 'content-length': '1000' } })));
  }, [LIST] as const);
  await start(page);
  await download(page);
  await page.locator('.rating-notices').getByRole('button', { name: '取消' }).click();
  await expect(page.getByText('下载未完成。')).toBeVisible();
});

test('S08-T10: a national table without a name column, a bad list name and the same file twice are refused', async ({ page }) => {
  await start(page);
  const choose = () => page.locator('input[type=file][accept=".csv,.txt,.tsv"]').first().setInputFiles(table);
  const dialog = window_(page, '导入国家表');
  const go = () => dialog.getByRole('button', { name: '导入', exact: true }).click();
  await choose();
  const column = dialog.getByRole('combobox', { name: '每一列是什么 姓名' });
  await column.selectOption({ label: '不导入' });
  await go();
  await expect(page.getByText('请指定哪一列是姓名。')).toBeVisible();
  await column.selectOption({ label: '名称' });
  await dialog.getByRole('textbox').fill('FIDE');
  await go();
  await expect(page.getByText('名单名称不能为空，也不能叫 FIDE。')).toBeVisible();
  await dialog.getByRole('textbox').fill('CCA');
  await go();
  await expect(dialog).toBeHidden();
  await page.getByRole('button', { name: '等级分库', exact: true }).click();
  await window_(page, '等级分库').locator('input[type=file][accept=".csv,.txt,.tsv"]').last().setInputFiles(table);
  await go();
  await expect(page.getByText('这份名单已经导入过了。')).toBeVisible();
});
