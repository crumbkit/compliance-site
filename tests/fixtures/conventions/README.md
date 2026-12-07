The directory that each run of an example, a recovery or a twin in
tests/conventions.rs starts in, a fresh copy each time.

- compliance.toml and reports/ are copies of tests/fixtures/compliance,
  which the build examples read.
- invalid.toml, board-source.toml, trial-outside.toml, unknown-group.toml
  and overlap-group.toml each differ from compliance.toml in one value that
  `build` refuses.
- local.toml reads one repository's report from a file, so a fetch of it
  starts no gh.
- bin/board is a Board that answers with text that is not a document.
  bin/ holds no gh, so the `fetch` that must fail with no_gh runs with
  bin/ as its whole PATH.
- site/ is the folder the `--out site` example writes into.
