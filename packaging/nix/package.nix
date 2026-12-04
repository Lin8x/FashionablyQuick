# Nix: the release AppImage, wrapped. Rendered by scripts/package-manifests.sh.
#   nix-build -E 'with import <nixpkgs> {}; callPackage ./package.nix {}'
{ lib, appimageTools, fetchurl, stdenv }:
let
  pname = "fashionablyquick";
  version = "@VERSION@";
  sources = {
    x86_64-linux = fetchurl {
      url = "https://github.com/Lin8x/FashionablyQuick/releases/download/v${version}/FashionablyQuick-Linux-x86_64.AppImage";
      sha256 = "@SHA256:FashionablyQuick-Linux-x86_64.AppImage@";
    };
    aarch64-linux = fetchurl {
      url = "https://github.com/Lin8x/FashionablyQuick/releases/download/v${version}/FashionablyQuick-Linux-aarch64.AppImage";
      sha256 = "@SHA256:FashionablyQuick-Linux-aarch64.AppImage@";
    };
  };
in
appimageTools.wrapType2 {
  inherit pname version;
  src = sources.${stdenv.hostPlatform.system} or (throw "unsupported system ${stdenv.hostPlatform.system}");
  meta = {
    description = "Your closet and outfits, on your devices";
    homepage = "https://github.com/Lin8x/FashionablyQuick";
    license = lib.licenses.asl20;
    platforms = [ "x86_64-linux" "aarch64-linux" ];
    mainProgram = "fashionablyquick";
  };
}
