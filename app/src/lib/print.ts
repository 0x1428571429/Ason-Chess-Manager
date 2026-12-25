/**
 * Lists and printing (S13): what the window remembers, the words the lists are
 * written in, and getting a list onto paper or into a file. The lists
 * themselves are made by `op_core::reports`, the same for the desktop app and
 * the web demo.
 */
import { chineseName } from './names';
import { fontFaces, loadFonts } from './fonts';
import { invoke, type Tournament } from './api';
import type { Key, Language, Translate } from './i18n';
import { nameKey } from './ties';
import { CODE_GROUPS } from './api';

export const LISTS = [
  'startingList', 'alphabetical', 'pairings', 'alphaPairings', 'results', 'standings', 'crossTable', 'playerCards',
  'federations', 'clubs', 'clubStandings', 'statistics', 'scoresheets', 'tableTents', 'signIn',
  'resultSlips', 'pairingCheck', 'gameCards', 'certificates', 'prizeList', 'prizeAudit',
  'resultCheck', 'missingResults', 'roundStatus',
] as const;
/** What is checked before and after a round (S06, section 5). */
export const CHECK_LISTS = ['alphaPairings', 'resultCheck', 'missingResults', 'roundStatus'] as const;
export type List = (typeof LISTS)[number];

export const LIST_NAMES: Record<List, Key> = {
  startingList: 'listStartingList', alphabetical: 'listAlphabetical', pairings: 'listPairings', alphaPairings: 'listAlphaPairings',
  results: 'listResults', standings: 'listStandings', crossTable: 'crossTable', playerCards: 'listPlayerCards',
  federations: 'listFederations', clubs: 'listClubs', clubStandings: 'listClubStandings', statistics: 'listStatistics',
  scoresheets: 'listScoresheets', tableTents: 'listTableTents', signIn: 'listSignIn', certificates: 'listCertificates',
  resultSlips: 'listResultSlips', pairingCheck: 'listPairingCheck', gameCards: 'listGameCards',
  prizeList: 'listPrizeList', prizeAudit: 'listPrizeAudit',
  resultCheck: 'listResultCheck', missingResults: 'listMissingResults', roundStatus: 'listRoundStatus',
};

/** Which lists each tab's print button offers, its own first. */
export const TAB_LISTS = {
  players: ['startingList', 'alphabetical', 'signIn', 'federations', 'clubs', 'statistics'],
  pairings: ['pairings', 'alphaPairings', 'results', 'scoresheets', 'tableTents', 'resultSlips', 'pairingCheck', 'gameCards', 'resultCheck', 'missingResults', 'roundStatus'],
  standings: ['standings', 'results', 'crossTable', 'playerCards', 'clubStandings', 'certificates', 'statistics', 'prizeList', 'prizeAudit'],
} satisfies Record<string, List[]>;

/** Lists of one round's games; the others are of players or of the ranking. */
export const OF_A_ROUND: List[] = ['pairings', 'alphaPairings', 'results', 'scoresheets', 'tableTents', 'resultSlips', 'pairingCheck', 'gameCards', 'resultCheck', 'missingResults', 'roundStatus'];
export const OF_A_RANKING: List[] = ['standings', 'crossTable', 'clubStandings', 'playerCards', 'certificates', 'statistics', 'prizeList', 'prizeAudit'];
/** Laid out as cards: nothing to choose among their columns. */
export const CARDS: List[] = ['scoresheets', 'tableTents', 'gameCards', 'resultSlips', 'certificates'];

export interface Layout {
  paper: '' | 'A4' | 'A5' | 'A3' | 'Letter';
  orientation: '' | 'portrait' | 'landscape';
  margin: number; serif: boolean; size: number; header: boolean; footer: boolean;
  headerText: string; footerText: string; signature: boolean; pageNumbers: boolean; generatedBy: boolean;
  logoLeft: string; logoRight: string; rowsPerPage: number; groupPerPage: boolean;
  /** Logos in colour, a wider edge to bind, both sides of the leaf, a list for the wall. */
  color: boolean; binding: boolean; duplex: boolean; poster: boolean;
}
export const LAYOUT: Layout = {
  paper: '', orientation: '', margin: 15, serif: false, size: 8.5, header: true, footer: true, headerText: '', footerText: '',
  signature: true, pageNumbers: true, generatedBy: true, logoLeft: '', logoRight: '', rowsPerPage: 0, groupPerPage: false,
  color: false, binding: false, duplex: false, poster: false,
};
/** The lists a wall poster is made of. */
export const POSTERS: List[] = ['pairings', 'results', 'standings'];

