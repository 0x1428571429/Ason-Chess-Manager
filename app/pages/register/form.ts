// What the registration page does with a form, without the page: the parts the
// organizer's program depends on byte for byte.

export type Need = 'hidden' | 'optional' | 'required';
export type Spec = {
  name?: string;
  cancelled?: boolean;
  info: { startDate?: string; city?: string; timeControl?: string; organizer?: string; prizes?: string };
  fields: Record<string, Need>;
  questions: { label: string; options: string[]; required: boolean }[];
  fee?: string;
  deadline?: string;
  payLink?: string;
  payNote?: string;
  venue?: string;
  mapLink?: string;
  card?: string;
  minorName?: 'full' | 'initials';
  /** Only from the arbiter's computer. */
  signup?: import('./server').Summary;
};

/** Without a form from the organizer: the usual one. */
export const USUAL: Spec = {
  fields: { birth: 'required', sex: 'required', federation: 'required', club: 'optional', fideId: 'optional', rating: 'optional', title: 'optional', contact: 'required' },
  questions: [],
  info: {},
};

export function withForm(given: unknown): Spec {
  const form = given as Partial<Spec> & { format?: string };
  if (form?.format !== 'open-pairing.form') return USUAL;
  return { ...USUAL, ...form, fields: { ...USUAL.fields, ...form.fields } };
}

/** The form carried in `#f=`; the usual one when there is none. */
export function fromFragment(hash: string): Spec {
  try {
    const bytes = Uint8Array.from(atob(hash.slice(3).replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));
    return withForm(JSON.parse(new TextDecoder().decode(bytes)));
  } catch {
    return USUAL;
  }
}

/** The link carries whatever its writer put in it: only https ever becomes a link. */
export const web = (url: unknown): url is string => typeof url === 'string' && url.startsWith('https://');

/** A short code for the payment note, the same each time the same player sends it. */
export function payCode(text: string) {
  let hash = 2166136261;
  for (const c of text) hash = Math.imul(hash ^ c.codePointAt(0)!, 16777619) >>> 0;
  return `OP${hash.toString(36).toUpperCase().padStart(5, '0').slice(-5)}`;
}

export function toPlayer(values: Record<string, string>, spec: Spec) {
  const text = (key: string) => (values[key] ?? '').trim();
  const latin = /^[\x00-\u024f]+$/.test(text('last') + text('first'));
  const player = {
    name: latin ? `${text('last')}, ${text('first')}` : text('last') + text('first'),
    rating: Number(values.rating) || null,
    fideId: Number(values.fideId) || null,
    title: text('title'),
    federation: text('federation').toUpperCase(),
    birth: text('birth'),
    sex: text('sex'),
    club: text('club'),
    contact: text('contact'),
    answers: Object.fromEntries(spec.questions.map((q, n) => [q.label, text(`q${n}`)]).filter(([, a]) => a)),
    reference: '',
  };
  if (spec.fee) player.reference = payCode(`${spec.name}|${player.name}|${player.birth}|${player.contact}`);
  return player;
}

/** The text a player sends the organizer: see docs/protocol.md. */
export function toCsv(player: ReturnType<typeof toPlayer>) {
  // `form` marks this as a registration, for the organizer's program to check and queue.
  const columns = ['name', 'rating', 'fide id', 'title', 'federation', 'birth', 'sex', 'club', 'contact', 'answers', 'reference', 'form'];
  const values: Record<string, unknown> = { ...player, 'fide id': player.fideId, answers: JSON.stringify(player.answers), form: 1 };
  // A leading =+-@ would be run as a formula by spreadsheets.
  const quote = (s: string) => {
    const safe = /^[=+\-@]/.test(s) ? `'${s}` : s;
    return /[",\n]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
  };
  return `${columns.join(',')}\n${columns.map((c) => quote(String(values[c] ?? ''))).join(',')}`;
}

export function mapLinks(venue: string, chinese: boolean, own: string | undefined, label: string): [string, string][] {
  const q = encodeURIComponent(venue);
  const apple: [string, string] = ['Apple Maps', `https://maps.apple.com/?q=${q}`];
  const google: [string, string] = ['Google Maps', `https://www.google.com/maps/search/?api=1&query=${q}`];
  const amap: [string, string] = ['高德地图', `https://uri.amap.com/search?keyword=${q}`];
  const baidu: [string, string] = ['百度地图', `https://api.map.baidu.com/geocoder?address=${q}&output=html&src=openpairing`];
  const maps = !venue ? [] : chinese ? [amap, baidu, apple, google] : [apple, google, amap, baidu];
  return web(own) ? [[label, own], ...maps] : maps;
}
