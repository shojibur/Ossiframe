#!/usr/bin/env bash
# Checks that Ossiframe Doctor stays read-only at the dependency level: no mutating module, and no
# terminal, file-access or tunnel module or feature (ADR-0008, ADR-0009, ADR-0010).
# Used by CI (.github/workflows/ci.yml) and by the Kiro hook in .kiro/hooks/scripts/.
# Reads Cargo metadata only; it compiles nothing and contacts no server.
set -euo pipefail
cd "$(dirname "$0")/.."

tree="$(cargo tree -p ossiframe-doctor -e normal)"
features="$(cargo tree -p ossiframe-doctor -e features)"
fail=0

deny() { # <text> <extended regex> <message>
  if printf '%s\n' "$1" | grep -E "$2"; then
    echo "error: $3" >&2
    fail=1
  fi
}

deny "$tree" 'ossiframe-mod-(app-deploy|ubuntu-provisioning)' "Doctor depends on a mutating module"
deny "$tree" 'ossiframe-mod-ssh-terminal' "Doctor depends on the terminal module"
deny "$features" 'feature "terminal"' "Doctor enables a terminal feature"
deny "$tree" 'ossiframe-mod-ssh-filesystem|russh-sftp' "Doctor depends on SFTP file access"
deny "$features" 'feature "(sftp|files)"' "Doctor enables a file access feature"
deny "$tree" 'ossiframe-mod-ssh-tunnel' "Doctor depends on the tunnel module"
deny "$features" 'feature "(forward|tunnels)"' "Doctor enables a forwarding feature"

if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "Doctor dependency boundary: ok"
