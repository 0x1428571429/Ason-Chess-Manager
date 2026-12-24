/**
 * Every shortcut of the app, in one place: what it does, the keys it starts
 * with, and what the arbiter has changed. Arrows, Home, End, Enter and Esc
 * move about and are not on the list.
 */
export type Press = { code: string; key: string; shiftKey: boolean; ctrlKey?: boolean; metaKey?: boolean; altKey?: boolean };

/** Keys that type a result, in the order of the settings page. */
export const ENTRY_ACTIONS = ['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit',
  'adjourned', 'special', 'skip', 'clear', 'swapColors'] as const;
export const OTHER_ACTIONS = ['find', 'missing', 'showAll', 'showMissing', 'prevRound', 'nextRound', 'retry',
  'results', 'standings', 'pair', 'absences', 'undo', 'redo', 'settings', 'verify', 'print', 'playerCard'] as const;
export type Action = (typeof ENTRY_ACTIONS)[number] | (typeof OTHER_ACTIONS)[number];
export type Bindings = Record<Action, string[]>;

export const DEFAULTS: Bindings = {
  whiteWins: ['1'], draw: ['2'], blackWins: ['3'], whiteForfeitWin: ['4'], blackForfeitWin: ['5'], doubleForfeit: ['6'],
  adjourned: ['7'], special: ['8'], skip: ['0'], clear: ['Delete', 'Backspace'], swapColors: ['c'],
  find: ['/', 'Mod+f', 'Alt+q'], missing: ['m'], showAll: ['Alt+a'], showMissing: ['Alt+e'],
  prevRound: ['PageUp'], nextRound: ['PageDown'], retry: ['Mod+s'],
  results: ['F7'], standings: ['F5'], pair: ['F6'], absences: ['Mod+Shift+e'], undo: ['Mod+z'], redo: ['Mod+y', 'Mod+Shift+z'], settings: ['Mod+,'], verify: ['Mod+Shift+v'], print: ['Mod+p'], playerCard: ['Mod+i'],
};

/** The result keys other programs' users have in their fingers. */
export const PRESETS = {
  'Swiss-Manager': {},
  Vega: { draw: ['5'], blackWins: ['0'], whiteForfeitWin: ['3'], blackForfeitWin: ['4'], doubleForfeit: ['2'], skip: ['Enter'], clear: ['9'] },
  // As Tornelo's own announcement lists them: letters under the right hand, or 1 = 0.
  Tornelo: {
    whiteWins: ['j', '1'], draw: ['k', '='], blackWins: ['l', '0'], whiteForfeitWin: ['u'], doubleForfeit: ['i'],
    blackForfeitWin: ['o'], adjourned: [], skip: ['Space'],
  },
} satisfies Record<string, Partial<Bindings>>;
export type Preset = keyof typeof PRESETS;

/**
 * The digit of the key that was pressed, by its place on the keyboard: an input
 * method or a French layout does not change it. A number pad key that is not
 * typing its digit (number lock off, or held with Shift) is not one.
 */
export function digitOf({ code, key }: Press): number | null {
  const found = /^(Digit|Numpad)([0-9])$/.exec(code);
  if (!found || (found[1] === 'Numpad' && key !== found[2] && key !== 'Process')) return null;
  return Number(found[2]);
}

const HELD = new Set(['Shift', 'Control', 'Meta', 'Alt', 'AltGraph', 'CapsLock']);

/** A key press as written in a binding: "1", "m", "F5", "Mod+Shift+z". */
export function chordOf(press: Press): string | null {
  const { code, key, shiftKey } = press;
  if (HELD.has(key)) return null;
  const digit = key === '/' ? null : digitOf(press);
  if (shiftKey && code.startsWith('Numpad')) return null;
  let name: string;
  if (digit !== null) name = String(digit);
  else if (/^[a-z]$/i.test(key)) name = key.toLowerCase();
  // An input method, Option on a Mac, or a layout without Latin letters.
  else if (/^Key[A-Z]$/.test(code) && (key === 'Process' || key === 'Dead' || (key.length === 1 && key.charCodeAt(0) > 127))) name = code[3].toLowerCase();
  else name = key === ' ' ? 'Space' : key;
  // A symbol already says whether Shift was needed to type it.
  const shift = shiftKey && (digit !== null || name.length > 1 || /^[a-z]$/.test(name));
  return `${press.ctrlKey || press.metaKey ? 'Mod+' : ''}${press.altKey ? 'Alt+' : ''}${shift ? 'Shift+' : ''}${name}`;
}

