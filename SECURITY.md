# Security policy

Report a suspected security problem through [private vulnerability reporting](https://github.com/fyodoriv/pastafarian-play/security/advisories/new). Include the release tag, macOS version and a minimal example using test data. Omit service credentials, media names, local paths and raw logs. If a credential was published, revoke it at the provider first.

## Supported updates

Use the [latest verified source release](https://github.com/fyodoriv/pastafarian-play/releases/latest). Fixes target the default branch. Older builds have no separate maintenance stream. [Verify and install updates](INSTALL.md#verify-an-update) manually. Keep macOS, Docker Desktop and Plex Media Server updated separately.

Dependabot checks the service image manifest daily and GitHub Actions weekly. Review each proposed digest against its publisher and test offline before merging. These checks do not inventory every package inside an image. Check upstream advisories for [Gluetun](https://github.com/qdm12/gluetun/security) and [LinuxServer](https://www.linuxserver.io/) as well. Keep the checksum for the history scanner in sync with its official release.

## Release controls

Pull requests run read-only checks. A push to main must pass history and source checks, the Apple silicon build and the service image checks before the publishing job can run. Only that job can write releases and request build provenance. GitHub locks published release assets. Fixes ship under a new tag.

The full local test also runs services on an isolated Docker network without live credentials. Hosted builds check the generated configuration and image availability separately. If the LinuxServer registry is unavailable, CI can fetch the identical digest from its Docker Hub mirror. The app keeps the configured registry. Neither test establishes that a live provider is connected. Keep the app's VPN guard enabled. Stop the services if the VPN check fails.
