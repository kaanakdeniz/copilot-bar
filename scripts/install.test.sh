#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0
PASSED=0
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

STUB_DIR="$WORK/gh-bin"
mkdir -p "$STUB_DIR"
cat > "$STUB_DIR/gh" <<'STUB'
#!/bin/sh
echo "$*" >> "$GH_CALLS"
case "$1 $2" in
  "auth status")
    case "$*" in
      # GH_OLD: a gh from before `auth status --json`, which rejects the flag.
      *--json*)
        [ -n "${GH_OLD:-}" ] && { echo "unknown flag: --json" >&2; exit 1; }
        [ -n "$GH_ACCOUNTS" ] && printf '%s\n' "$GH_ACCOUNTS"; exit 0 ;;
      # Checks only the active account; GH_ACTIVE_STATUS=1 also stands for a gh without --active.
      *--active*) exit "${GH_ACTIVE_STATUS:-0}" ;;
    esac
    exit "${GH_AUTH_STATUS:-0}" ;;
  "auth switch") exit "${GH_SWITCH_STATUS:-0}" ;;
  "auth token") echo "gho_secret"; exit 0 ;;
  "attestation verify") exit "${GH_ATTESTATION_STATUS:-0}" ;;
  "release download")
    while [ $# -gt 0 ]; do
      [ "$1" = --dir ] && dir=$2
      shift
    done
    cp "$GH_ARCHIVE" "$dir/CopilotBar.app.tar.gz"
    ;;
esac
STUB
chmod +x "$STUB_DIR/gh"

INSTALLER="$WORK/install.sh"
sed "s|^TRUSTED_GH_DIRS=.*|TRUSTED_GH_DIRS=\"\$TEST_GH_DIRS\"|" "$ROOT/install.sh" > "$INSTALLER"
grep -q '^TRUSTED_GH_DIRS="\$TEST_GH_DIRS"$' "$INSTALLER" || { echo "could not point the installer at the stub gh"; exit 1; }
sed -i '' "s|^TTY=.*|TTY=\"\$TEST_TTY\"|" "$INSTALLER"
grep -q '^TTY="\$TEST_TTY"$' "$INSTALLER" || { echo "could not point the installer at the test terminal"; exit 1; }

TAB=$(printf '\t')
# One account per line: login, state, active (as `gh auth status --json hosts --jq ...` prints them).
account() { printf '%s\n' "$1$TAB$2$TAB$3"; }

archive_with() {
  local name="$1" src
  src=$(mktemp -d "$WORK/src.XXXXXX")
  mkdir -p "$src/$name/Contents/MacOS"
  echo new > "$src/$name/Contents/MacOS/copilot-bar"
  tar -czf "$src.tar.gz" -C "$src" "$name"
  echo "$src.tar.gz"
}
GOOD_ARCHIVE=$(archive_with CopilotBar.app)
WRONG_ARCHIVE=$(archive_with Other.app)

pass() { echo "ok   - $1"; PASSED=$((PASSED + 1)); }
fail() { echo "FAIL - $1"; shift; for line in "$@"; do echo "       $line"; done; FAILED=$((FAILED + 1)); }

setup() {
  DEST=$(mktemp -d "$WORK/dest.XXXXXX")
  TEST_HOME=$(mktemp -d "$WORK/home.XXXXXX")
  TEST_TTY="$TEST_HOME/tty"
  GH_ACCOUNTS=$(account octo success true)
  export GH_CALLS="$WORK/calls.$RANDOM"
  : > "$GH_CALLS"
  mkdir -p "$DEST/CopilotBar.app/Contents/MacOS"
  echo old > "$DEST/CopilotBar.app/Contents/MacOS/copilot-bar"
}

# The test terminal: what the user types, one answer per line. No file means no terminal.
answers() { printf '%s\n' "$@" > "$TEST_TTY"; }
copilot_cli_login() {
  mkdir -p "$TEST_HOME/.copilot"
  printf '// Copilot CLI settings\n{"lastLoggedInUser":{"host":"https://github.com","login":"%s"}}\n' "$1" > "$TEST_HOME/.copilot/config.json"
}

run() {
  OUT=$(env TEST_GH_DIRS="${TEST_GH_DIRS:-$STUB_DIR}" GH_ARCHIVE="${GH_ARCHIVE:-$GOOD_ARCHIVE}" \
    GH_ACCOUNTS="$GH_ACCOUNTS" TEST_TTY="$TEST_TTY" HOME="$TEST_HOME" \
    COPILOTBAR_INSTALL_DIR="$DEST" COPILOTBAR_NO_OPEN=1 "$@" sh "$INSTALLER" 2>&1)
  STATUS=$?
}

installed() { cat "$DEST/CopilotBar.app/Contents/MacOS/copilot-bar" 2>/dev/null; }

test_installs_a_verified_release() {
  local name="installs the verified release over the old app"
  setup; run
  if [[ $STATUS -eq 0 && "$(installed)" == new && "$OUT" == *"Installed $DEST/CopilotBar.app"* ]] &&
     grep -qx "attestation verify .*/CopilotBar.app.tar.gz --repo kaanakdeniz/copilot-bar --signer-workflow kaanakdeniz/copilot-bar/.github/workflows/release.yml --hostname github.com" "$GH_CALLS" &&
     grep -qx "release download --repo github.com/kaanakdeniz/copilot-bar --pattern CopilotBar.app.tar.gz --dir .*" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_failed_attestation_keeps_the_old_app() {
  local name="a failed provenance check installs nothing"
  setup; run GH_ATTESTATION_STATUS=1
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"failed its provenance check. Nothing was installed."* ]]; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT"
  fi
}

