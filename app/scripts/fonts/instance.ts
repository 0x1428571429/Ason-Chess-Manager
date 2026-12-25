// One weight of a variable TrueType font as a font of its own. The browser's PDF
// writer can only put a variable font in a file as Type 3 (S13 F7 forbids it),
// and Noto Sans CJK comes in no static TrueType. Only what these fonts use is
// understood: one axis, `glyf` and `gvar`.
import { fontOf, tablesOf, type Tables } from './sfnt.ts';

const f2dot14 = (b: Buffer, at: number) => b.readInt16BE(at) / 16384;

/** Where the weight lies on the axis, from -1 to 1, as `gvar` counts. */
function place(t: Tables, weight: number) {
  const fvar = t.get('fvar')!;
  const axis = fvar.readUInt16BE(4);
  if (fvar.readUInt16BE(8) !== 1) throw new Error('one axis expected');
  const [min, def, max] = [4, 8, 12].map((n) => fvar.readInt32BE(axis + n) / 65536) as [number, number, number];
  const value = Math.min(max, Math.max(min, weight));
  let at = value === def ? 0 : value < def ? (value - def) / (def - min) : (value - def) / (max - def);
  at = Math.round(at * 16384) / 16384;
  const avar = t.get('avar');
  if (avar) {
    const map = Array.from({ length: avar.readUInt16BE(8) }, (_, i) => [f2dot14(avar, 10 + i * 4), f2dot14(avar, 12 + i * 4)] as const);
    const to = map.findIndex(([from]) => from >= at);
    if (to > 0) {
      const [a, b] = [map[to - 1]!, map[to]!];
      at = a[1] + ((b[1] - a[1]) * (at - a[0])) / (b[0] - a[0]);
    } else if (to === 0) at = map[0]![1];
  }
  return at;
}

/** A run-length packed list of point numbers; null is every point. */
function points(b: Buffer, at: number): [number[] | null, number] {
  let count = b[at++]!;
  if (count === 0) return [null, at];
  if (count & 0x80) count = ((count & 0x7f) << 8) | b[at++]!;
  const out: number[] = [];
  let last = 0;
  while (out.length < count) {
    const control = b[at++]!;
    for (let i = 0; i <= (control & 0x7f); i++) {
      last += control & 0x80 ? b.readUInt16BE(at) : b[at]!;
      at += control & 0x80 ? 2 : 1;
      out.push(last);
    }
  }
  return [out, at];
}

function deltas(b: Buffer, at: number, count: number): [number[], number] {
  const out: number[] = [];
  while (out.length < count) {
    const control = b[at++]!;
    for (let i = 0; i <= (control & 0x3f); i++) {
      if (control & 0x80) out.push(0);
      else if (control & 0x40) { out.push(b.readInt16BE(at)); at += 2; }
      else out.push(b.readInt8(at++));
    }
  }
  return [out, at];
}

/** Moves the points a tuple does not name along with their neighbours that it does. */
function untouched(ends: number[], at: number[], delta: (number | undefined)[]) {
  let start = 0;
  for (const end of ends) {
    const named = [];
    for (let i = start; i <= end; i++) if (delta[i] !== undefined) named.push(i);
    if (named.length) {
      for (let i = start; i <= end; i++) {
        if (delta[i] !== undefined) continue;
        const before = named.findLast((n) => n < i) ?? named.at(-1)!;
        const after = named.find((n) => n > i) ?? named[0]!;
        let [a, b, da, db] = [at[before]!, at[after]!, delta[before]!, delta[after]!];
        if (a > b) [a, b, da, db] = [b, a, db, da];
        const x = at[i]!;
        delta[i] = a === b ? (da === db ? da : 0) : x <= a ? da : x >= b ? db : da + ((db - da) * (x - a)) / (b - a);
      }
    }
    start = end + 1;
  }
}

