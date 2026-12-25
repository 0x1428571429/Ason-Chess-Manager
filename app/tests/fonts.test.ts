// S13 F2: the fonts the app brings, read file by file.
import { expect, test } from 'bun:test';
import { fontFile } from '../e2e/font-file';
import { missingFonts } from '../scripts/fonts';
import sources from '../fonts/sources.json' with { type: 'json' };

const files = [...sources.fonts, ...sources.instances].map((f) => f.file);

test('the print fonts are all there and are the pinned ones (bun run fonts)', () => {
  expect(missingFonts()).toEqual([]);
});

test('S13-N14 in every font the ten digits are equally wide with tabular figures on', () => {
  const without: string[] = [];
  for (const file of files) {
    const { digits } = fontFile(file);
    // A script font with no digits of its own never draws them: Noto Sans does.
    if (!digits.length) without.push(file);
    else expect({ file, count: digits.length, widths: new Set(digits).size }).toEqual({ file, count: 10, widths: 1 });
  }
  expect(without.filter((f) => /^NotoSans(-|SC|TC|JP|KR)/.test(f))).toEqual([]);
});
