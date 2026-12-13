<p align="center"><img src="assets/app-icon.png" width="128" height="128" alt="CopilotBar app icon"></p>

<h1 align="center">CopilotBar</h1>

<h3 align="center">Every AI Credit in view. Stay on pace until the reset.</h3>

<p align="center">GitHub Copilot usage, right in your macOS menu bar.</p>

<p align="center">
<a href="https://github.com/kaanakdeniz/copilot-bar/releases/latest"><img src="https://img.shields.io/github/v/release/kaanakdeniz/copilot-bar" alt="Latest release"></a>
<a href="LICENSE"><img src="https://img.shields.io/github/license/kaanakdeniz/copilot-bar" alt="License: MIT"></a>
<a href="#install"><img src="https://img.shields.io/badge/macOS-11%2B-blue" alt="Requires macOS 11 or later"></a>
</p>

<p align="center">
<a href="https://github.com/kaanakdeniz/copilot-bar/releases/latest"><img src="assets/readme/download-macos.svg" width="228" height="52" alt="Download for macOS"></a>
<a href="#homebrew"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme/homebrew-dark.svg"><img src="assets/readme/homebrew-light.svg" width="148" height="52" alt="Homebrew"></picture></a>
<a href="#install-script"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme/terminal-dark.svg"><img src="assets/readme/terminal-light.svg" width="133" height="52" alt="Terminal"></picture></a>
<a href="#security-and-privacy"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/readme/security-dark.svg"><img src="assets/readme/security-light.svg" width="200" height="52" alt="Security &amp; Privacy"></picture></a>
</p>

<p align="center"><img src="docs/screenshots/demo.gif" width="880" alt="CopilotBar demo: the menu bar icon, AI Credit usage and pace, Insights with the daily chart and models, the calendar and the dashboard"></p>

CopilotBar shows what you've used this Cycle, whether you're on pace to last until the reset, and which **projects, models and sessions** used it, from the Copilot logs already on your Mac.

## Why CopilotBar

- **Pace, not just a total.** See whether you're under, on or ahead of an even spread over your workdays (or every day), and how much you can use today.
- **Project and model breakdowns.** Find the repo folder, model or session that's eating your AI Credits (AIC). Runaway sessions are flagged.
- **Personal, Business and Enterprise plans.** Breakdowns come from local logs, not GitHub's billing API.
- **Your own limit.** Set a monthly Allowance, or use the one that comes with your plan.
- **Early warnings.** By default, notifications at 75%, 90% and 100%, when you get ahead of pace, and when you burn 10 AIC within an hour.
- **Local-first.** No telemetry, no tokens, no Keychain access.

It reads usage from the Copilot CLI, VS Code's Copilot agent and the Copilot App.

<details>
<summary>Screenshots</summary>

<img src="docs/screenshots/popover-light.png" width="49%" alt="Popover in light mode, On Pace">
<img src="docs/screenshots/popover-dark.png" width="49%" alt="Popover in dark mode, Ahead">
<img src="docs/screenshots/popover-expanded-light.png" width="49%" alt="Popover with Insights open: the daily chart and models">
<img src="docs/screenshots/popover-calendar-dark.png" width="49%" alt="Calendar popover in dark mode: AIC per day, colored against Even Pace">

<img src="docs/screenshots/dashboard-overview-light.png" alt="Dashboard Overview tab in light mode">
<img src="docs/screenshots/dashboard-overview-dark.png" alt="Dashboard Overview tab in dark mode">
<img src="docs/screenshots/dashboard-models-light.png" alt="Dashboard Models tab">
<img src="docs/screenshots/dashboard-projects-dark.png" alt="Dashboard Projects tab in dark mode">
<img src="docs/screenshots/dashboard-settings-light.png" alt="Dashboard Settings tab">

</details>

## Install

