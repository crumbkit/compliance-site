# Changelog

## Unreleased

- `build` marks a repository's column invalid, and names the field, when
  its report gives `board.rules_commit` or `repository.commit` as text
  that is not a full commit id. Before, the build used that text as it
  was.
- `build` marks a repository's column invalid, and names the field, when
  its fetch record holds a run commit that is not a full commit id or a
  time it cannot read. `fetch` fails a repository's row with
  `compliance-site::compliance::gh_failed` when GitHub's list of runs does.
- `build` also warns with `compliance-site::compliance::value_unknown`
  when a report gives a suite's newest run an `outcome` other than `pass`
  or `fail`, or a `finished` text that is not a time it can read. The
  suite's cell shows the same state as before. Before, the build gave no
  warning.
- `build` warns with `compliance-site::compliance::value_unknown` when a
  report gives a rule a checker kind, a quote, a `kind` or a `show` that
  Board's report format does not list. A report that gives a rule an
  unknown checker kind still describes its row as written, and an unknown
  quote keeps no finding text. Before, the build placed a rule of an
  unknown checker kind with the written rules without a word.
- `@crumbkit/compliance-headless` and `@crumbkit/compliance-react` now depend
  on `@crumbkit/ui` 0.3.0. The page is unchanged.
- CI checks BASE-59 and BASE-60 of the Rust standards with the shared lane's
  `debug profile` and `rebuild` steps. compliance-site's own compliance
  report lists both, and CLI-16, as not reported.
- A pull request to compliance-site fails when it adds a source file over
  400 lines, takes one past 400, or grows one already over 400 (REPO-12).
- compliance-site builds on crumbkit 0.9.2. A config error whose TOML
  message spans lines, such as one that quotes a multi-line string, is now
  printed on one line.
- `@crumbkit/compliance-headless` now depends on `@crumbkit/web` 0.1.1.
  The page is unchanged.
- compliance-site builds on crumbkit 0.9.3 and reads the clock through
  crumbkit-clock, so it keeps no clock module of its own. The times that
  `build` and `fetch` write and the time limits of gh and Board are
  unchanged.
- Test code calls the methods that clippy.toml refuses without an
  exception of its own, as BASE-5 of the Rust standards now allows.
  Production code is checked as before.
- compliance-site builds on crumbkit 0.9.5. `fetch` prints at most 20
  repositories as text, failed ones first, then a line that names the
  command that prints every one; it still writes every report. It takes
  `--limit` and `--all`, and its JSON is now `compliance-site/fetched/v2`,
  which adds `total`, `truncated` and an optional `next`, and keeps up to
  1,000 rows unless `--all` or a larger `--limit` is given. `schemas list`
  prints one id per line, and `commands list` one row per group.
- compliance-site's own compliance report takes the results of CI's `lane`,
  `contract` and `ui` jobs from the `[[job]]` entries of standards.toml.
  Its rules and its suite read as before.
- compliance-site builds on crumbkit 0.10.0 and starmap 0.5.0. At a
  terminal, a failure's `error:` label and the cell that marks a failed
  repository are red, and suggested commands are bold.
- `fetch` prints `none` under `newest_run` and `report_run` for a repository
  whose workflow has no such run, where it printed `-` or, when no repository had
  one, left the column out. Its JSON is unchanged.

## [0.6.1] - 2026-12-25

- Seven failures now give the paths, groups and records that their message
  names as fields too. The message of `out_failed` no longer ends with the
  path of a temporary file that is already gone.
- `fetch` reads the newest report when a rerun left two.

## [0.6.0] - 2026-12-25

- The page shows which version of each standard every repository pins, and
  how far each pin is behind the newest version. A repository's pins appear
  once trew 0.9.0 or later writes its report, and an old pin changes no
  state and no count.
- To show the newest versions, list the repositories of your standards in
  `[standards] sources` of a `compliance-site/config/v3` file. A standard
  whose repository the config does not name reads "newest unknown".
- `fetch` reads the releases and commits of those repositories through `gh`.
  With a config of any version, it also reads those of the repository in
  `[imposed] from` when a report pins a standard from it.
- `fetch` writes the newest versions to `standards.fetch.json` in the reports
  directory, where `build` reads them offline. Keep that file with the
  reports when you move them between the two commands.
- The page shows rows that the config names, each with a title and the rules
  you choose. A config v3 file names them in `[[matrix.row]]`, and a
  `[[rollup.concern]]` line can count one with `row`.
