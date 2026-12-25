// Pasted name lists (S32, T-R2-30): one player a line, "name", "name, rating"
// or "name, rating, club", with either comma or a tab.

export interface Line { line: number; name: string; rating: string; club: string; state: 'add' | 'duplicate' | 'bad' }

const same = (name: string) => name.trim().replace(/\s+/g, ' ').toLowerCase();

export function readList(text: string, entered: string[]): Line[] {
  const known = new Set(entered.map(same));
  return text.split('\n').flatMap((raw, at): Line[] => {
    if (!raw.trim()) return [];
    const fields = raw.split(/[,，\t]/).map((f) => f.trim());
    const [name = '', rating = '', club = ''] = fields;
    const bad = !name || /^\d+$/.test(name) || fields.length > 3 || (rating !== '' && !/^\d{1,4}$/.test(rating));
    const state = bad ? 'bad' : known.has(same(name)) ? 'duplicate' : 'add';
    if (state === 'add') known.add(same(name));
    return [{ line: at + 1, name: bad ? raw.trim() : name, rating, club, state }];
  });
}

/** The lines to be added, as a list with headings that the core reads. */
export function listCsv(lines: Line[]): string {
  const cell = (v: string) => (v.includes('"') ? `"${v.replaceAll('"', '""')}"` : v);
  return ['name,rating,club', ...lines.filter((l) => l.state === 'add').map((l) => [l.name, l.rating, l.club].map(cell).join(','))].join('\n');
}
