# Install or update

## Requirements

- Apple silicon Mac with macOS 13 or later and a compatible [Docker Desktop](https://docs.docker.com/desktop/setup/install/mac-install/) in Applications. Start its default local engine.
- [Plex Media Server](https://www.plex.tv/media-server-downloads/) on the same Mac for the Plex window.
- A NordVPN subscription with [manual setup service credentials](https://support.nordvpn.com/hc/en-us/articles/19685514639633-How-to-find-your-service-credentials-for-manual-NordVPN-setup).
- Install Xcode Command Line Tools with `xcode-select --install` if needed. They include Git. Install [stable Rust and Cargo](https://rustup.rs/) for source builds. The first build downloads locked crates. The installed app needs no Rust tools.

## Build from source

### Tell your agent

```text
Clone https://github.com/fyodoriv/beer-volcano and run ./setup on my Mac.
```

### Or run this in Terminal

```sh
git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup
```

### What setup does

Both routes download the source into a `beer-volcano` folder and run `./setup`.

- [Checks your Mac](scripts/doctor.sh) for Docker Desktop and the build tools, then looks for Plex Media Server.
- Builds and installs Beer Volcano in `~/Applications` if needed, or reuses a compatible installation.
- Links the [setup skill](skills/beer-volcano/SKILL.md) for Claude Code and Codex without replacing existing shortcuts. Keep the cloned folder for those links.

On first use, enter your NordVPN service credentials only in the **Set up NordVPN** dialog on your Mac. Keep them out of chat. **Setup never starts or stops transfers.**

The build is locally signed and has no Apple notarization. Keep macOS security protections on.

When updating, stop the media apps and quit the menu before replacing the app. Keep the previous bundle until the new build passes the checks. If the pinned images or settings changed, repeat **Set up NordVPN** while stopped.

### Upgrading an existing installation

Stop the media services in the previous app and quit its menu before upgrading. Back up the app, settings and media. Keep just one installed copy.

If the previous version used different folder names, move its settings folder to `~/Library/Application Support/Beer Volcano` and its media folder to `~/Movies/Beer Volcano` while stopped. If either destination already exists, stop and check both copies. Never merge or overwrite folders. Update your Plex library paths before scanning. Run **Set up NordVPN** again to refresh the service paths. Check **Media folders** before starting transfers.

## First session

1. Use the setup dialog. If it is closed, choose **Beer Volcano → Set up NordVPN** in the menu bar. Paste the service username and password into the native fields. Never share either value in a chat, issue, log or command.
2. Click **Start media apps**. The initial image downloads can take several minutes. Wait for **Running** and **Download apps · Protected**. The Mac VPN is controlled separately.
3. Open **Guide** in the menu. Follow its steps to set local logins, add authorized sources and subtitle providers, and point Plex at the Movies and TV Shows folders inside **Movies → Beer Volcano**.
4. Use **Open Plex** to sign in. Select **Downloads** to check activity. Click **Download** on a movie page only when ready to add it. The normal browser player remains available through **Open in Browser**.

### If downloads are unavailable

If startup fails, select **Open guide** and follow **Privacy and troubleshooting**. Check **Download apps** in the Beer Volcano menu. **This Mac** tracks a separate connection.

In the Plex window, **Downloads → Start apps** starts the media services and may resume saved downloads and uploads. If you see **VPN blocked**, check **Set up NordVPN** before selecting **Start apps**. Saving credentials leaves transfers stopped. If a VPN check fails, search stays disabled. After the menu shows **Protected**, select **Refresh** in Downloads to check again.

## Verify a build

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a Git checkout. Review [the pinned images](resources/images.json) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, pull the listed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. It checks the app, title action, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

## Optional agent setup

Use `/beer-volcano` in Claude Code or `$beer-volcano` in Codex to check status. Start a new agent session if the shortcut is missing.

Agent integrations have not been verified across Claude Code, Codex, OpenCode, Orca, Kimi, OpenHands or aider. The native app works without an agent.
