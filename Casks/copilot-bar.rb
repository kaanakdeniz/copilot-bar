cask "copilot-bar" do
  version "0.0.3"
  sha256 "310941378e2a28887c72ede7f46701396d443ee4280f630cbde205f635d3ed11"

  url "https://github.com/kaanakdeniz/copilot-bar/releases/download/v#{version}/CopilotBar_#{version}_universal.dmg"
  name "CopilotBar"
  desc "GitHub Copilot usage in the menu bar"
  homepage "https://github.com/kaanakdeniz/copilot-bar"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on formula: "gh"
  depends_on :macos

  app "CopilotBar.app"

  uninstall quit: "dev.copilotbar"

  zap trash: [
    "~/Library/Application Support/dev.copilotbar",
    "~/Library/Caches/dev.copilotbar",
    "~/Library/LaunchAgents/CopilotBar.plist",
    "~/Library/Preferences/dev.copilotbar.plist",
    "~/Library/WebKit/dev.copilotbar",
  ]

  caveats <<~EOS
    CopilotBar is ad-hoc signed and not notarized, so macOS blocks its first launch.
    Try to open it once, then choose "Open Anyway" in
    System Settings → Privacy & Security. A later `brew upgrade` may ask again.

    CopilotBar reads your plan through the GitHub CLI. Sign in if you haven't:
      gh auth login
  EOS
end
