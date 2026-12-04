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
- A joined row names a member from another standard by its standard and
  id, such as "rust-standards BASE-26", under the row's title and before
  its value, so two standards' rules with one id no longer read alike.
- A failing written rule with no finding reads "The report marks this
  written rule as failing and records no measure for it." in place of a
  sentence about 0 units and a limit of 0.
- The Stale list calls a stale report's rules "written rules" when every one
  is written, and "rules" when it holds measured and written rules, in place
  of always "measured rules".
