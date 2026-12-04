# Homebrew cask for the lin8x/tap tap (brew install --cask lin8x/tap/fashionablyquick).
# Rendered by scripts/package-manifests.sh at release.
cask "fashionablyquick" do
  version "@VERSION@"
  sha256 "@SHA256:FashionablyQuick-macOS.dmg@"

  url "https://github.com/Lin8x/FashionablyQuick/releases/download/v#{version}/FashionablyQuick-macOS.dmg"
  name "FashionablyQuick"
  desc "Your closet and outfits, on your devices"
  homepage "https://github.com/Lin8x/FashionablyQuick"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :monterey"

  app "FashionablyQuick.app"

  zap trash: [
    "~/Library/Application Support/io.github.lin8x.fashionablyquick",
    "~/Library/Caches/io.github.lin8x.fashionablyquick",
    "~/Library/WebKit/io.github.lin8x.fashionablyquick",
  ]
end
