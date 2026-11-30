# Ossiframe Deploy

Deploy installs base software on Ubuntu servers and deploys applications, after you review and approve a plan. Use it only on servers you can rebuild: approved changes run as root through `sudo -n`.

![Deploy Overview before connecting: the saved server, its pinned host key and a Connect button](./assets/screenshots/deploy-not-connected-light.png){.ossi-shot}

*The screenshots on this page are from the release build of Deploy, connected to a disposable Ubuntu 24.04 server. The server address and host key are replaced with placeholders.*

## Add and connect a server

The server form lists the private keys it finds in `~/.ssh`. Choose one, or choose **Other path** to type a path. Saving a password or passphrase to the OS keychain is optional.

![Deploy Add server dialog: name, host, port, user name, and a private key chosen from the keys found in the SSH folder](./assets/screenshots/deploy-add-server-light.png){.ossi-shot}

## Provision a server

<!--@include: ./user-guide.md#deploy-provision-a-server-->

The Software tab shows what is installed, with versions, and lets you tick what to add. Nothing is installed until you review a plan and approve it.

![Deploy Provisioning, Software tab: Git, NGINX, PHP, PHP-FPM, Composer and MySQL installed with their versions, and Redis not installed](./assets/screenshots/deploy-provisioning-light.png){.ossi-shot}

## Applications

<!--@include: ./user-guide.md#deploy-applications-->

![Deploy Applications: a list with one active static site, its domain, current release and last deploy](./assets/screenshots/deploy-applications-light.png){.ossi-shot}

Choose Laravel, generic PHP or a static site, then give the site its name, domain and Git repository.

![Deploy New application form: the choice of Laravel, PHP or static, then the site name, short name, domain and repository URL](./assets/screenshots/deploy-new-application-light.png){.ossi-shot}

A new site is served over HTTP. To serve it over HTTPS, open the application's **Settings** tab and choose **Enable HTTPS** (see [HTTPS](./user-guide.md#deploy-https)). Opening port 443 alone does not turn HTTPS on.

An application has tabs for its overview, deploys, repository, releases, environment and settings.

![Deploy application detail: the static site's current release, commit, branch and last operation](./assets/screenshots/deploy-application-detail-light.png){.ossi-shot}

## Opt-in tools

<!--@include: ./user-guide.md#opt-in-tools-->

Monitoring shows live metrics with a plain-language health summary.

![Deploy Monitoring in the dark theme: a health summary and live CPU, load, memory, swap, disk and network tiles](./assets/screenshots/deploy-monitoring-dark.png){.ossi-shot}

Files browses the server read-only unless you switch to read and write mode.

![Deploy Files in the dark theme: the folders and links in /var with size, modified time, permissions and owner, in read-only mode](./assets/screenshots/deploy-files-dark.png){.ossi-shot}

Tunnels forward a port on this computer to a port reached from the server. Forwarding is not read-only: the service behind it can change data.

![Deploy Tunnels in the dark theme: a warning about forwarding, and one tunnel listening on a local port for a database port on the server](./assets/screenshots/deploy-tunnels-dark.png){.ossi-shot}

The Assistant is optional and needs your own API key.

![Deploy Assistant in the dark theme, before setup: choose a provider and add an API key](./assets/screenshots/deploy-assistant-dark.png){.ossi-shot}

## Troubleshooting

<!--@include: ./user-guide.md#troubleshooting-->
