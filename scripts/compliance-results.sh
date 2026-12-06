#!/bin/sh
# Turns the result of CI's `lane` job into compliance-site's results file,
# a trew/results/v1 document on standard output. CI's `results` job runs it
# with the job's result, as GitHub Actions reports it in `needs`:
#
#   sh scripts/compliance-results.sh lane=success
#
# The `lane` job's Clippy and tests check the crumbkit rules in
# `lane_rules`, so each of those takes the job's result: `success` is
# `pass`, `failure` is `fail`, and `cancelled` and `skipped` are `not_run`
# with the code `trew::lanes::<result>`, as trew's own script maps them.
# KIT-1 and KIT-3 are judged by a review in standards.toml instead. The
# script refuses an unknown lane, an unknown result, and a lane that is
# missing or given twice: it exits with 2, says why on standard error and
# prints nothing on standard output.
# Every string it prints is fixed, so it needs no JSON escaping.
set -eu

# The lanes whose result the script takes.
lanes="lane"

# The crumbkit rules that the `lane` job's Clippy and tests check, in the
# order printed.
lane_rules="KIT-2 KIT-4 KIT-5 KIT-6 KIT-7 KIT-PROC-1"

# A result_<lane> inherited from the environment would count as a repeat of
# that lane or stand in for a lane the arguments leave out, so only the
# arguments set them.
for lane in $lanes; do
  unset "result_$lane"
done

refuse() {
  echo "compliance-results: $1" >&2
  exit 2
}

# Stores each lane's result in the variable result_<lane>.
for argument in "$@"; do
  case "$argument" in
    *=*) ;;
    *) refuse "the argument '$argument' is not <lane>=<result>" ;;
  esac
  lane="${argument%%=*}"
  result="${argument#*=}"
  known=no
  for name in $lanes; do
    if [ "$lane" = "$name" ]; then
      known=yes
    fi
  done
  if [ "$known" = no ]; then
    refuse "the lane '$lane' has no rules; the lanes are: $lanes"
  fi
  if eval "[ -n \"\${result_$lane+set}\" ]"; then
    refuse "the lane '$lane' is given twice"
  fi
  case "$result" in
    success | failure | cancelled | skipped) ;;
    *) refuse "the lane '$lane' has the result '$result'; a result is success, failure, cancelled or skipped" ;;
  esac
  eval "result_$lane=\$result"
done

for lane in $lanes; do
  if eval "[ -z \"\${result_$lane+set}\" ]"; then
    refuse "the lane '$lane' has no result; give $lane=<result>"
  fi
done

# Prints the entry of the rule `$1` that the job `$2` judged with `$3`.
entry() {
  case "$3" in
    success) echo "{\"id\": \"$1\", \"result\": \"pass\"}" ;;
    failure) echo "{\"id\": \"$1\", \"result\": \"fail\", \"output\": \"the $2 job failed; its log in this workflow run says why\"}" ;;
    *) echo "{\"id\": \"$1\", \"result\": \"not_run\", \"code\": \"trew::lanes::$3\", \"message\": \"The $2 job was $3, so this run did not judge the rule.\"}" ;;
  esac
}

entries=""
for rule in $lane_rules; do
  entries="$entries${entries:+,
}    $(entry "crumbkit/$rule" lane "$result_lane")"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
