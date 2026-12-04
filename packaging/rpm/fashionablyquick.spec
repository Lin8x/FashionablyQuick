# RPM spec for COPR and OBS: repackages the release's portable build (no network at build time).
# Rendered by scripts/package-manifests.sh at release.
Name:           fashionablyquick
Version:        @VERSION_PKG@
Release:        1%{?dist}
Summary:        Your closet and outfits, on your devices
License:        Apache-2.0
URL:            https://github.com/Lin8x/FashionablyQuick
Source0:        https://github.com/Lin8x/FashionablyQuick/releases/download/v@VERSION@/FashionablyQuick-Linux-x86_64.tar.gz
Source1:        https://github.com/Lin8x/FashionablyQuick/releases/download/v@VERSION@/FashionablyQuick-Linux-aarch64.tar.gz
ExclusiveArch:  x86_64 aarch64
Requires:       webkit2gtk4.1
Requires:       gtk3
Requires:       libsoup3
Recommends:     (gnome-keyring or kf6-kwallet)
%global debug_package %{nil}

%description
FashionablyQuick keeps your wardrobe and cosmetics on your own devices, encrypted. It suggests
outfits, removes photo backgrounds on the device, and syncs end to end encrypted through a server
you choose.

%prep
%ifarch x86_64
%setup -q -n FashionablyQuick
%else
%setup -q -T -b 1 -n FashionablyQuick
%endif

%install
install -Dm755 fashionablyquick %{buildroot}%{_bindir}/fashionablyquick

%files
%license LICENSE NOTICE
%{_bindir}/fashionablyquick

%changelog
* @DATE_RPM@ Lin8x <lin8x.github@gmail.com> - @VERSION_PKG@-1
- FashionablyQuick @VERSION@
