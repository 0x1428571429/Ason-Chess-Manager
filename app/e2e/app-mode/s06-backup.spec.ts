// S06-N05 where backups are kept: the line before pairing says how old the
// last one is.
import { confirmPair } from '../event';
import { expect, test } from '@playwright/test';
import { keep, seeded, side, zh } from './s14';

test.use({ locale: 'zh-CN' });

for (const [minutes, said] of [[30, false], [31, true], [45, true]] as const) {
  test(`S06-N05 a backup ${minutes} minutes old is ${said ? '' : 'not '}mentioned before pairing`, async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('showChecks', '1');
      (window as unknown as { showDirectoryPicker: unknown }).showDirectoryPicker = async () => (await navigator.storage.getDirectory()).getDirectoryHandle('copy', { create: true });
    });
    await seeded(page, { paired: 1, results: true });
    await side(page).getByRole('button', { name: zh.appSettings }).click();
    await page.getByRole('button', { name: zh.chooseFolder }).click();
    await side(page).getByRole('button', { name: '秋季公开赛' }).click();
    await keep(page);
    const written = () => page.evaluate(async () => {
      const folder = await (await navigator.storage.getDirectory()).getDirectoryHandle('copy') as unknown as { keys: () => AsyncIterable<string> };
      for await (const name of folder.keys()) if (name.startsWith('ason-backup-')) return Number(/\d+/.exec(name)![0]);
      return 0;
    });
    await expect.poll(written).toBeGreaterThan(0);
    // Half a minute past, so that the moment the file was closed does not tip it.
    await page.clock.setFixedTime(await written() + minutes * 60_000 + 30_000);
    await page.keyboard.press('F6');
    await confirmPair(page);
    const line = page.locator('[data-check="unsaved_backup"]');
    if (said) await expect(line).toContainText(`上次备份在 ${minutes} 分钟前。`);
    else await expect(page.locator('[data-check="unprinted_prev"]')).toBeVisible();
    if (!said) await expect(line).toHaveCount(0);
  });
}