export interface PrintTemplate {
  format: 'open-pairing.print';
  version: 1;
  name: string;
  layout: Layout;
  /** What a {qr} in the header or footer leads to. */
  qrText: string;
  columns: Partial<Record<List, string[]>>;
}
/** Looks as Swiss-Manager prints; it can be copied but not changed. */
export const BUILT_IN_PRINT: PrintTemplate = { format: 'open-pairing.print', version: 1, name: '', layout: LAYOUT, qrText: '', columns: {} };

export interface Catalog { lists: { list: List; all: string[]; usual: string[] }[]; missing: string[]; groups: string[] }

function read<T>(key: string, fallback: T): T {
  try {
    return (JSON.parse(localStorage.getItem(`print.${key}`) ?? 'null') as T | null) ?? fallback;
  } catch {
    return fallback;
  }
}
const write = (key: string, value: unknown) => localStorage.setItem(`print.${key}`, JSON.stringify(value));

const complete = (t: PrintTemplate): PrintTemplate => ({ ...BUILT_IN_PRINT, ...t, layout: { ...LAYOUT, ...t.layout }, columns: { ...t.columns } });

export const templates = () => read<PrintTemplate[]>('templates', []).map(complete);
export const storeTemplates = (list: PrintTemplate[]) => write('templates', list);
/** Which template each list is printed with; none is the built-in one. */
export const mapping = () => read<Partial<Record<List, string>>>('mapping', {});
export const templateFor = (list: List) => templates().find((t) => t.name === mapping()[list]) ?? BUILT_IN_PRINT;

export function mapTemplate(list: List, name: string) {
  write('mapping', { ...mapping(), [list]: name || undefined });
  // The template's own columns and paper take effect again.
  localStorage.removeItem(`print.columns.${list}`);
  localStorage.removeItem(`print.layout.${list}`);
}

/** The paper for a list: its template, and what was last changed by hand. */
export const layoutFor = (list: List): Layout => {
  const template = templateFor(list);
  return {
    ...template.layout,
    // Signed by default where a ranking is certified, not on every list (S13 F5).
    ...(template === BUILT_IN_PRINT && { signature: list === 'standings' || list === 'crossTable' }),
    ...read<Partial<Layout>>(`layout.${list}`, {}),
  };
};
export const keepLayout = (list: List, change: Partial<Layout>) => write(`layout.${list}`, { ...read(`layout.${list}`, {}), ...change });
/** The columns chosen for a list, in order; none chosen is the usual set. */
export const columnsFor = (list: List) => read<string[] | null>(`columns.${list}`, null) ?? templateFor(list).columns[list] ?? [];
export const keepColumns = (list: List, columns: string[]) => write(`columns.${list}`, columns);

/** Lists about players, whose saved file may take any profile field (S11). */
export const PLAYER_LISTS: readonly string[] = ['startingList', 'alphabetical', 'federations', 'clubs', 'signIn'];
/** Contact details and dates of birth: never taken along unless asked for. */
export const PRIVATE_COLUMNS: readonly string[] = ['birth', 'contact', 'answers', 'reference'];
/** The fields chosen for each kind of file, apart from the printed columns. */
export const fieldsFor = (format: string, list: List) => read<string[] | null>(`fields.${format}.${list}`, null) ?? [];
export const keepFields = (format: string, list: List, fields: string[]) => write(`fields.${format}.${list}`, fields);

export const presetColumns = (preset: 'sm' | 'compact' | 'full', all: string[], usual: string[]) => {
  if (preset === 'sm') return usual;
  if (preset === 'full') return all;
  const extra = ['title', 'federation', 'rating', 'club', 'whiteRating', 'blackRating', 'whiteNumber', 'blackNumber', 'whitePoints', 'blackPoints', 'opponentNumber', 'opponentRating'];
  return usual.filter((c) => !extra.includes(c));
};

