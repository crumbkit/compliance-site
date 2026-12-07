#!/bin/sh
# Installs a pinned Board under target/test-tools/bin, where the tests find
# it. Board is pinned for the contract test in tests/compliance.rs, which
# compares the copy of Board's rules/report/v3 schema in tests/fixtures/board/
# with the one this Board installs. The pin is the commit of a Board release
# tag. When it moves, rewrite the copy and the fixture reports with
# tests/fixtures/board/make-reports.sh, and check scripts/install-gitleaks.sh
# against the tag's bin/install-gitleaks. Board builds for macOS and Linux, so
# Windows skips it, and the contract test runs on Unix alone.
set -eu

# The commit of crumbkit/board's tag v0.1.12.
BOARD_REV=dd1a2401c50e985ccf9ce45bd78dd3081849257c

cd "$(dirname "$0")/.."
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) ;;
  *)
    cargo install --locked \
      --git https://github.com/crumbkit/board \
      --rev "$BOARD_REV" \
      --root target/test-tools \
      board-cli
    ;;
esac
