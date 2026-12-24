# Published events, version 3

How Ason Chess Manager hands an event to the phone app. One event is one file.
The same bytes are

- put on the web, at `/v1/events/{id}`;
- saved as `{name}.asonevent` and passed on by AirDrop, Quick Share, e-mail or a
  messenger;
- served on the local network, also at `/v1/events/{id}`, where no internet is
  needed.

A reader treats all three alike. The code is in `crates/publish`, sample files
are in `crates/publish/samples`, and `app/pages/reader` is a reader that
needs nothing else.

`/data.json` and the results page ([share-format.md](share-format.md)) stay as
they are; they are for browsers.

## The file

- bytes 0–3: `ASEV`
- byte 4: layout of the file, `1`
- byte 5: number of the encryption key
- byte 6: number of the signing key
- byte 7: compression, `1` is raw DEFLATE
- bytes 8–19: nonce, random for every file
- then the compressed JSON, encrypted with AES-256-GCM, with its 16-byte tag.
  Bytes 0–19 are the additional data.
- last 64 bytes: Ed25519 signature of everything before it

To read it: check the first five bytes, check the signature, decrypt,
decompress (at most 16 MiB), parse. Stop at the first step that fails and keep
the copy from before.

A reader holds two keys of each kind, one in use and one spare, and picks by
number. Keys do not expire. Encryption keeps casual scrapers out; it cannot
stop someone who takes the key out of the app. The signature does not depend on
that key: only the publisher can make a file that is accepted.

No real key belongs in this repository. Those in `samples` are test keys.

## Which copy wins

- The `id` inside must be the one asked for.
- The higher `revision` wins. An older one is refused, wherever it came from.
  It is the time of the change in milliseconds, or one more than the last one if
  that is higher. It moves only when something published has changed, and undo in
  the program never takes it back.
- With the same `revision`, the later `updatedAt` wins; if that is the same too,
  the copy already there stays. This happens when two computers publish without
  internet.
- A copy that came as a file or over the local network is checked against the
  web copy whenever there is internet, so that a correction or a withdrawal
  still arrives. A copy that was passed on cannot be called back from a phone
  that never goes online, or from another program.

## Rules

- Within version 3, fields and words can be added, never changed or removed.
  A reader ignores fields it does not know, and shows a word it does not know as
  "unknown" rather than failing. It asks for an update when `version` is higher.
- What has no value is left out. There is no `null` and no empty text.
- Days are `YYYY-MM-DD`. Moments are UTC, `2026-10-01T08:00:00Z`.
- `finished` can still be corrected, so it is no reason to stop looking forever.

## Fields

- `format`: `open-pairing.share`; `version`: `3`
- `id`: a letter, then 15 to 63 lower-case letters or digits. Random; stays with
  the event.
- `revision`, `updatedAt`
- `status`: `scheduled`, `ongoing`, `finished`, `cancelled` or `withdrawn`. A
  withdrawn event has no field below this line; a reader deletes its copy of the
  rest.
- `name`, `organizer`, `city`, `federation`, `startDate`, `endDate`,
  `timeControl`, `prizes`
- `system`: `swiss` or `roundRobin`; `roundsPlanned`
- `players[]`: `id`, `number` (starting number), `name`, `latinName`, `title`,
  `rating`, `federation`, `fideId`. `id` never changes within an event; `number`
  can. A player who is not to be named has `hidden`: `true` and only `id` and
  `number` besides.
- `rounds[]`: `number`, `date`, `boards[]`, `byes[]`
- `boards[]`: `table`, `white` and `black` (player ids), `whitePoints` and
  `blackPoints` (before the round), `result`
- `result`, left out until the game is over: `whiteWins`, `draw`, `blackWins`;
  by forfeit `whiteForfeitWin`, `blackForfeitWin`, `doubleForfeit`; played but
  not rated `whiteWinUnrated`, `drawUnrated`, `blackWinUnrated`; decided by the
  arbiter `halfZero`, `zeroHalf`, `zeroZero`; to be finished later `adjourned`