export type Output = 'printer' | 'pdf' | 'html' | 'xlsx' | 'text' | 'csv';
/** How a Chinese player is written on paper (S33); unset follows the screen. */
export type Names = 'local' | 'latin' | 'both';
export interface Saved { output: Output; comments: boolean; gbk: boolean; machine: boolean; names?: Names }
export const options = (): Saved => ({ output: 'printer', comments: true, gbk: false, machine: false, ...read<Partial<Saved>>('options', {}) });
export const keepOptions = (change: Partial<Saved>) => write('options', { ...options(), ...change });

export type Pack = 'pairings' | 'standings';
export const PACKS: Record<Pack, { offered: List[]; usual: List[] }> = {
  pairings: { offered: ['pairings', 'alphaPairings', 'gameCards', 'tableTents'], usual: ['pairings', 'alphaPairings', 'gameCards', 'tableTents'] },
  standings: { offered: ['results', 'standings', 'crossTable'], usual: ['results', 'standings', 'crossTable'] },
};
export const packFor = (pack: Pack) => read<List[]>(`pack.${pack}`, PACKS[pack].usual);
export const keepPack = (pack: Pack, lists: List[]) => write(`pack.${pack}`, lists);

/** Everything a tournament template carries to another computer. */
export interface PrintPrefs {
  templates: PrintTemplate[];
  mapping: Partial<Record<List, string>>;
  columns: Partial<Record<List, string[]>>;
  layouts: Partial<Record<List, Partial<Layout>>>;
}
export function printPrefs(): PrintPrefs {
  const each = <T>(prefix: string) => Object.fromEntries(LISTS.flatMap((list) => {
    const value = read<T | null>(`${prefix}.${list}`, null);
    return value ? [[list, value]] : [];
  }));
  return { templates: templates(), mapping: mapping(), columns: each<string[]>('columns'), layouts: each<Partial<Layout>>('layout') };
}
export function applyPrintPrefs(prefs: PrintPrefs) {
  const kept = templates().filter((t) => !prefs.templates?.some((n) => n.name === t.name));
  storeTemplates([...kept, ...(prefs.templates ?? []).map(complete)]);
  write('mapping', { ...mapping(), ...prefs.mapping });
  for (const list of LISTS) {
    if (prefs.columns?.[list]) write(`columns.${list}`, prefs.columns[list]);
    if (prefs.layouts?.[list]) write(`layout.${list}`, prefs.layouts[list]);
  }
}

/** The name of a column, for the chooser and for the list's heading. */
const COLUMNS: Record<string, Key> = {
  number: 'colNumber', title: 'title', name: 'name', rating: 'rating', federation: 'federation', club: 'club', fideId: 'fideId',
  birth: 'birth', sex: 'sex', ageGroup: 'colAgeGroup', type: 'smType', group: 'playerGroup', overall: 'colOverall', signature: 'signature', board: 'board', white: 'white', black: 'black',
  whiteNumber: 'colNumber', blackNumber: 'colNumber', whiteTitle: 'title', blackTitle: 'title', whiteRating: 'rating', blackRating: 'rating',
  whitePoints: 'points', blackPoints: 'points', result: 'result', colour: 'colour', opponent: 'opponent', rank: 'rank', points: 'points',
  ties: 'colTies', bonus: 'colBonus', opponentAverage: 'colOpponentAverage', performance: 'colPerformance', rounds: 'rounds',
  round: 'roundColumn', opponentNumber: 'colNumber', opponentRating: 'rating', total: 'colTotal', players: 'players',
  state: 'status', opponentPoints: 'opponentPoints',
  item: 'colItem', value: 'colValue', whiteColours: 'colWhiteColours', blackColours: 'colBlackColours',
  whiteDifference: 'colWhiteDifference', blackDifference: 'colBlackDifference', whiteFloats: 'colWhiteFloats',
  blackFloats: 'colBlackFloats', rematch: 'colRematch', nationalTitle: 'colNationalTitle', nationalRating: 'colNationalRating', latinName: 'latinName', nationalId: 'fieldNationalId', contact: 'contact', answers: 'fieldAnswers', reference: 'reference',
  grade: 'colGrade', ratingChange: 'colRatingChange',
  prize: 'colPrize', amount: 'colAmount', note: 'colNote', derivation: 'colDerivation', rule: 'colRule',
  tiedWith: 'colTiedWith', received: 'colReceived', unawarded: 'colUnawarded',
};
export const columnName = (t: Translate, key: string) => t(COLUMNS[key] ?? (key as Key));

