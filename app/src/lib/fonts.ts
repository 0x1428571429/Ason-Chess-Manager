// The fonts of the printed page (S13 F2). They are files beside the app, fetched
// by the browser only when a page has letters of their range; where one cannot
// be had, the system's font stands in. `reports/html/mod.rs` names the families.
// @font-face has no effect inside a shadow tree: the rules go in a document.

/** A family, its files' name, and the characters it is loaded for. */
const SCRIPTS: [string, string, string?][] = [
  ['OP Arabic', 'NotoSansArabic', 'U+0600-06FF,U+0750-077F,U+08A0-08FF,U+FB50-FDFF,U+FE70-FEFF'],
  ['OP Hebrew', 'NotoSansHebrew', 'U+0590-05FF,U+FB1D-FB4F'],
  ['OP Devanagari', 'NotoSansDevanagari', 'U+0900-097F,U+A8E0-A8FF'],
  ['OP Thai', 'NotoSansThai', 'U+0E01-0E5B'],
  ['OP Georgian', 'NotoSansGeorgian', 'U+10A0-10FF,U+1C90-1CBF,U+2D00-2D2F'],
  ['OP Armenian', 'NotoSansArmenian', 'U+0530-058F,U+FB13-FB17'],
  ['OP Bengali', 'NotoSansBengali', 'U+0980-09FF'],
  ['OP Tamil', 'NotoSansTamil', 'U+0B80-0BFF'],
];

const HAN = 'U+2E80-303F,U+3100-312F,U+3190-4DBF,U+4E00-9FFF,U+F900-FAFF,U+FE30-FE4F,U+FF00-FF64,U+FFA0-FFEF,U+20000-3FFFF';
const KANA = 'U+3040-30FF,U+31F0-31FF,U+FF65-FF9F';
const HANGUL = 'U+1100-11FF,U+3130-318F,U+AC00-D7AF';

/**
 * The four CJK fonts share their characters and differ in how some are drawn,
 * so the reader's language says which comes first: "OP CJK 1".
 */
function cjk(language: string): string[] {
  const first = /^zh-(Hant|TW|HK|MO)/i.test(language) ? 'TC' : language.startsWith('ja') ? 'JP' : language.startsWith('ko') ? 'KR' : 'SC';
  return [first, ...['SC', 'TC', 'JP', 'KR'].filter((l) => l !== first)];
}

const face = (family: string, file: string, weight: string, range?: string) =>
  `@font-face{font-family:"${family}";font-weight:${weight};src:url("${new URL(`fonts/${file}.ttf`, document.baseURI).href}") format("truetype")`
  + `${range ? `;unicode-range:${range}` : ''}}`;

const widths = (family: string, files: string, width: string, range?: string) =>
  (['400', '600', '700'] as const).map((weight) =>
    face(family, `${files}-${width}${{ 400: '', 600: 'SemiBold', 700: 'Bold' }[weight]}`, weight, range)).join('');

export function fontFaces(language: string): string {
  return widths('OP Sans', 'NotoSans', 'SemiCondensed')
    + widths('OP Condensed', 'NotoSans', 'Condensed')
    + SCRIPTS.map(([family, files, range]) => widths(family, files, 'SemiCondensed', range)).join('')
    + cjk(language).map((l, i) => {
      // Kana is Japanese and Hangul Korean whatever the reader's language.
      const range = [HAN, l === 'JP' && KANA, l === 'KR' && HANGUL].filter(Boolean).join(',');
      return face(`OP CJK ${i + 1}`, `NotoSans${l}-Regular`, '400', range) + face(`OP CJK ${i + 1}`, `NotoSans${l}-SemiBold`, '600 900', range);
    }).join('');
}

/**
 * Fetches what these pages are set in before they go to the printer: a face
 * nothing on screen uses would otherwise arrive after the page is printed.
 */
export async function loadFonts(pages: HTMLElement | ShadowRoot) {
  const wanted = new Map<string, string>();
  for (const element of pages.querySelectorAll<HTMLElement>('*')) {
    const own = Array.from(element.childNodes, (n) => (n.nodeType === 3 ? n.textContent : '')).join('');
    if (!own.trim()) continue;
    const style = getComputedStyle(element);
    // The host is not displayed on screen, but its styles are still worked out.
    for (const family of style.fontFamily.split(',').map((f) => f.trim().replace(/^"|"$/g, '')).filter((f) => f.startsWith('OP '))) {
      const key = `${style.fontWeight} 10px "${family}"`;
      wanted.set(key, (wanted.get(key) ?? '') + own);
    }
  }
  const all = Promise.all(Array.from(wanted, ([font, text]) => document.fonts.load(font, text).catch(() => [])));
  await Promise.race([all, new Promise((done) => setTimeout(done, 15_000))]);
}
