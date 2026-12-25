// What the S13 font cases read from a shipped font file: which characters it
// has, how wide its digits are once `tnum` is on, and its width class.
import { readFileSync } from 'node:fs';
import { tablesOf } from '../scripts/fonts/sfnt.ts';

/** `cmap`: the characters of the Unicode subtables (formats 4 and 12). */
function characters(cmap: Buffer) {
  const map = new Map<number, number>();
  for (let i = 0; i < cmap.readUInt16BE(2); i++) {
    const at = cmap.readUInt32BE(8 + i * 8);
    const format = cmap.readUInt16BE(at);
    if (format === 12) {
      for (let g = 0; g < cmap.readUInt32BE(at + 12); g++) {
        const group = at + 16 + g * 12;
        const [from, to, glyph] = [0, 4, 8].map((n) => cmap.readUInt32BE(group + n)) as [number, number, number];
        for (let c = from; c <= to; c++) map.set(c, glyph + c - from);
      }
    } else if (format === 4) {
      const segments = cmap.readUInt16BE(at + 6) / 2;
      const ends = at + 14;
      for (let s = 0; s < segments; s++) {
        const [to, from] = [cmap.readUInt16BE(ends + s * 2), cmap.readUInt16BE(ends + 2 + (segments + s) * 2)];
        const delta = cmap.readUInt16BE(ends + 2 + (segments * 2 + s) * 2);
        const offsetAt = ends + 2 + (segments * 3 + s) * 2;
        const offset = cmap.readUInt16BE(offsetAt);
        for (let c = from; c <= to && c < 0xffff; c++) {
          let glyph = offset ? cmap.readUInt16BE(offsetAt + offset + (c - from) * 2) : c;
          if (!offset || glyph) glyph = (glyph + delta) & 0xffff;
          if (glyph && !map.has(c)) map.set(c, glyph);
        }
      }
    }
  }
  return map;
}

function covered(gsub: Buffer, at: number): number[] {
  const count = gsub.readUInt16BE(at + 2);
  if (gsub.readUInt16BE(at) === 1) return Array.from({ length: count }, (_, i) => gsub.readUInt16BE(at + 4 + i * 2));
  return Array.from({ length: count }, (_, i) => {
    const [from, to] = [gsub.readUInt16BE(at + 4 + i * 6), gsub.readUInt16BE(at + 6 + i * 6)];
    return Array.from({ length: to - from + 1 }, (_, n) => from + n);
  }).flat();
}

/** The single substitutions the `tnum` feature makes, glyph for glyph. */
function tabular(gsub: Buffer | undefined) {
  const map = new Map<number, number>();
  if (!gsub) return map;
  const features = gsub.readUInt16BE(6);
  const lookups = gsub.readUInt16BE(8);
  const wanted = new Set<number>();
  for (let i = 0; i < gsub.readUInt16BE(features); i++) {
    const record = features + 2 + i * 6;
    if (gsub.toString('latin1', record, record + 4) !== 'tnum') continue;
    const table = features + gsub.readUInt16BE(record + 4);
    for (let n = 0; n < gsub.readUInt16BE(table + 2); n++) wanted.add(gsub.readUInt16BE(table + 4 + n * 2));
  }
  for (const index of wanted) {
    const lookup = lookups + gsub.readUInt16BE(lookups + 2 + index * 2);
    for (let n = 0; n < gsub.readUInt16BE(lookup + 4); n++) {
      let at = lookup + gsub.readUInt16BE(lookup + 6 + n * 2);
      let type = gsub.readUInt16BE(lookup);
      if (type === 7) { type = gsub.readUInt16BE(at + 2); at += gsub.readUInt32BE(at + 4); }
      if (type !== 1) throw new Error(`tnum lookup of type ${type} is not understood`);
      covered(gsub, at + gsub.readUInt16BE(at + 2)).forEach((glyph, i) => {
        if (!map.has(glyph)) map.set(glyph, gsub.readUInt16BE(at) === 1 ? (glyph + gsub.readInt16BE(at + 4)) & 0xffff : gsub.readUInt16BE(at + 6 + i * 2));
      });
    }
  }
  return map;
}

/** The name a PDF calls the font by. */
function postScriptName(name: Buffer) {
  for (let i = 0; i < name.readUInt16BE(2); i++) {
    const at = 6 + i * 12;
    if (name.readUInt16BE(at) !== 3 || name.readUInt16BE(at + 6) !== 6) continue;
    const from = name.readUInt16BE(4) + name.readUInt16BE(at + 10);
    return Buffer.from(name.subarray(from, from + name.readUInt16BE(at + 8))).swap16().toString('utf16le');
  }
  return '';
}

export function fontFile(file: string) {
  const t = tablesOf(readFileSync(new URL(`../public/fonts/${file}`, import.meta.url)));
  const chars = characters(t.get('cmap')!);
  const metrics = t.get('hhea')!.readUInt16BE(34);
  const tnum = tabular(t.get('GSUB'));
  return {
    chars,
    name: postScriptName(t.get('name')!),
    variable: t.has('fvar') || t.has('CFF ') || t.has('CFF2'),
    widthClass: t.get('OS/2')!.readUInt16BE(6),
    /** The advance of each of 0–9 the font has, with `tnum` on. */
    digits: [...'0123456789'].flatMap((d) => {
      const glyph = chars.get(d.codePointAt(0)!);
      return glyph ? [t.get('hmtx')!.readUInt16BE(Math.min(tnum.get(glyph) ?? glyph, metrics - 1) * 4)] : [];
    }),
  };
}
