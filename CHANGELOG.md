# Changelog

## Unreleased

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

[0.1.0]: https://github.com/crumbkit/compliance-site/releases/tag/v0.1.0
