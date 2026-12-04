# Privacy

FashionablyQuick has no account, no analytics, no ads, no tracking and no crash reporting. Here
is everything that leaves your device, and when.

| What | When | Where it goes | What it contains |
| --- | --- | --- | --- |
| Sync | When you connect a server and while syncing | The FashionablyQuick server you chose | Encrypted changes and photos. The server learns sizes, timing and which of your devices sent them, never their contents ([encryption.md](encryption.md#what-isnt-encrypted)). |
| Friend shares | When you share | The same server | Encrypted for your friend's devices only. |
| Notifications | Only if you turn them on | Your server, then Google, Mozilla, Apple or Microsoft (browsers) or your UnifiedPush distributor (Android) | An empty "something arrived" message. No closet data. |
| Inspiration | Only when you tap Explore | Wikimedia Commons and Openverse | The words you typed and the filters you chose. Never your photos or closet. |
| Update checks | Once a day in the desktop and Android apps (can be turned off), or when you check | GitHub | A normal request for the list of releases, with the app's name and version as its user agent. |
| Backups to your storage | When you set storage up | The SFTP, WebDAV, HTTP or S3 storage you configured | Encrypted backup files. |
| Downloads of the background-removal model | The first time it's needed, from your server | Your server | Nothing about you. |

**Photos never leave the device for processing.** Background removal and color detection run on
your device. **Location metadata** is removed from photos when you add them.

**The server operator** can see which invite codes were used, how much storage each closet uses,
its devices and when they were last seen, and nothing else. Server logs never include closet
data, passwords or tokens.

**On your device**, the closet is encrypted at rest; its key is in the system keystore (or sealed
with your passphrase). Your browser or operating system's own backups may include the encrypted
files.

**Removing everything:** in the app, Settings → Data lets you delete the closet on this device;
the install scripts' `--uninstall --purge` (or `-Uninstall -Purge`) removes the app and its data.
The server operator can remove a closet's encrypted data from the server.

Questions or concerns: open an issue, or for security matters see [SECURITY.md](../SECURITY.md).
