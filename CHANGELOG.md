# Changelog

## Unreleased

- compliance-site starts as the compliance site builder split out of
  flightdeck 0.6.0 at commit `eedbeb9`. `flightdeck compliance fetch` and
  `flightdeck compliance build` are now `compliance-site fetch` and
  `compliance-site build`, with the same options, documents, failure codes
  and page.
- The variables that name the Board are now `COMPLIANCE_SITE_BOARD_PROGRAM`
  and `COMPLIANCE_SITE_BOARD`, in place of flightdeck's
  `FLIGHTDECK_BOARD_PROGRAM` and `FLIGHTDECK_BOARD`.
- Under Rows › Shared rules, the matrix draws every group the config names in
  `[matrix] one_row`, even one that reaches a single shown repository, so a
  standard that only one repository adopts shows by default. Such a row is
  no longer listed under "Reach only one of them", and the caption's count
  of rows that reach two or more leaves it out.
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
