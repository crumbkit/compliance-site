#!/bin/sh
# Fails when tests/fixtures/trew/report.json is not byte for byte trew's
# crates/trew-cli/tests/golden/report.json at the commit that ci.yml pins
# for trew's compliance.yml. CI's `contract` job runs it from a checkout:
#
#   sh scripts/check-trew-report.sh [<base>]
#
# trew's own test compares its file with the report trew writes, and
# tests/trew_report.rs builds the page from the copy, so a pull request that
# moves the pin also shows whether the page reads the report of the new trew.
# <base> is the URL that trew's commits are read below, GitHub's raw files of
# crumbkit/trew unless given; the tests give a file:// URL.
#
# It exits with 1 when the two files differ, and with 2 when ci.yml does not
# pin exactly one commit or the download fails.
set -eu

refuse() {
  echo "check-trew-report: $2" >&2
  exit "$1"
}

base=${1:-https://raw.githubusercontent.com/crumbkit/trew}
root=$(cd "$(dirname "$0")/.." && pwd)
copy=tests/fixtures/trew/report.json
workflow=.github/workflows/ci.yml

# Each commit that a `uses:` line of ci.yml pins for compliance.yml, one a
# line and each once, since the `compliance` and `standards` jobs both call
# it. It handles a `uses:` written on one line without quotes, as ci.yml
# writes it, and finds no commit in any other form, which is refused below.
commits=$(sed -n \
  's|^ *uses: crumbkit/trew/\.github/workflows/compliance\.yml@\([0-9a-f]\{40\}\)\( .*\)\{0,1\}$|\1|p' \
  "$root/$workflow" | sort -u)
case $commits in
  "") refuse 2 "$workflow pins no commit of crumbkit/trew's compliance.yml" ;;
  *[!0-9a-f]*) refuse 2 "$workflow calls crumbkit/trew's compliance.yml at more than one commit; pin one commit" ;;
esac

url=$base/$commits/crates/trew-cli/tests/golden/report.json
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl --proto '=https,file' --tlsv1.2 --retry 3 --max-time 60 -sSfL -o "$work/report.json" "$url" ||
  refuse 2 "cannot download $url; run the job again"
cmp -s "$root/$copy" "$work/report.json" ||
  refuse 1 "$copy differs from $url; copy trew's file over it and run the tests"
echo "$copy is trew's file at $commits"
