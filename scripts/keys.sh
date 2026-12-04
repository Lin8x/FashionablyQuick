#!/usr/bin/env bash
# Makes FashionablyQuick's release signing keys, once. Run it yourself, in your own terminal:
#
#   ./scripts/keys.sh
#
# It makes, in a private temporary folder (in memory where possible):
#   - the OpenPGP release key "FashionablyQuick Releases <lin8x.github@gmail.com>" (Ed25519,
#     signing only, expires in 3 years) and its revocation certificate;
#   - the Android release keystore (RSA 4096, alias "fashionablyquick", valid 30 years).
# Then it:
#   1. writes an encrypted backup of all of it (keys, revocation certificate, keystore and their
#      generated passwords) to ~/Lin8x-signing-backup/fashionablyquick/. GnuPG asks YOU for the
#      backup passphrase (twice, then once more to check the backup opens). The script never
#      chooses, shows, prints or logs it. Keep it somewhere safe and offline: without it the
#      backup can't be opened;
#   2. stores the signing material as GitHub Actions secrets with `gh secret set` (values go
#      through stdin, never the command line): RELEASE_GPG_PRIVATE_KEY, RELEASE_GPG_PASSPHRASE,
#      ANDROID_KEYSTORE_B64, ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS;
#   3. writes the public key to docs/release-key.asc and its fingerprint to
#      docs/release-key.fingerprint, commits them (signed) on main and pushes;
#   4. uploads the public key to keys.openpgp.org and asks it to email lin8x.github@gmail.com a
#      link that makes the key findable by that address (click it);
#   5. deletes the temporary folder.
# The keys' own passwords are random and never shown; they're in the backup and the secrets.
#
# Needs: gpg (2.2+), gh signed in with access to the repository's secrets, keytool (a JDK),
# curl and jq. It stops before making anything if a key already exists or something is missing.
set -euo pipefail
set +x
umask 077
cd "$(dirname "$0")/.."

REPO="Lin8x/FashionablyQuick"
UID_NAME="FashionablyQuick Releases"
UID_EMAIL="lin8x.github@gmail.com"
ALIAS="fashionablyquick"
BACKUP_DIR="$HOME/Lin8x-signing-backup/fashionablyquick"

