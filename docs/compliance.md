# The Compliance site

## Fetching the reports

- `compliance-site fetch --config <FILE> --reports <DIR>` downloads
  each repository's newest rules report before the build runs.
- For a repository whose source is `github-artifact`, it runs `gh`, found
  on `PATH`, with the token gh already holds. compliance-site never reads,
  prints or passes a token.
  - It lists the newest 10 finished runs of the source's `workflow` on its
    `branch`, and takes the report from the newest run that holds an
    unexpired artifact named `artifact`. The artifact must hold one file.
  - When that run holds more than one unexpired artifact named
    `artifact`, as a rerun leaves one for each attempt, it reads the one
    GitHub created last and downloads it by its id. When the newest two
    were created at the same time, the row fails with
    `compliance-site::compliance::artifact_unexpected`.
  - A downloaded zip larger than 16 MiB fails the row with
    `compliance-site::compliance::gh_failed`, and a report that is larger
    than 16 MiB after unpacking fails the row with
    `compliance-site::compliance::artifact_unexpected`.
  - It passes over a run of a `pull_request` or `pull_request_target`
    event, and over a run whose code came from another repository, such
    as a fork's branch that is also named `main`. Such a run is neither
    the report's run nor the newest run.
  - It refuses a run whose address is not a page under
    `https://github.com/`, and the build reads a record holding such an
    address as `invalid_report`.
  - It writes the report to `<DIR>/<owner>/<repo>.json`, and a
    `compliance-site/fetch/v1` record to
    `<DIR>/<owner>/<repo>.fetch.json`. The record names the newest run,
    the run the report came from, and the commits on the branch since the
    report's commit, which `gh api .../compare` counts.
  - When no listed run holds the artifact, it writes the record and
    removes any older report, so the build reads no report for it.
  - A failed query of GitHub fails that repository's row and leaves its
    files as they were. While the record is written, the old report waits
    as `<owner>/.fetch-parked-<random>/<repo>.json`, apart from the
    downloaded artifact, and when the record cannot be written, the fetch
    puts the old report back. When putting it back fails too, the parked
    directory stays, and the row's message names its path.
- A fetch takes an exclusive lock on `<DIR>/.fetch.lock` once it has read
  the config and started gh, and holds it until it ends. A second fetch of
  the same `<DIR>` fails with `compliance-site::compliance::fetch_busy` and
  writes nothing; run it again once the first has ended. A lock that cannot
  be opened fails with `compliance-site::compliance::write_failed` and
  writes nothing. Both failures name the lock file in the field `lock`. The lock file stays in `<DIR>` as an empty file. The
  lock is not reliable on a network file system that ignores `flock`.
- Before the first repository, a fetch recovers from a fetch that was
  killed. In each configured owner's directory, it puts back each parked
  report whose repository has no report in place, then removes the
  `.fetch-*` temporary files and directories. The config therefore refuses
  a repository whose name starts with `.fetch-`, in any case.
- For a `path` source, it removes any record beside the report, then
  copies the file at that path, relative to the config's directory. A
  `url` source fails its row.
- A config whose `[source]` or repository source has the kind `board`, which
  compliance-site 0.1.0 read, fails with
  `compliance-site::compliance::config_invalid` and the line of `kind`, in
  `fetch` and in `build`, and nothing is written. Name the report's file with
  a `path` source, or its CI artifact with a `github-artifact` source.
- `build` and `fetch` check every source when they read the config, and
  check `[source]` even when every repository names its own. A
  `github-artifact` source names `workflow`, `artifact` and `branch`, and a
  `path` source names `path`. A workflow or an artifact is 1 to 255
  letters, digits, dots, dashes and underscores that does not start with a
  dash. A branch is 1 to 255 characters with no space or control character
  that does not start with a dash. A source that breaks one of these fails
  with `compliance-site::compliance::config_invalid` and the line of the bad
  key, or of `kind` when a key is missing, and nothing is written.
- `--config board:<path>` reads the config from a record in the board that
  `COMPLIANCE_SITE_BOARD` names, or the personal board, such as
  `board:/projects/compliance/compliance.toml`. A `path` source in it
  is then relative to the directory compliance-site started in, and the
  config is invalid at the `path` line when one is absolute or holds `..`,
  because a record is shared. Only a config record reads `COMPLIANCE_SITE_*` variables for the
  build. A path that is not in the board fails with `compliance-site::compliance::no_config`,
  whose field `record` names the path and `board` the board's directory, or
  null for the personal board, and a Board that does not start with
  `compliance-site::compliance::no_board`.
- The config may not list both `<owner>/<repo>` and `<owner>/<repo>.fetch`,
  because the report of the second is the record of the first.
- It prints one row per repository, with the failed rows first. Text
  prints at most 20 rows, then a line that names the command with `--all`,
  unless `--limit` or `--all` is given; the fetch still writes every
  repository. A failed repository makes the command exit with 1, also when
  its row is left out. When any source is `github-artifact`
  and `gh` does not start, the command fails with
  `compliance-site::compliance::no_gh` and writes nothing.
