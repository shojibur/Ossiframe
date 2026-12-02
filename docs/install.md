# Install Ossiframe Doctor and Ossiframe Deploy
Builds are for macOS on Apple Silicon (M1 or later). Intel Macs, Linux and Windows are not built. The first release is [v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0).
- **Ossiframe Doctor**: read-only discovery and audit of Linux servers, verified on Ubuntu 24.04.
- **Ossiframe Deploy**: installs base software on Ubuntu 24.04 servers and deploys applications. It runs commands as root through passwordless sudo, on servers you approve.
Both apps need no account, backend or subscription. After installing, see the [user guide](user-guide.md).
## 1. Download
| App | Disk image | Zip |
| --- | --- | --- |
| Ossiframe Doctor | [Ossiframe-Doctor_0.1.0_aarch64.dmg](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Doctor_0.1.0_aarch64.dmg) | [Ossiframe-Doctor_0.1.0_aarch64.app.zip](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Doctor_0.1.0_aarch64.app.zip) |
| Ossiframe Deploy | [Ossiframe-Deploy_0.1.0_aarch64.dmg](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Deploy_0.1.0_aarch64.dmg) | [Ossiframe-Deploy_0.1.0_aarch64.app.zip](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Deploy_0.1.0_aarch64.app.zip) |

Also download [`SHA256SUMS`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/SHA256SUMS), the SHA-256 checksum of every file.
## 2. Verify the download
In the folder with the downloads:
```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
```
Each file you downloaded must print `OK`. Do not open a file that fails.
## 3. Install
- `.dmg`: open it and drag the app to Applications.
- `.app.zip`: double-click to unzip, then move the app to Applications.
## 4. First launch
v0.1.0 is ad-hoc signed and not notarized, so macOS blocks the first launch of each app. This is expected and does not mean the app is malware. On macOS 26 Deploy showed: *Apple could not verify “Ossiframe Deploy” is free of malware that may harm your Mac or compromise your privacy.*

After checking the download against `SHA256SUMS`:
1. Click **Done**, not Move to Trash.
2. Open System Settings → Privacy & Security.
3. Under Security, click **Open Anyway** next to the blocked app and confirm.

Do this once per app. In Terminal, `xattr -dr com.apple.quarantine "/Applications/Ossiframe Deploy.app"` removes the download mark instead; use it only for files you verified.

**Not verified:** other macOS versions, a notarized build, and keychain prompts on a downloaded build.
## Keychain
The apps store SSH key passphrases, passwords and optional AI keys only in your macOS login keychain, never in their database or logs. macOS may ask you to allow access the first time an app reads a saved secret. Choose **Always Allow** only if you trust the build you verified above.
**Not verified:** whether an ad-hoc signed build asks again after each update.
## Where data lives
| App    | Local data                                            | Keychain service       |
| ------ | ----------------------------------------------------- | ---------------------- |
| Doctor | `~/Library/Application Support/dev.ossiframe.doctor/` | `dev.ossiframe.doctor` |
| Deploy | `~/Library/Application Support/dev.ossiframe.deploy/` | `dev.ossiframe.deploy` |
- The data folder holds a SQLite database: `doctor.sqlite3` for Doctor, `deploy.sqlite3` for Deploy. It stores server profiles and pinned host keys, plus, for Deploy, operation history and application records. It holds no secrets.
- Keychain items sit under the service name above. A saved SSH password or passphrase is an item with a random identifier as its name. An AI provider key is `ai-key:anthropic`, `ai-key:openai` or `ai-key:bedrock`, and exists only if you add one. The apps never share a key.
- Deploy's per-app database passwords and deploy keys live on the server, not on your computer.
## Uninstall
1. Quit the app and delete it from Applications.
2. Delete its data folder from the table above.
3. In Keychain Access, search for the service name from the table and delete those items.
Servers are not changed. Applications that Deploy set up keep running. Pinned SSH host keys were in the deleted database, so a reinstalled app asks you to trust each server again.
## Known limitations
See [known-limitations.md](known-limitations.md).