- `build` and `fetch` read `compliance-site/config/v3`. Config v1 and v2
  files read as before.
- `build` writes `compliance.json` as `compliance-site/compliance/v4` in place
  of v3. A front end needs `@crumbkit/compliance-headless` 0.6.0 to read it,
  and that version no longer reads v3.
- `@crumbkit/compliance-headless` exports `./pins` and `./named`, which give
  the pinned standards and the named rows. It now also depends on
  `@crumbkit/web`, and its type declarations no longer describe each field of
  the document.
- Each run of compliance-site adds one line to a usage log on your computer.
  Set `COMPLIANCE_SITE_USAGE_LOG=off` to turn it off; the README says what a
  line holds.
- `compliance-site self usage`, `self figures list`, `self runs list` and
  `self runs export` read the usage log back.
- On a wide window, the matrix of many repositories gives rule names more
  room.
- The built page is larger, so the size that `build --out site` prints
  changes.

## [0.5.0] - 2026-12-22

- A page built from trew's reports draws opted-out and n/a rules in one
  blue, in the matrix's cells and chips and in the Opted out · n/a tile,
  and counts them as green. Before, they were muted and in no count but
  their own tile. The key under the matrix groups the states into what
  counts as green, what keeps the page from green and what is not a check.
  A page whose only checks that are not current are opted out or n/a now
  says "Nothing fails or is stale" in its headline, so a page that 0.4.0
  showed as not green can now show as green.
- Under the headline, a bar draws every counted check by what it means for
  green, with a sentence that counts them. A page with roll-ups now shows
  the headline under its heading.
- The By repository card's columns are Current, Opted out · n/a, Stale and
  Failing, and each repository has a green, stale or failing chip. A
  repository's page has the same bar and sentence, says it is green when
  nothing fails or is stale, and its written rules show each state as the
  matrix's chip, with a stale rule's reason beside it. At phone width the
  blue tile comes last, across the row, with its caption under its figure.
- `@crumbkit/compliance-headless` exports `./green`, which counts a
  document's checks by what they mean for green.
- The page's size budget rises from 122 kB to 123 kB, and the size that
  `build --out site` prints changes with it.
- compliance-site's own trew report carries a current result for BASE-5,
  BASE-21 and BASE-50 of the Rust standards and EMB-5 of the TypeScript
  standards. Commands, flags, config keys, schemas and failure codes are
  unchanged.

## [0.4.0] - 2026-12-17

- `build` and `fetch` read `compliance-site/config/v2`. A v2 file adds a
  `title`, gives each repository a `kind` (`command-line-tool`, `service`,
  `library` or `standard`), and adds `[[rollup.language]]`,
  `[[rollup.concern]]` and `[[left_out]]`. docs/compliance.md describes the
  keys. The page built from it opens with a summary that says what the page
  covers and lists the repositories it leaves out, each with its reason. A
  `[[left_out]]` with `private` gives only the number of private
  repositories left out, and their names are neither on the page nor in
  `compliance.json`. The page has four cards. Three count repositories by
  language, by kind and by configuration concern, and the fourth counts
  each repository's checks. Each count that is not zero links to the
  matrix narrowed to the rows and repositories it stands for. Beside the
  key, the page says how many rules the reports list as not reported. No
  roll-up line counts those rules. A roll-up line that names a group no
  report carries fails with `compliance-site::compliance::group_unknown`. A
  `compliance-site/config/v1` file still reads, and its page is unchanged.
- `compliance.json` is now a `compliance-site/compliance/v3` document. It
  adds `rollups`, `left_out` and `left_out_private`, and gives each
  repository a `kind` and a `source`. A document built from a config v1
  file holds none of these fields, so it differs from a 0.3.0 document only
  in its id. A program that checks the id must accept v3.
  compliance-site no longer publishes the `compliance-site/compliance/v2`
  schema, and `@crumbkit/compliance-headless` reads only v3.
- Each `build` and `fetch` failure now includes a typed recovery that
  states the next step. A failure that needs a repair has a
  recovery of kind `after`, whose `repair` says what to fix and whose
  `then` is a retry. Its `help:` line ends "then run the same command
  again". A page with no place for the document has a recovery of kind
  `program` that runs `pnpm --dir ui run build`. An environment value that
  starmap.toml refuses has a recovery of kind `run` that names
  `compliance-site self environment list`. A script that matched
  `"kind": "hint"` on these failures must match the new kinds. The
  `failure/v1` schema already allows them, so its id does not change.