- After the reports, it writes `<DIR>/standards.fetch.json`, a
  `compliance-site/standards/v1` record of the pinned standards' newest
  versions, over the one of an earlier fetch. "Pinned standards" below says
  which sources it asks GitHub about, and what it asks.
- A source may set `every_hours`, how often its controls job runs. The
  pages use it in sentences such as "Its controls job runs daily".
- The build reads each record beside its report:
  - A record written by compliance-site 0.1.0 names an old id, such as
    `flightdeck/compliance-fetch/v1`, and makes its repository read
    `invalid_report`; a new fetch writes the record under the new id, or
    removes it for a `path` source. A record of a board's report,
    `compliance-site/board-fetch/v1`, reads the same.
  - A record whose newest run uploaded no report makes the repository read
    `no_report`. Its cells read `no_report` where the earlier run's report
    held the rule, so the Rules page counts those rules as stale.
  - The document's columns gain `newest_run`, `report_run`,
    `commits_since`, `commits_since_code` and `every_hours`, and each row
    gains the `paths` its rule applies to.
  - `compliance-site build --rules-branch <NAME>` writes the imposed set's
    branch as `imposed.branch`.
  - `imposed.commit` is the commit `--rules-commit` names, with
    `imposed.commit_from` `flag`. Without the flag it is the
    `board.rules_commit` of the newest readable report, by `generated`,
    that read the config's imposed set (the same `rules_from` and root),
    with `commit_from` `newest_report`; a tie goes to the config's first
    repository. With neither, both are null. Each report that names a
    different commit from `imposed.commit` reads `drift.behind: true`;
    without the flag that commit need not be older than the chosen one. A
    report that names no commit, such as one from trew 0.2.0 or earlier,
    reads `drift.behind: null`, which counts as no difference. The pages add
    ", the rules commit of the newest report" after a commit that
    `newest_report` gave.
  - The document names a config record in `config`.
  - A build with no fetch records writes no `newest_run`, `report_run`,
    `commits_since` or `commits_since_code`. It writes `every_hours`,
    `imposed.branch` and `paths` only when the config, the
    `--rules-branch` flag or a report gives them.

## Reading the reports

- The build reads `rules/report/v3`, which Board 0.1.10 is the first
  release to write, and `trew/compliance-report/v1`, which trew 0.5.0 is
  the first release to write. Each column names the type it read in
  `report_type`.
- A `rules/report/v1` or `rules/report/v2` report, which Board 0.1.9 and
  earlier write, makes the repository's column `invalid_report` at the
  field `$type`, with a message that names the type, the Board version the
  report names, `rules/report/v3` and Board 0.1.10. Any other `$type` makes
  the column `invalid_report` with a message that names both types.
  A field of the wrong type does the same, with the field's path in
  `field`.
- A report's `board.rules_commit` and `repository.commit` are each a full
  commit id, 40 or 64 lowercase hexadecimal digits, or null. Other text
  makes the column `invalid_report` at that field. Such a report does not
  name `imposed.commit`, and the other columns are read as usual.
- A v3 report gives pattern, doc-tree, exists and contains rules results
  of their own: `matched`, `unlinked`, `missing` and `lacking`. Each reads
  `failing`, and its cell's facts gain the lists behind it: `findings`,
  `over_level`, `too_deep`, `unreached`, `broken_links`, `missing` and
  `lacking`, with how many each left out in `omitted`. A result this build
  does not know reads `not_readable`, and the report still reads, as
  Board's schema asks of a reader.
- A pattern finding keeps its matched text only when the rule's checker
  quotes `pattern`. Board's `match-only` hides only the expression and
  still quotes what matched. compliance-site drops the matched text of a
  rule that quotes `match-only` or names no quote as its own policy, and
  keeps the file and line, so the page never shows that text.
- A pattern, doc-tree, exists or contains rule from a v3 report that
  reaches a file is a measured rule, whichever column comes first. One
  whose only target is `body` stays a written rule.
- A report can give a rule a checker kind, a quote, a `kind` or a `show`
  that Board's v3 schema does not list, such as a checker kind a later
  Board adds. The report still reads, though a `kind` or `show` that is
  not text makes the column `invalid_report` as before. A report that
  gives a rule an unknown checker kind describes its row as written, and
  the first report that holds the rule decides the row's section. A
  finding under an unknown quote keeps no matched text, and the document
  copies an unknown `kind` or `show` as the report gave it. The build still succeeds, and
  writes a `compliance-site::compliance::value_unknown` entry in the
  document's `warnings` for each such value, naming the rule, the
  repository whose report gave it, the field and the value. The text
  output prints each one as a `Warning` line on standard error.
- A suite's newest run can give an `outcome` other than `pass` or `fail`,
  or a `finished` text that the build cannot read as a time. The report still
  reads, though an `outcome` or `finished` that is not text makes the
  column `invalid_report` as before. An unknown outcome makes the suite's
  cell read `not_readable`. An unreadable `finished` gives the cell no
  `age_s`, so a passing run reads `not_readable`. The cell's `run` copies
  both as the report gave them. The build writes a
  `compliance-site::compliance::value_unknown` warning for each such
  value, whose `rule` is the suite's path, naming the repository, the
  field and the value. A null `finished` gives no warning.
