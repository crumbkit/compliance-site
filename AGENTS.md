# Agent notes

- Run `scripts/install-test-tools.sh` once before the full tests. It
  installs the pinned Board under `target/test-tools/bin` for the contract
  test. A plain `cargo nextest run` leaves that test binary out; run
  `cargo nextest run --ignore-default-filter` for every test.
- Only `src/spawn.rs` and its child modules start processes, each with the
  five items that PROC-2 lists.
- `tests/released/` holds a frozen copy of each released schema, which
  `tests/released.rs` compares with the published one. Never edit a copy;
  a changed shape takes a new id.
- In `ui/`, run `pnpm run schemas`, `lint`, `typecheck`, `knip`, `test`,
  `build`, `size` and `acceptance` before a push, and commit the rebuilt
  `ui/dist/compliance.html`. Build `target/debug/compliance-site` first,
  because `acceptance` runs it.
- `ui/headless/src/api/generated/` is written by `pnpm run schemas` from
  `tests/golden/schemas/`; never edit it by hand. Its two format warnings
  are harmless.
- crumbkit-standards.toml binds the rules of crumbkit's standard to
  compliance-site's files. A change to a crumbkit dependency updates it,
  with Cargo.lock and standards/crumbkit.toml.
- `SNAPSHOTS=overwrite cargo nextest run --test conventions` rewrites the
  golden files of crumbkit's convention checks in `tests/golden/conventions/`.
  A rebuilt `ui/dist/compliance.html` changes the page size that the
  `build --out site` example prints, so rewrite them after it.
