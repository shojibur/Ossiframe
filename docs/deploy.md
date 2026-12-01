# Ossiframe Deploy

Deploy installs base software on Ubuntu servers and deploys applications, after you approve a plan. Use it only on servers you can rebuild: approved changes run as root through `sudo -n`.

![Deploy Overview before connecting: the saved server, its pinned host key and a Connect button](./assets/screenshots/deploy-not-connected-light.png){.ossi-shot}

*Screenshots are from the release build, connected to a disposable Ubuntu 24.04 server. Server address and host key are replaced with placeholders.*

## Add and connect a server

The server form lists the private keys found in `~/.ssh`. Choose one, or choose **Other path** to type a path. Saving a password or passphrase to the OS keychain is optional.

![Deploy Add server dialog: name, host, port, user name, and a private key chosen from the keys found in the SSH folder](./assets/screenshots/deploy-add-server-light.png){.ossi-shot}

## Provision a server

<!--@include: ./user-guide.md#deploy-provision-a-server-->

The Software tab shows installed components with versions. Nothing is installed until you approve a plan.

![Deploy Provisioning, Software tab: Git, NGINX, PHP, PHP-FPM, Composer and MySQL installed with their versions, and Redis not installed](./assets/screenshots/deploy-provisioning-light.png){.ossi-shot}

## Applications

<!--@include: ./user-guide.md#deploy-applications-->

![Deploy Applications: a list with one active static site, its domain, current release and last deploy](./assets/screenshots/deploy-applications-light.png){.ossi-shot}

Choose Laravel, generic PHP or a static site, then enter the name, domain and Git repository.

![Deploy New application form: the choice of Laravel, PHP or static, then the site name, short name, domain and repository URL](./assets/screenshots/deploy-new-application-light.png){.ossi-shot}

A new site is served over HTTP. For HTTPS, choose **Enable HTTPS** on the application's **Settings** tab (see [HTTPS](./user-guide.md#https)). Opening port 443 alone does not enable it.

![Deploy application detail: the static site's current release, commit, branch and last operation](./assets/screenshots/deploy-application-detail-light.png){.ossi-shot}

## Opt-in tools

<!--@include: ./user-guide.md#opt-in-tools-->

![Deploy Monitoring in the dark theme: a health summary and live CPU, load, memory, swap, disk and network tiles](./assets/screenshots/deploy-monitoring-dark.png){.ossi-shot}

![Deploy Files in the dark theme: the folders and links in /var with size, modified time, permissions and owner, in read-only mode](./assets/screenshots/deploy-files-dark.png){.ossi-shot}

Forwarding is not read-only: the service behind a tunnel can change data.

![Deploy Tunnels in the dark theme: a warning about forwarding, and one tunnel listening on a local port for a database port on the server](./assets/screenshots/deploy-tunnels-dark.png){.ossi-shot}

The Assistant is optional and needs your own API key.

![Deploy Assistant in the dark theme, before setup: choose a provider and add an API key](./assets/screenshots/deploy-assistant-dark.png){.ossi-shot}

## Troubleshooting

<!--@include: ./user-guide.md#troubleshooting-->