- Each row gains its rule's `targets` (`file`, `body`, or `unknown` for a
  value this build does not know), the `judged_by` suite of a written rule,
  and the `owed_by` record of an obligation, with a pull request's `number`
  and `url`. Each cell's facts gain `pins`, every version a version rule
  found, passing or not, with its file and line. Each refusal keeps its
  `severity`. Each group's `counts` gain `matched`, `unlinked`, `missing`
  and `lacking`. A report from a Board before the contains checker leaves
  `lacking` out, and the document then writes null for a group's
  `counts.lacking`, a rule's `lacking` list and its `omitted.lacking`.
- A suite's `groups` make it a member of each group it names: the suite's
  row gains those `groups`, and the group's `members` its id. A group cell
  takes the worst state of its rules and suites, so a failing suite run
  makes it failing and a suite with no run stale, and gains `suites`, the
  report's `pass`, `fail` and `no_run` counts for the group, or null when
  the report has no such group.
- Two reports can give one rule different `targets`, `judged_by` or
  `owed_by`, such as reports made on different commits of the imposed set.
  The report of the first repository by name decides. Only a report whose
  cells the page draws takes part, so a report from a run older than the
  newest run does not. A null decides like any value, so a later report
  that names a suite or a record raises the warning. The build still
  succeeds, and writes a `compliance-site::compliance::reports_disagree` entry
  in the document's `warnings`, naming the rule, the field and both
  reports. The text output prints each one as a `Warning` line on standard
  error.
- The Compliance page captions a failing v3 cell under its chip: "2
  matches", "missing", "3 unlinked", "1 over level", "1 too deep" or "2
  lacking". A key under the matrix says what each caption it draws means.
  A contains rule that is current in a report that left `lacking` out says
  "not checked" under its chip and in a group cell's panel, because Board
  did not check its expressions, and the Rules page names those
  repositories, as "billing-worker: not checked".
  The Failing and Trial lists give the sentence behind it, such as the
  first match's file and line, or a doc and its level's budget. An exists
  rule's sentence names no path, because a v3 report does not name the
  paths it looked for.
- The Rules page captions each rule from these fields: "pins 1.9.8" under
  a current version rule, or "pins 1.9.8 and 2 more" when its repositories
  pin several versions, and no caption when a report's list of pins is
  incomplete, with `omitted.pins` above 0; "applied when a body is
  evaluated" and "a model reads the body against the rubric" under a
  pattern or judged rule whose only target is `body`; "judged by the review
  suite" under a written rule that `/suites/review` judges, and "judged by a
  review or a CI job" under one that names no suite; and "owed by pull
  request #1460", "owed by a review" or "owed by a decision" under an
  obligation.
- A row's `requirement` and `purpose` come from the first report that holds
  the rule. Both are null when the reports give the rule different
  requirements, as trew's reports do when each repository describes in its
  own words how it meets a standard's rule. A report made against another
  commit of the imposed set counts only for a rule that no other report
  holds.
- A written rule that trew judges is stale when its report records no CI
  result or review for it (`no_run`), or an out-of-date review (`stale`).
- A `trew/compliance-report/v1` report is `rules/report/v3` with three
  more results and their fields:
  - `opted_out`: the repository chose not to follow the rule. The cell
    reads `opted_out`.
  - `not_applicable`: the rule does not apply to the repository. The cell
    reads `not_applicable`.
  - `not_reported`: the repository adopts the rule's standard and profile,
    and its report neither measures nor declares the rule. The cell reads
    `not_reported`, which counts like stale.

  Each rule gains `reason`, `link` (a decision or an issue) and
  `declared_by`: `standards.toml` when the repository's own file declares
  it, `profile` when the map's profiles rule it out, and `unknown` for a
  value this build does not know. Each cell copies them. Each group's
  counts gain `not_reported`, `opted_out` and `not_applicable`.
- A `rules/report/v3` report that names one of those three results reads
  it as a result this build does not know, so the cell reads
  `not_readable`.
- A rule draws a row only when some report measures it, binds it, or
  declares it in its `standards.toml`. A `not_reported` result and a
  `not_applicable` result from the map's profiles draw no row on their
  own. Each column lists, in `not_reported`, the rules of its report that
  read `not_reported` and that no row draws. No count holds those rules.
- A rule that reads `not_reported`, `opted_out` or `not_applicable` takes
  no part in its group's `state`, as in trew's own report. A group whose
  counted members reach a repository only as such rules reads
  `not_reached` there, and so does a group whose rules no row draws when
  the repository's report counts them in the group. The Groups page and
  the trial roll-up read such a group "not reached", never "current" and
  never the dash of a repository that does not use the standard.

### trew's report

- `tests/fixtures/trew/report.json` is a byte-for-byte copy of
  `crates/trew-cli/tests/golden/report.json` in crumbkit/trew, which trew's
  own test compares with the report trew writes. `tests/trew_report.rs`
  builds the document and the page from it.
