import board from '../cards/board.svg?raw';
import clock from '../cards/clock.svg?raw';
import knight from '../cards/knight.svg?raw';
import scoresheet from '../cards/scoresheet.svg?raw';
import type { Tournament } from './api';

export const TEMPLATES = {
  board: { svg: board, accent: '#c2410c' },
  clock: { svg: clock, accent: '#f5a524' },
  scoresheet: { svg: scoresheet, accent: '#c0392b' },
  knight: { svg: knight, accent: '#1f4fd8' },
} as const;
export type TemplateName = keyof typeof TEMPLATES;

const escape = (text: string) => text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
/** Widths in em, roughly: CJK and kana are square, Latin letters about half. */
const width = (text: string) => [...text].reduce((sum, c) => sum + (/[\u2e80-\u9fff\uac00-\ud7af\uff00-\uff60]/.test(c) ? 1 : 0.56), 0);

export function wrap(text: string, em: number, lines: number): string[] {
  const out: string[] = [];
  let line = '';
  // Words stay together; CJK breaks anywhere.
  for (const word of text.trim().match(/[\u2e80-\u9fff\uff00-\uff60]|[^\s\u2e80-\u9fff\uff00-\uff60]+\s*|\s+/g) ?? []) {
    if (line && width(line + word.trimEnd()) > em) {
      out.push(line.trimEnd());
      line = '';
    }
    line += word;
  }
  if (line) out.push(line.trimEnd());
  if (out.length > lines) out.splice(lines - 1, out.length, `${out[lines - 1]}…`);
  return out;
}

export interface CardText { template: string; headline: string; note: string; accent: string; custom: string; language?: string }

export const template = (card: CardText) => card.custom || (TEMPLATES[card.template as TemplateName] ?? TEMPLATES.board).svg;

/** The code's own drawing placed inside the card: a picture within a picture can
 *  come out blank when the card is turned into a PNG. */
const nested = (qr: string, x: number, y: number, size: number) => qr
  .replace(/^<\?xml[^>]*\?>/, '')
  .replace(/<svg([^>]*)>/, (_, attributes: string) => `<svg x="${x}" y="${y}" width="${size}" height="${size}"${attributes.replace(/\s(width|height)="[^"]*"/g, '')}>`);

/** For right-to-left languages: the written lines and the code change sides.
 *  Decoration stays where it is. */
const mirrored = (svg: string) => {
  const wide = +(/viewBox="0 0 (\d+)/.exec(svg)?.[1] ?? 750);
  return svg
    .replace(/<text([^>]*?) x="(\d+)"([^>]*)>(\{\{)/g, (_, before, x, after, open) => `<text${before} x="${wide - +x}"${after} direction="rtl">${open}`)
    .replace(/\{\{qr:(\d+),(\d+),(\d+)\}\}/g, (_, x, y, size) => `{{qr:${wide - +x - +size},${y},${size}}}`);
};

/** The card as SVG. `qr` is the registration code, or empty while none is open. */
export function drawCard(card: CardText, t: Tournament, headline: string, qr: string, rtl = false): string {
  const accent = /^#[0-9a-f]{6}$/i.test(card.accent)
    ? card.accent : (TEMPLATES[card.template as TemplateName] ?? TEMPLATES.board).accent;
  const title = wrap(t.name, 9.6, 3);
  // Short names sit on the last lines, next to the rule below them.
  while (title.length < 3) title.unshift('');
  const note = wrap(card.note, 21, 2);
  const values: Record<string, string> = {
    headline: card.headline || headline,
    title1: title[0], title2: title[1], title3: title[2],
    note1: note[0] ?? '', note2: note[1] ?? '',
    date: [t.info.startDate, t.info.endDate !== t.info.startDate ? t.info.endDate : ''].filter(Boolean).join(' – '),
    city: t.info.city, time: t.info.timeControl, organizer: t.info.organizer,
  };
  return (rtl ? mirrored(template(card)) : template(card))
    .replace(/\{\{qr:(\d+),(\d+),(\d+)\}\}/g, (_, x, y, size) => (qr
      ? `<rect x="${x}" y="${y}" width="${size}" height="${size}" rx="14" fill="#fff"/>${nested(qr, +x + 8, +y + 8, size - 16)}`
      : ''))
    .replaceAll('{{accent}}', accent)
    .replace(/\{\{(\w+)\}\}/g, (_, key) => escape(values[key] ?? ''));
}

export const dataUrl = (svg: string) => `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;

/** A picture to send around: twice the drawn size, as PNG bytes. */
export async function png(svg: string): Promise<Uint8Array> {
  const image = new Image();
  image.src = dataUrl(svg);
  await image.decode();
  const canvas = document.createElement('canvas');
  canvas.width = 1500;
  canvas.height = 2000;
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob>((done, fail) => canvas.toBlob((b) => (b ? done(b) : fail(new Error('png'))), 'image/png'));
  return new Uint8Array(await blob.arrayBuffer());
}
