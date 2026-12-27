The directory that each run of an example, a recovery or a twin in
tests/conventions.rs starts in, a fresh copy each time.

- compliance.toml is a copy of the one in tests/fixtures/compliance, which
  the build examples read.
- reports/ holds the reports of 2 December 2026, which the build examples
  read. Their `--built-at` is the day after. make-reports.sh does not write
  this copy, so a new Board pin leaves the examples in the help as they are.
- invalid.toml, board-source.toml, trial-outside.toml, unknown-group.toml
  and overlap-group.toml each differ from compliance.toml in one value that
  `build` refuses.
- local.toml reads two repositories' reports from files, so a fetch of it
  starts no gh, and `fetch --limit 1` leaves a row out.
  A fetch that names it as its reports directory cannot open its lock in
  it, because it is a file.
- bin/board is a Board that answers with text that is not a document.
  bin/ holds no gh, so the `fetch` that must fail with no_gh runs with
  bin/ as its whole PATH.
- site/ is the folder the `--out site` example writes into.