- `scripts/check-trew-report.sh` downloads trew's file at the commit that
  `.github/workflows/ci.yml` pins for trew's `compliance.yml`, and CI's
  `contract` job fails when the copy differs. A pull request that moves the
  pin therefore also refreshes the copy:

  ```sh
  curl -sSfL -o tests/fixtures/trew/report.json \
    "https://raw.githubusercontent.com/crumbkit/trew/<commit>/crates/trew-cli/tests/golden/report.json"
  sh scripts/check-trew-report.sh
  cargo nextest run --test trew_report
  ```

  When a test then fails because trew's example changed, change what the
  test expects; when the page no longer reads the report, change the page.

## Pinned standards

- A `trew/compliance-report/v1` report from trew 0.9.0 or later lists, in
  `standards`, each standard that the repository's adoption maps name, with
  its `source` repository, its `version` and its `commit`. Only `standard`
  is never null, and one standard has two entries when two maps differ.
- Each repository's column holds that list in `standards`, with every
  entry. It is null when the report has no list, as from trew 0.8.0 or
  earlier and from Board, and empty when the repository adopts no standard.
- A report names the sources of its own pins, and `fetch` asks GitHub only
  about a source that the config names too, in either letter case:
  - `[imposed] from`, in a config of any version; or
  - an entry of `[standards] sources`, which a `compliance-site/config/v3`
    file may hold. Each entry is an `owner/repo`. An entry of another form,
    or one that repeats an earlier entry, fails with
    `compliance-site::compliance::config_invalid` at its line.

```toml
[standards]
sources = ["acme/rust-standards", "acme/typescript-standards"]
```

- An entry of `[[repositories]]` does not name its repository as the source of
  a standard.
- `fetch` sends no request about a source that the config does not name. It
  names those sources in one `note:` line on standard error, with `--json`
  too, so an operator can add them to `[standards] sources`. The printed rows
  and the exit code stay the same.
- `fetch` reads the pins of every report in its directory, and asks GitHub
  through `gh` once for each source that the config names:
  - A source with releases is judged by them. The newest version is the
    full release that was published last, and a pin is behind by the number
    of full releases published after the release that its `version` names,
    with or without a leading `v`. Drafts and prereleases are never the
    newest version and are not counted, but a pin may name a prerelease.
    When `version` names no release of the source, how far the pin is
    behind is not known.
  - A source with no full release is judged by its commits. The newest
    version is the newest commit on `main`, and a pin is behind by the
    number of commits after its `commit` that touch `profiles/`, leaving out
    merges. The version's name plays no part, so `draft` and `0.1.0` at one
    commit are the same pin.
  - A pin with no source or no commit asks GitHub nothing.
- The record keeps every pin. When the newest version of a source, or how far
  a pin is behind it, is not known, the record holds null there and gives no
  reason. It is the same for a source that the config does not name, for one
  that GitHub refuses or answers 404 about, and when `gh` does not start, and
  the fetch still succeeds.
- A fetch whose repositories' sources are all paths starts `gh` only when a
  report pins a standard whose source the config names. A record that cannot
  be written fails the fetch with `compliance-site::compliance::write_failed`
  after the reports are written.
- `build` reads the record and asks GitHub nothing. The document lists each
  pinned standard in `standards` with its `newest` version, which says
  whether it is a `release` or a `commit`, and each pin has `behind`, which
  is 0 for the newest version. Both are null when they are not known.
- When it is not known how a pin with a source and a commit compares with the
  newest version, the build succeeds and the document has one
  `compliance-site::compliance::newest_unknown` entry in `warnings`, which
  names the sources and the repositories that pin them. Its wording is the
  same whatever the reason, also when the record is missing or is not one the
  build reads. A pin whose `version` names no release of its source gives no
  warning.
- `build` uses only the record's entries whose source the config names, by
  the same two keys as `fetch`. It reads any other entry as missing, so that
  standard's newest version is not known.
- An old pin changes no state and no count.
- The Compliance page's matrix has a section "Standards each repository
  pins" above the written rules, with one row for each standard:
  - The line under the standard's name gives its newest version and what an
    age counts: "newest 0.7.1 · counts releases", or "no releases · newest
    f301c25 · counts rule changes".
  - A pin at the newest version is a green chip over "newest". A pin at
    another commit with no rule change since is green over "same rules". An
    older pin is grey over a count such as "3 behind".
  - A chip shows the pinned version for a standard with releases and the
    short commit for one without. When the newest version is not known, it
    shows the version, or the commit when the pin has no version. If two
    pins of that standard anywhere in the document have the same version at
    different commits, every pin of it shows its commit instead. The matrix,
    a named row's panel and the repository's card show the same word.
  - A pin whose newest version is not known is grey over "newest unknown".
    When the newest version is known and the pin's distance from it is not,
    the words are "age unknown".
  - A pin that names no source takes the one source that the document knows
    for that standard, and so its newest version. It has no distance, so it
    reads "age unknown". When the document knows two or more sources for the
    standard, the pin has a row of its own that reads "newest unknown".
  - A repository whose maps pin two versions of one standard shows both. A
    dash means that the repository does not adopt the standard, and "not in
    report" that its report has no list of pins.
  - A line above the matrix names each standard with a row that reads
    "newest unknown", with the same words whatever the reason.
  - A pin has no state, so the section is left out while a tile, a count of
    a summary card or Show narrows the matrix to a state.
