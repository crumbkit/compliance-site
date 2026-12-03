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
