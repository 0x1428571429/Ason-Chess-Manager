// The reader as it is handed out: one file, opened from disk with no network.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';

const publish = new URL('../../crates/publish/', import.meta.url);
const page = new URL('reader.html?lang=zh', publish).href;
const sample = (name: string) => fileURLToPath(new URL(`samples/frozen-v3/${name}.asonevent`, publish));
// The test keys of crates/publish/src/samples.rs.
const keys = {
  name: 'keys.json', mimeType: 'application/json',
  buffer: Buffer.from(JSON.stringify({ encryption: { 1: '11'.repeat(32) }, signing: { 1: 'a09aa5f47a6759802ff955f8dc2d2a14a5c99d23be97f864127ff9383455a4f0' } })),
};

test('opens an event with no app, no server and no internet', async ({ page: tab, context }) => {
  await context.setOffline(true);
  const asked: string[] = [];
  tab.on('request', (r) => { if (!/^(file|data|blob):/.test(r.url())) asked.push(r.url()); });
  await tab.goto(page);
  await tab.getByLabel('读取密钥（.json）').setInputFiles({ ...keys, buffer: Buffer.from('{}') });
  await expect(tab.getByRole('alert')).toHaveText('这不是读取密钥文件。');
  await tab.getByLabel('读取密钥（.json）').setInputFiles(keys);
  const file = tab.getByLabel('赛事文件（.asonevent）');

  await file.setInputFiles(sample('ongoing'));
  await expect(tab.getByRole('heading')).toHaveText('示例公开赛');
  await tab.getByRole('button', { name: '对阵 1' }).click();
  await expect(tab.getByRole('row').nth(1)).toContainText('示例甲');
  await expect(tab.getByRole('row').nth(1)).toContainText('1 - 0');
  // The player who is not to be named.
  await expect(tab.getByRole('row').nth(3)).toContainText('#3');
  await tab.getByRole('button', { name: '排名' }).click();
  await expect(tab.getByRole('columnheader', { name: '积分' })).toBeVisible();

  const forged = readFileSync(sample('ongoing'));
  forged[60]! ^= 1;
  await file.setInputFiles({ name: 'x.asonevent', mimeType: '', buffer: forged });
  await expect(tab.getByRole('alert')).toHaveText('这不是真实的赛事文件，或者文件已损坏。');
  await expect(tab.getByRole('table')).toHaveCount(0);

  const later = readFileSync(sample('ongoing'));
  later[4] = 2;
  await file.setInputFiles({ name: 'x.asonevent', mimeType: '', buffer: later });
  await expect(tab.getByRole('alert')).toHaveText('这个文件需要新版阅读器。');

  await file.setInputFiles(sample('withdrawn'));
  await expect(tab.getByText('主办方已撤回这场比赛。')).toBeVisible();
  expect(asked).toEqual([]);
});