- The By configuration card of a page with a summary has a "Standard pins"
  line. It says how many of the repositories that use one standard pin its
  newest release: the standard with releases that most repositories use, or
  the most used one when none has releases. It then says how many
  repositories pin the newest version of every standard they use, unless a
  pin whose age is not known could change that number.
- A repository's own page lists its pins in the card "Standards it pins",
  with each one's newest version and age. A page has none of these parts
  when no report names a pin.

## Rules in trial

- A new imposed rule starts in the imposed set's trial folder, and the
  pages list it without counting it, so a rule can warn before it counts.
- The config's `[imposed]` table may name the folder as `trial`. When it
  is left out, the folder is `<root>/imposed/trial`, such as
  `/rules/imposed/trial`. A `trial` that is not a folder under `root` fails
  the build with `compliance-site::compliance::trial_outside_root`, with the
  line of the key and the two folders in the fields `trial` and `root`, and
  nothing is written.
- An imposed rule whose path is under the folder is a trial row, and the
  document gives it `trial: true`. A repository's own rule at such a path
  is not a trial row.
- The document's `counts`, each column's `counts` and each group's `state`
  leave the trial rows out. The document's `trial_counts` holds what the
  trial rows' cells read. A group with a trial member gives each of its
  cells `trial_counts`, and a cell whose reaching members are all in trial
  reads `absent`.
- A document with no trial row has none of these fields, so it is the
  document a build wrote before trial rows existed.
- The Compliance page of a document with trial rows adds:
  - a note under the headline that says what the trial checks read, with
    a link to the Trial list. When no counted check fails, the headline
    says "No counted check fails in" the repositories with a report;
  - a fifth tile, "In trial, not counted", which keeps only the trial rows
    in the matrix when pressed;
  - an "In trial" heading at the end of the matrix, with each trial row's
    `trial` tag and dashed chips, and a button that shows the written
    trial rules. The heading names each report that names no trial rule,
    neither among its rules nor as a rule that reaches no file, because
    that report was made before the trial rules. A report that read
    another rule set is not named;
  - a Trial list beside the Failing list, failing checks first;
  - the roll-up of each group that holds a trial member, over its counted
    members, with "+1 trial" beside a state and "trial only" where every
    member that reaches the repository is in trial.
- The Rules page and a repository's page tag each trial rule and leave it
  out of their headlines and tiles. A report's drift marks a trial rule it
  lacks as "trial, not counted", and that item does not make the report
  drift. A control's page counts drift the same way.
- The Groups page leaves trial members out of each group's state, its
  counts and its headline. A group whose every member is in trial reads
  "trial only".
- The summary the build prints leaves a trial rule's drift out of each
  repository's drift count.
- To count a rule, move it out of the trial folder in the rules board. The
  next build counts it.

## Groups drawn as one row

- The config's optional `[matrix]` table says how the Compliance page's
  matrix draws groups of rules:
  - `one_row` lists the paths of groups whose members draw as one row,
    such as `["/rules/groups/toolchains"]`, in the order the matrix lists
    them.
  - `written` is `per-rule`, the default, which draws each written rule in
    a row of its own, or `per-group`, which draws each group's written
    rules as one row.
- The build checks the table before it writes anything:
  - A `one_row` group that no report carries, neither in its `groups` nor
    in a rule's `groups`, fails with `compliance-site::compliance::group_unknown`
    and the line that names it, with the group's path in the field `group`. When a configured repository sent a report
    the build cannot read, such as a rules/report/v1 report or one that is
    not JSON, that report may carry the group, so the build writes the page
    and names that report instead.
  - An imposed rule or a suite in two `one_row` groups fails with
    `compliance-site::compliance::group_overlap`, naming it in the field
    `member` and both groups in `groups`.
  - Any other `written` word fails with
    `compliance-site::compliance::config_invalid`, naming `[matrix] written`.
- The document gains `joined`, one entry per joined row: the group's path
  and title, `by` (`one_row` or `written`), the matrix section of its first
  member, its members' ids, and one cell per repository. A cell's `state`
  is the worst of its members' states, `reaching` names the members that
  reach the repository, and `deciding` the members whose state it took,
  such as the one member whose result cannot be read. Without `[matrix]`
  the document has no `joined` and is the document of an earlier build.
- Members are the counted imposed rows and the suites whose `groups` name
  the group, as for a group's roll-up. A written group's row holds no
  suite. A repository's own rules and trial rows keep their own rows. A
  rule or suite in a `one_row` group draws only in that row, and `rows`
  still holds each member, so the Rules page and a repository's page are
  unchanged. A cell a suite decides shows the suite's run age, or "no
  run", under its chip.

## Rows that the config names

- A `compliance-site/config/v3` file holds every key of config v2 and may
  add rows to `[matrix]`. A `[[matrix.row]]` has a `title` and `rules`, each
  with the rule's full `path` and one `sentence` that says what it asks for.
  A row can hold rules of several standards and groups. It may also list
  `[standards] sources`, which "Pinned standards" above describes. Config v1
  and v2 files still read as before.
