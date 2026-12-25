// The fonts a PDF of the browser's carries: how each is written into the file,
// and whether any character was drawn with the missing-glyph box.
import { objectsOf, streamOf } from './pdf-text';

export function pdfFonts(pdf: Buffer) {
  const objects = objectsOf(pdf);
  const all = [...objects.values()];
  const dictionaries = all.filter((o) => /\/Type\s*\/Font\b(?!Descriptor)/.test(o));
  const descriptors = all.filter((o) => /\/Type\s*\/FontDescriptor/.test(o));
  const name = (o: string, key: string) => new RegExp(`/${key}\\s*/([\\w+,-]+)`).exec(o)?.[1] ?? '';
  let missing = 0;
  for (const o of all) {
    if (!/\/Type\s*\/Page(?!s)/.test(o)) continue;
    for (const [, id] of /\/Contents\s*(\[[^\]]*\]|\d+ 0 R)/.exec(o)![1]!.matchAll(/(\d+) 0 R/g)) {
      for (const [, codes] of streamOf(objects.get(Number(id))!).matchAll(/<((?:[0-9A-Fa-f]{4})+)>\s*Tj/g)) {
        missing += codes!.match(/.{4}/g)!.filter((c) => c === '0000').length;
      }
    }
  }
  return {
    types: [...new Set(dictionaries.map((o) => name(o, 'Subtype')))].sort(),
    /** Font names without the six letters that mark a subset. */
    names: [...new Set(descriptors.map((o) => name(o, 'FontName').replace(/^[A-Z]{6}\+/, '')))].sort(),
    embedded: descriptors.length > 0 && descriptors.every((o) => /\/FontFile2\s+\d+ 0 R/.test(o)),
    missing,
  };
}
