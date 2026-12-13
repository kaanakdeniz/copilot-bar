#!/usr/bin/env bash
# Run by .github/workflows/security.yml. `merge` queues Dependabot's security fixes for
# merging; `release` tags a patch release once a shipped vulnerability is fixed on main.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

die() { echo "security-update: $*" >&2; exit 1; }
: "${GITHUB_REPOSITORY:?}"

BOT='dependabot[bot]'
# What ends up in the app. Unreleased changes here by anyone but Dependabot need a person.
SHIPPED=(index.html vite.config.ts src src-tauri/src src-tauri/capabilities src-tauri/icons
  src-tauri/tauri.conf.json src-tauri/Info.plist src-tauri/build.rs)
ISSUE="Security fix waiting for a manual release"

# True when going from $1 to $2 stays compatible: same major, and same minor below 1.0.
compatible() {
  local a b
  IFS=. read -r -a a <<<"$1"
  IFS=. read -r -a b <<<"$2"
  [[ "${a[0]}" == "${b[0]}" ]] && { [[ "${a[0]}" != 0 ]] || [[ "${a[1]:-}" == "${b[1]:-}" ]]; }
}

merge() {
  local owner=${GITHUB_REPOSITORY%/*} name=${GITHUB_REPOSITORY#*/} numbers n pr title sha others
  # shellcheck disable=SC2016
  numbers=$(gh api graphql -F owner="$owner" -F name="$name" -f query='
    query($owner: String!, $name: String!) {
      repository(owner: $owner, name: $name) {
        vulnerabilityAlerts(states: OPEN, first: 100) {
          nodes { dependabotUpdate { pullRequest { number state } } }
        }
      }
    }' --jq '[.data.repository.vulnerabilityAlerts.nodes[].dependabotUpdate.pullRequest
      | select(. != null and .state == "OPEN") | .number] | unique | .[]')
  for n in $numbers; do
    pr=$(gh api "repos/$GITHUB_REPOSITORY/pulls/$n")
    title=$(jq -r .title <<<"$pr")
    sha=$(jq -r .head.sha <<<"$pr")
    others=$(gh api --paginate "repos/$GITHUB_REPOSITORY/pulls/$n/commits" --jq '.[] | .author.login // "unknown"' |
      grep -vxF "$BOT" || true)
    if [[ "$(jq -r .user.login <<<"$pr")" != "$BOT" || -n "$others" ]]; then
      echo "#$n has work by someone other than Dependabot; leaving it for a person."
    elif ! [[ "$title" =~ from\ ([0-9][^ ]*)\ to\ ([0-9][^ ]*) ]] ||
      ! compatible "${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}"; then
      echo "#$n may be a breaking update ($title); leaving it for a person."
    else
      # GitHub merges it once the required checks pass.
      gh pr merge "$n" --repo "$GITHUB_REPOSITORY" --auto --squash --match-head-commit "$sha"
    fi
  done
}

release() {
  local tag since fixed manual version major minor patch
  tag=$(git describe --tags --abbrev=0 --match 'v*')
  since=$(git log -1 --format=%ct "$tag")
  fixed=$(gh api --paginate "repos/$GITHUB_REPOSITORY/dependabot/alerts?state=fixed&per_page=100" |
    jq -r --argjson since "$since" '.[]
      | select(.dependency.scope != "development" and (.fixed_at | fromdate) > $since)
      | "\(.security_advisory.ghsa_id) \(.dependency.package.name)"')
  if [[ -z "$fixed" ]]; then
    echo "No shipped vulnerability has been fixed since $tag."
    return
  fi

  manual=$(git log --format='%ae %h %s' "$tag..HEAD" -- "${SHIPPED[@]}" | grep -vF "$BOT@" || true)
  if [[ -n "$manual" ]]; then
    echo "Unreleased app changes since $tag; not releasing automatically:"
    echo "$manual"
    if [[ -z "$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --search "$ISSUE in:title" --json number --jq '.[].number')" ]]; then
      gh issue create --repo "$GITHUB_REPOSITORY" --title "$ISSUE" --label ready-for-human \
        --body "These are fixed on main but not released, because main also has unreleased app changes since $tag. Cut the release by hand (docs/RELEASING.md).

$fixed"
    fi
    return
  fi

  version=${tag#v}
  IFS=. read -r major minor patch <<<"$version"
  echo "Releasing for:"
  echo "$fixed"
  scripts/bump-version.sh "$major.$minor.$((patch + 1))"
  git push --atomic --follow-tags origin HEAD:main
}

case "${1:-}" in
  merge) merge ;;
  release) release ;;
  *) die "usage: security-update.sh merge|release" ;;
esac