/** Keys that keep their own meaning and cannot be given away. */
export const reserved = (chord: string) => /^(?:Mod\+|Alt\+|Shift\+)*(?:Escape|Tab|Arrow\w+|Home|End)$/.test(chord);

export const actionOf = (bindings: Bindings, chord: string | null): Action | undefined =>
  chord === null ? undefined : (Object.keys(bindings) as Action[]).find((action) => bindings[action].includes(chord));

/** Gives a chord to one action, taking it from whichever had it. */
export function rebind(bindings: Bindings, action: Action, chord: string): { bindings: Bindings; from?: Action } {
  const from = actionOf(bindings, chord);
  const next = { ...bindings, [action]: [chord] };
  if (from && from !== action) next[from] = bindings[from].filter((c) => c !== chord);
  return { bindings: next, from: from === action ? undefined : from };
}

/** The result keys of a preset; everything else stays as it was. */
export function withPreset(bindings: Bindings, preset: Preset): Bindings {
  const next = { ...bindings };
  const keys: Partial<Bindings> = PRESETS[preset];
  for (const action of ENTRY_ACTIONS) next[action] = keys[action] ?? DEFAULTS[action];
  // A preset's letter wins over whatever else was on it.
  const taken = new Set(ENTRY_ACTIONS.flatMap((action) => next[action]));
  for (const action of OTHER_ACTIONS) next[action] = next[action].filter((c) => !taken.has(c));
  return next;
}

/** Whether 0 is free to skip or to clear; some presets type a result with it. */
export const zeroFree = (bindings: Bindings) => ['skip', 'clear', undefined].includes(actionOf(bindings, '0'));

/** The older Swiss-Manager habit: 0 clears the result instead of skipping the game. */
export function zeroClears(bindings: Bindings, on: boolean): Bindings {
  if (!zeroFree(bindings)) return bindings;
  const without = (chords: string[]) => chords.filter((c) => c !== '0');
  return on
    ? { ...bindings, skip: without(bindings.skip), clear: [...without(bindings.clear), '0'] }
    : { ...bindings, skip: [...without(bindings.skip), '0'], clear: without(bindings.clear) };
}

export const presetOf = (bindings: Bindings): Preset | undefined =>
  (Object.keys(PRESETS) as Preset[]).find((preset) =>
    ENTRY_ACTIONS.every((action) => {
      // 0 clearing is a setting of its own, not a change of preset.
      const plain = bindings.clear.includes('0') ? zeroClears(withPreset(bindings, preset), true) : withPreset(bindings, preset);
      return String(plain[action]) === String(bindings[action]);
    }));

const STORE = 'shortcuts';

export function loadBindings(): Bindings {
  try {
    return { ...DEFAULTS, ...JSON.parse(globalThis.localStorage?.getItem(STORE) ?? '{}') as Partial<Bindings> };
  } catch {
    return DEFAULTS;
  }
}

/** Only what differs is kept, so a later default still reaches everyone else. */
export function saveBindings(bindings: Bindings) {
  const changed = (Object.keys(DEFAULTS) as Action[]).filter((a) => String(bindings[a]) !== String(DEFAULTS[a]));
  localStorage.setItem(STORE, JSON.stringify(Object.fromEntries(changed.map((a) => [a, bindings[a]]))));
}

const mac = () => /Mac|iPhone|iPad/.test(globalThis.navigator?.userAgent ?? '');

/** As printed on the keys. */
export const chordLabel = (chord: string) => chord.split('+')
  .map((part) => (part === 'Mod' ? (mac() ? '⌘' : 'Ctrl') : part === 'Alt' && mac() ? '⌥' : part.length === 1 ? part.toUpperCase() : part))
  .join('+');

export const keyOf = (bindings: Bindings, action: Action) => (bindings[action][0] ? chordLabel(bindings[action][0]) : '');
