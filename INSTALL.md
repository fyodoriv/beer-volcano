# Install or update

## Requirements

- Apple silicon Mac with macOS 13 or later and a compatible [Docker Desktop](https://docs.docker.com/desktop/setup/install/mac-install/) in Applications. Start its default local engine.
- [Plex Media Server](https://www.plex.tv/media-server-downloads/) on the same Mac for the Plex window.
- A NordVPN subscription with [manual setup service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup).
- To build, install Xcode Command Line Tools, Python 3 and `rsvg-convert`. Homebrew provides the last tool through `brew install librsvg`.

## Build from source

[Download the source](https://github.com/fyodoriv/beer-volcano/archive/refs/heads/main.zip). Review it and open the extracted folder. Ask your agent **Set up Beer Volcano.** Or run this command there.

```sh
./setup
```

The installer runs the doctor, checks for Plex Media Server and installs a local build in `~/Applications` if needed. Repeat setup to reuse the app. Setup never starts or stops a transfer. The build is locally signed and has no Apple notarization. Keep macOS security protections on.

When updating, stop the media apps and quit the menu before replacing the app. Keep the previous bundle until the new build passes the checks. If the pinned images or settings changed, repeat **Set up NordVPN** while stopped.

### Upgrading an existing installation

Stop the media services in the previous app and quit its menu before upgrading. Back up the app, settings and media. Keep just one installed copy.

If the previous version used different folder names, move its settings folder to `~/Library/Application Support/Beer Volcano` and its media folder to `~/Movies/Beer Volcano` while stopped. If either destination already exists, stop and check both copies. Never merge or overwrite folders. Update your Plex library paths before scanning. Run **Set up NordVPN** again to refresh the service paths. Check **Media folders** before starting transfers.

## First session

1. Use the setup dialog. If it is closed, choose **Beer Volcano → Set up NordVPN** in the menu bar. Paste the service username and password into the native fields. Never share either value in a chat, issue, log or command.
2. Click **Start media apps**. The initial image downloads can take several minutes. Wait for **Running** and **Download apps · Protected**. The Mac VPN is controlled separately.
3. Open **Guide** in the menu. Follow its steps to set local logins, add authorized sources and subtitle providers, and point Plex at the Movies and TV Shows folders inside **Movies → Beer Volcano**.
4. Use **Open Plex** to sign in. Select **Downloads** to check activity. Click **Download** on a movie page only when ready to add it. The normal browser player remains available through **Open in Browser**.

## Verify a build

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a Git checkout. Review [the pinned images](resources/images.json) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, pull the listed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. It checks the app, title action, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

## Optional agent setup

The [setup skill](skills/beer-volcano/SKILL.md) links to the project folder for Claude Code and Codex during setup. Keep the folder in place. Existing shortcuts are preserved. Use `/beer-volcano` in Claude Code or `$beer-volcano` in Codex to check status. Start a new agent session if the shortcut is missing.

Agent integrations have not been verified across Claude Code, Codex, OpenCode, Orca, Kimi, OpenHands or aider. The native app works without an agent.
