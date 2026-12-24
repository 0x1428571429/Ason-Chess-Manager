// S08: getting lists, keeping versions, and what goes wrong on the way.
import { expect, test } from '@playwright/test';
import { fx12 } from './fx';
import { box, install, installMonth, LIST, list, options, serve, start, window_ } from './s08';

const download = (page: import('@playwright/test').Page) => page.getByRole('button', { name: '下载 FIDE 表' }).first().click();
const library = async (page: import('@playwright/test').Page) => {
  await page.getByRole('button', { name: '等级分库', exact: true }).click();
  return window_(page, '等级分库');
};

test('S08-E01: with the server unreachable the reason and Retry are shown, and the old list still works', async ({ page }) => {
  await start(page);
  await download(page);
  await expect(page.getByText('下载失败：网络不通。')).toBeVisible();
  await expect(page.getByRole('button', { name: '重试' })).toBeVisible();
  await installMonth(page, '2026-12');
  await (await library(page)).getByRole('button', { name: '下载 FIDE 表' }).click();
  await expect(window_(page, '等级分库').getByText('下载失败：网络不通。')).toBeVisible();
  await window_(page, '等级分库').getByRole('button', { name: '关闭', exact: true }).click();
  await box(page).fill('f8600001');
  await expect(options(page)).toHaveCount(1);
});

for (const [status, said] of [[403, '下载失败：服务器拒绝访问（403）。'], [404, '下载失败：服务器上没有这个文件（404）。']] as const) {
  test(`S08 T-F10: a ${status} says why and a chosen file takes its place`, async ({ page }) => {
    await start(page);
    await page.route('https://lists.invalid/**', (route) => route.fulfill({ status, headers: { 'access-control-allow-origin': '*' } }));
    await download(page);
    await expect(page.getByText(said)).toBeVisible();
    await page.locator('.rating-notices').getByLabel('选择本地文件').setInputFiles({ name: 'list.txt', mimeType: 'text/plain', buffer: fx12('2026-12') });
    await expect(page.getByText('已导入 500 人')).toBeVisible();
    await expect(page.getByText(said)).toBeHidden();
  });
}

test('S08-E02 T-C-144: a download cancelled half way leaves the version and its count', async ({ page }) => {
  // The service sends half of the file and then waits.
  await page.addInitScript(([url]) => {
    const real = window.fetch;
    window.fetch = (input, init) => {
      if (String(input) !== url) return real(input, init);
      const body = new ReadableStream({
        start(stream) {
          stream.enqueue(new Uint8Array(500));
          init?.signal?.addEventListener('abort', () => stream.error(new DOMException('stopped', 'AbortError')));
        },
      });
      return Promise.resolve(new Response(body, { headers: { 'content-length': '1000' } }));
    };
  }, [LIST] as const);
  await start(page);
  await installMonth(page, '2026-12');
  const window_ = await library(page);
  await window_.getByRole('button', { name: '下载 FIDE 表' }).click();
  await expect(window_.getByText('正在下载 FIDE 表 50%')).toBeVisible();
  await window_.locator('.rating-notices').getByRole('button', { name: '取消' }).click();
  await expect(window_.getByText('下载未完成，仍在用 2026-12 版。')).toBeVisible();
  await expect(window_.getByRole('table', { name: '管理版本' }).locator('tbody tr')).toHaveCount(1);
  await expect(window_.locator('tbody tr')).toContainText('500');
});

test('S08-N03 T-C-144: an unchanged file is not downloaded again', async ({ page }) => {
  await start(page, [], { at: '2026-12-01T10:00:00' });
  const asked: string[] = [];
  await serve(page, fx12('2026-12'), undefined, asked);
  await download(page);
  await expect(page.getByText('已导入 500 人')).toBeVisible();
  asked.length = 0;
  const window_ = await library(page);
  await window_.getByRole('button', { name: '检查更新' }).click();
  await expect(window_.getByText('FIDE 等级分库没有新版本（当前是 2026-12，12 月 1 日下载）。')).toBeVisible();
  expect(asked).toEqual(['HEAD']);
});

test('S08-N02: from the first of a month a newer list is offered', async ({ page }) => {
  await start(page, [], { at: '2026-12-15T10:00:00' });
  await installMonth(page, '2026-12');
  await serve(page, fx12('2026-11'), { etag: '"b"', modified: 'Fri, 01 Jan 2027 00:00:00 GMT' });
  await page.clock.setFixedTime(new Date('2027-01-02T10:00:00'));
  await page.reload();
  await expect(page.getByText('有新的 FIDE 等级分表（2027-01），要下载吗？')).toBeVisible();
  await expect(page.getByRole('button', { name: '下载', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '暂不下载' }).click();
  await expect(page.getByText('有新的 FIDE 等级分表（2027-01），要下载吗？')).toBeHidden();
});

test('S08-B01: a list is called old only after two full months', async ({ page }) => {
  await start(page, [], { at: '2026-10-24T10:00:00' });
  await installMonth(page, '2026-12');
  for (const [day, old] of [['2026-12-24', false], ['2026-12-25', true]] as const) {
    await page.clock.setFixedTime(new Date(`${day}T10:00:00`));
    await page.reload();
    await box(page).fill('f8600001');
    await expect(options(page)).toHaveCount(1);
    await expect(page.getByText('等级分表是 2026-10 的')).toBeVisible({ visible: old });
  }
});

test('S08-N04 T-C-144 T-C-145: seven versions are told, none deleted; the one in use cannot be, and an old one can be used again', async ({ page }) => {
  await start(page, [], { at: '2026-06-02T10:00:00' });
  for (let month = 6; month <= 12; month++) {
    await page.clock.setFixedTime(new Date(`2026-${String(month).padStart(2, '0')}-02T10:00:00`));
    await install(page, list([{ id: 9100001, name: 'Quell, Hanna', rating: 1500 + month }]), 1);
  }
  await expect(page.getByText('已有 7 个版本，可以删掉最旧的 2026-06 版')).toBeVisible();
  const window_ = await library(page);
  const versions = window_.getByRole('table', { name: '管理版本' }).locator('tbody tr');
  await expect(versions).toHaveCount(7);
  await expect(versions.first().getByRole('button', { name: '删除' })).toBeDisabled();
  await expect(versions.first()).toContainText('正在使用的版本不能删除');
  await window_.locator('tr[data-version="2026-07"]').getByRole('button', { name: '设为当前' }).click();
  await window_.getByRole('button', { name: '关闭', exact: true }).click();
  await box(page).fill('Quell');
  await expect(options(page).first()).toContainText('1507');
});

test('a national table is mapped column by column and its template kept', async ({ page }) => {
  await start(page);
  const file = { name: 'CCA.csv', mimeType: 'text/csv', buffer: Buffer.from('编号,姓名,等级分\nN001,张三,1550\n') };
  await page.locator('.rating-notices input[type=file]').setInputFiles(file);
  const window_ = page.getByRole('dialog', { name: '导入国家表' });
  await expect(window_.getByRole('cell', { name: '张三' })).toBeVisible();
  await window_.getByRole('button', { name: '导入', exact: true }).click();
  await expect(window_).toBeHidden();
  await box(page).fill('zs');
  await expect(options(page).first()).toContainText('CCA');
});
