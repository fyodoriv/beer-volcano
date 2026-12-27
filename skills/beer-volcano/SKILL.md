---
name: beer-volcano
description: Set up Beer Volcano, check its VPN status, open Plex or guide a movie or TV request on a Mac. Use for the Beer Volcano source preview and upgrades from Pastafarian Play.
---

Handle the computer steps. Give the user a short status and one next action. Keep credentials in the native dialog. Never request them in chat, shell arguments, files or logs. Never change the Mac VPN. An install, check or open request does not authorize starting or stopping transfers.

## First use

Use the trusted project folder. From this skill, resolve the real path of SKILL.md and go up three directories to the checkout. Confirm it contains scripts/agent.py and INSTALL.md. If the skill was copied alone, use an existing trusted preview checkout. If none exists and setup was requested, follow the checkout instructions in [INSTALL.md](../../INSTALL.md) from the [preview branch](https://github.com/fyodoriv/beer-volcano/tree/feature/authorized-media). Review the source before executing it.

1. Run `python3 scripts/agent.py check`. With no goal, report this result. If the user wants to contribute, follow CONTRIBUTING.md and skip installation.
2. For setup, resolve missing prerequisites using INSTALL.md. If Docker Desktop is already installed but stopped, open it and recheck. Keep existing installs and skills. Run `python3 scripts/agent.py setup`. It checks dependencies, reuses a verified app or builds a missing one, and links this skill. Keep the checkout in place. Do not repeat a blocked action without resolving its cause.
3. If the result is **setup**, let the user type the two NordVPN service credentials into the Mac dialog and choose **Save setup**. If the menu is already open, use **Set up NordVPN** there. After they finish, run the check again. Only **off** or **on** confirms configuration. Setup alone cannot verify a working tunnel.
4. For a new library, open **Media folders**. Help add Movies and TV Shows in Plex. Use the paths the app shows. Sign-in and decisions about sources and permissions stay with the user. Leave transfers off after setup.

## Everyday use

- To open Plex, run `python3 scripts/agent.py open`. Existing media plays with transfers off. The Mac window contains **Downloads** and **Activity**.
- For a direct session request, use the verified app in Applications or the user's Applications. Its `Contents/MacOS/BeerVolcano` executable lists menu controls with `--action actions`. Read `--action status` first. Only on explicit request, use `--action start` or `--action stop` once and verify status again. Keep the menu running. Starting may resume the queue and uploads. If rights are unclear, leave transfers off.
- Report download protection separately from the Mac VPN. If the app cannot confirm protection, stop the workflow and use INSTALL.md. Never bypass the firewall.
- For a movie or season, open Downloads, find the title and check the year. Leave the rights confirmation to the person for each request. Never automate it. Do not add unverified sources. Check Activity before retrying.
- Use **Guide** for the optional local invitation editor. Saving and sharing stay with the organizer.
