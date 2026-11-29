# Install Ossiframe Doctor and Ossiframe Deploy
Builds are for macOS on Apple Silicon (M1 or later). Intel Macs, Linux and Windows are not built. No release has been published yet, so there is nothing to download until the first release.
- **Ossiframe Doctor**: read-only discovery and audit of Ubuntu servers.
- **Ossiframe Deploy**: installs base software on Ubuntu servers and deploys applications. It runs commands as root, through passwordless sudo, on servers you approve.
Both apps are local-first: no account, no Ossiframe backend, no subscription. For what to do after installing, see the [user guide](user-guide.md).
## 1. Download
From the project's [GitHub Releases](https://github.com/shojibur/Ossiframe/releases), download these files:
- `Ossiframe-Doctor_<version>_aarch64.dmg` or `.app.zip`
- `Ossiframe-Deploy_<version>_aarch64.dmg` or `.app.zip`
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
How the build is signed depends on how the maintainer built the release ([release.md](release.md)):
- **Ad-hoc signed (default).** The release workflow signs with an ad-hoc identity and does not notarize. macOS blocks the first launch with a warning that it cannot check the app.
- **Developer ID signed and notarized.** Only when the release was built with the Apple signing secrets. The release notes say which kind a release is.
For an ad-hoc build:
1. Try to open the app once, and close the warning.
2. Open System Settings → Privacy & Security.
3. Under Security, next to the message about the blocked app, click **Open Anyway**, and confirm.
After that, the app opens normally.
**Not verified** (release blocker, see [known-limitations.md](known-limitations.md)): the exact Gatekeeper wording on current macOS, the behaviour of a notarized build, and the keychain prompts on a downloaded build. A release dry run is required first ([release.md](release.md)).
## Keychain
The apps store SSH key passphrases, passwords and optional AI keys only in your macOS login keychain. They never write secrets to their database or logs. macOS may ask you to allow access the first time an app reads a saved secret. Choose **Always Allow** only if you trust the build you verified above.
**Not verified:** whether an ad-hoc signed build asks again after each update.
## Where data lives
| App    | Local data                                            | Keychain service       |
| ------ | ----------------------------------------------------- | ---------------------- |
| Doctor | `~/Library/Application Support/dev.ossiframe.doctor/` | `dev.ossiframe.doctor` |
| Deploy | `~/Library/Application Support/dev.ossiframe.deploy/` | `dev.ossiframe.deploy` |
- The data folder holds a SQLite database: `doctor.sqlite3` for Doctor, `deploy.sqlite3` for Deploy. It stores server profiles and pinned host keys, plus, for Deploy, operation history and application records. It holds no secrets.
- Keychain items sit under the service name above. A saved SSH password or passphrase is an item named with a random identifier. An AI provider key is an item named `ai-key:anthropic` or `ai-key:openai`, and exists only if you add one. Each app has its own keychain service, so the two apps never share a key.
- Deploy's per-app database passwords and deploy keys are not stored on your computer. They live on the server.
## Uninstall
1. Quit the app and delete it from Applications.
2. Delete its data folder from the table above.
3. In Keychain Access, search for the service name from the table above and delete those items.
Servers are not changed by uninstalling. Applications that Deploy set up keep running. The pinned SSH host keys are in the database you deleted, so a reinstalled app asks you to trust each server again.
## Known limitations
See [known-limitations.md](known-limitations.md).
