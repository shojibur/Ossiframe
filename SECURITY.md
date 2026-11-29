# Security policy

## Reporting a vulnerability

Report vulnerabilities privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability** ([direct link](https://github.com/shojibur/Ossiframe/security/advisories/new)). Do not open a public issue, pull request or discussion for a vulnerability.

Include the affected version or commit, the app (Doctor, Deploy, a generated app or the generator), steps to reproduce and the impact you expect. Do not include real server addresses, keys or passwords. If you need to show output, replace them first.

Ossiframe is maintained by volunteers. Reports are acknowledged and handled as time allows. There is no bug bounty.

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |
| Earlier commits | No. Update to the latest release |

## Scope

In scope: the Ossiframe crates, modules, apps, starter template and generator in this repository.

Out of scope: vulnerabilities in third-party dependencies (report them upstream; tell us if Ossiframe is affected), the servers you manage with Ossiframe, and AI providers you configure.

## Security model

What Ossiframe guarantees, and what it does not, is described in [docs/security.md](docs/security.md). Unverified behaviour is listed in [docs/known-limitations.md](docs/known-limitations.md).