say() { printf '\033[1m›\033[0m %s\n' "$*"; }
ok() { printf '\033[32m✓\033[0m %s\n' "$*"; }
die() { printf '\033[31m✗\033[0m %s\n' "$*" >&2; exit 1; }
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { sed -n '2,30p' "$0" | sed 's/^# \{0,1\}//'; exit 0; }
[[ $# -eq 0 ]] || die "keys.sh takes no options (see --help)."
[[ -t 0 && -t 1 ]] || die "Run this in your own terminal: GnuPG needs to ask you for the backup passphrase."

say "Checking before making anything"
for c in gpg gh keytool curl jq git base64; do command -v "$c" >/dev/null || die "Missing $c."; done
gh auth status >/dev/null 2>&1 || die "Sign in to GitHub first: gh auth login"
gh secret list --repo "$REPO" >/dev/null 2>&1 || die "gh can't read $REPO's secrets (needs admin access)."
if grep -qx RELEASE_GPG_PRIVATE_KEY <<<"$(gh secret list --repo "$REPO" --json name --jq '.[].name')"; then
  die "The repository already has a release key secret. Rotating keys isn't something this script does."
fi
[[ ! -e docs/release-key.asc && ! -e docs/release-key.fingerprint ]] || die "docs/release-key.* already exist: the release key was made before."
[[ "$(git rev-parse --abbrev-ref HEAD)" == main ]] || die "Switch to main first."
[[ -z "$(git status --porcelain)" ]] || die "Commit or stash your changes first (this script commits the public key)."
git pull --ff-only --quiet origin main || die "Couldn't update main from GitHub."
[[ -n "$(git config user.signingkey)" ]] || die "Set up commit signing first (git config user.signingkey)."
ok "Ready"

# A private working folder, in memory where possible, removed however the script ends.
base="${XDG_RUNTIME_DIR:-}"
[[ -d "$base" && -w "$base" ]] || base="$(dirname "$(mktemp -u)")"
WORK="$(mktemp -d "$base/fq-keys.XXXXXXXX")"
cleanup() {
  gpgconf --homedir "$WORK/gnupg" --kill all >/dev/null 2>&1 || true
  if command -v shred >/dev/null; then find "$WORK" -type f -exec shred -u {} + 2>/dev/null || true; fi
  rm -rf "$WORK"
}
trap cleanup EXIT INT TERM
export GNUPGHOME="$WORK/gnupg"
GPG_TTY="$(tty)"
export GPG_TTY
mkdir -m 700 "$GNUPGHOME"
mkdir -m 700 "$WORK/out"

# Random passwords for the keys themselves (never displayed).
gen_secret() { head -c 32 /dev/urandom | base64 | tr -d '/+=\n' | head -c 40; }
gen_secret >"$WORK/out/gpg-passphrase.txt"
gen_secret >"$WORK/out/android-keystore-password.txt"

say "Making the OpenPGP release key"
gpg --batch --quiet --pinentry-mode loopback --passphrase-file "$WORK/out/gpg-passphrase.txt" \
  --quick-gen-key "$UID_NAME <$UID_EMAIL>" ed25519 sign 3y
FPR="$(gpg --batch --with-colons --list-secret-keys "$UID_EMAIL" | awk -F: '/^fpr:/ {print $10; exit}')"
[[ "$FPR" =~ ^[0-9A-F]{40}$ ]] || die "Couldn't read the new key's fingerprint."
gpg --batch --armor --export "$FPR" >"$WORK/out/release-key.asc"
gpg --batch --pinentry-mode loopback --passphrase-file "$WORK/out/gpg-passphrase.txt" \
  --armor --export-secret-keys "$FPR" >"$WORK/out/release-key-SECRET.asc"
cp "$GNUPGHOME/openpgp-revocs.d/$FPR.rev" "$WORK/out/release-key-revocation.rev"
ok "Release key $FPR"

say "Making the Android release keystore"
keytool -genkeypair -noprompt -storetype PKCS12 -keystore "$WORK/out/android-release.p12" \
  -alias "$ALIAS" -keyalg RSA -keysize 4096 -validity 10950 \
  -dname "CN=Lin8x, O=FashionablyQuick, C=US" \
  -storepass:file "$WORK/out/android-keystore-password.txt" >/dev/null 2>&1 ||
  die "keytool couldn't make the keystore."
APK_CERT="$(keytool -list -v -keystore "$WORK/out/android-release.p12" -alias "$ALIAS" \
  -storepass:file "$WORK/out/android-keystore-password.txt" 2>/dev/null | awk '/SHA256:/ {print $2; exit}')"
[[ -n "$APK_CERT" ]] || die "Couldn't read the keystore's certificate."
ok "Android keystore (certificate SHA-256 $APK_CERT)"

cat >"$WORK/out/README.txt" <<EOF
FashionablyQuick signing keys, made $(date -u +%F) by scripts/keys.sh.

OpenPGP release key: $UID_NAME <$UID_EMAIL>
  fingerprint  $FPR
  secret key   release-key-SECRET.asc   (its passphrase: gpg-passphrase.txt)
  revocation   release-key-revocation.rev  (gpg --import it to revoke the key if it's lost or leaked)
Android release keystore: android-release.p12, alias $ALIAS
  certificate SHA-256  $APK_CERT
  password     android-keystore-password.txt (store and key)

These are also GitHub Actions secrets in $REPO: RELEASE_GPG_PRIVATE_KEY, RELEASE_GPG_PASSPHRASE,
ANDROID_KEYSTORE_B64, ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS.
EOF

say "Encrypting the backup: GnuPG asks for a backup passphrase you choose (twice)"
mkdir -p "$BACKUP_DIR"
chmod 700 "$BACKUP_DIR"
backup="$BACKUP_DIR/fashionablyquick-signing-$(date -u +%Y%m%d)-${FPR: -16}.tar.gpg"
[[ ! -e "$backup" ]] || die "$backup already exists."
# Symmetric AES-256 with the strongest S2K GnuPG offers. The passphrase prompt comes from GnuPG's
# own pinentry, in your terminal or a dialog; this script never sees it.
tar -C "$WORK/out" -cf - . | gpg --symmetric --cipher-algo AES256 --s2k-mode 3 --s2k-digest-algo SHA512 \
  --s2k-count 65011712 --no-symkey-cache --output "$backup"
chmod 600 "$backup"
say "Checking the backup opens: GnuPG asks for the backup passphrase once more"
gpg --quiet --no-symkey-cache --decrypt "$backup" 2>/dev/null | tar -tf - >/dev/null ||
  die "The backup didn't open with that passphrase. Nothing was published; run keys.sh again."
cp "$WORK/out/README.txt" "$BACKUP_DIR/README-$(date -u +%Y%m%d)-${FPR: -16}.txt"
ok "Backup in $backup"

say "Storing the GitHub Actions secrets"
put() { gh secret set "$1" --repo "$REPO" <"$2" >/dev/null || die "Couldn't set the secret $1."; }
put RELEASE_GPG_PRIVATE_KEY "$WORK/out/release-key-SECRET.asc"
put RELEASE_GPG_PASSPHRASE "$WORK/out/gpg-passphrase.txt"
base64 <"$WORK/out/android-release.p12" | tr -d '\n' >"$WORK/out/android-release.p12.b64"
put ANDROID_KEYSTORE_B64 "$WORK/out/android-release.p12.b64"
put ANDROID_KEYSTORE_PASSWORD "$WORK/out/android-keystore-password.txt"
printf '%s' "$ALIAS" >"$WORK/out/alias.txt"
put ANDROID_KEY_ALIAS "$WORK/out/alias.txt"
ok "Secrets stored"

say "Publishing the public key in the repository"
cp "$WORK/out/release-key.asc" docs/release-key.asc
printf '%s\n' "$FPR" >docs/release-key.fingerprint
printf '%s\n' "$APK_CERT" >docs/android-signing-certificate.sha256
chmod 644 docs/release-key.asc docs/release-key.fingerprint docs/android-signing-certificate.sha256
git add docs/release-key.asc docs/release-key.fingerprint docs/android-signing-certificate.sha256
git commit -S --quiet -m "docs(release): publish the release signing key

OpenPGP $FPR ($UID_NAME <$UID_EMAIL>), Ed25519, expires in 3 years.
Android signing certificate SHA-256 $APK_CERT."
git push --quiet origin main || die "Couldn't push; push main yourself (the key files are committed)."
ok "docs/release-key.asc committed and pushed"

say "Uploading the public key to keys.openpgp.org"
token="$(jq -n --rawfile k docs/release-key.asc '{keytext: $k}' |
  curl -fsS -H 'Content-Type: application/json' --data @- https://keys.openpgp.org/vks/v1/upload | jq -r .token)" || token=""
if [[ -n "$token" && "$token" != null ]]; then
  jq -n --arg t "$token" --arg a "$UID_EMAIL" '{token: $t, addresses: [$a]}' |
    curl -fsS -H 'Content-Type: application/json' --data @- https://keys.openpgp.org/vks/v1/request-verify >/dev/null &&
    ok "Uploaded; keys.openpgp.org emailed $UID_EMAIL a link to confirm the address" ||
    printf '  Uploaded, but asking for the confirmation email failed; do it at https://keys.openpgp.org/upload\n'
else
  printf '  Upload failed; upload docs/release-key.asc at https://keys.openpgp.org/upload\n'
fi

echo
ok "Done. Release key $FPR; Android certificate $APK_CERT."
echo "  Keep the backup passphrase safe. The next release (./scripts/release.sh) signs with these keys."
