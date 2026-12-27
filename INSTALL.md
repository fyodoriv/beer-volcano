# Install or update

## Requirements

- Apple silicon Mac with macOS 13 or later and a compatible [Docker Desktop](https://docs.docker.com/desktop/setup/install/mac-install/) in Applications. Start its default local engine.
- [Plex Media Server](https://www.plex.tv/media-server-downloads/) on the same Mac for the Plex window.
- A NordVPN subscription with [manual setup service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup).
- To build, install Xcode Command Line Tools, Python 3 and `rsvg-convert`. Homebrew provides the last tool through `brew install librsvg`.

## Verify your first download

Download the named source ZIP from the [latest release](https://github.com/fyodoriv/pastafarian-play/releases/latest). Use the current [GitHub CLI](https://cli.github.com/) signed in to GitHub. In the download folder, run these commands together. They verify the exact release asset and the workflow that built it.

~~~sh
(
  set -eu
  repo=fyodoriv/pastafarian-play
  tag=$(gh api "repos/$repo/releases/latest" --jq 'select(.immutable) | .tag_name')
  test -n "$tag"
  asset="Pastafarian-Play-$tag-source.zip"
  gh release verify-asset "$tag" "$asset" -R "$repo"
  gh attestation verify "$asset" --repo "$repo" --deny-self-hosted-runners \
    --signer-workflow "$repo/.github/workflows/ci.yml" --source-ref refs/heads/main \
    --source-digest "$(gh api "repos/$repo/commits/$tag" --jq .sha)"
)
~~~

Extract the archive only if both checks pass. Continue with [Build from source](#build-from-source).

## Verify an update

Use **Watch → Custom → Releases** on GitHub for notifications. From a trusted copy of this repository, use a current [GitHub CLI](https://cli.github.com/) signed in to GitHub and Python 3.

~~~sh
bash scripts/update.sh
~~~

The command checks the latest immutable release, the archive's GitHub provenance, its commit on the main workflow and its SHA-256 checksum. It extracts verified source into a new folder in Downloads. It never executes the download or changes your installed app. If verification fails, keep your current copy and check [security guidance](SECURITY.md).

Review the changes and run the build commands below from the verified folder. The attached source ZIP is the verified asset. GitHub also generates separate, generic source archives.

## Build from source

From the extracted source folder or a Git checkout, run the following.

~~~sh
bash scripts/setup.sh
open "$(cat build/latest)"
~~~

The setup script prints the app path and finishes with the doctor check. Move **Pastafarian Play.app** to Applications if desired. The build is local and ad hoc signed. Keep your Mac’s security settings enabled.

When updating, stop the media apps and quit the menu before replacing the app. Keep the previous bundle until the new build passes the checks. If the pinned images or settings changed, repeat **Set up NordVPN** while stopped.

## First session

Read the [authorized-use rules](README.md#before-you-request-anything). Leave services stopped if the existing queue, monitored releases or sources may include material you cannot download and share. Do not connect automatic watchlist imports. They can submit requests outside the confirmation panel.

1. Choose **Pastafarian → Set up NordVPN** in the menu bar. Paste the service username and password into the native fields. Never share either value in a chat, issue, log or command.
2. Click **Start media apps**. The initial image downloads can take several minutes. Wait for **Running** and **Download apps · Protected**. The Mac VPN is controlled separately.
3. Open **Guide** in the menu. Follow its steps to set local logins, add authorized sources and subtitle providers, and point Plex at the Movies and TV Shows folders inside **Movies → Pastafarian Play**.
4. Use **Open Plex** to sign in. Select **Downloads** to check activity. Search inside this panel. Review one movie or season and confirm your permission to download and share it. Choose **Cancel** if unsure. The normal browser player remains available through **Open in Browser**.

## Verify a build

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a full Git checkout with Gitleaks 8.30.1 or newer. Review [the pinned images](resources/Dockerfile) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, run `python3 scripts/pins.py` and pull the printed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. It checks the app, permission and cancellation controls, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

## Optional agent setup

Ask whether the goal is use or contribution. Compare [the command](commands/pastafarian-play.md) with any existing copy before merging changes. Preview `agentbrew sync --dry-run` before deploying `/pastafarian-play`. Run the doctor and offer a draft issue or PR for problems. See [CONTRIBUTING.md](CONTRIBUTING.md).

Agent integrations have not been verified across Claude Code, Codex, OpenCode, Orca, Kimi, OpenHands or aider. The native app works without an agent.