const PRIZE_WORDS = [
  'overall', 'female', 'male', 'below', 'place', 'places', 'final', 'provisional', 'mode', 'noSplit', 'splitEqual', 'hort',
  'excluded', 'vacant', 'remainder', 'remainderYuan', 'missingBirth', 'passed', 'passedLower', 'joiner', 'hortNote', 'splitNote',
  'deriveRank', 'deriveGroup', 'deriveOwn', 'deriveRest', 'deriveShare', 'unawarded', 'unawardedOther', 'unawardedLevel', 'buchholz',
];

/** Every word a list may print, in the reader's language. */
export function words(t: Translate): Record<string, string> {
  const out: Record<string, string> = {};
  for (const key of Object.keys(COLUMNS)) out[`col.${key}`] = columnName(t, key);
  for (const list of LISTS) out[`list.${list}`] = t(LIST_NAMES[list]);
  for (const { codes } of CODE_GROUPS) for (const code of codes) out[`tie.${code}`] = t(nameKey(code));
  // On paper the cuts go by FIDE's own names (C.07), the same in every language.
  Object.assign(out, { 'modifier.C1': 'Cut 1', 'modifier.C2': 'Cut 2', 'modifier.M1': 'Median 1', 'modifier.M2': 'Median 2' });
  const plain: Record<string, Key> = {
    white: 'white', black: 'black', 'letter.white': 'letterWhite', 'letter.black': 'letterBlack', yes: 'yesWord', no: 'noWord',
    'bye.pairing': 'bye', 'bye.short': 'bye', 'bye.full': 'byeFull', 'bye.half': 'byeHalf', 'bye.zero': 'byeZero',
    'empty.players': 'noPlayersYet',
    'note.tieBreaks': 'noteTieBreaks', 'note.separator': 'noteSeparator', 'note.joiner': 'noteJoiner', 'note.unplayedSwiss': 'noteUnplayedSwiss',
    'note.unplayedRoundRobin': 'noteUnplayedRoundRobin', 'note.forfeitsCount': 'countForfeits',
    'footer.arbiter': 'signArbiter', 'footer.organizer': 'signOrganizer', 'footer.date': 'signDate', 'footer.made': 'footerMade',
    'info.sheet': 'infoSheet', 'info.name': 'infoName', 'info.place': 'infoPlace', 'info.dates': 'infoDates', 'info.organizer': 'infoOrganizer',
    'info.arbiter': 'infoArbiter', 'info.rounds': 'infoRounds', 'info.scoring': 'infoScoring', 'info.tieBreaks': 'infoTieBreaks',
    'info.software': 'infoSoftware', 'info.time': 'infoTime', 'info.ratings': 'infoRatings', 'card.signature': 'signature',
    'cert.title': 'certificateTitle', 'cert.body': 'certificateBody',
  };
  for (const [name, key] of Object.entries(plain)) out[name] = t(key);
  // The prize lists' own words; the core fills in what is between braces.
  for (const name of PRIZE_WORDS) out[`prize.${name}`] = t(`prize${name[0].toUpperCase()}${name.slice(1)}` as Key, '{n}', '{m}', '{k}');
  out['empty.prizes'] = t('noPrizesYet');
  out['empty.missing'] = t('emptyMissing');
  out['empty.status'] = t('emptyStatus');
  out['state.withdrawn'] = t('withdrawn');
  out['empty.finished'] = t('noFinishedRound');
  // Numbers are filled in by the core.
  out['empty.pairings'] = t('noPairingsYet', '{n}');
  out.round = t('round', '{n}');
  out.afterRound = t('afterRound', '{n}');
  out.part = t('printPart', '{n}', '{m}');
  out['note.unrated'] = t('noteUnrated', '{n}');
  out['note.manual'] = t('noteManual', '{n}');
  out['footer.page'] = t('footerPage', '{n}', '{m}');
  out['footer.engine'] = t('footerEngine', '{n}', '{m}', '{k}');
  for (const stat of ['players', 'rated', 'averageRating', 'highestRating', 'entered', 'rounds', 'games', 'whiteWins', 'draws', 'blackWins', 'forfeits']) {
    out[`stat.${stat}`] = t(`stat_${stat}` as Key);
  }
  return out;
}

