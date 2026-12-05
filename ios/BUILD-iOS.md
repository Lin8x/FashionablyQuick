# Building FashionablyQuick for iPhone and iPad

The app is SwiftUI on the same Rust core as every other FashionablyQuick app (fq-core, through
the `fq-ffi` UniFFI bindings). It needs iOS 17 or newer.

## What you need

- A Mac with Xcode 16 or newer.
- From the Xcode zip (`FashionablyQuick-iOS-Xcode.zip` on the release page): nothing else; the
  Rust core is already built in `FqFFI.xcframework` and the Swift bindings are in `Generated/`.
- From a clone of the repository: Rust (`rustup`), and `brew install xcodegen`. Then run
  `./scripts/build.sh ios-xcode` once to build the core, the bindings and the Xcode project.

## Run it on your iPhone

1. Open `ios/FashionablyQuick.xcodeproj`.
2. Open `Signing.xcconfig` and set `DEVELOPMENT_TEAM` to your team ID (Xcode → Settings →
   Accounts shows it; a free Apple ID works for your own devices). If Xcode says the bundle ID
   is taken, change `PRODUCT_BUNDLE_IDENTIFIER` to one of your own, such as
   `com.yourname.fashionablyquick`.
3. Choose your iPhone as the run destination and press Run.

With a free Apple ID, apps you build expire after 7 days; run it again from Xcode to renew.

## The unsigned .ipa

`FashionablyQuick-iOS.ipa` on the release page is built without signing
(`CODE_SIGNING_ALLOWED=NO`). Install it with a sideloading tool that signs it with your own Apple
ID, such as AltStore (add the FashionablyQuick source), SideStore or Sideloadly. Check it first:

```sh
./scripts/verify.sh FashionablyQuick-iOS.ipa
```

## Tests

```sh
cd ios && xcodebuild test -project FashionablyQuick.xcodeproj -scheme FashionablyQuick \
  -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO
```

They run the real Rust core on the simulator through the Swift bindings.

## What's in this first iOS version

Closet (photos with backgrounds removed on the device by Vision, colors from the core), Today's
outfit suggestions, end-to-end encrypted sync through a FashionablyQuick server (connect with an
invite, pair this iPhone with an existing closet, add other devices), Face ID / Touch ID lock with
the key in the Keychain (bound to the check), and encrypted backups you can save or send. Friend
shares and restoring backups on iPhone are not in it yet; the other apps have them.
