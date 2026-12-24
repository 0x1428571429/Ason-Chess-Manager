# Ason Chess Manager

A free, open-source chess tournament manager that runs on your own computer:
macOS, Windows and Linux. No account, no server, no fee.

[Website](https://0x1428571429.github.io/Ason-Chess-Manager/) ·
[How it works](docs/whitepaper.md) ([中文](docs/whitepaper.zh.md)) ·
[Building](BUILD.md) · [Releasing](RELEASE.md)

![Pairings in Ason Chess Manager](docs/img/en-pairings.png)

## What it does

- FIDE Dutch Swiss pairing in Rust, with Baku acceleration; single or multiple round robin
- Results, byes, forfeits, absences, manual pairing, pairing checklist
- Tie-breaks after FIDE C.07, cross table
- Print and export: pairings, standings, result slips, table cards, certificates
  and more, to paper, PDF, Excel, CSV or HTML, with print templates
- PGN import matched to the boards, game viewer, PGN export
- TRF16 import and export with a check first, TRF26 (draft), CSV, FIDE rating list
- Big screen for the hall, with a QR code
- Read-only sharing on the local network, so phones can follow
  ([data format](docs/share-format.md))
- Command line pairings checker and random tournament generator

![Both engines pairing one round, in real time](docs/charts/race.svg)

![Slowest round by field size](docs/charts/time.svg)

![Peak memory by field size](docs/charts/memory.svg)

Measurements and method: [white paper, section 8](docs/whitepaper.md#8-performance).
Hover for values on the [website](https://0x1428571429.github.io/Ason-Chess-Manager/#speed).
Screenshots here are the real interface rendered in a browser, with invented
players.

Not yet: team events, prize lists, online registration. It is **not** endorsed or
certified by FIDE; see [what is missing](docs/whitepaper.md#9-towards-fide-endorsement).

这是一个免费开源的国际象棋赛事编排软件，支持 macOS、Windows、Linux。说明见
[中文白皮书](docs/whitepaper.zh.md)。尚未获得 FIDE 认证。

## Quick start

Needs Rust and Bun ([details](BUILD.md)).

```bash
git clone https://github.com/0x1428571429/Ason-Chess-Manager
```

```bash
cd Ason-Chess-Manager/app && bun install && bun run tauri dev
```

## Layout

- `crates/core`: tournament, tie-breaks, TRF, command line tools
- `app`: desktop app (Tauri and React)

The pairing engine is its own library under Apache 2.0:
[open-pairing-engine](https://github.com/0x1428571429/open-pairing-engine).

## Licence

[AGPL-3.0-or-later](LICENSE). The engine is ported from
[bbpPairings](https://github.com/BieremaBoyzProgramming/bbpPairings) by Jeremy
Bierema; see its [NOTICE](https://github.com/0x1428571429/open-pairing-engine/blob/main/NOTICE).

Not affiliated with Swiss-Manager or chess-results.com.