/** How far each of a glyph's points moves; the four phantom points come last. */
function moves(gvar: Buffer, glyph: number, coord: number, xs: number[], ys: number[], ends: number[]) {
  const count = xs.length + 4;
  const dx = new Array<number>(count).fill(0);
  const dy = new Array<number>(count).fill(0);
  const long = gvar.readUInt16BE(14) & 1;
  const offset = (i: number) => (long ? gvar.readUInt32BE(20 + i * 4) : gvar.readUInt16BE(20 + i * 2) * 2);
  const array = gvar.readUInt32BE(16);
  const from = array + offset(glyph);
  if (array + offset(glyph + 1) === from) return { dx, dy };
  const tuples = gvar.readUInt16BE(from);
  let header = from + 4;
  let data = from + gvar.readUInt16BE(from + 2);
  let shared: number[] | null = null;
  if (tuples & 0x8000) [shared, data] = points(gvar, data);
  for (let n = 0; n < (tuples & 0x0fff); n++) {
    const size = gvar.readUInt16BE(header);
    const flags = gvar.readUInt16BE(header + 2);
    header += 4;
    let peak: number;
    if (flags & 0x8000) { peak = f2dot14(gvar, header); header += 2; }
    else peak = f2dot14(gvar, gvar.readUInt32BE(8) + (flags & 0x0fff) * 2);
    let low = Math.min(peak, 0);
    let high = Math.max(peak, 0);
    if (flags & 0x4000) { low = f2dot14(gvar, header); high = f2dot14(gvar, header + 2); header += 4; }
    const scalar = peak === 0 || coord === peak ? 1 : coord <= low || coord >= high ? 0
      : coord < peak ? (coord - low) / (peak - low) : (high - coord) / (high - peak);
    let at = data;
    data += size;
    if (!scalar) continue;
    let named = shared;
    if (flags & 0x2000) [named, at] = points(gvar, at);
    const total = named ? named.length : count;
    let mx: number[], my: number[];
    [mx, at] = deltas(gvar, at, total);
    [my] = deltas(gvar, at, total);
    const tx = new Array<number | undefined>(count);
    const ty = new Array<number | undefined>(count);
    for (let i = 0; i < total; i++) {
      const p = named ? named[i]! : i;
      tx[p] = mx[i];
      ty[p] = my[i];
    }
    if (named) {
      untouched(ends, xs, tx);
      untouched(ends, ys, ty);
    }
    for (let i = 0; i < count; i++) {
      dx[i]! += (tx[i] ?? 0) * scalar;
      dy[i]! += (ty[i] ?? 0) * scalar;
    }
  }
  return { dx, dy };
}

interface Part { flags: number; glyph: number; x: number; y: number; transform: Buffer }
type Box = [number, number, number, number];
type Glyph =
  | { kind: 'simple'; ends: number[]; xs: number[]; ys: number[]; on: boolean[]; overlap: boolean }
  | { kind: 'composite'; parts: Part[] };

function parse(g: Buffer): Glyph {
  const contours = g.readInt16BE(0);
  let at = 10;
  if (contours < 0) {
    const parts: Part[] = [];
    let flags: number;
    do {
      flags = g.readUInt16BE(at);
      const glyph = g.readUInt16BE(at + 2);
      at += 4;
      const words = flags & 1;
      const xy = flags & 2;
      const read = (n: number) => (words ? (xy ? g.readInt16BE(at + n * 2) : g.readUInt16BE(at + n * 2)) : xy ? g.readInt8(at + n) : g[at + n]!);
      const [x, y] = [read(0), read(1)];
      at += words ? 4 : 2;
      const size = flags & 8 ? 2 : flags & 0x40 ? 4 : flags & 0x80 ? 8 : 0;
      parts.push({ flags, glyph, x, y, transform: g.subarray(at, at + size) });
      at += size;
    } while (flags & 0x20);
    return { kind: 'composite', parts };
  }
  const ends = Array.from({ length: contours }, (_, i) => g.readUInt16BE(10 + i * 2));
  at += contours * 2;
  at += 2 + g.readUInt16BE(at);
  const total = contours ? ends[contours - 1]! + 1 : 0;
  const flags: number[] = [];
  while (flags.length < total) {
    const flag = g[at++]!;
    flags.push(flag);
    if (flag & 8) for (let n = g[at++]!; n > 0; n--) flags.push(flag);
  }
  const coordinates = (short: number, same: number) => {
    let value = 0;
    return flags.map((flag) => {
      if (flag & short) value += flag & same ? g[at++]! : -g[at++]!;
      else if (!(flag & same)) { value += g.readInt16BE(at); at += 2; }
      return value;
    });
  };
  const xs = coordinates(2, 16);
  const ys = coordinates(4, 32);
  return { kind: 'simple', ends, xs, ys, on: flags.map((f) => !!(f & 1)), overlap: !!((flags[0] ?? 0) & 0x40) };
}

