# User guide
How to use Ossiframe Doctor and Ossiframe Deploy. A feature marked **Not verified** is implemented but has not run on a real server. The status words are explained in [Compatibility](compatibility.md).
- **Doctor** reads a server and reports on it. It cannot change the server. See [security.md](security.md#doctor-guarantees).
- **Deploy** installs base software and deploys applications, after you approve a plan. It also has Monitoring, Logs, Terminal, Files and Tunnels.
Both apps keep their data on your computer and need no account. The only outside service they contact is the AI provider you choose, if you set up the optional assistant.
## Install and first run
Download, verify and open an app as described in [install.md](install.md). Builds are for macOS on Apple Silicon. The first launch needs **Open Anyway** in System Settings, because the build is not notarized.
## Server prerequisites
<!-- #region server-prerequisites -->
| Need                    | For                                                                                          |
| ----------------------- | -------------------------------------------------------------------------------------------- |
| Ubuntu 24.04 LTS        | Everything. Ubuntu 26.04 is not verified.                                                    |
| SSH access with a key   | Connecting. Password login is implemented but not verified.                                  |
| Passwordless sudo       | Deploy provisioning and application deployment only. Doctor needs no sudo.                   |
| SFTP subsystem          | Files. OpenSSH on Ubuntu enables it by default.                                              |
| `AllowTcpForwarding`    | Tunnels. If sshd sets it to `no`, tunnels are refused.                                       |
| `adm` or `systemd-journal` group | Logs. Files under `/var/log` need `adm`. The journal needs `adm` or `systemd-journal`. Ossiframe does not use sudo for logs. |

Passwordless sudo is root-equivalent. Use it only on servers you control.
<!-- #endregion server-prerequisites -->
## Add a server
<!-- #region add-a-server -->
1. Choose to add a server and fill in the form:
   - **Name**: a label for you.
   - **Host (IP or DNS name)** and **Port**.
   - **Username**.
   - **Authentication**: **Private key file** or **Password**. For a key, choose one of the private key files found in `~/.ssh` on your computer, or choose **Other path…** and type an absolute path or `~/…`. Only the file names are listed; Ossiframe never reads or sends the key itself here, and the file stays where it is.
2. Select the server and connect. The app asks for the password or key passphrase. Tick **Save in the OS keychain after a successful login** to avoid being asked next time.
Secrets are stored only in the macOS login keychain, never in the app's database. Changing authentication deletes the saved secret. Changing the host or port disconnects the server and removes its pinned host key, so you verify the fingerprint again. Removing a server deletes its profile, pinned key and saved secret from your computer. It does not touch the server.
Encrypted keys (the passphrase prompt) and the changed-host-key flow have not been run on a real server.
<!-- #endregion add-a-server -->
## Trust a host key
<!-- #region trust-a-host-key -->
On the first connection the app shows the server's fingerprint and sends nothing yet. Compare it with your provider's console, or run `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub` on the server. Choose **Trust and connect** only if they match. The key is then pinned.
If a later connection shows **Host key changed**, the app blocked it before sending any credential. The server may have been reinstalled, or someone may be intercepting the connection. Close the dialog unless you know why it changed. To accept the new key, choose **Review replacement**, type the host name, and choose **Replace pinned key**.
<!-- #endregion trust-a-host-key -->
## Doctor
<!-- #region doctor -->
1. Connect to a server and open **Overview**.
2. Choose **Run assessment**. The steps run in order. You can cancel.
3. Read the results.
   - **Overview** shows counts by severity and the top findings.
   - **Diagnostics**, **Security**, **Network**, **Services** and **Software** show the checks and evidence behind each result. You can filter by outcome, severity and category, and search.
   - Each check has an outcome: **passed**, **finding** (with a severity from info to critical), **not applicable**, or **not assessed**. *Not assessed* covers checks that were unavailable, incomplete or failed, for example because a file needs root. It is not a pass. An empty findings list does not mean the server has no problems.
4. Open **Reports** to prepare a snapshot of the latest assessment. Choose JSON or HTML, optionally tick **Omit connection address**, then export. The save dialog is opened by the app. Reports contain hostnames, service names, package versions, ports, process names and file paths. They do not contain passwords, passphrases, key files or paths, or the SSH username. They are not anonymized. Review a report before you share it.
Assessment results are kept in memory. They are marked as possibly out of date when the connection drops. **Verified live** on one Ubuntu 24.04 server: [s03](verification/s03-ossiframe-doctor.md).
Doctor runs predefined read-only commands as your SSH user. It has no terminal, file access, tunnels, provisioning or deployment.
<!-- #endregion doctor -->
## Deploy: provision a server
<!-- #region deploy-provision-a-server -->
Provisioning installs the base stack: NGINX, PHP 8.3 with PHP-FPM, Composer, MySQL, Git, and optional Redis and Certbot, from the Ubuntu archive. The pages are tabs under **Provisioning**, in this order.
1. **Software.** Choose **Check the server** (a read-only preflight, also on the Preflight tab), then tick the components to add.
2. **Preflight.** Shows blockers, warnings and package sources. Installing is blocked until blockers are fixed. A common blocker is a sudo that needs a password.
3. **Plan.** Choose **Review install plan**. The plan lists packages, expected service changes, steps, privileges and limitations. A plan expires, and nothing changes if it does. Create a new one.
4. **Approve.** Choose **Review and approve…** and confirm. Approving starts changes on the server. Ossiframe runs only the plan you reviewed.
5. **Operation.** Shows progress and the result of each step. History and Operation stay readable while disconnected.
6. **History.** Lists past operations and their recorded details.
**Partly verified:** one full install ran on a fresh Ubuntu 24.04 server ([s04](verification/s04-infrastructure-provisioning.md)). The recovery paths have not run.
### Unknown outcome
If the connection drops during an operation, Ossiframe cannot know whether the remote command finished. The operation becomes **Unknown outcome**. It is never retried automatically. On the Operation tab:
- **Reconcile** reads the server and reports what it can prove.
- **Mark resolved after inspection…** closes the operation as failed after you inspected the server. It does not repair or retry anything. For package installs, it refuses while an apt or dpkg process runs, a package lock is held, or an Ossiframe step unit is still active.
### The remote lock
Ossiframe takes a lock on the server while it runs an operation, so a second Ossiframe instance cannot start another one. The lock is cooperative and stops only Ossiframe, not other tools or people. If the holder is an Ossiframe operation that no longer exists, the Plan tab offers **Release stale lock…**. Use it only after checking that no other Ossiframe installation uses the server.
<!-- #endregion deploy-provision-a-server -->
## Deploy: applications
<!-- #region deploy-applications -->
Open **Applications** in the sidebar. Application records are stored locally and can be viewed while disconnected. Creating or deploying needs a connection and a provisioned server.
### Create an application
Choose **New application**, then pick what you are deploying (Laravel, generic PHP or static HTML) and fill in:
- **Name** and **Short name (slug)**.
- **Domain**. For a quick test on a server with a public IPv4 address, a button can fill in a `<slug>.<server-ip>.sslip.io` name. That depends on the free sslip.io DNS service, and anyone who knows the address can open the site.
- **Repository URL**, **Branch**, and for some types an **Entry file**.
- Options: **Use a MySQL database** and **Disable the NGINX default site**.
Review the plan and approve it, as for provisioning. On an application's Overview tab, **Visit** next to the address opens the site in your default browser. A new site is served over HTTP. See HTTPS below to change that.
An application you removed stays in the list as **Removed**, with its record and releases. Open it and choose **Delete this record** on the Settings tab to take it off the list. That only deletes the local record: the server is not contacted, and the operation history is kept.
<!-- #region deploy-https -->
### HTTPS
On an application's **Settings** tab, **HTTPS** gets a free Let's Encrypt certificate for the application's domain, serves the site over HTTPS and redirects HTTP to it. **Implemented, not yet verified on a real server.**
1. Point the domain's DNS record at the server, and open ports 80 and 443 in your hosting provider's console. Ossiframe cannot see that firewall.
2. Enter a contact email. Let's Encrypt sends expiry notices there. Approving the plan accepts the Let's Encrypt subscriber agreement. Optionally tick **Strict-Transport-Security**, which is hard to undo.
3. Choose **Review HTTPS plan**. The plan checks that the domain resolves to this server, that NGINX is healthy and that a server firewall (`ufw`) allows ports 80 and 443. If Certbot is missing, the plan installs it from the Ubuntu archive, and nothing else.
4. Approve. Ossiframe adds the challenge location to the site, asks Let's Encrypt for the certificate, then writes the HTTPS site. If NGINX rejects a new site file, the previous file is restored. A certificate that was already issued stays on the server.
5. The result checks that `https://` answers with a certificate that verifies for the name, that HTTP redirects to it, and that Certbot's renewal timer and a renewal test work. A failing renewal test is a warning: the certificate is valid but may not renew.
Certbot renews the certificate by itself. **Disable HTTPS** serves the site over HTTP again and keeps the certificate. Removing the application deletes its certificate. Ossiframe never reads the certificate's private key. Names such as `sslip.io` are shared and may be refused or rate limited by Let's Encrypt: use a domain you own.
<!-- #endregion deploy-https -->
### Private repositories and deploy keys
Use an SSH URL such as `git@github.com:owner/repo.git`. Private HTTPS repositories are not supported. The **Deploy** tab (or the Repository tab) guides you:
1. Copy the public key. The app generates the key on the server. The private key never leaves it.
2. Add it to the repository as a deploy key at your Git host.
3. Choose **Check access**. The result says whether the key works, the branch exists, or what failed.
4. Deploy.
If the Git host is not one Ossiframe knows, it shows the host's fingerprint for you to confirm before anything is created. Git uses only pinned host keys.
### Environment values
The **Environment** tab reads the app's `.env` from the server each time. Values are hidden. You can add, change or remove a value. Each change goes through the review and approval dialog. Plans that carry secrets are held in memory only. If the app restarts before you approve, create the plan again.
### Releases, redeploy and rollback
- **Deploy** creates a new release from the branch (optionally another branch for this deploy only). **Run database migrations** is off by default. Migrations cannot be undone by a rollback.
- **Releases** lists the last few releases. Choose a previous one to roll back. Rollback switches the code only.
- A failed check after the switch leaves the new release live. The Overview offers a rollback.
- Deployments are manual. Each one needs your approval.
### Settings and removal
The **Repository** tab changes the branch, or the URL within the same host and access type. The **Settings** tab has the danger zone: **Remove application**, with optional, permanent choices to drop the database and its user and to delete the application files and Linux user. Type the application's slug to confirm.
**Partly verified:** one static site ran ([s05](verification/s05-application-deployment.md)). Laravel with a database, private repositories, redeploy, rollback and removal have not.
<!-- #endregion deploy-applications -->
## Opt-in tools
<!-- #region opt-in-tools -->
These tools are in Deploy. Doctor has Monitoring and Logs but not Terminal, Files or Tunnels. Each is only partly verified: [Compatibility](compatibility.md) lists what ran. [Security](security.md#opt-in-tools) describes the safety design.
### Monitoring
Live CPU, load, memory, disk, network and process figures, polled at 2, 5, 10 or 30 seconds. Polling pauses when the page is hidden. History stays in memory. Process CPU is approximate. Doctor has this page too.
### Logs
Choose a source (Journal, NGINX access, NGINX error, PHP-FPM, MySQL error), set filters, and choose **Load**. **Live tail** follows new lines. You can copy lines or save them. The buffer keeps the newest 5,000 lines. Lines are read with your SSH user's permissions, so a source can show "Log not available" with a hint about the `adm` or `systemd-journal` group. Logs can contain sensitive data. Doctor has this page too.
### Terminal
**Open terminal** gives you a shell on the server over the existing SSH connection. It runs whatever you type, as your SSH user. It does not use plans or approval, and Ossiframe does not track what you change. Pasting several lines asks for confirmation first. Sessions close on disconnect or when the host key changes.
### Files
Browse the server's files over SFTP. The mode selector starts at **Read-only** every time you connect. Choose **Read and write** to create folders, upload, rename, move or delete.
- Changes apply directly as your SSH user. Ossiframe does not track or undo them.
- Delete removes files, symbolic links and empty folders only, after you type the name.
- Changes to `~/.ssh` and to folders containing it are refused, to protect your SSH access. This is best-effort.
- Replacing an existing file asks for confirmation. The old content is not kept.
- Previews are plain text, up to 256 KiB.
### Tunnels
A tunnel forwards a port on your computer to a destination reached through the server, for example a MySQL port. Choose **New tunnel**, set a local port, a remote host and a remote port, then **Start**.
- The local port listens on `127.0.0.1` only. Any program on your computer can use it while it runs.
- **Tunnels are not read-only.** A database or admin client used through a tunnel can change the remote service, and Ossiframe does not see or track that traffic.
- Tunnels do not start automatically and do not reconnect. They stop when the server disconnects or the app exits.
<!-- #endregion opt-in-tools -->
## AI assistant (optional)
<!-- #region ai-assistant-optional -->
The assistant is off until you add a provider key. It works with your own key for Anthropic, OpenAI or Amazon Bedrock. Ossiframe has no account or AI service of its own.
1. Open the AI settings, choose the provider and a model, and paste your API key. The key goes into the macOS keychain and is not shown again. **Test connection** sends one fixed question, with no server data and no tools, and tells you whether the key, region and model work. The model field suggests ids but accepts any.
   - **Amazon Bedrock** needs a Bedrock API key from the AWS console, an AWS region such as `us-east-1`, and a model or inference profile id that is enabled in your account and supports tool use. Requests go to `bedrock-runtime.<region>.amazonaws.com`, and consent is asked again if you change the region.
2. The first time you ask something for a server, a consent dialog lists what is sent. Options: **Hide server address and hostname** (on by default) and **Also allow service and NGINX logs** (off by default, because logs can contain sensitive data). Nothing is sent until you choose **Accept**.
3. Use **Analyze with AI** or the assist buttons, or ask a question.
What is sent: the context you chose, and results of read-only checks the AI asks Ossiframe to run. Not sent: `.env` values, database passwords, API keys, private keys, the SSH key path, or the SSH username. Secret masking in log lines is best effort and can miss a secret. Opening a page or finishing a scan never contacts a provider. The assistant never runs commands it suggests. Full details: [security.md](security.md#ai-assistant-data-flow-optional).
The assistant is **not verified** with a real provider key for any of the three providers ([known limitations](known-limitations.md)).
<!-- #endregion ai-assistant-optional -->
## Troubleshooting
<!-- #region troubleshooting -->
| Symptom | What to do |
| ------- | ---------- |
| **Host key changed** dialog | The server presented a different key than the pinned one. Check why (reinstall, new server at the same address, or interception). Replace the pinned key only if you know the cause. |
| Preflight says sudo needs a password | Deploy uses only passwordless sudo. Configure `NOPASSWD` for the SSH user, knowing it is root-equivalent, or use another user. |
| Preflight says the user may not run sudo | Use a user with passwordless sudo. |
| Keychain error, or a prompt that does not appear | The login keychain may be locked. Unlock it in Keychain Access and try again. |
| Logs show "Log not available" with a permission hint | Add the SSH user to the `adm` group (files) or `adm` or `systemd-journal` (journal), then reconnect. Ossiframe does not use sudo for logs. |
| A tunnel is refused ("the server does not allow port forwarding") | `AllowTcpForwarding` is `no` in the server's sshd configuration. Change it on the server, or do not use tunnels there. |
| Files cannot open | The server must provide the SFTP subsystem for your SSH user. |
| **Unknown outcome** on an operation | Open Provisioning → Operation. Run **Reconcile**. If it cannot decide, inspect the server (for packages: `dpkg --audit` and running apt processes). Then use **Mark resolved after inspection…**. Nothing is retried for you. |
| A plan expired | Nothing changed. Create a new plan. |
| An application create failed and its name is taken | A failed create keeps its slug. Remove the application and create it under a different slug. |

More: [known-limitations.md](known-limitations.md).
<!-- #endregion troubleshooting -->
