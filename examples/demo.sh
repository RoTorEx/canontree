#!/bin/sh
# CanonTree in 30 seconds.
#
# Copies examples/vet-clinic (a made-up vet clinic website) into a throwaway
# Git repository, then plays the two mistakes a coding agent makes most often
# and shows how `canontree check` catches each one with an exact file:line:
#
#   1. code changed, owning business contract left stale   (rule 10, --diff)
#   2. a new state nobody can reach and nobody can leave   (rules 5 and 6)
#
# The files the "agent" adds live in examples/demo-fixtures.
#
# Usage:
#   sh examples/demo.sh              # run the walkthrough
#   DEMO_PAUSE=2 sh examples/demo.sh # pause 2 s between steps (screen recording)
#   DEMO_KEEP=1 sh examples/demo.sh  # keep the sandbox and print how to open the map
#   CANONTREE="npx -y canontree" sh examples/demo.sh
#
# Nothing outside the temporary sandbox is modified.
set -eu

CANONTREE="${CANONTREE:-canontree}"
PAUSE="${DEMO_PAUSE:-0}"
KEEP="${DEMO_KEEP:-0}"
SOURCE="$(cd "$(dirname "$0")/vet-clinic" && pwd)"
FIXTURES="$(cd "$(dirname "$0")/demo-fixtures" && pwd)"
SANDBOX="$(mktemp -d "${TMPDIR:-/tmp}/canontree-demo.XXXXXX")"
ACCOUNT="business/account/sign-in.md"
PETS="business/pets/pets.md"

cleanup() {
  if [ "$KEEP" = "1" ]; then
    printf '\nSandbox kept. Open the live map with:\n  %s serve --root %s --open\n' "$CANONTREE" "$SANDBOX"
  else
    rm -rf "$SANDBOX"
  fi
}
trap cleanup EXIT

say() { printf '\n\033[1;36m# %s\033[0m\n' "$1"; }
pause() { [ "$PAUSE" = "0" ] || sleep "$PAUSE"; }
# Print the command, run it, and report (rather than abort on) its exit code.
run() {
  printf '\033[1m$ %s\033[0m\n' "$*"
  set +e
  "$@"
  code=$?
  set -e
  if [ "$code" -eq 0 ]; then
    printf '\033[32m  exit 0\033[0m\n'
  else
    printf '\033[31m  exit %s\033[0m\n' "$code"
  fi
  pause
}
edit() { sed "$1" "$2" > "$2.tmp" && mv "$2.tmp" "$2"; }

cp -R "$SOURCE/." "$SANDBOX/"
cd "$SANDBOX"
git init -q
git add -A
git -c user.name=demo -c user.email=demo@example.invalid commit -q -m "baseline"

say "1. A healthy product map: 6 states, every one reachable, every screen claimed"
# shellcheck disable=SC2086
run $CANONTREE check

say "2. An agent makes sign-in codes last 30 minutes in code and forgets the business rule"
printf '\033[1m$ sed -i s/TTL_MINUTES = 10/TTL_MINUTES = 30/ src/account.ts\033[0m\n'
edit 's/TTL_MINUTES = 10/TTL_MINUTES = 30/' src/account.ts
# shellcheck disable=SC2086
run $CANONTREE check --diff

say "3. Update the owning contract in the same change and the gate opens"
printf '\033[1m$ sed -i "s/after 10 minutes/after 30 minutes/" %s\033[0m\n' "$ACCOUNT"
edit 's/after 10 minutes/after 30 minutes/' "$ACCOUNT"
# shellcheck disable=SC2086
run $CANONTREE check --diff

say "4. The agent adds a Vaccines screen and state but wires them to nothing"
printf '\033[1m$ cp ../demo-fixtures/pets-vaccines.html screens/\033[0m\n'
cp "$FIXTURES/pets-vaccines.html" screens/
printf '\033[1m$ cat ../demo-fixtures/vaccines-state.md >> %s\033[0m\n' "$PETS"
cat "$FIXTURES/vaccines-state.md" >> "$PETS"
# shellcheck disable=SC2086
run $CANONTREE check

say "5. Wire it into the flow: your pets -> vaccines -> back"
printf '\033[1m$ git apply ../demo-fixtures/wire-vaccines.patch\033[0m\n'
git apply "$FIXTURES/wire-vaccines.patch"
# shellcheck disable=SC2086
run $CANONTREE check --diff

say "Done. The same graph is served to agents (canontree mcp) and to you (canontree serve)."