const boxOf = (xs: number[], ys: number[]): Box => [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
const i16 = (...values: number[]) => {
  const out = Buffer.alloc(values.length * 2);
  values.forEach((v, i) => out.writeInt16BE(v, i * 2));
  return out;
};

function encode(glyph: Glyph, box: Box): Buffer {
  if (glyph.kind === 'composite') {
    const parts = glyph.parts.map((p, i) => {
      // Offsets are written as words, whatever the source did.
      const flags = (p.flags | 1) & ~0x100 & (i < glyph.parts.length - 1 ? 0xffff : ~0x20);
      const head = Buffer.alloc(8);
      head.writeUInt16BE(flags, 0);
      head.writeUInt16BE(p.glyph, 2);
      if (p.flags & 2) { head.writeInt16BE(p.x, 4); head.writeInt16BE(p.y, 6); }
      else { head.writeUInt16BE(p.x, 4); head.writeUInt16BE(p.y, 6); }
      return Buffer.concat([head, p.transform]);
    });
    return Buffer.concat([i16(-1, ...box), ...parts]);
  }
  const flags: number[] = [];
  const x: number[] = [];
  const y: number[] = [];
  let [lastX, lastY] = [0, 0];
  glyph.xs.forEach((px, i) => {
    let flag = (glyph.on[i] ? 1 : 0) | (i === 0 && glyph.overlap ? 0x40 : 0);
    const pack = (d: number, out: number[], short: number, same: number) => {
      if (d === 0) flag |= same;
      else if (d >= -255 && d <= 255) { flag |= short | (d > 0 ? same : 0); out.push(Math.abs(d)); }
      else out.push((d >> 8) & 0xff, d & 0xff);
    };
    pack(px - lastX, x, 2, 16);
    pack(glyph.ys[i]! - lastY, y, 4, 32);
    [lastX, lastY] = [px, glyph.ys[i]!];
    flags.push(flag);
  });
  return Buffer.concat([i16(glyph.ends.length, ...box), i16(...glyph.ends.map((e) => (e << 16) >> 16)), i16(0), Buffer.from([...flags, ...x, ...y])]);
}

/** Copyright, trademark, makers and licence: the source's own, which OFL 1.1 has every copy carry. */
function notices(name: Buffer): [number, string][] {
  const out: [number, string][] = [];
  for (let i = 0; i < name.readUInt16BE(2); i++) {
    const at = 6 + i * 12;
    const [platform, , language, id, length, offset] = [0, 2, 4, 6, 8, 10].map((n) => name.readUInt16BE(at + n)) as [number, number, number, number, number, number];
    if (platform !== 3 || language !== 0x409 || ![0, 7, 8, 11, 12, 13, 14].includes(id)) continue;
    const from = name.readUInt16BE(4) + offset;
    out.push([id, Buffer.from(name.subarray(from, from + length)).swap16().toString('utf16le')]);
  }
  if (!out.some(([id]) => id === 0)) throw new Error('the source font names no copyright');
  return out;
}

/** The names a reader of the file sees: the family and this weight, and the source's notices. */
function names(source: Buffer, family: string, style: string): Buffer {
  const plain = style === 'Regular' || style === 'Bold';
  const records: [number, string][] = [
    [1, plain ? family : `${family} ${style}`], [2, plain ? style : 'Regular'], [3, `${family} ${style}; instance`],
    [4, `${family} ${style}`], [6, `${family.replaceAll(' ', '')}-${style}`], [16, family], [17, style],
    ...notices(source),
  ];
  records.sort((a, b) => a[0] - b[0]);
  const texts = records.map(([, text]) => Buffer.from(text, 'utf16le').swap16());
  const head = Buffer.alloc(6 + records.length * 12);
  head.writeUInt16BE(records.length, 2);
  head.writeUInt16BE(head.length, 4);
  let offset = 0;
  records.forEach(([id], i) => {
    const at = 6 + i * 12;
    [3, 1, 0x409, id, texts[i]!.length, offset].forEach((v, n) => head.writeUInt16BE(v, at + n * 2));
    offset += texts[i]!.length;
  });
  return Buffer.concat([head, ...texts]);
}

export function instance(font: Buffer, weight: number, family: string, style: string): Buffer {
  const t = tablesOf(font);
  const coord = place(t, weight);
  const [head, hhea, hmtx, loca, glyf, gvar] = ['head', 'hhea', 'hmtx', 'loca', 'glyf', 'gvar'].map((tag) => t.get(tag)!);
  const count = t.get('maxp')!.readUInt16BE(4);
  const longLoca = head!.readInt16BE(50);
  const at = (i: number) => (longLoca ? loca!.readUInt32BE(i * 4) : loca!.readUInt16BE(i * 2) * 2);
  const metrics = hhea!.readUInt16BE(34);
  const advanceOf = (i: number) => hmtx!.readUInt16BE(Math.min(i, metrics - 1) * 4);
  const bearingOf = (i: number) => hmtx!.readInt16BE(i < metrics ? i * 4 + 2 : metrics * 4 + (i - metrics) * 2);

  const glyphs: (Glyph | null)[] = [];
  const boxes: (Box | undefined)[] = [];
  const advances: number[] = [];
  const origins: number[] = [];
  for (let i = 0; i < count; i++) {
    const glyph = at(i + 1) > at(i) ? parse(glyf!.subarray(at(i), at(i + 1))) : null;
    const xs = !glyph ? [] : glyph.kind === 'simple' ? glyph.xs : glyph.parts.map((p) => p.x);
    const ys = !glyph ? [] : glyph.kind === 'simple' ? glyph.ys : glyph.parts.map((p) => p.y);
    const { dx, dy } = moves(gvar!, i, coord, xs, ys, glyph?.kind === 'simple' ? glyph.ends : []);
    // The phantom points: the left and right ends of the glyph's advance.
    const left = (glyph ? glyf!.readInt16BE(at(i) + 2) : 0) - bearingOf(i);
    const origin = Math.round(left + dx[xs.length]!);
    origins.push(origin);
    advances.push(Math.max(0, Math.round(left + advanceOf(i) + dx[xs.length + 1]!) - origin));
    if (glyph?.kind === 'simple') {
      glyph.xs = glyph.xs.map((x, n) => Math.round(x + dx[n]!));
      glyph.ys = glyph.ys.map((y, n) => Math.round(y + dy[n]!));
      boxes[i] = glyph.xs.length ? boxOf(glyph.xs, glyph.ys) : [0, 0, 0, 0];
    } else if (glyph) {
      glyph.parts.forEach((p, n) => {
        if (p.flags & 2) { p.x = Math.round(p.x + dx[n]!); p.y = Math.round(p.y + dy[n]!); }
      });
    }
    glyphs.push(glyph);
  }

  /** The points of a glyph, its parts put where the composite puts them. */
  const outline = (i: number, depth = 0): [number, number][] => {
    const glyph = glyphs[i];
    if (!glyph || depth > 8) return [];
    if (glyph.kind === 'simple') return glyph.xs.map((x, n) => [x, glyph.ys[n]!]);
    return glyph.parts.flatMap((p) => {
      const m = p.transform;
      const [a, b, c, d] = m.length === 2 ? [f2dot14(m, 0), 0, 0, f2dot14(m, 0)] : m.length === 4 ? [f2dot14(m, 0), 0, 0, f2dot14(m, 2)]
        : m.length === 8 ? [f2dot14(m, 0), f2dot14(m, 2), f2dot14(m, 4), f2dot14(m, 6)] : [1, 0, 0, 1];
      const [ox, oy] = p.flags & 2 ? [p.x, p.y] : [0, 0];
      return outline(p.glyph, depth + 1).map(([x, y]) => [Math.round(a * x + c * y + ox), Math.round(b * x + d * y + oy)] as [number, number]);
    });
  };

  const offsets = Buffer.alloc((count + 1) * 4);
  const bodies: Buffer[] = [];
  const widths = Buffer.alloc(count * 4);
  let length = 0;
  let all: Box = [0, 0, 0, 0];
  let widest = 0;
  glyphs.forEach((glyph, i) => {
    if (glyph?.kind === 'composite') {
      const found = outline(i);
      boxes[i] = found.length ? boxOf(found.map((p) => p[0]), found.map((p) => p[1])) : [0, 0, 0, 0];
    }
    const box = boxes[i];
    offsets.writeUInt32BE(length, i * 4);
    if (glyph && box) {
      let body = encode(glyph, box);
      if (body.length % 2) body = Buffer.concat([body, Buffer.alloc(1)]);
      bodies.push(body);
      length += body.length;
      all = [Math.min(all[0], box[0]), Math.min(all[1], box[1]), Math.max(all[2], box[2]), Math.max(all[3], box[3])];
    }
    widest = Math.max(widest, advances[i]!);
    widths.writeUInt16BE(advances[i]!, i * 4);
    widths.writeInt16BE(box ? box[0] - origins[i]! : 0, i * 4 + 2);
  });
  offsets.writeUInt32BE(length, count * 4);

  const newHead = Buffer.from(head!);
  all.forEach((v, i) => newHead.writeInt16BE(v, 36 + i * 2));
  newHead.writeInt16BE(1, 50);
  const newHhea = Buffer.from(hhea!);
  newHhea.writeUInt16BE(widest, 10);
  newHhea.writeUInt16BE(count, 34);
  const os2 = Buffer.from(t.get('OS/2')!);
  os2.writeUInt16BE(weight, 4);

  for (const tag of ['fvar', 'gvar', 'avar', 'cvar', 'HVAR', 'VVAR', 'MVAR', 'STAT', 'DSIG']) t.delete(tag);
  t.set('glyf', Buffer.concat(bodies)).set('loca', offsets).set('hmtx', widths).set('head', newHead)
    .set('hhea', newHhea).set('OS/2', os2).set('name', names(t.get('name')!, family, style));
  return fontOf(t);
}
