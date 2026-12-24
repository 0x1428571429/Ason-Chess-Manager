// The backlog a check is excused for: one item per line in baseline/g0N.txt,
// '#' starts a comment. The list only shrinks. A failure that is not on it fails
// the check, and so does a line that no longer fails: take it out with
// `bun run checks:prune`, which never adds one.

const isItem = (line: string) => line !== '' && !line.startsWith('#');

/** The new failures, and the items of the baseline that are fixed. */
export function compare(failing: string[], baseline: string) {
  const listed = new Set(baseline.split('\n').filter(isItem));
  const now = new Set(failing);
  return {
    size: listed.size,
    fresh: failing.filter((item) => !listed.has(item)),
    fixed: [...listed].filter((item) => !now.has(item)),
  };
}

/** The baseline without the items that are fixed; comments stay. */
export function prune(failing: string[], baseline: string) {
  const now = new Set(failing);
  return baseline.split('\n').filter((line) => !isItem(line) || now.has(line)).join('\n');
}