- What a failure did to the files now ends its error line, such as
  "; nothing was written", and no longer ends its `help:` line.
- `build` and `fetch` now refuse a config whose source lacks a key its
  kind needs, or names a workflow, artifact or branch that breaks its rule,
  with `compliance-site::compliance::config_invalid` at the line of that
  key, or of `kind` for a missing key, and write nothing. Before, only that
  repository's fetch row failed, with
  `compliance-site::compliance::source_invalid`, a code that
  compliance-site no longer gives. A config that built before and now fails
  has a `github-artifact` source without `workflow`, `artifact` or
  `branch`, a `path` source without `path`, a name that breaks the rules in
  docs/compliance.md, or an incomplete `[source]` that every repository
  replaces with its own. Fix the line the failure names, or delete the
  unused `[source]`. When the config is a board record
  (`--config board:<path>`) and a `path` source's path is absolute or
  contains `..`, the command now reports the error at the `path` line
  instead of the repository's line.
- When `fetch` cannot put an old report back after a failed record write,
  the row's message now ends "the old report could not be put back
  (<error>); it remains at <path> and the next fetch will restore it if no
  report exists, or delete it if a new report is present". The next fetch
  removes that copy when a report is already in place, so the old message's
  "is kept at <path>" overstated how long it stays.

## [0.3.0] - 2026-12-15

- The build reads trew's own report type, `trew/compliance-report/v1`,
  which trew 0.5.0 writes, as well as `rules/report/v3`. A rule that a
  repository opted out of reads "opted out", one that does not apply reads
  "n/a", and one that the
  repository's report neither measures nor declares reads "not reported",
  which counts like stale. The reason shows when the pointer rests on the
  cell, when its link takes the focus, and in the rule's detail on the
  repository's page. Opted out and n/a are in no count but their own
  muted tile, and the Rules page lists every opt-out with its reason. On a
  page of trew's reports a dash means the repository does not use the
  standard. A rule that only a `not_reported` result or the map's profiles
  name draws no row, and each repository's page lists those rules. A not
  reported rule leaves its group's state as the group's other rules make
  it, as trew's own report does, and the rule still reads stale on its own
  control. A phone's summary of a repository names its not reported rules,
  such as "2 not reported", and the trial roll-up's caption counts trial
  members that are not reported, opted out or n/a. A group whose members
  reach a repository only as not reported, opted out or n/a rules reads
  "not reached" there, as trew's `not_reached`, on the Groups page and in
  the trial roll-up. On a page that also holds trew's reports, the column
  of a `rules/report/v3` report reads "older report: a dash may also be a
  rule it does not state" under its caption.
- The document's type is now `compliance-site/compliance/v2`, because
  cells, columns and counts gained fields. A page reads only v2.
- A fetch that was killed, or that ran beside another fetch, no longer
  loses a repository's last good report. A fetch now holds a lock on
  `<reports>/.fetch.lock`, and a second fetch of the same directory fails
  with `compliance-site::compliance::fetch_busy` before it writes
  anything. A fetch that was killed while the old report was moved aside
  gets that report back on the next fetch, which used to delete it. When
  the old report cannot be put back after a failed record, it stays in
  its `.fetch-parked-*` directory and the row's message names the path. A
  `path` source removes the old record before it writes the report, so a
  copy that fails keeps the old report.

## [0.2.1] - 2026-12-13

- The headings of the Compliance page and of a repository's page count the
  checks that are not readable, such as a word limit that matches no file.
  They said "Every check is current" or "owner/app passes every check" while
  such a check was in the matrix. They now say "1 check is not readable" or
  "owner/app fails nothing, and 1 of its checks is not readable", after any
  failing and stale checks. A repository with no report, or an invalid one,
  is still counted once as a repository, and its checks are not counted
  again.
- A repository's page gives a budget the limit that its report judged it by.
  A repository that raised its limit read the shared limit, such as "max
  200", beside a larger file that its report called current. When the two
  limits differ, the Checker column now says "budget · words per file · max
  400 here, shared limit 200". A repository's own rule gives its own limit
  alone.

## [0.2.0] - 2026-12-07

