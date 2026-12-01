# Install Ossiframe Doctor and Ossiframe Deploy
Builds are for macOS on Apple Silicon (M1 or later). Intel Macs, Linux and Windows are not built. The first release is [v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0).
- **Ossiframe Doctor**: read-only discovery and audit of Ubuntu servers.
- **Ossiframe Deploy**: installs base software on Ubuntu servers and deploys applications. It runs commands as root, through passwordless sudo, on servers you approve.
Both apps are local-first: no account, no Ossiframe backend, no subscription. For what to do after installing, see the [user guide](user-guide.md).
## 1. Download
From the [v0.1.0 release](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0), under **Assets**, download these files:
- `Ossiframe-Doctor_0.1.0_aarch64.dmg` or `Ossiframe-Doctor_0.1.0_aarch64.app.zip`
- `Ossiframe-Deploy_0.1.0_aarch64.dmg` or `Ossiframe-Deploy_0.1.0_aarch64.app.zip`
- `SHA256SUMS`, which lists the SHA-256 checksum of every asset.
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
**v0.1.0 is ad-hoc signed and not notarized** (Apple notarization needs a paid developer account, which this release does not use). macOS therefore blocks the first launch of each app. This is expected. It does not mean the app is malware: macOS shows the message for any downloaded app that Apple has not notarized.

On macOS 26, the maintainer saw this message when opening Ossiframe Deploy for the first time:
> Apple could not verify “Ossiframe Deploy” is free of malware that may harm your Mac or compromise your privacy.

To open the app, after you have checked the download against `SHA256SUMS`:
1. Click **Done** in the warning. Do not click Move to Trash.
2. Open System Settings → Privacy & Security.
3. Scroll to the Security section, find the message about the blocked app, click **Open Anyway**, and confirm with your password if asked.

After that, the app opens normally. Do this once per app.

**Alternative in Terminal.** This removes the download mark from the two apps and skips the prompt:
```sh
xattr -dr com.apple.quarantine "/Applications/Ossiframe Doctor.app" "/Applications/Ossiframe Deploy.app"
```
Only do this for files you verified against `SHA256SUMS`.

**Not verified:** which of these two ways the maintainer used (the message above was seen; the Open Anyway steps are the standard macOS route and have not been recorded step by step), the exact Privacy & Security wording on other macOS versions, the behaviour of a notarized build, and the keychain prompts on a downloaded build.
## Keychain
The apps store SSH key passphrases, passwords and optional AI keys only in your macOS login keychain. They never write secrets to their database or logs. macOS may ask you to allow access the first time an app reads a saved secret. Choose **Always Allow** only if you trust the build you verified above.
**Not verified:** whether an ad-hoc signed build asks again after each update.
## Where data lives
| App    | Local data                                            | Keychain service       |
| ------ | ----------------------------------------------------- | ---------------------- |
| Doctor | `~/Library/Application Support/dev.ossiframe.doctor/` | `dev.ossiframe.doctor` |
| Deploy | `~/Library/Application Support/dev.ossiframe.deploy/` | `dev.ossiframe.deploy` |
- The data folder holds a SQLite database: `doctor.sqlite3` for Doctor, `deploy.sqlite3` for Deploy. It stores server profiles and pinned host keys, plus, for Deploy, operation history and application records. It holds no secrets.
- Keychain items sit under the service name above. A saved SSH password or passphrase is an item named with a random identifier. An AI provider key is an item named `ai-key:anthropic`, `ai-key:openai` or `ai-key:bedrock`, and exists only if you add one. Each app has its own keychain service, so the two apps never share a key.
- Deploy's per-app database passwords and deploy keys are not stored on your computer. They live on the server.
## Uninstall
1. Quit the app and delete it from Applications.
2. Delete its data folder from the table above.
3. In Keychain Access, search for the service name from the table above and delete those items.
Servers are not changed by uninstalling. Applications that Deploy set up keep running. The pinned SSH host keys are in the database you deleted, so a reinstalled app asks you to trust each server again.
## Known limitations
See [known-limitations.md](known-limitations.md).
