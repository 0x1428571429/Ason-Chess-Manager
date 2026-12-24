/** The table the game at `index` is played on: emptied tables keep their number. */
export const boardNumber = (round: { vacated?: number[] }, index: number) =>
  [...(round.vacated ?? [])].sort((a, b) => a - b).reduce((n, empty) => (empty <= n ? n + 1 : n), index + 1);
