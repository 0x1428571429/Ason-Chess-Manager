// The text of a PDF the browser made, read the way a reader of the file would:
// through each font's ToUnicode table. There is no pdftotext on the machines
// the tests run on. Only what that browser writes is understood.
import { inflateSync } from 'node:zlib';

export function objectsOf(pdf: Buffer) {
  const raw = pdf.toString('latin1');
  return new Map(Array.from(raw.matchAll(/(?:^|\n)(\d+) 0 obj\b([\s\S]*?)endobj/g), (m) => [Number(m[1]), m[2]]));
}

export function streamOf(body: string) {
  const stream = /stream\r?\n([\s\S]*?)\r?\nendstream/.exec(body)?.[1] ?? '';
  return /FlateDecode/.test(body) ? inflateSync(Buffer.from(stream, 'latin1')).toString('latin1') : stream;
}

const utf16 = (hex: string) => String.fromCharCode(...(hex.match(/.{4}/g) ?? []).map((x) => parseInt(x, 16)));

/** A font's glyph codes and the text each stands for. */
function cmap(text: string) {
  const map = new Map<string, string>();
  let width = 4;
  for (const [, block] of text.matchAll(/beginbfchar([\s\S]*?)endbfchar/g)) {
    for (const [, from, to] of block.matchAll(/<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]*)>/g)) {
      width = from.length;
      map.set(from.toUpperCase(), utf16(to));
    }
  }
  for (const [, block] of text.matchAll(/beginbfrange([\s\S]*?)endbfrange/g)) {
    for (const [, from, to, start] of block.matchAll(/<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>/g)) {
      width = from.length;
      for (let code = parseInt(from, 16), n = 0; code <= parseInt(to, 16); code++, n++) {
        const last = parseInt(start.slice(-4), 16) + n;
        map.set(code.toString(16).toUpperCase().padStart(width, '0'), utf16(start.slice(0, -4)) + String.fromCharCode(last));
      }
    }
  }
  return { map, width };
}

/** The text of every page, in the order it is drawn. */
export function pdfText(pdf: Buffer): string[] {
  const objects = objectsOf(pdf);
  const resolve = (value: string) => {
    const ref = /^\s*(\d+) 0 R/.exec(value);
    return ref ? objects.get(Number(ref[1]))! : value;
  };
  const pages = [...objects.values()].filter((o) => /\/Type\s*\/Page(?!s)/.test(o));
  return pages.map((page) => {
    const resources = resolve(page.slice(page.indexOf('/Resources') + '/Resources'.length));
    const fontsAt = resources.indexOf('/Font');
    const fontDict = fontsAt < 0 ? '' : resolve(resources.slice(fontsAt + '/Font'.length));
    const fonts = new Map<string, ReturnType<typeof cmap>>();
    for (const [, name, id] of fontDict.slice(0, fontDict.indexOf('>>')).matchAll(/\/(\w+)\s+(\d+) 0 R/g)) {
      const to = /\/ToUnicode\s+(\d+) 0 R/.exec(objects.get(Number(id))!)?.[1];
      if (to) fonts.set(name, cmap(streamOf(objects.get(Number(to))!)));
    }
    const contents = /\/Contents\s*(\[[^\]]*\]|\d+ 0 R)/.exec(page)![1];
    let text = '';
    let font: ReturnType<typeof cmap> | undefined;
    for (const [, id] of contents.matchAll(/(\d+) 0 R/g)) {
      const content = streamOf(objects.get(Number(id))!);
      // Where a glyph does not say which character it stands for, the browser
      // writes the text beside it (/ActualText), and readers take that.
      let replaced = false;
      for (const m of content.matchAll(/\/ActualText\s*<FEFF([0-9A-Fa-f]*)>|\bEMC\b|\/(\w+)\s+[\d.]+\s+Tf|<([0-9A-Fa-f]+)>/g)) {
        if (m[1] !== undefined) { text += utf16(m[1]); replaced = true; }
        else if (m[0] === 'EMC') replaced = false;
        else if (m[2]) font = fonts.get(m[2]);
        else if (font && !replaced) for (let i = 0; i < m[3].length; i += font.width) text += font.map.get(m[3].slice(i, i + font.width).toUpperCase()) ?? '\ufffd';
      }
    }
    return text;
  });
}
