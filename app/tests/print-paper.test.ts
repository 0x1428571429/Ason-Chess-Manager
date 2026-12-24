import { expect, test } from 'bun:test';
import { usualPaper } from '../src/lib/print';

test('S13-N33 Letter is chosen by the federation, else by the region (F1)', () => {
  expect(usualPaper('zh-CN')).toBe('');
  expect(usualPaper('en-US')).toBe('Letter');
  expect(usualPaper('es-CL')).toBe('Letter');
  expect(usualPaper('en-US', 'CHN')).toBe('');
  expect(usualPaper('zh-CN', 'can')).toBe('Letter');
});
