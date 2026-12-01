#!/bin/sh
# CopilotBar installer for macOS. Read it before you run it:
#   curl -fsSL https://raw.githubusercontent.com/kaanakdeniz/copilot-bar/main/install.sh -o install.sh
#   less install.sh && sh install.sh
set -eu

REPO=kaanakdeniz/copilot-bar
ARCHIVE=CopilotBar.app.tar.gz
APP=CopilotBar.app
TRUSTED_GH_DIRS="/opt/homebrew/bin /usr/local/bin /usr/bin"
# Answers come from the terminal, not stdin: stdin may be this script, piped from curl.
TTY=/dev/tty

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
fail() { printf 'Error: %s\n' "$*" >&2; exit 1; }

find_gh() {
  for dir in $TRUSTED_GH_DIRS; do
    if [ -x "$dir/gh" ]; then
      echo "$dir/gh"
      return 0
    fi
  done
  return 1
}

install_dir() {
  if [ -n "${COPILOTBAR_INSTALL_DIR:-}" ]; then
    echo "$COPILOTBAR_INSTALL_DIR"
  elif [ -w /Applications ]; then
    echo /Applications
  else
    echo "$HOME/Applications"
  fi
}

# The Copilot CLI's account, from its config.json (which starts with // comment lines).
copilot_cli_login() {
  config="$HOME/.copilot/config.json"
  [ -r "$config" ] || return 0
  grep -v '^[[:space:]]*//' "$config" | plutil -extract lastLoggedInUser.login raw -o - - 2>/dev/null || true
}

# The github.com accounts gh is signed in to, one per line: login, state, active.
# Only these fields are read: the installer never asks gh for a token.
gh_accounts() {
  "$gh" auth status --hostname github.com --json hosts \
    --jq '(.hosts["github.com"] // [])[] | [.login, .state, (.active | tostring)] | @tsv' 2>/dev/null
}

switch_command() { echo "gh auth switch --hostname github.com --user $1"; }

# Make sure gh's active github.com account works, and offer to switch to the
# Copilot CLI's account when it is a different one.
choose_account() {
  if ! accounts=$(gh_accounts); then
    # A gh too old for --json: check only the active account, so another account's
    # broken sign-in doesn't stop the install. A gh too old for --active too can only
    # check every account.
    "$gh" auth status --hostname github.com --active >/dev/null 2>&1 ||
      "$gh" auth status --hostname github.com >/dev/null 2>&1 ||
      fail "Sign in to the GitHub CLI first: gh auth login"
    return 0
  fi

  tab=$(printf '\t')
  active="" active_ok="" working=""
  while IFS="$tab" read -r login state is_active; do
    [ -n "$login" ] || continue
    if [ "$is_active" = true ]; then
      active=$login
      [ "$state" = success ] && active_ok=1
    fi
    [ "$state" = success ] && working="$working $login"
  done <<ACCOUNTS
$accounts
ACCOUNTS
  working=${working# }
  [ -n "$working" ] || fail "Sign in to the GitHub CLI first: gh auth login"

  cli=$(copilot_cli_login)
  cli_works=""
  if [ -n "$cli" ]; then
    case " $working " in *" $cli "*) cli_works=1 ;; esac
  fi

  if [ -n "$active_ok" ]; then
    { [ -n "$cli_works" ] && [ "$cli" != "$active" ]; } || return 0
    default=$cli
    say "The GitHub CLI's active account ($active) isn't the Copilot CLI's ($cli)."
  else
    if [ -n "$cli_works" ]; then default=$cli; else default=${working%% *}; fi
    say "The GitHub CLI's active account${active:+ ($active)} isn't signed in."
  fi

  ( : <"$TTY" ) 2>/dev/null ||
    fail "Choose a GitHub CLI account, then run the installer again: $(switch_command "$default")"

  echo "Switch the GitHub CLI to:"
  n=0 default_n=""
  for login in $working; do
    n=$((n + 1))
    note=""
    [ "$login" = "$cli" ] && note=" (Copilot CLI)"
    [ "$login" = "$active" ] && note="$note (active)"
    [ "$login" = "$default" ] && default_n=$n
    echo "  $n) $login$note"
  done
  keep=""
  [ -n "$active_ok" ] && keep=", n to keep $active"

  while :; do
    printf 'Account [%s%s]: ' "$default_n" "$keep"
    read -r answer <&3 ||
      fail "No answer. Choose an account, then run the installer again: $(switch_command "$default")"
    answer=${answer:-$default_n}
    case "$answer" in
      n | N) [ -n "$active_ok" ] && return 0 ;;
      '' | *[!0-9]*) ;;
      *) [ "$answer" -ge 1 ] && [ "$answer" -le "$n" ] && break ;;
    esac
    echo "Type a number from 1 to $n."
  done 3<"$TTY"

  # shellcheck disable=SC2086 # $working is a space-separated list of logins.
  choice=$(printf '%s\n' $working | sed -n "${answer}p")
  [ "$choice" = "$active" ] && return 0
  "$gh" auth switch --hostname github.com --user "$choice" >/dev/null ||
    fail "Couldn't switch the GitHub CLI. Run: $(switch_command "$choice")"
  say "The GitHub CLI now uses $choice"
}

main() {
  [ "$(uname -s)" = Darwin ] || fail "CopilotBar runs on macOS only."

  gh=$(find_gh) || fail "CopilotBar needs the GitHub CLI. Install it with: brew install gh"
  choose_account

  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT

  say "Downloading the latest release"
  "$gh" release download --repo "github.com/$REPO" --pattern "$ARCHIVE" --dir "$work" ||
    fail "Download failed."

  say "Checking that it was built by this repository's release workflow"
  "$gh" attestation verify "$work/$ARCHIVE" --repo "$REPO" --signer-workflow "$REPO/.github/workflows/release.yml" --hostname github.com >/dev/null ||
    fail "The download failed its provenance check. Nothing was installed."

  tar -xzf "$work/$ARCHIVE" -C "$work" || fail "The archive could not be unpacked."
  [ -d "$work/$APP" ] || fail "The archive has no $APP."

  dest=$(install_dir)
  mkdir -p "$dest"
  pkill -f "$dest/$APP/Contents/MacOS/" 2>/dev/null || true
  rm -rf "${dest:?}/$APP"
  mv "$work/$APP" "$dest/"
  say "Installed $dest/$APP"

  if [ -z "${COPILOTBAR_NO_OPEN:-}" ]; then
    open "$dest/$APP"
    say "Look for the Copilot icon in your menu bar."
  fi
}

main "$@"
