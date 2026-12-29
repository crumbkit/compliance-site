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
  `gh` or from a path, and asks GitHub for the newest version of each
  pinned standard whose source the config names.
- `compliance-site build --config <FILE> --reports <DIR> --out <SITE>`
  writes `<SITE>/compliance.json` and `<SITE>/compliance.html`.

`--config` takes a `compliance-site/config/v3` TOML file, which can name
rows of the matrix, lists the sources of pinned standards and gives the page
its roll-ups, a `compliance-site/config/v2` one with the roll-ups alone, a
`compliance-site/config/v1` one, or `board:<path>` for a record in a board.
Run `compliance-site commands list --all` for every command,
`compliance-site commands list --all --json --full` for every command and
option, and `compliance-site schemas list` for every document it prints and
reads. [docs/compliance.md](docs/compliance.md) describes the fetch, the
build and the page in full.

## Usage log

Each run of `compliance-site` appends one line to `usage.jsonl` in
compliance-site's folder of the state directory:
`$XDG_STATE_HOME/compliance-site/usage.jsonl` when `XDG_STATE_HOME` is set
to an absolute path, `~/.local/state/compliance-site/usage.jsonl`
otherwise, and `%LOCALAPPDATA%\compliance-site\usage.jsonl` on Windows. A
line holds the command, the names of the flags it was given, the exit and
failure codes, how long the run took, how many bytes it printed, the
program that ran compliance-site, such as a coding agent,
compliance-site's version, trace ids, and keyed hashes of the session and
of the whole argument list. It never holds an argument's value, a path, a
URL, an error message or a variable's value, so the GitHub token that `gh`
reads never reaches it. The folder and its files are readable only by
your account, and nothing uploads them. Past 10 MB, the next run keeps
the newest 5 MB.

`compliance-site self usage`, `self figures list`, `self runs list` and
`self runs export` read the log back.

`COMPLIANCE_SITE_USAGE_LOG=off` turns the log off. Any other non-empty
value turns it off too, except `1`, `on`, `true` and `yes`, which leave it
on in any letter case, such as `ON` or `Yes`. An empty or unset variable
leaves it on. With the log off, compliance-site writes no line and creates
no folder. `CRUMBKIT_USAGE_LOG`, which older releases of other tools
read, no longer turns the log off.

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