- A line of `[[rollup.concern]]` may name a row's title as its `row`, in
  place of `groups`, `adoption` or `not_measured`, and then counts the rules
  of that row.

```toml
[[matrix.row]]
title = "Wire types and schemas"
rules = [
  { path = "/rules/rust-standards/SVC-3", sentence = "A service's client is generated from its schema." },
  { path = "/rules/typescript-standards/BASE-21", sentence = "Wire types come from one source." },
]

[[rollup.concern]]
name = "Wire types and schemas"
row = "Wire types and schemas"
```

- The document lists each row in `named_rows`, with each rule's `id`,
  `sentence` and state in each repository, in the order of `repositories`.
  The states come from the reports, so a rule that a repository adopts and
  no check is bound to reads `not_reported` there, although it draws no row
  of its own. A repository that does not use the rule reads `absent`.
- The row's own `states` hold the worst state of its rules in each
  repository, where `not_reported` counts as `stale` and `not_applicable` as
  `absent`. The concern's line reads the same rules, so an unbound rule makes
  a repository stale on it.
- A named row changes no other row and no count. Its rules keep their own
  rows.
- The Compliance page draws each named row first among the written rules,
  after the joined ones, with its rules' names under its title. A failing
  or stale cell says how many of the row's rules that reach the repository
  decide it, such as "2 of 3".
- Pressing a cell opens a panel with each rule that reaches the repository,
  worst first: its path, its state, its sentence, what the report says of
  it, and the version of its standard that the repository pins, such as "no
  check bound · pins rust-standards 0531f36, 8 behind".
- A count of a concern with a `row` leads to that row in the matrix, also
  when the only rule behind the count is one that no check is bound to.
- A row with an empty title, another row's title or no rule, and a rule with
  a path that does not start with `/`, an empty sentence, a path given twice
  in its row, or a path in the trial folder, fail with
  `compliance-site::compliance::config_invalid` at their line. So does a
  concern whose `row` is no row's title. Nothing is written.
- When every repository's report was read and none holds a rule of a row,
  the build succeeds and the document has a
  `compliance-site::compliance::rule_unknown` entry in `warnings` that names
  the row and the rule. The path may be misspelled, or no repository may use
  the rule yet.

## Roll-ups and the repositories left out

- A `compliance-site/config/v2` or `v3` file gives the Compliance page a summary
  and a statement of what it covers. It holds every key of config v1 and
  adds the ones below. A `compliance-site/config/v1` file still reads, and
  its page has no summary.
- `title` names the set of repositories, such as `platform`: the page is
  headed "platform compliance" and covers "14 platform repositories".
- Each repository names its `kind`: `command-line-tool`, `service`,
  `library` or `standard`.
- `[[rollup.language]]` and `[[rollup.concern]]` are the lines of By
  language and By configuration. A line has a `name`, an optional `detail`
  that says what measures it, and exactly one of:
  - `groups`: the paths of the groups whose imposed rules and suites it
    counts;
  - `not_measured`: why nothing measures it, which the page shows in place
    of counts;
  - `adoption = true`, for a concern: whether the report itself is current
    and does not differ from the imposed set.
- `[[left_out]]` lists `repositories` that the page leaves out for one
  `reason`. One `[[left_out]]` may instead have `private` alone, the number
  of private repositories that the page leaves out. It keeps their names off
  the page and out of `compliance.json`: the page counts them among the
  repositories left out, and its list ends with "This page leaves out 5
  private repositories."

```toml
[[repositories]]
name = "owner/app"
kind = "service"

[[rollup.language]]
name = "Rust"
detail = "rust-standards"
groups = ["/rules/groups/rust"]

[[rollup.language]]
name = "Shell"
not_measured = "No shell standard exists."

[[left_out]]
repositories = ["owner/old"]
reason = "It is archived."

[[left_out]]
private = 5
```

- A repository counts once on a line, in the worst state of the checks the
  line counts there. One that fails or cannot be read makes it failing. One
  that is stale or not reported makes it stale. One whose checks are current
  except for rules it opted out of is opted out. A check that is written or
  not applicable takes no part, and a repository with no other check is not
  counted. Rules in trial take no part.
- A rule with no row, which a column lists in `not_reported`, is on no line.
  A repository can therefore be compliant on a line while its own report
  names a rule of the line's groups as not reported. The page says beside
  the key how many such rules its reports name. A repository's page lists
  the ones that its own report names as not reported, and none when its
  report is missing or cannot be read. A report in an older format, from a
  repository whose committed indexes are in `trew/index/v2`, can leave such
  rules out. They are then on neither that repository's page nor in the
  number, unless another report names them.
- A repository with no readable report is failing on the line of its kind
  and on each concern. No report says which languages it uses, so no
  language counts it, unless an earlier run's report still says which rules
  reach it.
- On an `adoption` line, a report that is old, or that read another commit
  of the imposed set, is stale, and one that differs in any other way is
  failing.