- `byes[]`: `player` (id), `kind`: `pairing`, `full`, `half` or `zero`
- `tieBreaks[]`: as FIDE C.07 writes them (`BH-C1`, `SB`, `DE`)
- `standings[]`: `rank`, `player` (id), `points`, `values[]` in the order of
  `tieBreaks`

Never published: birth date, sex, club, contact, arbiters' notes (also the one
on a bye), and whether a result was checked.

## Which event is which

The id, the revision and the ids of the players are kept inside the tournament
(`publication`), so they are saved in the same step and go along when its file
is opened on another computer. Going by the name or the place in the list would
not do: names are not unique and places move. An id never goes to another event:

- renaming, undo and redo keep it; deleting others changes nothing
- a new event of the same name, and every group of a split one, gets its own
- of a file opened twice on one computer, the first keeps the id

A player keeps an id while the list changes, found again by FIDE ID, name, birth
date and club, which stay on the computer. Before round 1 a player whose name is
corrected, with no FIDE ID to go by, counts as a new one.

One computer at a time should make new versions of an event. Others can pass its
files on as they are.

## On the organizer's computer

The keys are read from `publish-keys.json` in the folder of the program's data:

```json
{ "encryptionId": 1, "encryption": "64 hexadecimal digits", "signingId": 1, "signing": "64 hexadecimal digits" }
```

Without that file the program is as before: no button, no code, no address. With
it, the page for the big screen offers to save the file, and sharing on the
local network also answers `/v1/events/{id}`, for the shared event only. Turning
sharing off is not a withdrawal.

## Other computers that help

In the settings of the program, a computer on the same network can take the code
shown on the organizer's computer and pass the event on. It needs no key: it
hands out the files as they came, asks for a newer one every two seconds, and
keeps the last on disk, so it goes on after the first computer, or itself, was
switched off. It cannot tell a forged file from a real one; the phone can, and
asks the next computer. Its own code works for phones and for a further
computer. All of this is within one local network: computers behind a home or
venue router cannot be reached from the internet.

The same help works without the Manager, as a small program of its own with
nothing but Rust's standard library in it (`crates/relay`):

    cargo build --release -p op-relay
    target/release/op-relay 'chess://event/{id}?lan={address}'

It keeps a copy in `relay/`, prints the code for phones, and runs until Ctrl-C.
No ready-made download of it exists yet.

## Without the app

Should the app be gone, these still receive events, each without the others:

- `crates/publish/reader.html`: one file to pass on. A browser opens it from the
  disk, with no internet and no server, and it shows an `.asonevent` file. It asks
  for a file of reading keys; a copy to hand out can carry them in the element
  `keys`. Whoever has a copy with keys can read every event, but cannot make one.
- `app/pages/reader/event.ts`: opens, checks and fetches events, for use in other
  programs. It needs `@noble/ciphers`, `@noble/curves` and `fflate`.
- `crates/publish`: the same in Rust, and the side that writes.

Reading keys, with the public halves of the signing keys:

```json
{ "encryption": { "1": "64 hexadecimal digits" }, "signing": { "1": "64 hexadecimal digits" } }
```

A page opened from the disk may not ask other computers, so it reads files only.

## Put on the web by the Manager

A computer with the publishing keys and `publish-upload.json` in its data folder
shows "Put on the web". The file is never committed or shared:

```json
{ "endpoint": "https://<account>.r2.cloudflarestorage.com", "bucket": "…",
  "region": "auto", "accessKeyId": "…", "secretAccessKey": "…" }
```

- Any storage with the S3 interface will do. Without TLS only `127.0.0.1` and
  `localhost` are accepted, for testing.
- The object is `v1/events/{id}`, written with `Cache-Control: public, max-age=5`.
- Every two seconds the Manager compares each chosen event with what it last
  uploaded and uploads what differs. Nothing is queued: after any time offline
  only the newest version goes out. After a failure it waits longer, up to a
  minute.
- Taking down writes the withdrawn copy over the event. Nothing is deleted, so
  that phones and caches learn of it. The local network, saved files and relays
  give the same withdrawn copy until the arbiter puts the event on the web again.
  The button is there only with `publish-upload.json`.
