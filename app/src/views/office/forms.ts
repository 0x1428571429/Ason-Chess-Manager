// The FIDE forms (S18, part 3), in English as FIDE takes them in. Signatures and
// declarations stay blank: the arbiter signs, and nothing is submitted.
import type { Tournament } from '../../lib/api';
import type { Arbiter, NormRow, PostReport } from '../../lib/office';

export const escape = (value: unknown) => String(value ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const CSS = 'body{font:11pt system-ui,sans-serif;margin:16mm}h1{font-size:15pt}table{border-collapse:collapse;width:100%;margin:8px 0}td,th{border:1px solid #444;padding:4px 8px;text-align:start;vertical-align:top}tr{break-inside:avoid}.form{break-after:page}.sign{height:14mm}@page{size:A4;margin:12mm}';

export const page = (title: string, body: string, dir = 'ltr', lang = 'en') =>
  `<!doctype html><html lang="${lang}" dir="${dir}"><head><meta charset="utf-8"><title>${escape(title)}</title><style>${CSS}</style></head><body>${body}</body></html>`;

const rows = (list: [string, unknown][]) => `<table>${list.map(([k, v]) => `<tr><th>${escape(k)}</th><td>${escape(v)}</td></tr>`).join('')}</table>`;
const signature = (who: string) => `<table><tr><th>${escape(who)}</th><th>Date</th><th>Signature</th></tr><tr><td class="sign"></td><td></td><td></td></tr></table>`;
const named = (a: Arbiter) => [a.name, a.fideId && `(FIDE ID ${a.fideId})`].filter(Boolean).join(' ');
const event = (t: Tournament): [string, unknown][] => [
  ['Name of tournament', t.name], ['FIDE event ID', t.office?.fideEvent], ['Venue', t.info.city], ['Federation', t.info.federation],
  ['Starting date', t.info.startDate], ['Ending date', t.info.endDate], ['Time control', t.info.timeControl], ['Organizer', t.info.organizer],
];

/** Which program and engine paired which rounds (R27). */
function pairedBy(t: Tournament): [string, unknown][] {
  if (t.system !== 'swiss') return [];
  const used: { from: number; to: number; program: string; engine: string }[] = [];
  for (const [key, v] of Object.entries(t.office?.roundVersions ?? {}).sort(([a], [b]) => Number(a) - Number(b))) {
    const round = Number(key);
    const last = used.at(-1);
    if (last && last.program === v.program && last.engine === v.engine && last.to + 1 === round) last.to = round;
    else used.push({ from: round, to: round, ...v });
  }
  return used.map((u) => [`Pairing software, rounds ${u.from === u.to ? u.from : `${u.from}–${u.to}`}`, `Ason Chess Manager ${u.program}, Dutch engine ${u.engine}`]);
}

export function it3(t: Tournament, r: PostReport) {
  const titles = Object.entries(r.titles).map(([title, n]) => `${title} ${n}`).join(', ');
  return page(`IT3 ${t.name}`, `<div class="form"><h1>IT3 Tournament Report</h1>${rows([
    ...event(t), ['System of play', r.swiss ? 'Swiss' : 'Round robin / other'], ['Number of rounds', r.rounds],
    ['Number of players', r.players], ['Rated players', r.rated], ['Federations', r.federations], ['Titled players', titles || '0'],
    ['Chief arbiter', named(r.chief)], ['Deputy arbiters', r.deputies.map(named).join('; ')],
    ...pairedBy(t), ['Special remarks', ''],
  ])}${signature('Chief arbiter')}</div>`);
}

/** One certificate for each title a player has made. */
export const earned = (r: PostReport) => r.norms.flatMap((row) => row.norms.filter((n) => n.met).map((n) => ({ row, title: n.title })));

export function it1(t: Tournament, r: PostReport) {
  const certificate = ({ row, title }: { row: NormRow; title: string }) => `<div class="form"><h1>IT1 Certificate of Title Result: ${escape(title)}</h1>${rows([
    ['Player', row.name], ['FIDE ID', t.players[row.number - 1]?.fideId], ['Federation', t.players[row.number - 1]?.federation],
    ...event(t), ['Games', row.games], ['Score', row.score], ['Average rating of opponents', row.average], ['Performance', row.performance],
    ['Chief arbiter', named(r.chief)],
  ])}${signature('Chief arbiter')}${signature('Federation')}</div>`;
  return page(`IT1 ${t.name}`, earned(r).map(certificate).join(''));
}

export function arbiterNorms(t: Tournament, r: PostReport) {
  const form = (a: Arbiter) => `<div class="form"><h1>IA1 / FA1 Arbiter Norm Report</h1>${rows([
    ['Arbiter', a.name], ['FIDE ID', a.fideId], ...event(t), ['Number of rounds', r.rounds], ['Number of players', r.players],
    ['Duties performed', ''], ['Assessment', ''],
  ])}${signature('Chief arbiter')}${signature('Arbiter')}</div>`;
  return page(`IA1 FA1 ${t.name}`, r.deputies.map(form).join(''));
}
