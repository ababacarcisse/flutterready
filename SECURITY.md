# Security policy

FlutterReady reads untrusted input (packages from pub.dev and the pub cache), so security issues matter.

## Reporting a vulnerability

Please report vulnerabilities privately with GitHub's "Report a vulnerability" button on the Security tab of the repository, not in a public issue. Include the steps to reproduce and, if possible, a minimal package or archive that triggers the problem. The maintainer will reply as soon as possible.

## Scope

In scope: crashes, hangs or excessive memory use on crafted packages or archives; path traversal; terminal or HTML injection from package contents; anything that makes `ready` run a command or write a file it should not.

The design rules are listed in [docs/architecture.md](docs/architecture.md#security-model).
