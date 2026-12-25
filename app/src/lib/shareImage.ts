// The pairings of a published round as a tall picture to send around (S30,
// T-R2-22): title and round on top, the public address as a QR code below.

export const PER_IMAGE = 100;

export interface Row { board: number; white: string; black: string }

export const split = <T>(rows: T[]): T[][] =>
  Array.from({ length: Math.ceil(rows.length / PER_IMAGE) }, (_, i) => rows.slice(i * PER_IMAGE, (i + 1) * PER_IMAGE));

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const WIDTH = 750;
const LINE = 34;

export interface Picture { svg: string; width: number; height: number }

/** `qr` is the SVG the core draws for the link. */
export function pictures(title: string, round: string, rows: Row[], link: string, qr: string): Picture[] {
  const parts = split(rows);
  return parts.map((part, at) => {
    const top = 130;
    const foot = top + part.length * LINE + 20;
    const height = foot + 300;
    const text = (x: number, y: number, size: number, words: string, anchor = 'start') =>
      `<text x="${x}" y="${y}" font-size="${size}" text-anchor="${anchor}">${escape(words)}</text>`;
    const lines = part.map((r, i) => {
      const y = top + i * LINE + 24;
      return (i % 2 ? '' : `<rect x="20" y="${y - 24}" width="${WIDTH - 40}" height="${LINE}" fill="#f2f2f2"/>`)
        + text(50, y, 20, String(r.board), 'middle') + text(90, y, 20, r.white) + text(430, y, 20, r.black);
    }).join('');
    const code = qr.replace('<svg', `<svg x="${WIDTH / 2 - 100}" y="${foot}" width="200" height="200"`);
    const page = parts.length > 1 ? ` (${at + 1}/${parts.length})` : '';
    return {
      width: WIDTH,
      height,
      svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${height}" viewBox="0 0 ${WIDTH} ${height}" font-family="system-ui,sans-serif" fill="#111">`
        + `<rect width="${WIDTH}" height="${height}" fill="#fff"/>${text(WIDTH / 2, 55, 30, title, 'middle')}${text(WIDTH / 2, 100, 24, round + page, 'middle')}`
        + `${lines}${code}${text(WIDTH / 2, foot + 240, 18, link, 'middle')}</svg>`,
    };
  });
}

/** Twice the drawn size, as PNG bytes. */
export async function toPng({ svg, width, height }: Picture): Promise<Uint8Array> {
  const image = new Image();
  image.src = `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  await image.decode();
  const canvas = document.createElement('canvas');
  canvas.width = width * 2;
  canvas.height = height * 2;
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob>((done, fail) => canvas.toBlob((b) => (b ? done(b) : fail(new Error('png'))), 'image/png'));
  return new Uint8Array(await blob.arrayBuffer());
}
