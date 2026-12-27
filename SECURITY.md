# Security policy

Report a suspected security problem through [private vulnerability reporting](https://github.com/fyodoriv/pastafarian-play/security/advisories/new). Include the release tag, macOS version and a minimal example using test data. Omit service credentials, media names, local paths and raw logs. If a credential was published, revoke it at the provider first.

## Local data

The paths below apply to new installations. [Existing installations](INSTALL.md#upgrading-from-pastafarian-play) keep their original paths. The optional invitation editor runs in the local guide page. It sends no messages. Anyone with the exported text file can read it. Use public details only.

- The app saves NordVPN service credentials in **unencrypted, owner-only files** under `~/Library/Application Support/Noodly Play`. Protect that folder and its backups. Never share its contents.
- Your media stays under `~/Movies/Noodly Play`. No accounts, indexers, media or personal library settings ship with the source.
- The media service interfaces listen on loopback. Other users on the same Mac may reach them. Set local logins and use a trusted Mac.

## VPN scope

The app checks the gateway and firewall before starting the workers. It checks their network configuration and schedules a guard every 30 seconds while running. The guard requests a stop if verification fails. Keep the menu open while the services run. Confirm **Stopped** before quitting.

The dedicated VPN covers the five media services. Plex and Docker image downloads use your Mac’s connection. The app does not change the Mac VPN. A protected network indicator says nothing about permission to download or share a file.

## Supported updates

Use the [preview build instructions](INSTALL.md#build-the-preview) for this branch. Once a verified source ZIP appears in [Releases](https://github.com/fyodoriv/pastafarian-play/releases), [verify and install updates](INSTALL.md#updates) manually. Fixes target the default branch. Older builds have no separate maintenance stream. Keep macOS, Docker Desktop and Plex Media Server updated separately.

The preview configures Dependabot to check the service image manifest daily and GitHub Actions weekly. Review each proposed digest against its publisher and test offline before merging. These checks do not inventory every package inside an image. Check upstream advisories for [Gluetun](https://github.com/qdm12/gluetun/security) and [LinuxServer](https://www.linuxserver.io/) as well. Keep the checksum for the history scanner in sync with its official release.

## Release controls

These checks and update schedules apply once their configuration reaches the default branch.

Pull requests run read-only checks. A push to main must pass history and source checks, the Apple silicon build and the service image checks before the publishing job can run. Only that job can write releases and request build provenance. GitHub locks published release assets. Fixes ship under a new tag.

The full local test also runs services on an isolated Docker network without live credentials. Hosted builds check the generated configuration and image availability separately. If the LinuxServer registry is unavailable, CI can fetch the identical digest from its Docker Hub mirror. The app keeps the configured registry. Neither test establishes that a live provider is connected. Keep the app's VPN guard enabled. Stop the services if the VPN check fails.
