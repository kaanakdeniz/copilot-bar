# Homebrew

This repository is its own Homebrew tap: the cask is [`Casks/copilot-bar.rb`](../Casks/copilot-bar.rb). It installs the universal DMG of a published Release. It is not in the official Homebrew cask repository, which requires apps that pass Gatekeeper.

## Install

```sh
brew tap kaanakdeniz/copilot-bar https://github.com/kaanakdeniz/copilot-bar
brew install --cask kaanakdeniz/copilot-bar/copilot-bar
gh auth login   # if the GitHub CLI isn't signed in yet
```

The URL is required, because the repository isn't named `homebrew-copilot-bar`. Use the full cask name: it tells Homebrew to trust this cask. To use the short name `copilot-bar`, run `brew trust --cask kaanakdeniz/copilot-bar/copilot-bar` first.

The cask installs `gh` from Homebrew and puts `CopilotBar.app` in `/Applications`.

**First launch.** Releases are ad-hoc signed, not notarized. Open CopilotBar once, then choose **System Settings → Privacy & Security → Open Anyway**. Unlike `install.sh`, the cask does not check the build-provenance attestation. Homebrew checks only that the DMG matches the SHA-256 in the cask.

**Already installed** by `install.sh` or the DMG? Homebrew won't overwrite the app. Take it over with `brew install --cask --adopt kaanakdeniz/copilot-bar/copilot-bar`. If it is in `~/Applications`, add `--appdir="$HOME/Applications"`.

## Update and remove

CopilotBar has its own updater (**Check for Updates** in the menu bar menu). Homebrew can also upgrade it, and macOS may then ask for **Open Anyway** again:

```sh
brew update && brew upgrade --cask kaanakdeniz/copilot-bar/copilot-bar
```

`brew upgrade` leaves the app alone when it has already updated itself to the cask's version.

```sh
brew uninstall --cask kaanakdeniz/copilot-bar/copilot-bar         # keeps settings
brew uninstall --zap --cask kaanakdeniz/copilot-bar/copilot-bar   # removes settings too
brew untap kaanakdeniz/copilot-bar
```

## Updating the cask

Do this after you publish a Release. Drafts can't be downloaded by users, so never point the cask at one. You need `gh` 2.68 or later, signed in.

1. Download the DMG, check that the release workflow built it from that tag, and only then hash it. Stop if the check fails. Don't copy the hash from `SHA256SUMS`: whoever can change a Release can change that file too.

   ```sh
   v=x.y.z
   dir=$(mktemp -d)
   dmg="$dir/CopilotBar_${v}_universal.dmg"
   gh release download "v$v" --repo kaanakdeniz/copilot-bar --pattern "CopilotBar_${v}_universal.dmg" --dir "$dir" &&
   gh attestation verify "$dmg" --repo kaanakdeniz/copilot-bar \
     --signer-workflow kaanakdeniz/copilot-bar/.github/workflows/release.yml \
     --source-ref "refs/tags/v$v" &&
   shasum -a 256 "$dmg"
   ```

2. In `Casks/copilot-bar.rb`, change only `version` and `sha256`.
3. Commit on a branch, then test that commit on a Mac through a temporary tap. A tap is a clone, so uncommitted changes aren't tested.

   ```sh
   brew tap local/copilot-bar-test "$PWD"
   brew trust --cask local/copilot-bar-test/copilot-bar
   brew style --cask local/copilot-bar-test/copilot-bar
   brew audit --cask --strict --online local/copilot-bar-test/copilot-bar
   brew fetch --cask local/copilot-bar-test/copilot-bar
   brew untrust --cask local/copilot-bar-test/copilot-bar
   brew untap local/copilot-bar-test
   ```

4. Merge to `main`. Users get the new cask at their next `brew update`.

`brew livecheck --cask kaanakdeniz/copilot-bar/copilot-bar` shows whether the cask is behind the latest Release.
