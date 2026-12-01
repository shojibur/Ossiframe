# Ossiframe Doctor

Doctor reads a server and reports on it. It cannot change the server: it registers no mutating or privileged command, and CI checks this. The guarantees are listed in [Security](./security.md#doctor-guarantees).

![Doctor Overview: uptime, CPU, memory and disk tiles, and an assessment with three findings](./assets/screenshots/doctor-overview-light.png){.ossi-shot}

*The screenshots on this page are from the release build of Doctor, connected to a disposable Ubuntu 24.04 server. The server address and host key are replaced with placeholders.*

## Before you start

<!--@include: ./user-guide.md#server-prerequisites-->

## Add a server

<!--@include: ./user-guide.md#add-a-server-->

## Trust a host key

<!--@include: ./user-guide.md#trust-a-host-key-->

## Using Doctor

<!--@include: ./user-guide.md#doctor-->

### Diagnostics

Every check with its outcome, severity, evidence and what Doctor could not see. Select a row for the explanation and a recommendation. Doctor only advises; it never changes the server.

![Doctor Diagnostics: 13 checks, with the UFW configuration finding selected and its explanation, recommendation, evidence and limitations](./assets/screenshots/doctor-diagnostics-light.png){.ossi-shot}

### Network and services

Listening sockets and systemd services, read as the SSH user. A process is shown as "not visible" when that user may not read it.

![Doctor Network: listening TCP and UDP sockets with their binding and whether the address is private](./assets/screenshots/doctor-network-light.png){.ossi-shot}

![Doctor Services in the dark theme: systemd units with their load, active and enabled state](./assets/screenshots/doctor-services-dark.png){.ossi-shot}

### Monitoring

A plain-language health summary, then live tiles for processor and memory, disk and network, with in-memory history. Rates need two samples in a row.

![Doctor Monitoring: a health summary and live CPU, load, memory, swap, disk and network tiles](./assets/screenshots/doctor-monitoring-light.png){.ossi-shot}

![Doctor Monitoring history: CPU, load average, memory, disk throughput and network throughput charts](./assets/screenshots/doctor-monitoring-history-light.png){.ossi-shot}

### Logs

Journal and log file reads with filters, live tail, copy and export. Lines are shown as plain text and read with the SSH user's own permissions.

![Doctor Logs: journal lines for a server with source, unit, priority, time range and search filters](./assets/screenshots/doctor-logs-light.png){.ossi-shot}

## AI assistant (optional)

<!--@include: ./user-guide.md#ai-assistant-optional-->

![Doctor Assistant before setup: choose a provider and add your own API key, which is stored in the OS keychain](./assets/screenshots/doctor-assistant-light.png){.ossi-shot}

The dark theme follows the system setting or your choice in the sidebar.

![Doctor Overview in the dark theme](./assets/screenshots/doctor-overview-dark.png){.ossi-shot}
