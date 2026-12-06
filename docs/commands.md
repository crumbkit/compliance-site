# Commands of `compliance-site`

This reference is generated from the help of `compliance-site`. Edit the help in the tool's code, and not this file.

## `compliance-site`

Build a compliance page from the rules reports of many repositories

### Commands

- [`compliance-site build`](#compliance-site-build): Join each repository's rules report into one compliance document
- [`compliance-site fetch`](#compliance-site-fetch): Download each repository's newest rules report
- [`compliance-site commands`](#compliance-site-commands): Explore compliance-site's commands
- [`compliance-site completion`](#compliance-site-completion): Set up compliance-site's completion in a shell
- [`compliance-site schemas`](#compliance-site-schemas): Explore the JSON documents that compliance-site prints
- [`compliance-site self`](#compliance-site-self): Review compliance-site itself

### Arguments

- `--json`: Print the result as a JSON document. The default prints text. Works after every subcommand.
- `--fields <FIELD>`: Print only these comma-separated fields, in this order. The default prints the compact columns. Takes more than one value. Works after every subcommand.
- `--long`: Add the long columns after the compact ones. The default prints only the compact columns. Works after every subcommand.
- `--full`: With --json, print every field of every row. The default prints only the fields of the columns. Works after every subcommand.
- `--no-input`: Fail instead of asking a question. Works after every subcommand.

## `compliance-site build`

Join each repository's rules report into one compliance document

### Arguments

- `--config <FILE>`: The config: a file, or board:\<path\>.

  The flightdeck/compliance-config/v1 file, or board:\<path\> for a record in the board that COMPLIANCE\_SITE\_BOARD names, or the personal board. Required.
- `--reports <DIR>`: The directory of the reports, one at \<owner\>/\<repo\>.json each. Required.
- `--out <DIR>`: Also write \<DIR\>/compliance.json and \<DIR\>/compliance.html, the page that draws it with no server
- `--build-run <LABEL>`: The label of the run that builds the pages
- `--build-url <URL>`: The address of that run
- `--rules-commit <SHA>`: The imposed set's current commit
- `--rules-branch <NAME>`: The imposed set's branch, such as main
- `--built-at <TIME>`: The build's time, such as 2026-11-25T06:00:00Z; now when left out

### Examples

Print one line per repository with its report's time and its failing, stale and drift counts.

```sh
compliance-site build --config compliance.toml --reports reports --built-at 2026-12-03T06:00:00Z
```

Write site/compliance.json and site/compliance.html, the page that draws it, and print one line per repository.

```sh
compliance-site build --config compliance.toml --reports reports --out site --built-at 2026-12-03T06:00:00Z
```

Effects: additive, idempotent, closed-world.

## `compliance-site fetch`

Download each repository's newest rules report

### Arguments

- `--config <FILE>`: The flightdeck/compliance-config/v1 file, whose sources say where each report comes from, or board:\<path\> for a record in the board that COMPLIANCE\_SITE\_BOARD names, or the personal board. Required.
- `--reports <DIR>`: The directory to write each report into, at \<owner\>/\<repo\>.json, with its record at \<owner\>/\<repo\>.fetch.json. Required.

### Examples

Write each repository's newest report from GitHub and the record of its runs, and print one line per repository, failed ones first.

```sh
compliance-site fetch --config compliance.toml --reports reports
```

Read the config from the board's record, and write each report, a board source's from board rules report.

```sh
compliance-site fetch --config board:/projects/compliance/compliance.toml --reports reports
```

### Columns

- `repository`: The repository, `owner/repo`.
- `state`: `fetched`, `no_report`, `copied`, `reported` or `failed`.
- `newest_run`: The number of the newest finished run on the branch; null when the workflow has none or the fetch failed.
- `report_run`: The number of the run the written report came from; null when none holds the artifact.
- `commits_since`: Commits on the branch since the report's commit; null when not counted.
- `code`: Why the repository failed, or why its commits since are null.

### Columns that `--long` adds

- `message`: What gh or the file system said, for people; null when nothing failed.

Effects: additive, idempotent, open-world.

## `compliance-site commands`

Explore compliance-site's commands

### Commands

- [`compliance-site commands list`](#compliance-site-commands-list): List a branch of compliance-site's commands with their arguments, examples and columns

## `compliance-site commands list`

List a branch of compliance-site's commands with their arguments, examples and columns

### Arguments

- `<PATH>`: The names of the commands below the root that lead to the branch, such as `books list`. Takes more than one value.
- `--limit <N>`: Print at most this many rows. Default: `25`.
- `--all`: Print every row

### Examples

List every command.

```sh
compliance-site commands list
```

Print commands list with its arguments, examples and columns as JSON.

```sh
compliance-site commands list commands list --json --full
```

### Columns

- `path`: The command line that runs the command, such as `shelf books list`.
- `about`: The command's one-line description, or its full description when it has no one-line description.

Effects: read-only, closed-world.

## `compliance-site completion`

Set up compliance-site's completion in a shell

### Commands

- [`compliance-site completion install`](#compliance-site-completion-install): Install compliance-site's completion where the shell loads it
- [`compliance-site completion check`](#compliance-site-completion-check): Check that compliance-site's installed completion file matches this compliance-site
- [`compliance-site completion print`](#compliance-site-completion-print): Print compliance-site's completion registration script for a shell

## `compliance-site completion install`

Install compliance-site's completion where the shell loads it

### Arguments

- `--shell <SHELL>`: Install for this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.
- `--force`: Replace a file or a link that install did not write; a link's target stays as it is

### Examples

Install compliance-site's completion for fish.

```sh
compliance-site completion install --shell fish
```

Install it for zsh, replacing a file or a link that install did not write.

```sh
compliance-site completion install --shell zsh --force
```

### Columns

- `state`: What install did: failed, skipped, written or unchanged.
- `shell`: The shell: bash, elvish, fish, powershell or zsh.
- `path`: The completion file that install wrote or left. When the file is a link to a file that install wrote, the path of that file.
- `reason`: Why install skipped or failed, or what it replaced under --force, such as `linked to /path/to/target.fish`, or null.

Effects: additive, idempotent, closed-world.

## `compliance-site completion check`

Check that compliance-site's installed completion file matches this compliance-site

### Arguments

- `--shell <SHELL>`: Check the file of this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.

### Examples

Report zsh's completion file when it is missing or differs.

```sh
compliance-site completion check --shell zsh
```

### Columns

- `state`: Whether the file holds the script that install writes: missing, differs, unreadable, linked or current.
- `shell`: The shell: bash, elvish, fish, powershell or zsh.
- `path`: The completion file that was checked. When the file is a link to a file that install wrote, the path of that file.
- `reason`: Why the file differs, cannot be read or is linked, such as `linked to /path/to/target.fish`, or null.

Effects: read-only, closed-world.

## `compliance-site completion print`

Print compliance-site's completion registration script for a shell

### Arguments

- `--shell <SHELL>`: Print the script of this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.

### Examples

Print the registration script for fish.

```sh
compliance-site completion print --shell fish
```

Effects: read-only, closed-world.

## `compliance-site schemas`

Explore the JSON documents that compliance-site prints

### Commands

- [`compliance-site schemas list`](#compliance-site-schemas-list): List the JSON documents that compliance-site prints, with a description of each
- [`compliance-site schemas show`](#compliance-site-schemas-show): Print the JSON Schema of each document

## `compliance-site schemas list`

List the JSON documents that compliance-site prints, with a description of each

### Arguments

- `--limit <N>`: Print at most this many rows. Default: `25`.
- `--all`: Print every row

### Examples

List every document that compliance-site prints.

```sh
compliance-site schemas list
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`, which `schemas show` takes.
- `kind`: output when a command prints the document with its schema id, unwrapped when a command prints it without the envelope that holds its schema id, and file when it is a file format that users write and no command prints.
- `form`: stream when a command prints the document as a stream, one document on each line as each row arrives, and document when a command prints it once or it is a file format.
- `description`: What the document holds, in one line.

### Columns that `--long` adds

- `commands`: The command lines that print the document. It is empty for the failure document, which every command prints when it fails with --json, and for a file format.

Effects: read-only, closed-world.

## `compliance-site schemas show`

Print the JSON Schema of each document

### Arguments

- `<ID>`: The ids of the documents that `schemas list` lists, separated by spaces. Required. Takes more than one value.

### Examples

Print the JSON Schema of the record of a board source's fetch.

```sh
compliance-site schemas show flightdeck/compliance-board-fetch/v1
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`.
- `schema`: The document's 2020-12 JSON Schema.

Effects: read-only, closed-world.

## `compliance-site self`

Review compliance-site itself

### Commands

- [`compliance-site self environment`](#compliance-site-self-environment): Explore the environment variables that compliance-site reads

## `compliance-site self environment`

Explore the environment variables that compliance-site reads

### Commands

- [`compliance-site self environment list`](#compliance-site-self-environment-list): List the variables that compliance-site and crumbkit read, with their rules and values

## `compliance-site self environment list`

List the variables that compliance-site and crumbkit read, with their rules and values

### Examples

List the variables the tool declares and their values.

```sh
compliance-site self environment list
```

Print each variable as JSON, where a withheld value has no text.

```sh
compliance-site self environment list --json
```

### Columns

- `name`: The variable's name.
- `type`: The type of the variable's value, such as port or integer 1..=100.
- `unset`: What happens when the variable has no value, in local mode and, when it differs, in production.
- `source`: Where the variable's value comes from, with the kind of its bind.
- `value`: The variable's value in this shell, or its default; a withheld value prints as eight dots and has no text in JSON.
- `owner`: The library that reads the variable in every tool, such as `crumbkit`; empty, and left out of `--json`, for a variable that the tool's own declaration holds.

### Columns that `--long` adds

- `show`: Whether the value may be shown or is withheld.
- `bind`: The variable's bind, such as a 1Password reference, when it has one.
- `cache`: `never` when the bind keeps the value out of any cache of resolved values; empty, and left out of `--json`, when a cache may keep it.
- `purpose`: The sentence that says what the variable is for.
- `effect`: The sentence that says what the application does when the variable is unset; empty, and left out of `--json`, when the spec states none.
- `values`: Each value of a named enumeration with its description; empty, and left out of `--json`, for any other type.
- `check`: The sentence that states the check the application's own code makes of the value, which starmap never runs; empty, and left out of `--json`, when the spec states none.
- `group`: The name of the group of variables that are set together or not at all, which the variable belongs to; empty, and left out of `--json`, when it belongs to none.
- `state`: Where the value comes from: `set` when this shell sets the variable, `default` when it leaves the variable unset and the default applies, `unset` when the variable has no value, and `invalid` when this shell sets a value that does not fit the type. The same state as `value.state`, at the top level.

Effects: read-only, closed-world.
