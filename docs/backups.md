# Backups

Backups are files (`.fqbackup`) holding your whole closet (items, photos, outfits, wear history,
measurements and preferences), compressed and encrypted (XChaCha20-Poly1305, format FQB1 in
[encryption.md](encryption.md)). Nobody can read one without a key that opens it.

## What opens a backup

Each backup has a fresh random key, locked by one or two **slots**:

- your closet's backup key, so **any of your paired devices** can restore it;
- a **recovery passphrase** you choose (Argon2id, 256 MiB), so you can restore it **even if you
  lose every device**. Set one in **Settings → Backups**; automatic backups include it from then
  on. Without it, automatic backups open only on your paired devices.

Keep the recovery passphrase somewhere safe and offline. Nobody can recover it for you.

## Making backups

- **By hand:** Settings → Backups → *Back up now*, or *Export* to save a file anywhere.
- **On a schedule:** daily or weekly, keeping the last *N* (1 to 60). In the browser and desktop
  apps they run while the app is open, and a missed one runs when you next open it.
- **In the background on Android:** turn on *Back up in the background*, with *Only on Wi-Fi* and
  *Only while charging* if you like. Android runs them when its conditions allow, even when the
  app is closed. A closet with a passphrase or fingerprint lock can't be backed up unattended
  (nobody is there to unlock it); the app says so.

## Where they go

- **On the device:** the browser's private storage, or the app's data folder.
- **Your own storage**, as well:
  - **SFTP** (desktop and Android apps): user name with a password or private key. The first
    test shows the server's host key fingerprint; check it and keep it, and backups are refused
    if it ever changes.
  - **WebDAV** (Nextcloud, ownCloud, a NAS), **HTTP PUT**, or **S3-compatible** storage (AWS,
    Backblaze B2, Wasabi, MinIO, Cloudflare R2). From a browser these need HTTPS and must allow
    the app's address (CORS). Android's background backups send to SFTP, WebDAV and HTTP; S3
    copies are sent when the app is open.

Storage passwords and keys are kept encrypted on the device. The files they receive are already
encrypted.

## Restoring

**Settings → Backups → Restore**, or **Start from a backup** on a new device. Choose the file,
enter the recovery passphrase if asked, and look at the preview of what it contains. Restoring
**merges**: it adds what's missing and keeps newer changes you've made since; nothing you have is
deleted. JSON exports from 0.1.0 and the server's `/migrate` download restore the same way.

## The server

The sync server holds only ciphertext, so backing it up protects sync history, not readable
closets; see [self-hosting.md](self-hosting.md#backing-up-the-server).
