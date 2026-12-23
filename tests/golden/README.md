# Golden files

- `s01-t19.trf`: our TRF16 of a ten-player Swiss after round 1, board 1 won by forfeit (result entry spec, case T19).
  Written by `UPDATE_GOLDEN=1 cargo test -p op-core --test results s01_t19`.
- `s01-t19.bbp.txt`: bbpPairings' round 2 for that file, `bbpPairings.exe --dutch s01-t19.trf -p s01-t19.bbp.txt`,
  built from the source vendored in open-pairing-engine (v6.0.0-5-g8f9e3c5, Apache-2.0).
