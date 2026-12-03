# compliance-site

compliance-site builds a compliance page from the rules reports of many
repositories. Each repository's CI publishes a Board `rules report`, and
compliance-site joins those reports into one document,
`compliance.json`, and one self-contained page, `compliance.html`, that
shows each rule and check per repository as current, stale or failing.
The page loads no other file, so it can be shared as one HTML file or kept
as a workflow artifact.

## Commands

- `compliance-site fetch --config <FILE> --reports <DIR>` downloads each
  repository's newest rules report, from a GitHub Actions artifact through
  `gh`, from a path, or from a board through `board rules report`.
- `compliance-site build --config <FILE> --reports <DIR> --out <SITE>`
  writes `<SITE>/compliance.json` and `<SITE>/compliance.html`.

`--config` takes a `flightdeck/compliance-config/v1` TOML file, or
`board:<path>` for a record in a board. Run `compliance-site commands list`
for every command and option, and `compliance-site schemas list` for every
document it prints and reads. [docs/compliance.md](docs/compliance.md)
describes the fetch, the build and the page in full.

## Install

Build it from source with Rust 1.99 or later:

```sh
cargo install --locked --git https://github.com/crumbkit/compliance-site
```

The release workflow builds archives for macOS, Linux and Windows. The
first release, v0.1.0, has not been tagged yet.

## Packages

The page's state and its React hooks are two npm packages,
`@crumbkit/flightdeck-headless` and `@crumbkit/flightdeck-react`, so another
front end can render the same pages. [docs/packages.md](docs/packages.md)
says how to use them. They are not published yet.

## Names kept from flightdeck

The document ids (`flightdeck/compliance/v1` and the other
`flightdeck/compliance-*` ids), the failure codes
(`flightdeck::compliance::*`), the two package names and the browser
storage key (`flightdeck.compliance.view.<set>`) keep the names they had in
flightdeck. A later release renames them to compliance-site's own names in
one change, and the page then reads a view stored under the old key once.

## History

This repository was split out of
[crumbkit/flightdeck](https://github.com/crumbkit/flightdeck) at commit
`eedbeb9ffa67d8111e92e7024a1c41ea648064cb` with `git filter-repo`, so the
history of every file that came across is kept. The pull requests and
issues that built the compliance site, crumbkit/flightdeck#63 to #93, stay
in flightdeck.

## Development

Run the Rust tests with `cargo nextest run`. The contract test in
`tests/compliance.rs` needs the pinned Board: run
`scripts/install-test-tools.sh` once, then
`cargo nextest run --ignore-default-filter`. The page lives in `ui/`; see
[AGENTS.md](AGENTS.md) for the steps to run there before a push.

## License

MIT OR Apache-2.0, at your option.
