// S29: what the hall's screen is set to, and the sums behind it. No app imports,
// so that the network page can use it too.

export type PageKind = 'pairings' | 'finder' | 'standings' | 'countdown' | 'notice' | 'results' | 'checkin' | 'live' | 'sponsors';
export const PAGES: PageKind[] = ['pairings', 'finder', 'standings', 'countdown', 'notice', 'results', 'checkin', 'live', 'sponsors'];
export interface Slide { page: PageKind; seconds: number }
export type Preset = 'before' | 'during' | 'checkin';
export const PRESETS: Record<Preset, PageKind[]> = { before: ['pairings', 'finder', 'countdown'], during: ['live', 'standings'], checkin: ['checkin'] };
export const COLUMNS = ['rating', 'unit', 'id', 'tieBreak'] as const;
export type Column = (typeof COLUMNS)[number];
export const FONTS = ['standard', 'large', 'xlarge'] as const;
export const THEMES = ['light', 'dark', 'contrast', 'event'] as const;
export const SECONDS = 15;

export interface Settings {
  preset: Preset | null;
  playlists: Record<Preset, Slide[]>;
  auto: boolean;
  font: (typeof FONTS)[number];
  theme: (typeof THEMES)[number];
  announcement: string;
  /** "HH:MM", when the next round starts. */
  startTime: string;
  hide: Column[];
  boards: number[];
  eboard: string;
  sponsors: string[];
}

const slides = (pages: PageKind[]) => pages.map((page) => ({ page, seconds: SECONDS }));
export const DEFAULTS: Settings = {
  preset: null,
  playlists: { before: slides(PRESETS.before), during: slides(PRESETS.during), checkin: slides(PRESETS.checkin) },
  auto: true,
  font: 'xlarge',
  theme: 'dark',
  announcement: '',
  startTime: '',
  hide: ['unit', 'id'],
  boards: [],
  eboard: '',
  sponsors: [],
};

const KEY = 'show';
export function loadSettings(): Settings {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Settings> };
  } catch {
    return DEFAULTS;
  }
}
export const saveSettings = (s: Settings) => localStorage.setItem(KEY, JSON.stringify(s));

export interface Person { name: string; rating: number | null; unit: string | null; id: number | null }
export interface ShowData {
  event: string;
  round: number | null;
  coming: number | null;
  finished: boolean;
  games: { board: number; white: Person; black: Person; points: [number, number]; result: string | null }[];
  sitting: { player: Person; kind: string }[];
  seats: { name: string; board: number | null; white: boolean }[];
  standings: { rank: number; player: Person; points: number; tie_break: number | null }[];
}
export interface LiveBoard { id: string; board: number; white: string; black: string; lastMove: string | null; whiteClock: string | null; blackClock: string | null; result: string | null; found: boolean }

/** The state of the round decides the preset: before its first result, games
 *  running, and before anything is published the check-in. */
export function presetFor(data: ShowData): Preset {
  if (data.round === null) return data.coming !== null && data.coming > 1 ? 'before' : 'checkin';
  return data.games.some((g) => g.result !== null) || data.finished ? 'during' : 'before';
}

export function playlistOf(s: Settings, data: ShowData): Slide[] {
  const preset = s.auto ? presetFor(data) : s.preset ?? presetFor(data);
  return s.playlists[preset].length ? s.playlists[preset] : slides(PRESETS[preset]);
}

export const pagesOf = (length: number, per: number) => Math.max(1, Math.ceil(length / per));

/** Every screenful in turn: a long list takes as many as it needs, each for the slide's time. */
export function screens(list: Slide[], lengths: (page: PageKind) => number, per: number) {
  return list.flatMap((slide) => Array.from({ length: pagesOf(lengths(slide.page), per) }, (_, part) => ({ ...slide, part, parts: pagesOf(lengths(slide.page), per) })));
}

/** "12:05" until the time of day `start`, nothing once it has come. */
export function remaining(start: string, now: Date): string | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(start);
  if (!match) return null;
  const at = new Date(now);
  at.setHours(Number(match[1]), Number(match[2]), 0, 0);
  const left = Math.ceil((at.getTime() - now.getTime()) / 1000);
  if (left <= 0) return null;
  const two = (n: number) => String(n).padStart(2, '0');
  const hours = Math.floor(left / 3600);
  return `${hours ? `${hours}:` : ''}${two(Math.floor(left / 60) % 60)}:${two(left % 60)}`;
}