You need macOS 11+. CopilotBar reads your usage from local logs without anything else, but it needs the [GitHub CLI](https://cli.github.com), signed in, for your plan's limit and reset date and for updates.

### Install script

The script needs the GitHub CLI before you run it:

```sh
brew install gh && gh auth login
```

Then:

```sh
curl -fsSL https://raw.githubusercontent.com/kaanakdeniz/copilot-bar/main/install.sh | sh
```

The [script](install.sh) downloads the latest release with `gh`, checks that it was built by this repository's release workflow, and only then installs it into `/Applications` (or `~/Applications` without admin rights). To read it first: `curl -fsSLO https://raw.githubusercontent.com/kaanakdeniz/copilot-bar/main/install.sh`, then `sh install.sh`.

### Homebrew

This repository is its own tap, so both commands name it:

```sh
brew tap kaanakdeniz/copilot-bar https://github.com/kaanakdeniz/copilot-bar
brew install --cask kaanakdeniz/copilot-bar/copilot-bar
```

This also installs `gh` from Homebrew; if it isn't signed in yet, run `gh auth login`. The cask checks the DMG's SHA-256, not its build-provenance attestation, and macOS blocks the first launch as it does for a [DMG download](#dmg). Upgrading, removing and taking over an existing install: [Homebrew guide](docs/HOMEBREW.md).

### DMG

Download `CopilotBar_<version>_universal.dmg` (Apple Silicon and Intel) from the **[latest release](https://github.com/kaanakdeniz/copilot-bar/releases/latest)** and drag CopilotBar onto Applications.

> [!IMPORTANT]
> Releases are ad-hoc signed, **not notarized by Apple**. macOS blocks the first launch of a browser-downloaded copy. Try to open it once, then choose **System Settings → Privacy & Security → Open Anyway** (on macOS 11 and 12: **System Preferences → Security & Privacy**).

To check the download, get `SHA256SUMS` from the same release and, in the folder with both files, run these (the second needs GitHub CLI 2.51 or later, signed in):

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
gh attestation verify CopilotBar_*_universal.dmg --repo kaanakdeniz/copilot-bar \
  --signer-workflow kaanakdeniz/copilot-bar/.github/workflows/release.yml
```

<details>
<summary>Build from source</summary>

With the Xcode Command Line Tools and Node.js 22.12+:

```sh
git clone https://github.com/kaanakdeniz/copilot-bar.git && cd copilot-bar
./scripts/build-from-source.sh   # installs Rust if needed, builds, installs, launches
```

</details>

## Security and privacy

- **Your usage stays on your Mac.** Logs are read-only; no log content or usage data is sent anywhere. No telemetry.
- **GitHub traffic only, through your own `gh`.** It fetches your plan data and CopilotBar releases. CopilotBar has no network code of its own and never sees a token.
- **Signed updates.** It checks for new releases (you can turn that off) and installs one only when you click, and only if it's signed with this project's key for that version.

See the [security policy](SECURITY.md) to report a vulnerability privately.

## Getting started

Click the Copilot icon in the menu bar. The welcome card shows how many Copilot sessions it found and lets you set your own monthly limit (the **Allowance**). Leave it empty to use your plan's.

- **Left-click** opens the popover; **⌥⌘C** opens it from anywhere.
- **Right-click** gives Open Dashboard, Refresh Now, Settings, Check for Updates and Quit.
- In the popover, **⌘I** shows the daily chart and models, **⌘K** the calendar, **⌘D** the dashboard.

Usage comes from the local logs. Your plan's limit and reset date come from `gh`; if `gh` isn't ready, Settings → **Sign-in** says what to run.

## How it works

CopilotBar reads `~/.copilot/session-state`, where Copilot clients log every call with its model, tokens and AIC. It adds your plan's limit, reset date and GitHub's own usage counter from `gh api copilot_internal/user`. Usage GitHub counted that isn't in your local logs (github.com, mobile, other machines, the cloud agent) shows as **Not in local logs**, so the totals still match GitHub's.

CopilotBar runs `gh` only from `/opt/homebrew/bin`, `/usr/local/bin` or `/usr/bin`.

Details: [how it works](docs/how-it-works.md) · [glossary](GLOSSARY.md) · [design decisions](docs/adr/)

## Limitations

- macOS only.
- Releases are ad-hoc signed, not notarized. The install script avoids the Gatekeeper prompt; a DMG or Homebrew install needs **Open Anyway** (see [DMG](#dmg)).
- Plan data comes from an undocumented GitHub endpoint. If GitHub changes it, the limit and reset date can disappear until CopilotBar is updated. Local usage keeps working.
- Usage outside this Mac's logs has no model, token or session detail.

## Support the project

If CopilotBar helps you keep an eye on your credits, a [star on GitHub](https://github.com/kaanakdeniz/copilot-bar) helps other Copilot users find it.

## Contributing

Bug reports and pull requests are welcome. See [docs/DEVELOPING.md](docs/DEVELOPING.md) to build and test, and [SECURITY.md](SECURITY.md) to report a vulnerability privately.

## License

[MIT](LICENSE). Third-party licenses are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

CopilotBar is an unofficial tool, not affiliated with or endorsed by GitHub or Microsoft. GitHub and Copilot are trademarks of their owners.
