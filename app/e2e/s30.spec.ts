// Notification settings (spec S30). Invented players only.
import { expect, test } from '@playwright/test';
import { event, open } from './event';

test('S30 T01 notifications are off until switched on, and need the results site', async ({ page }) => {
  await open(page, await event());
  await page.getByRole('tab', { name: '设置' }).click();
  const panel = page.getByRole('region', { name: '通知' });
  await expect(panel).toContainText('需要先发布到成绩站');
  await expect(panel.getByRole('checkbox', { name: '向订阅者发送通知' })).not.toBeChecked();
  await expect(panel.locator('[data-channel="sms"]')).toContainText('缺少：自己的短信服务商密钥');
  await panel.getByRole('textbox', { name: '公告内容' }).fill('午休到 14:00');
  await expect(panel.getByRole('button', { name: '发送' })).toBeDisabled();
});
