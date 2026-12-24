# Ason Chess Manager: how it works

[中文版](whitepaper.zh.md)

Ason Chess Manager is a free, open-source (AGPL-3.0-or-later) chess tournament manager
that runs on the arbiter's own computer. This paper states which rules it
implements, how, how that was checked, how fast it is, and what is still missing.

**It is not endorsed or certified by FIDE**, and no application has been
submitted. It is not affiliated with Swiss-Manager or chess-results.com.

## 1. Scope

Individual Swiss and round-robin events: players, pairings, results, tie-breaks,
printing, TRF exchange, a big screen for the hall, and read-only sharing on the
local network.

Not built yet: team events, prize lists, online registration, publishing to the
internet, rating reports to a federation.

## 2. Architecture

```mermaid
flowchart LR
  UI[React interface] -- commands --> Shell[Tauri shell, Rust]
  Shell --> Core[op-core: tournament, tie-breaks, TRF]
  Core --> Pairing[open-pairing-engine: FIDE Dutch]
  Shell --> Disk[(tournaments.json)]
  Shell --> LAN[read-only web server, off by default]
  CLI[open-pairing command line] --> Core
  Pairing -. tests only .-> Cpp[bbpPairings, C++]
```

- The pairing engine is a separate library, [open-pairing-engine](https://github.com/0x1428571429/open-pairing-engine).
- `crates/core` has no user interface and no file access, so all of it can be
  tested.
- Every change is applied to a copy and kept only once it is written to disk: the
  new file is written aside and renamed over the old one. A file that cannot be
  read is an error, never an empty list.
- No account and no server. Nothing leaves the computer unless the arbiter
  exports a file or switches sharing on ([format](share-format.md)).

## 3. A tournament

```mermaid
flowchart LR
  A[Players in: typed, CSV, TRF, FIDE list] --> B[Starting numbers]
  B --> C[Pair a round]
  C --> D[Checklist, print, big screen]
  D --> E[Results]
  E --> F{More rounds?}
  F -- yes --> C
  F -- no --> G[Standings, cross table, TRF export]
```

## 4. Rules implemented

References are to the FIDE Handbook. The code is the authority on details.

- **Starting numbers** (C.04.2): rating, then title (GM, IM, WGM, FM, WIM, CM,
  WFM, WCM, none), then name. Fixed once round 1 is paired.
- **Swiss pairing** (C.04.3, FIDE Dutch): section 5.
- **Accelerated pairing** (C.04.7, Baku): section 6.
- **Round robin**: Berger tables, any number of cycles.
- **Results**: 1-0, ½-½, 0-1, and the forfeits +/-, -/+, -/-.
- **Byes**: pairing-allocated (1 point), requested half-point and zero-point, and
  full-point byes with a warning that they are deprecated.
- **Absences and withdrawals**: excluded from the round's pairing and recorded.
- **Club protection** (optional): players of one club are not paired together.
- **Manual pairing** and swapping colours or players, marked as manual.
- **Tie-breaks** (C.07): Buchholz, Buchholz Cut-1, Sonneborn-Berger, direct
  encounter, number of wins, games won, games with black, wins with black,
  progressive score, Koya, average rating of opponents, tournament performance
  rating. Unplayed games follow article 16; forfeits in round robins count as
  games (article 15.2); performance uses table 8.1a of the Rating Regulations.
  Direct encounter is applied only when all tied players have met: article 6.3
  (a certain leader among players who have not all met) is not implemented.
- **Exchange**: TRF16 import and export (with `XXR`, `XXC`, `XXA`), CSV, and the
  FIDE rating list (the downloaded zip or text file).

## 5. The pairing engine

The Dutch system is a list of criteria in strict priority. The engine turns that
list into one number per possible pair and asks for the heaviest matching, the
method of [bbpPairings](https://github.com/BieremaBoyzProgramming/bbpPairings)
by Jeremy Bierema, of which `dutch.rs` is a Rust port
([NOTICE](https://github.com/0x1428571429/open-pairing-engine/blob/main/NOTICE)).

```mermaid
flowchart TD
  A[Order players by score, then starting number] --> B[Can everyone be paired? Who may get the bye?]
  B -- no --> X[Report that no valid pairing exists]
  B -- yes --> C[Take the next bracket: moved-down players, score group, next group]
  C --> D[Weigh every pair and solve a maximum weight matching]
  D --> E[Fix which moved-down players are paired, and with whom]
  E --> F[Fix exchanges between the halves, then opponents in order]
  F --> G[Unpaired players move down]
  G --> H{Players left?}
  H -- yes --> C
  H -- no --> I[Allocate colours and order the boards]
```

**The weight.** A wide unsigned integer made of fields, highest priority first:
absolute criteria (no rematch, no forbidden colour), completion of the round and
bye eligibility, number and scores of pairs in this bracket and the next,
unplayed games of the bye taker, four colour-preference criteria, then
downfloats and upfloats of the last two rounds. A higher field always outweighs
everything below it, so maximising the sum applies the criteria in order.

**The matcher.** Edmonds' blossom algorithm (primal-dual). The solution and dual
values are kept between solves, so changing the weights of one player costs one
augmenting search instead of a new solve.

**Colours and boards** follow C.04.3; boards are ordered by the higher score,
then the sum of scores, then the lower starting number.

## 6. Acceleration (Baku)

For events scored 1 / ½ / 0. Before round 1 the group GA is fixed: the top
2 × ⌈players / 4⌉. The accelerated rounds are the first ⌈rounds / 2⌉. GA players
get one virtual point in the first half (rounded up) of them, half a point in the
rest. Virtual points change score groups and board order only, never standings.

**A known difference.** bbpPairings orders the boards of an accelerated round by
real points. Ason Chess Manager orders them by points including virtual points
(C.04.2 article 3.6). The same players meet with the same colours; some board
numbers differ.

## 7. How it is checked

- **Against the C++ engine**: simulated events (byes, absences, forfeits,
  forbidden pairs, acceleration) are paired by both engines round by round. The
  last run: 4,000 events, 25,381 rounds, all identical. With acceleration the
  set of pairs and colours is compared, not the board order (section 6).
- **Larger fields**: 250 and 501 players, two 1,000-player events of 12 rounds,
  and the first two rounds of a 2,000-player event were identical in earlier
  runs.
- **Published cases**: the engine's official Dutch test cases pass. One case
  belonging to the Burstein system was not ported.
- **Independent checker**: tournaments from our random generator, checked by the
  pairings checker of the bbpPairings program. The last run: 1,935
  tournaments of 10 to 200 players (483 of them accelerated), 15,482 rounds, no
  differences. A deliberately altered file was flagged.
- **Invariants** over many generated events: nobody meets twice, everyone is
  seated once, colour limits hold, scores add up, and TRF and JSON round trips
  keep every score.
- **Tie-breaks**: hand-worked cases. They have not been checked against a second
  implementation.

Run it yourself (the engine comparison is in the engine repository, with
`cargo test --release --features reference`):

```bash
cargo test --release -p op-core
```

```bash
cargo build --release -p op-core --bin open-pairing
```

```bash
./target/release/open-pairing generate --players 120 --rounds 9 --seed 7 -o event.trf
```

```bash
./target/release/open-pairing check event.trf
```

## 8. Performance

Measured with Ason-Chess-Engine 0.5.0 on a Linux virtual machine (Intel Xeon,
2.1 GHz; the engines use one core); data in [bench.csv](data/bench.csv). Slowest
round and peak memory per field size (this engine / bbpPairings) and rounds with
identical pairings.

- 64 players: 0.003 s / 0.009 s, 5 MB / 5 MB, identical 9/9
- 128 players: 0.019 s / 0.054 s, 5 MB / 6 MB, identical 9/9
- 250 players: 0.10 s / 0.38 s, 6 MB / 10 MB, identical 9/9
- 500 players: 0.66 s / 3.7 s, 9 MB / 35 MB, identical 9/9
- 1000 players: 5.4 s / 36 s, 20 MB / 130 MB, identical 11/11
- 2000 players: 57 s / 417 s, 59 MB / 336 MB, identical 4/4

Up to 1,000 players a round takes at most 6 s; the slowest round at 2,000 took
about 57 s. A single group of more than about 4,000 is refused; split the field
into groups.

## 9. Towards FIDE endorsement

Requirements of C.04.A as quoted in the
[COPP report](http://tec.fide.com/wp-content/uploads/2024/05/COPP-Report.pdf)
(2023). Check the current Handbook before applying.

**In place**: Dutch system as default; English interface; TRF16 import and export
in UTF-8; free pairings checker and random tournament generator; Baku
acceleration; pairing numbers independent of rating changes; standard forfeit
codes; requested half-point byes; warning on full-point byes; rating list import.

**Missing**:

- an explicit "FIDE mode" that disables non-conforming functions (manual pairing
  and club protection are available at any time today)
- results ½-0, 0-½ and unforfeited 0-0
- a configurable value for the pairing-allocated bye
- adjourned games (optional in the check list)
- direct encounter article 6.3, and verification of every tie-break
- freezing of pairing numbers exactly after round 4 for late entries (today
  players cannot be added or renumbered once round 1 is paired)
- TRF06 import; the 2026 TRF format
- the application itself (form FE-1), and whatever testing and fees FIDE sets

## 10. Privacy

Player data stays in one file on the arbiter's computer. Sharing publishes names,
titles, ratings, federations, FIDE IDs, pairings and standings to the local
network, and no birth date, sex or club. An organizer publishing names of minors
is responsible for the consent their rules require.