test_archive_without_the_app_keeps_the_old_app() {
  local name="an archive without CopilotBar.app installs nothing"
  setup; GH_ARCHIVE="$WRONG_ARCHIVE" run
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"The archive has no CopilotBar.app."* ]]; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT"
  fi
}

test_signed_out_gh_stops_before_downloading() {
  local name="a signed-out gh stops before any download"
  setup; GH_ACCOUNTS=""; run GH_AUTH_STATUS=1
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"Sign in to the GitHub CLI first: gh auth login"* ]] &&
     ! grep -q "release download" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_gh_outside_the_trusted_dirs_is_not_used() {
  local name="gh outside the trusted folders is not used"
  setup; TEST_GH_DIRS="$WORK/empty" PATH="$STUB_DIR:$PATH" run
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"brew install gh"* && ! -s "$GH_CALLS" ]]; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT"
  fi
}

switched_to() { grep -qx "auth switch --hostname github.com --user $1" "$GH_CALLS"; }
switched() { grep -q "^auth switch" "$GH_CALLS"; }

test_one_working_account_asks_nothing() {
  local name="one working account installs with no prompt"
  setup; copilot_cli_login octo; answers 2; run
  if [[ $STATUS -eq 0 && "$(installed)" == new && "$OUT" != *"Switch"* ]] && ! switched; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_another_broken_account_does_not_block() {
  local name="a broken account that isn't active doesn't stop the install"
  setup
  GH_ACCOUNTS="$(account octo success true; account old-work error false)"
  run GH_AUTH_STATUS=1
  if [[ $STATUS -eq 0 && "$(installed)" == new && "$OUT" != *"Switch"* ]] && ! switched; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_broken_active_account_switches_to_the_choice() {
  local name="a broken active account lists the working ones and switches to the choice"
  setup
  GH_ACCOUNTS="$(account old-work error true; account octo success false; account hubot success false)"
  answers 2; run GH_AUTH_STATUS=1
  if [[ $STATUS -eq 0 && "$(installed)" == new && "$OUT" == *"1) octo"* && "$OUT" == *"2) hubot"* && "$OUT" != *") old-work"* ]] &&
     switched_to hubot; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_copilot_cli_account_is_the_default() {
  local name="an active account that isn't the Copilot CLI's offers the Copilot CLI's as the default"
  setup; copilot_cli_login hubot
  GH_ACCOUNTS="$(account octo success true; account hubot success false)"
  answers ""; run
  if [[ $STATUS -eq 0 && "$(installed)" == new && "$OUT" == *"hubot (Copilot CLI)"* ]] && switched_to hubot; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_declining_keeps_the_current_account() {
  local name="declining the switch keeps the current account and installs"
  setup; copilot_cli_login hubot
  GH_ACCOUNTS="$(account octo success true; account hubot success false)"
  answers n; run
  if [[ $STATUS -eq 0 && "$(installed)" == new ]] && ! switched; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_no_terminal_prints_the_switch_command() {
  local name="with no terminal to ask, it stops with the gh auth switch command"
  setup; copilot_cli_login hubot
  GH_ACCOUNTS="$(account octo error true; account hubot success false)"
  run GH_AUTH_STATUS=1
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"gh auth switch --hostname github.com --user hubot"* ]] &&
     ! switched && ! grep -q "release download" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_no_working_account_says_to_sign_in() {
  local name="with no working account, it says to run gh auth login"
  setup; GH_ACCOUNTS="$(account octo error true)"; answers 1; run GH_AUTH_STATUS=1
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"gh auth login"* ]] && ! switched; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_old_gh_with_another_broken_account_installs() {
  local name="on a gh without --json, a broken account that isn't active doesn't stop the install"
  setup; run GH_OLD=1 GH_ACTIVE_STATUS=0 GH_AUTH_STATUS=1
  if [[ $STATUS -eq 0 && "$(installed)" == new ]] && grep -qx "auth status --hostname github.com --active" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_old_gh_without_active_falls_back_to_the_plain_check() {
  local name="on a gh without --active, a working sign-in installs"
  setup; run GH_OLD=1 GH_ACTIVE_STATUS=1 GH_AUTH_STATUS=0
  if [[ $STATUS -eq 0 && "$(installed)" == new ]] && grep -qx "auth status --hostname github.com" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_old_gh_signed_out_says_to_sign_in() {
  local name="on an old gh with no working sign-in, it says to run gh auth login"
  setup; run GH_OLD=1 GH_ACTIVE_STATUS=1 GH_AUTH_STATUS=1
  if [[ $STATUS -ne 0 && "$(installed)" == old && "$OUT" == *"gh auth login"* ]] && ! grep -q "release download" "$GH_CALLS"; then
    pass "$name"
  else
    fail "$name" "status=$STATUS installed=$(installed)" "$OUT" "$(cat "$GH_CALLS")"
  fi
}

test_never_reads_a_token() {
  local name="no case reads a token"
  local calls="$WORK/all-calls"
  cat "$WORK"/calls.* > "$calls" 2>/dev/null
  if [[ -s "$calls" ]] && ! grep -q "auth token\|show-token" "$calls"; then
    pass "$name"
  else
    fail "$name" "$(cat "$calls")"
  fi
}

test_installs_a_verified_release
test_failed_attestation_keeps_the_old_app
test_archive_without_the_app_keeps_the_old_app
test_signed_out_gh_stops_before_downloading
test_gh_outside_the_trusted_dirs_is_not_used
test_one_working_account_asks_nothing
test_another_broken_account_does_not_block
test_broken_active_account_switches_to_the_choice
test_copilot_cli_account_is_the_default
test_declining_keeps_the_current_account
test_no_terminal_prints_the_switch_command
test_no_working_account_says_to_sign_in
test_old_gh_with_another_broken_account_installs
test_old_gh_without_active_falls_back_to_the_plain_check
test_old_gh_signed_out_says_to_sign_in
test_never_reads_a_token

echo
echo "$PASSED passed, $FAILED failed"
[[ $FAILED -eq 0 ]]