- A missing `kind`, a name given twice, a line with none or two of the keys
  above, an empty list or reason, and a repository that is both covered and
  left out, or left out twice, fail with
  `compliance-site::compliance::config_invalid` at their line. So does a
  `left_out` that is not a list of tables, such as a string or an inline
  table, an item of `left_out` that is not a table, such as a string, a
  number or an array, a `[[left_out]]` that has a key other than
  `private`, `repositories` and `reason`, a `[[left_out]]` that has
  `private` with any other key, a
  `private` that is not a whole number from 1 to 9007199254740991 (the
  largest whole number the page reads exactly), a second `private`, and a
  `[[left_out]]` with neither `private` nor `repositories`. These refusals
  of `left_out` print none of its items, keys or values, because an item,
  a key or a value may be a private repository's name, also when a key is
  misspelled.
  A group that
  no report carries fails with `compliance-site::compliance::group_unknown`
  at its line, unless a repository's report was not read, which may carry
  it. Nothing is written.
- The document gains `rollups`, with each repository's state on each line,
  `left_out` and `left_out_private`, the number of private repositories, and
  each repository gains its `kind` and the `source` of its report.

## The files the build writes

`compliance-site build --out <DIR>` writes two files:

- `compliance.json`: the `compliance-site/compliance/v4` document.
- `compliance.html`: one page that draws that document with no server.

A file that cannot be written fails with
`compliance-site::compliance::out_failed`, whose field `path` names it, and
leaves the earlier file as it was.

## The page

- The page holds its script, its styles and the document inside the one
  file. It requests no other file, font or image.
- It opens from disk, in a browser tab, and inside a frame whose policy
  allows inline script and style, and `data:` images, and nothing else.
- It has three pages, reached from the top bar and kept in the address
  after `#`:
  - `#/`: the Compliance page. It shows the headline, Add repository,
    Categories, the Rows, Show and Group chips, the count tiles that narrow
    the matrix, the matrix of rules and checks by repository, and the lists
    of failing checks, repositories without a current report and stale
    checks.
  - `#/rules`: the Rules page. It shows each repository's report with its
    run, commit and age, and the rules table with its Kind, Checker, Shown
    and State chips. A stale report's run says how often its controls job
    runs and how old its newest run is. A repository whose newest run
    uploaded no report names that run and its commit. Under the header, a
    note names each repository whose report reads `drift.behind: true`,
    such as "owner/api's report was made against a different commit of the
    imposed rules, 86b33d4, so its rules may differ from the set shown
    here."
  - `#/repositories/<name>`: one repository's page. It shows its report,
    the commits on the branch since the report's run, its measured rules, its rules with nothing to measure, its suites, its
    written rules, the detail of the selected rule and a legend. The detail
    says how to check the report again: `trew report --results
    results.json` for a report that trew wrote, and only a new run of the
    repository's CI for a report that Board wrote. A budget's Checker names
    the limit the report judged the repository by, beside the shared limit
    when the two differ: "max 400 here, shared limit 200".
- The headings of the Compliance page and of a repository's page count the
  failing, stale, not reported and not-readable checks of the reports that
  were read, in that order, such as "2 are stale, and 1 is not readable". A repository
  with no report, or an invalid one, is counted once, as a repository.
- A page with a `trew/compliance-report/v1` report draws trew's states as
  the opted-out mockup does: a grey-bordered "opted out" chip, a muted
  "n/a" mark, and a "not reported" chip in the stale colour. Each one's
  cell shows a tooltip with its reason and source on hover and on focus,
  and the rule's detail gives the reason, the linked decision or issue and
  where it was declared. A link that does not start with `https://` is
  shown as text. The tiles are Failing, Stale, Not reported, Current and a
  muted "Opted out · n/a, not counted" tile, and a legend of every state
  sits under the matrix. A dash in a column of trew's report means the
  repository does not use the standard. Beside trew's reports, an older
  report's column says that its dash may also be a rule it does not state.
- A rule is named by its requirement. A rule with none is named by its
  standard and id, such as "rust-standards BASE-24", when trew wrote every
  report that holds it and it is in its standard's group. The matrix and a
  repository's page then show the title of its other group, such as
  "Secrets and safety", under the name. Any other rule with no requirement,
  such as one in the `local` group, is named by its path.
- A stale written rule says "no result" or "old review" under its chip, on
  the Rules page, on its repository's page and in a group cell's panel. The
  Stale list has one item for each repository and reason, such as "No CI
  result or review is recorded for BASE-24 and PROC-1." or "The recorded
  review of BASE-24 is out of date." A rule that is stale because its report
  is older than the window gives the report's age. A rule with no result and
  a suite with no run come first, as the oldest.
- Filters, the sort and the selected rule live in the address, so a reload
  or a shared link opens the same view.
