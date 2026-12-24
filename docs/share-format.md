# `open-pairing.share`, version 2

While sharing on the local network is switched on, the app serves:

- `/`: a read-only page with pairings and standings
- `/data.json`: the same data for other programs

The server listens on port 8737 (another free port if that one is taken), and
stops when sharing is switched off or the app quits. It is plain HTTP without a
password: anyone on the same network can read it, nobody can write.

## Fields

- `format`: `"open-pairing.share"`
- `version`: `2`. New fields may be added within a version; removing or changing
  one raises the number.
- `name`, `roundsPlanned`
- `info`: `organizer`, `city`, `federation`, `startDate`, `endDate`,
  `timeControl`
- `players[]`: `number` (starting number), `name`, `title`, `rating`,
  `federation`, `fideId`
- `rounds[]`: `boards[]` (`white`, `black` as starting numbers; `result` is
  `whiteWins`, `draw`, `blackWins`, `whiteForfeitWin`, `blackForfeitWin`,
  `doubleForfeit` or `null`; `manual`), `byes[]` (`player`, `kind`: `pairing`,
  `full`, `half`, `zero`)
- `standings[]`: `rank`, `number`, `points`, `values[]` in the order of
  `tieBreaks[]`
- `tieBreaks[]`: the tie-breaks applied, as FIDE C.07 writes them (`BH-C1`,
  `SB`, `DE`)

Version 1 named tie-breaks in words (`buchholzCut1`).

Birth dates, sex and club are never published.

## Following a player from another app

`players[].fideId` identifies a player across events. An app that follows a
player finds them by it, then reads their board and result from the last entry of
`rounds` and their place from `standings`. Players without a FIDE ID can only be
matched by name, which is not reliable.

No app reads this format yet.
