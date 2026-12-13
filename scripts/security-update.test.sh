#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export GITHUB_REPOSITORY=o/r FAKE="$WORK/fake"
export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.com GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.com
export GIT_CONFIG_GLOBAL=/dev/null
BOT_EMAIL='1+dependabot[bot]@users.noreply.github.com'

# gh: answers from the files in $FAKE and records what would have changed.
mkdir -p "$WORK/bin" "$FAKE"
cat > "$WORK/bin/gh" <<'GH'
#!/usr/bin/env bash
args="$*"
jqf=""
while [[ $# -gt 0 ]]; do [[ "$1" == --jq ]] && jqf="$2"; shift; done
out() { if [[ -n "$jqf" ]]; then jq -r "$jqf" "$1"; else cat "$1"; fi; }
case "$args" in
  "api graphql"*) out "$FAKE/graphql" ;;
  *dependabot/alerts*) out "$FAKE/alerts" ;;
  *pulls/*/commits*) out "$FAKE/commits" ;;
  *pulls/*) out "$FAKE/pr" ;;
  "issue list"*) : ;;
  "pr merge"* | "issue create"*) echo "$args" >> "$FAKE/calls" ;;
  *) echo "unexpected gh $args" >&2; exit 1 ;;
esac
GH
chmod +x "$WORK/bin/gh"
export PATH="$WORK/bin:$PATH"

check() { # name, command...
  local name=$1
  shift
  if "$@"; then echo "ok - $name"; else
    echo "not ok - $name"
    FAILED=1
  fi
}

new_repo() {
  rm -rf "$WORK/repo" "$WORK/origin.git"
  git init -q --bare -b main "$WORK/origin.git"
  git init -q -b main "$WORK/repo"
  cd "$WORK/repo" || exit 1
  mkdir -p src src-tauri scripts
  cp "$ROOT/scripts/security-update.sh" "$ROOT/scripts/bump-version.sh" scripts/
  cp "$ROOT/package.json" "$ROOT/package-lock.json" .
  cp "$ROOT/src-tauri/Cargo.toml" "$ROOT/src-tauri/Cargo.lock" src-tauri/
  git add -A
  git commit -q -m Initial
  git tag -a v"$(node -p 'require("./package.json").version')" -m tag
  git remote add origin "$WORK/origin.git"
  : > "$FAKE/calls"
}

commit() { # author email, file
  echo change >> "$2"
  git add -A
  GIT_AUTHOR_EMAIL=$1 git commit -q -m "change $2"
}

alert() { # scope, fixed_at
  jq -n --arg s "$1" --arg f "$2" '[{fixed_at: $f, dependency: {scope: $s, package: {name: "p"}}, security_advisory: {ghsa_id: "GHSA-x"}}]' > "$FAKE/alerts"
}

run() { scripts/security-update.sh "$1" > "$WORK/out" 2>&1; }
tags() { git tag | wc -l; }

current=$(node -p "require('$ROOT/package.json').version")
next="${current%.*}.$((${current##*.} + 1))"
LATER=2099-01-01T00:00:00Z

new_repo
commit "$BOT_EMAIL" src-tauri/Cargo.lock.note
alert runtime "$LATER"
run release
check "a fixed runtime alert releases the next patch" git --git-dir="$WORK/origin.git" show-ref --quiet --tags "v$next"
check "and pushes the release commit" test "$(git --git-dir="$WORK/origin.git" rev-parse main)" = "$(git rev-parse HEAD)"

for case in "development $LATER" "runtime 2000-01-01T00:00:00Z"; do
  new_repo
  # shellcheck disable=SC2086
  alert $case
  run release
  check "no release for: $case" test "$(tags)" -eq 1
done

new_repo
commit test@example.com src/App.tsx
alert runtime "$LATER"
run release
check "unreleased app changes block the release" test "$(tags)" -eq 1
check "and open an issue" grep -q "^issue create" "$FAKE/calls"

new_repo
commit test@example.com README.md
alert runtime "$LATER"
run release
check "a docs-only commit does not block it" test "$(tags)" -eq 2

echo '{"data":{"repository":{"vulnerabilityAlerts":{"nodes":[{"dependabotUpdate":{"pullRequest":{"number":7,"state":"OPEN"}}},{"dependabotUpdate":null}]}}}}' > "$FAKE/graphql"
pull() { # title, PR author, commit author
  jq -n --arg t "$1" --arg u "$2" '{title: $t, head: {sha: "abc"}, user: {login: $u}}' > "$FAKE/pr"
  jq -n --arg u "$3" '[{author: {login: $u}}]' > "$FAKE/commits"
}
merged() { grep -q "^pr merge 7 .*--auto --squash --match-head-commit abc" "$FAKE/calls"; }
not() { ! "$@"; }

B='dependabot[bot]'
new_repo
pull "Bump serde_json from 1.0.1 to 1.0.2 in /src-tauri" "$B" "$B"
run merge
check "a compatible security fix is queued" merged

for title in "Bump a from 1.2.0 to 2.0.0" "Bump a from 0.2.0 to 0.3.0" "Bump the npm group with 2 updates"; do
  new_repo
  pull "$title" "$B" "$B"
  run merge
  check "left for a person: $title" not merged
done

new_repo
pull "Bump a from 1.0.0 to 1.0.1" "$B" someone
run merge
check "someone else's commit on the branch is not merged" not merged

exit $FAILED