- The Compliance page's matrix:
  - heads each column with the repository's name, under one header for its
    organisation with a light line over its columns;
  - draws a joined row with the group's title and its members' short
    names, and shows under each cell's chip the repository's own value: the
    pinned version, a budget's use against its limit, a suite's run age, or
    for a written group how many of its rules reach the repository and how
    many are owed. With two repositories or fewer each member's value is
    listed. A member that trew wrote, whose own group is not the row's
    group, is named by its standard and id, such as "rust-standards
    BASE-26", under the title and before its value. A member's own group is
    the group in its `groups` whose last segment is the folder its path sits
    in. trew wrote a member when every column it reaches whose report names
    a program has a `board_version` that starts with "trew ". A member that
    a Board report holds keeps its short name in every row, including a
    member that reaches both a Board column and a trew column. trew's report
    does not say which groups are standards, so in a trew column a member
    whose own group is `local` or a results group is also named by that
    group when it joins another group's row, such as "local docs-tree";
  - opens a panel beside it when a joined row's cell is pressed, listing
    each member that reaches the repository, failing first, with its
    requirement or its name, its state and its value, then the members that do not reach it.
    A suite member shows its title and the sentence the Failing or Stale
    list gives it, and a suite of another repository is left out of the
    members that do not reach it;
  - lists only the rows that reach two or more shown repositories. Rows ›
    All rules, `?rows=all`, lists every row. With two repositories the
    rows that reach one of them are listed beside the Failing list, and a
    failing check whose row the matrix leaves out says so;
  - says, under the matrix, why a column with no readable report reads "no
    report" in each cell, with the code and field of an unreadable report
    and the message of a report older than `rules/report/v3`.
- Add repository lists the config's repositories that are not on the page,
  with each report's age and commit. A column header's menu removes its
  column. Categories hides or shows the measured rules, the suites, the
  written rules and the trial rows, and each hidden one keeps a line in the
  matrix with its row count and Show. Reset shows every repository and
  category. The headline, the tiles and the lists count only the shown
  repositories, in every category. Under `written = "per-group"` the
  fourth tile counts the written rules' cells in the shown repositories in
  place of No report.
- At phone width the controls stack and are 44 px tall, the tiles go to two
  columns without their chips, and the matrix drops its Checker column and
  the members' names and shows one value per cell. On the Rules page and a
  repository's page the cards, the filters and each table's row stack, and
  the selected rule's detail comes first. No page is wider than the window;
  the matrix scrolls inside its card.
- The page keeps the removed repositories and hidden categories in its
  address, as `#/?removed=owner%2Fa,owner%2Fb&hidden=suites,written`, so a
  reload, a bookmark or a link keeps them in every browser. It also keeps
  them in the browser's `localStorage`, under
  `compliance-site.view.<imposed set name>`, as
  `{"v":1,"removed":[...],"hidden":[...]}`, for a visit that opens the page
  with no view in its address; the page then writes the stored view into
  the address. A view in the address wins over the stored one, and the
  page stores it. An address view with a key given twice, an encoding that
  does not decode, an empty name or an unknown category is ignored whole,
  as is a stored value that fails its shape. A removed repository the
  config no longer lists is dropped, and a repository the config adds later
  shows. A view that compliance-site 0.1.0 stored under
  `flightdeck.compliance.view.<imposed set name>` moves to the new key on
  the first visit with no view in the address, unless the new key already
  holds one, and the old key is removed. Reset also removes the old key. A
  browser that refuses storage, such as a private window or a
  Flare share's frame, keeps the choices in the address only, and the page
  says "Not kept: this browser does not let the page store it".
- A page built from a config v2 file opens with its title, what it was built
  from and what it covers, with the repositories left out in a list that
  opens. Under the tiles, four cards count the shown repositories By
  language, By tool or service, By configuration and By repository, whose
  counts are checks. Each count that is not zero links to the matrix
  narrowed to the repositories and rows it stands for, kept in the address
  as `#/?by=language&line=Rust&state=stale`. A bar over the matrix names the
  count, and Show all rows ends it, as does a tile, a Rows choice or a Show
  choice. A count the document does not have is ignored.
- The page follows the system's light or dark appearance.
- Links to the build run and to each report's GitHub Actions run open in
  a new tab. The page itself makes no request for them.
- When the document is missing or does not match the schema, the page draws
  one line: `compliance-site::compliance::<code>: <message>`. The codes are
  `no_document`, `invalid_document` and `source_failed`.

## Building it

- The page's source is `ui/compliance.html` and `ui/src/compliance-site/`.
- `pnpm run build` in `ui/` writes `ui/dist/compliance.html`, which the
  binary embeds. Its words and views come from
  `@crumbkit/compliance-headless` and `@crumbkit/compliance-react`
  ([packages.md](packages.md)).
- `compliance-site build --out` puts the document in the embedded page, in a
  `<script type="application/json" id="compliance-document">` element, with
  every `<` written as `\u003c`.
- When the embedded page has no marker for the document, the command fails
  with `compliance-site::compliance::no_page` after it writes `compliance.json`.
- With `--json`, the printed document's `site` names both files, the page's
  size and the codes of any warnings about the page.

## Size

- Flare, the host that shares one HTML file, takes a file up to 4 MiB.
- When `compliance.html` is over 4 MiB, the command reports the warning
  `compliance-site::compliance::over_flare_cap` in its text output's note and in
  `site.warnings`, and the warning leaves the exit code at 0.
- compliance-site prints at most 1 MiB on standard output. A document too large
  to print, which every document in a page over 4 MiB is in `--json`, fails
  with `compliance-site::output::over_budget` after both files are written, and
  no warning is printed.
  Publish that page as a workflow artifact only.
- The empty page is held under 126.02 kB brotli by the `compliance page`
  budget in `ui/package.json`.
