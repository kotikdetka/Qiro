cask "qiro-app" do
  version "2026.1103.4940"
  sha256 "c602a1574b2599872fb3cebfe754cb9504f82ff6016ddf3cd9c2adc401c4cf16"

  url "https://github.com/kotikdetka/Qiro/releases/download/v#{version}/qiro-macos-aarch64.zip"
  name "Qiro"
  desc "Unofficial Telegram client"
  homepage "https://kotikdetka.github.io/Qiro/"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "Qiro.app"
  binary "#{appdir}/Qiro.app/Contents/MacOS/qiro"

  zap trash: [
    "~/Library/Application Support/org.kotikdetka.Qiro",
    "~/Library/Caches/org.kotikdetka.Qiro",
    "~/Library/Preferences/org.kotikdetka.qiro.plist",
    "~/Library/Saved Application State/org.kotikdetka.qiro.savedState",
  ]
end
