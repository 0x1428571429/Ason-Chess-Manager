// The operation log (S31) as read by the panel and written out as CSV.

export interface Operation {
  seq: number; at: number; by: string; device: string; event: string; action: string; round: number;
  target: string; before: string; after: string; reason: string;
}

const COLUMNS = ['at', 'by', 'device', 'event', 'action', 'round', 'target', 'before', 'after', 'reason'] as const;

export function operationsCsv(entries: Operation[], heads: string[]): string {
  // A cell starting like a formula is kept as words by the spreadsheet.
  const cell = (v: string) => {
    const safe = /^[=+\-@]/.test(v) ? `'${v}` : v;
    return /[",\r\n]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
  };
  const rows = entries.map((e) => COLUMNS.map((c) => cell(c === 'at' ? new Date(e.at).toISOString() : c === 'round' ? String(e.round || '') : String(e[c]))).join(','));
  return `\uFEFF${[heads.map(cell).join(','), ...rows].join('\r\n')}\r\n`;
}
