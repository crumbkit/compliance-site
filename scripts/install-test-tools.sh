#!/bin/sh
# Installs a pinned Board under target/test-tools/bin, where the tests find
# it. Board is pinned for the contract test in tests/compliance.rs, which
# compares the copy of Board's rules/report/v3 schema in tests/fixtures/board/
# with the one this Board installs. The commit is one on Board's main that
# prints rules/report/v3 (crumbkit/board#468), until the tag v0.1.10 names the
# first release that prints it. compliance-site also reads the
# rules/report/v2 that Board 0.1.9 and earlier print, so the v2 fixtures
# under tests/fixtures/compliance/reports-v2 and the v2 schema copy stay as
# Board 0.1.7 printed them. When the pin moves to the tag, refresh
# tests/fixtures/board/rules-report-v3.schema.json from it, rewrite the
# fixtures with tests/fixtures/board/make-reports.sh, delete or refresh
# rules-report-v3-lacking.schema.json and its tests, and check
# scripts/install-gitleaks.sh against the tag's bin/install-gitleaks. Board
# builds for macOS and Linux, so Windows skips it, and the contract test runs
# on Unix alone.
set -eu

# A commit on crumbkit/board's main that prints rules/report/v3.
BOARD_REV=d6464fd67d593b2d0efb38b675e849fb9483a6b6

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
