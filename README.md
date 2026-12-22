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
  `gh` or from a path.
- `compliance-site build --config <FILE> --reports <DIR> --out <SITE>`
  writes `<SITE>/compliance.json` and `<SITE>/compliance.html`.

`--config` takes a `compliance-site/config/v2` TOML file, which gives the
page its roll-ups, a `compliance-site/config/v1` one, or `board:<path>` for a record in a board. Run `compliance-site commands list`
for every command and option, and `compliance-site schemas list` for every
document it prints and reads. [docs/compliance.md](docs/compliance.md)
describes the fetch, the build and the page in full.

## Install

Build it from source with Rust 1.99 or later:

```sh
cargo install --locked --git https://github.com/crumbkit/compliance-site
```

Each [release](https://github.com/crumbkit/compliance-site/releases) has
a binary archive for macOS on Apple silicon, for Linux on Arm and on
x86-64, and for Windows on x86-64, with a `SHA256SUMS` file.

## Packages

The page's state and its React hooks are two npm packages,
`@crumbkit/compliance-headless` and `@crumbkit/compliance-react`, so another
front end can render the same pages. [docs/packages.md](docs/packages.md)
says how to use them. They are not published yet.

## Upgrading from 0.1.0

The release after 0.1.0 renames the document ids, the failure codes, the
two packages and the page's storage key from flightdeck's names to
compliance-site's own. [CHANGELOG.md](CHANGELOG.md) maps each old name to
its new one. A config must name `compliance-site/config/v1`, and a
fetched directory needs a new `compliance-site fetch`.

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