export interface Item { list: List; round?: number; group?: string; columns?: string[]; layout?: Layout }
export interface Made { extension: string; text: string; bytes: number[]; pages: number; empty: string | null; unprintable: { name: string; row: number }[] }

const today = () => {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
};

export const catalog = async (index: number) =>
  JSON.parse((await invoke<Made>('report', { index, request: { items: [], date: today() }, format: 'catalog' })).text) as Catalog;

/** Where Letter is the paper in the printer (S13 F1); elsewhere it is A4. */
const LETTER_LOCALE = /[-_](BZ|CA|CL|CO|CR|GT|MX|NI|PA|PH|PR|SV|US|VE)\b/i;
const LETTER_FEDERATIONS = ['BIZ', 'CAN', 'CHI', 'COL', 'CRC', 'GUA', 'MEX', 'NCA', 'PAN', 'PHI', 'PUR', 'ESA', 'USA', 'VEN'];
/** The event's federation decides; without one, the reader's region. */
export const usualPaper = (locale: string, federation = ''): Layout['paper'] =>
  (federation ? LETTER_FEDERATIONS.includes(federation.trim().toUpperCase()) : LETTER_LOCALE.test(locale)) ? 'Letter' : '';

/** The sign between a number and its fraction, with the digits the lists use. */
const decimalMark = (language: Language) =>
  new Intl.NumberFormat(language, { numberingSystem: 'latn' }).formatToParts(1.5).find((p) => p.type === 'decimal')?.value ?? '.';

/** The clock the time was read from: "UTC+4", "UTC-3:30". */
export function zone(when: Date) {
  const minutes = -when.getTimezoneOffset();
  const [hours, rest] = [Math.floor(Math.abs(minutes) / 60), Math.abs(minutes) % 60];
  return `UTC${minutes < 0 ? '-' : '+'}${hours}${rest ? `:${String(rest).padStart(2, '0')}` : ''}`;
}

/** A bitmap logo too small to print sharply at the 12 mm a header gives it. */
export async function blurryLogo(source: string) {
  if (!source.startsWith('data:image/') || source.startsWith('data:image/svg')) return false;
  const image = new Image();
  image.src = source;
  await image.decode().catch(() => {});
  if (!image.naturalHeight) return false;
  const millimetres = Math.min(12, (30 * image.naturalHeight) / image.naturalWidth);
  return image.naturalHeight / (millimetres / 25.4) < 300;
}

export async function make(index: number, tournament: Tournament, t: Translate, language: Language, items: Item[],
  format: 'html' | 'text' | 'csv' | 'xlsx' | 'json', more: { copies?: number; maxPages?: number; comments?: boolean; machine?: boolean; names?: Names } = {}) {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  const order = new Intl.Collator(language);
  const full = items.map((item) => ({
    list: item.list, round: item.round ?? 0, group: item.group ?? '',
    columns: item.columns ?? columnsFor(item.list), layout: item.layout ?? layoutFor(item.list),
  })).map((item) => ({ ...item, layout: { ...item.layout, paper: item.layout.paper || usualPaper(navigator.language, tournament.info?.federation) } }));
  const qrText = items.map((item) => templateFor(item.list).qrText).find(Boolean);
  return invoke<Made>('report', {
    index, format,
    request: {
      items: full, labels: words(t),
      order: tournament.players.map((_, i) => i + 1).sort((a, b) => order.compare(tournament.players[a - 1].name, tournament.players[b - 1].name)),
      date: today(), time: `${two(now.getHours())}:${two(now.getMinutes())}`, zone: zone(now),
      version: import.meta.env?.VITE_APP_VERSION ?? '',
      rtl: language === 'ar', copies: more.copies ?? 1, maxPages: more.maxPages ?? 0, comments: more.comments ?? options().comments,
      machine: more.machine ?? false, decimal: decimalMark(language),
      // Names are rewritten only where someone has a Chinese one (S33).
      names: tournament.players.some(chineseName) ? more.names ?? options().names ?? (language.startsWith('zh') ? 'local' : 'latin') : '',
      qr: qrText ? await invoke<string>('qr_code', { text: qrText }) : '',
    },
  });
}