- compliance-site names its documents, failure codes, packages and stored
  view after itself, in place of the names they had in flightdeck. To
  upgrade from 0.1.0, change each name you use:

  | Kind | 0.1.0 | Now |
  | --- | --- | --- |
  | Document | `flightdeck/compliance/v1` | `compliance-site/compliance/v1` |
  | Config | `flightdeck/compliance-config/v1` | `compliance-site/config/v1` |
  | Fetch record | `flightdeck/compliance-fetch/v1` | `compliance-site/fetch/v1` |
  | Fetch output | `flightdeck/compliance-fetched/v1` | `compliance-site/fetched/v1` |
  | Failure codes | `flightdeck::compliance::<reason>` | `compliance-site::compliance::<reason>` |
  | Failure code | `flightdeck::environment::invalid` | `compliance-site::environment::invalid` |
  | Failure code | `flightdeck::output::over_budget` | `compliance-site::output::over_budget` |
  | Package | `@crumbkit/flightdeck-headless` | `@crumbkit/compliance-headless` |
  | Package | `@crumbkit/flightdeck-react` | `@crumbkit/compliance-react` |
  | Browser storage | `flightdeck.compliance.view.<set>` | `compliance-site.view.<set>` |

  - In a config, change the `schema` line to `compliance-site/config/v1`. A
    config that names the old id fails with
    `compliance-site::compliance::config_invalid`, and the hint names the
    new id.
  - In the same edit, replace each source of the kind `board`, which
    compliance-site no longer reads. Name the report's file with a `path`
    source, or its CI artifact with a `github-artifact` source.
  - Run `compliance-site fetch` again. A repository whose fetch record names
    an old id reads `invalid_report`, and the message names the new id.
  - The page moves a reader's stored view to the new key on their first
    visit and removes the old key. A view the new key already holds wins,
    and an old view that does not read is removed.
- compliance-site no longer reads a report from a board. `fetch` and `build`
  refuse a config whose source has the kind `board` with
  `compliance-site::compliance::config_invalid`, name the line of the kind
  and write nothing. `--config board:<path>` still reads a config from a
  board.
  - A config has no `board` key, and a fetch row has no `reported` state.
  - The page has no column for a board, and a column of
    `compliance-site/compliance/v1` has no `place`, `board_path`,
    `fetch_failure` or `fetched_here`.
  - `@crumbkit/compliance-headless` has no `./board` export.
- The page's top bar reads "compliance-site" in place of "flightdeck", and
  the error of a page with no document names `compliance-site build --out`.
  The Rules page no longer says "Flightdeck stores nothing.", because the
  page keeps a reader's view in the browser.
- The description of `compliance-site/fetch/v1` that `compliance-site schemas
  list` prints names the command `compliance-site fetch`.
- A report from a Board before the contains checker leaves out which
  expressions a contains rule's files lack. compliance-site wrote that as an
  empty list and 0, so the page said "every expression found". In
  `compliance-site/compliance/v1` a rule's `lacking` list, its
  `omitted.lacking` and a group's `counts.lacking` are now null in that
  case, and the page says "not checked" in the matrix, in a group cell's
  panel, on a repository's page and on the Rules page.
- A build not given `--rules-commit` takes the imposed set's commit from the
  newest readable report on that set, and the document's
  `imposed.commit_from` says whether the flag or that report named it. A
  report on another commit then reads behind. The Compliance page's last
  line, the Rules page's header and the Source line of
  `@crumbkit/compliance-headless` add "the rules commit of the newest
  report" after the commit, and the Rules page draws a note for each report
  that reads behind, also when `--rules-commit` named the commit. A report
  that names no rules commit, such as one from trew 0.2.0 or earlier, has a
  null `drift.behind` and gets no note.
- A report's suites join the groups they name. A group's roll-up takes their
  states, so a failing review suite makes its group fail, and each group
  cell gains `suites`, the report's pass, fail and no-run counts. A suite in
  a `[matrix] one_row` group draws only in that group's row, with its run's
  age or "no run" under the cell, and the group panel lists it with its
  title and the sentence the Failing or Stale list gives it. A suite in two
  `one_row` groups fails the build with
  `compliance-site::compliance::group_overlap`.
- The page says why a written rule is stale. A rule with no recorded CI
  result or review, or with an out-of-date review, was blamed on the age of
  its report, such as "Its report is 0 days old". The Stale list now has one
  item for each repository and reason, such as "No CI result or review is
  recorded for BASE-24 and PROC-1.", and the cells say "no result" or "old
  review".