- Take an event down before deleting its tournament; afterwards there is no
  button for it.
- Two computers that both have one event chosen overwrite each other. Phones keep
  the higher revision, but someone new may get the older one.
- What is chosen is kept in `publish-online.json`.

The signing and upload code is in `crates/upload`, which knows nothing of
tournaments. Without the Manager:
`cargo run -p op-upload --example upload -- settings.json ID file.asonevent`

## Names that are not published

The arbiter can tick players under the event's screen. A ticked player goes out
with `hidden: true` and no name, rating, title, federation or FIDE ID, in the
saved file, on the local network, through a helping computer and on the web
alike. The record kept with the tournament remembers them, also through undo, a
corrected name, or being removed and added again. When a hidden player cannot be
found again in the list, everyone who is new in it is hidden too, for the arbiter
to untick: one name too few is better than one given away.

This changes only what is published from then on. Copies already saved or passed
on keep the name. Free text such as the event's name or the prizes is published
as written. The older way of sharing on the local network, its results page and
`data.json`, shows a ticked player as `—` with nothing else about them, and
everyone else as before. Exported files and printouts keep every name. A tick belongs to one tournament.

## The public list

`/v1/events` is one sealed file of the same kind, with `format`
`open-pairing.list`, `version` `1`, `revision`, `updatedAt` and `events[]`:
`id`, `name`, `city`, `federation`, `startDate`, `endDate`, `status`,
`fideIds[]`. An event reached only by its link is not in it, nor is a withdrawn
one; hidden players have no FIDE ID there. The higher `revision` wins.

## The code to scan

`chess://event/{id}` opens an event from the web. On the local network it is
`chess://event/{id}?lan=192.168.1.5:8737`: the app tries that address first,
then the web. It accepts only addresses of a private network there, and checks
the signature as always.

## What must keep working

If the web, or everyone who looked after it, is gone, an event still reaches a
phone. Several computers may serve the same event; a reader asks all it knows
and keeps the best copy.

Tested on every change, without internet (`crates/publish/src/samples.rs`,
`app/tests/event-nodes.test.ts`):

- files made on the first day open, in Rust and in TypeScript. The folder
  `samples/frozen-v3` is never changed.
- the web does not answer, one computer does
- of several computers the newest copy wins
- forged, cut or foreign answers, errors and sign-in pages are passed over
- a computer that never answers does not hold up the others
- with no computer left, the phone keeps what it had
- an old copy does not bring back a withdrawn event
- a file passed on twice is still the same event
- the program itself serves the sealed file, then a new result, then an undone
  one, each with a higher revision (`app/src-tauri/src/events.rs`)
- a second and a third computer pass on every change, and go on with the first
  one switched off, also after a restart (`app/src-tauri/src/relay.rs`)
- `reader.html` opens an event from the disk with the network off, and refuses a
  changed one (`app/e2e/reader.spec.ts`)
- the id never moves to another event (`crates/publish/src/record.rs`)

Can only be tested once the parts are built, before each release, on real
iPhones and Android phones:

- F1: no internet, phone and computer on one router: scan, read, see a new
  result
- F2: the same through the computer's or a phone's hotspot
- F3: the first computer is switched off, a second one takes over
- F4: AirDrop, Quick Share, e-mail and WeChat hand the file to the app
- F5: the date on the phone is ten years ahead: files still open
- F6: the web is back: a correction and a withdrawal arrive

## Not built or tried yet

Publishing on the web, hiding a player and withdrawing are not tried on the real
services. The phone app has a first reader for `chess://event/…` links, tested on
computers only: it has no reading keys or web address yet, and does not open
`.asonevent` files. Still to do there: allow plain HTTP to the local network on
Android, word the local-network permission on iOS, and register the file type.
To check on real phones before relying on the local network:

- whether iOS and Android let the app read plain HTTP on a local address, and
  what they ask the user
- venue Wi-Fi that keeps devices apart; a hotspot or a travel router avoids it
- that AirDrop, Quick Share and WeChat hand an `.asonevent` file to the app