/** Signs a GBK file has no code for, written as they are commonly typed. */
const PLAIN: Record<string, string> = { '½': '1/2', 'ⁿ': 'n', '−': '-', '–': '-', '\ufeff': '' };
let codes: Map<string, [number, number]> | undefined;

/** Text in GBK. The browser only reads GBK, so the table is its reading turned round. */
export function gbk(text: string): Uint8Array {
  if (!codes) {
    codes = new Map();
    const decoder = new TextDecoder('gbk');
    for (let a = 0x81; a <= 0xfe; a++) {
      for (let b = 0x40; b <= 0xfe; b++) {
        if (b === 0x7f) continue;
        const c = decoder.decode(new Uint8Array([a, b]));
        if (c.length === 1 && c !== '\ufffd' && !codes.has(c)) codes.set(c, [a, b]);
      }
    }
  }
  const out: number[] = [];
  for (const char of text) {
    for (const c of PLAIN[char] ?? char) {
      if (c < '\x80') out.push(c.charCodeAt(0));
      else out.push(...(codes.get(c) ?? [0x3f]));
    }
  }
  return new Uint8Array(out);
}

/** Saves what was made and says where it went. */
export function save(name: string, made: Made, asGbk = false) {
  const bytes = made.extension === 'xlsx' ? made.bytes
    : Array.from(made.extension === 'txt' && asGbk ? gbk(made.text) : new TextEncoder().encode(made.text));
  return invoke<string>('save_file', { name, extension: made.extension, bytes });
}

/**
 * Hands the pages to the system's print window, where "save as PDF" is too.
 * They sit beside the app in their own shadow tree, so neither styles the other.
 */
export function printPages(html: string, name?: string) {
  const page = new DOMParser().parseFromString(html, 'text/html');
  document.getElementById('print-host')?.remove();
  document.getElementById('print-style')?.remove();
  const style = document.createElement('style');
  style.id = 'print-style';
  style.textContent = `${fontFaces(document.documentElement.lang)}#print-host{display:none}@media print{html,body{margin:0!important;padding:0!important;height:auto!important;min-height:0!important;overflow:visible!important;background:#fff!important}`
    + `body>:not(#print-host){display:none!important}#print-host{display:block}}${page.getElementById('pages')?.textContent ?? ''}`;
  const host = document.createElement('div');
  host.id = 'print-host';
  host.lang = document.documentElement.lang;
  host.dir = page.documentElement.dir;
  const root = host.attachShadow({ mode: 'open' });
  root.innerHTML = `<style>${page.getElementById('look')?.textContent ?? ''}${page.getElementById('pages')?.textContent ?? ''}</style>${page.body.innerHTML}`;
  document.head.append(style);
  document.body.append(host);
  // The print window offers the page's title as the PDF's file name (S13 F7).
  const title = document.title;
  if (name) document.title = name.replace(/[\\/:*?"<>|]+/g, '-');
  const done = () => {
    document.title = title;
    host.remove();
    style.remove();
    window.removeEventListener('afterprint', done);
  };
  window.addEventListener('afterprint', done);
  const images = Array.from(root.querySelectorAll('img'), (image) => image.decode().catch(() => {}));
  void Promise.all([...images, loadFonts(root)]).then(() => requestAnimationFrame(() => window.print()));
}
