#!/bin/sh
# Installs a pinned Board under target/test-tools/bin, where the tests find
# it. Board is pinned for the contract test in tests/compliance.rs, which
# compares the copy of Board's rules/report/v3 schema in tests/fixtures/board/
# with the one this Board installs. tests/fixtures/board/make-reports.sh wrote
# that copy and the fixture reports with this Board. It runs `board rules
# report`, which crumbkit/board#526 removed after the tag v0.1.12, so it does
# not run with a later Board. When the pin moves, check
# scripts/install-gitleaks.sh against that commit's bin/install-gitleaks. Board
# builds for macOS and Linux, so Windows skips it, and the contract test runs
# on Unix alone.
set -eu

# The commit of crumbkit/board's tag v0.1.12.
BOARD_REV=dd1a2401c50e985ccf9ce45bd78dd3081849257c

cd "$(dirname "$0")/.."
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) ;;
  *)
    # Board's commit holds a copy of the starlark crate whose warnings cargo
    # shows as Board's own. CI denies warnings, so this build alone allows
    # them.
    CARGO_BUILD_WARNINGS=warn cargo install --locked \
      --git https://github.com/crumbkit/board \
      --rev "$BOARD_REV" \
      --root target/test-tools \
      board-cli
    ;;
esac