- A rule that the reports give different requirements has a null
  `requirement` and `purpose` in `compliance-site/compliance/v1`, where it
  had the first report's. A script that reads `compliance.json` finds null
  for such a rule. The page names it by its standard and id, such as
  "rust-standards BASE-24", with its concern's title under the name.
- At phone width the Rules page and a repository's page stack their columns,
  filters and tables, so no page is wider than the window and no card covers
  the rules table.
- The page no longer tells a reader to run `board rules report`, which Board
  has removed. For a report that trew wrote it gives `trew report --results
  results.json`, and for one that Board wrote it says to run the
  repository's CI again.
- The page calls a suite a suite, such as "Gates suite", where it said
  "Gates audit", and says that a review or a CI job judges a written rule.
- The drift list of `@crumbkit/compliance-headless` says that a report "Reads
  a different commit of the imposed set", where it said "an older commit".
- In `@crumbkit/compliance-headless`, `rowName` takes the document's
  repositories, a matrix row has `concern`, a repository's written rules have
  `text`, `concern` and `status`, and the `argv` of `recheck` is null for a
  report that Board wrote.
- compliance-site's own report holds the suite `gates`, with the results of
  CI's `lane`, `contract` and `ui` jobs, and the crumbkit/standards commit
  of its indexes.
- Each published format is frozen: a test compares its JSON Schema with a
  copy in `tests/released/`, so a changed shape takes a new id.
- compliance-site reads only Board's `rules/report/v3`. A
  `rules/report/v2` report, which Board 0.1.9 and earlier write, now makes
  its repository's column `invalid_report` at `$type`, as a
  `rules/report/v1` report already did, with a message that names Board
  0.1.10 as the first release that writes `rules/report/v3`.

## [0.1.0] - 2026-12-06

- compliance-site takes crumbkit 0.6.5, and its own report holds the
  eight rules of crumbkit's standard that crumbkit-standards.toml adopts.
  CI's `lane` job judges KIT-2, KIT-4, KIT-5, KIT-6, KIT-7 and KIT-PROC-1,
  through the new `results` job's file, and a dated review in
  standards.toml judges KIT-1 and KIT-3.
- The examples of `compliance-site build` name a build time with
  `--built-at`, and the example of `compliance-site schemas show` prints
  the schema of the board fetch record.
- compliance-site starts as the compliance site builder split out of
  flightdeck 0.6.0 at commit `eedbeb9`. `flightdeck compliance fetch` and
  `flightdeck compliance build` are now `compliance-site fetch` and
  `compliance-site build`, with the same options, documents, failure codes
  and page.
- The variables that name the Board are now `COMPLIANCE_SITE_BOARD_PROGRAM`
  and `COMPLIANCE_SITE_BOARD`, in place of flightdeck's
  `FLIGHTDECK_BOARD_PROGRAM` and `FLIGHTDECK_BOARD`.
- Under Rows › Shared rules, the matrix draws every group the config names in
  `[matrix] one_row` that reaches at least one shown repository, so a
  standard that only one repository adopts shows by default. Such a row is
  no longer listed under "Reach only one of them". The caption and a
  phone's heading count it apart from the rows that reach two or more, as
  "6 rows reach both. 1 standard reaches only one of them." and "6 shared
  rows and 1 standard on one repository".
- A joined row names a member from another standard by its standard and
  id, such as "rust-standards BASE-26", under the row's title and before
  its value, so two standards' rules with one id no longer read alike. Only
  members that trew wrote are named so; a rule a Board report holds keeps
  its short name in every row. A trew member whose own group is `local` or
  a results group is also named by that group in another group's row, such
  as "local docs-tree", because trew's report does not say which groups are
  standards.
- A failing written rule with no finding reads "The report marks this
  written rule as failing and records no measure for it." in place of a
  sentence about 0 units and a limit of 0.
- The Stale list calls a stale report's rules "written rules" when every one
  is written, and "rules" when it holds measured and written rules, in place
  of always "measured rules".

[0.6.1]: https://github.com/crumbkit/compliance-site/releases/tag/v0.6.1
[0.6.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.6.0
[0.5.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.5.0
[0.4.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.4.0
[0.3.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.3.0
[0.2.1]: https://github.com/crumbkit/compliance-site/releases/tag/v0.2.1
[0.2.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.2.0
[0.1.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.1.0
