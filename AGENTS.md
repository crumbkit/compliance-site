# Agent notes

- Run `scripts/install-test-tools.sh` once before the full tests. It
  installs the pinned Board under `target/test-tools/bin` for the contract
  test. A plain `cargo nextest run` leaves that test binary out; run
  `cargo nextest run --ignore-default-filter` for every test.
- Only `src/spawn.rs` and its child modules start processes, each with the
  five items that PROC-2 lists.
- Keep the `flightdeck/compliance*` ids, the `flightdeck::compliance::*`
  codes, the package names and the storage key until the planned rename.
- In `ui/`, run `pnpm run schemas`, `lint`, `typecheck`, `knip`, `test`,
  `build`, `size` and `acceptance` before a push, and commit the rebuilt
  `ui/dist/compliance.html`. Build `target/debug/compliance-site` first,
  because `acceptance` runs it.
- `ui/headless/src/api/generated/` is written by `pnpm run schemas` from
  `tests/golden/schemas/`; never edit it by hand.
