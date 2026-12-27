---
name: beer-volcano
description: Set up Beer Volcano, check its VPN status, open Plex or guide a movie or TV request on a Mac. Use for setup and upgrades.
---

Handle the computer steps. Give the user a short status and one next action. Keep credentials in the native dialog. Never request them in chat, shell arguments, files or logs. Never change the Mac VPN. An install, check or open request does not authorize starting or stopping transfers.

## First use

Use the trusted project folder. Resolve this file and go up three directories to find it. Confirm that the folder contains `setup`, `scripts/agent.py` and INSTALL.md. If the skill was copied alone, use an existing trusted checkout. Follow [INSTALL.md](../../INSTALL.md) for prerequisites.

- For “Set up Beer Volcano”, run `./setup` from the project folder. Resolve any missing prerequisite using INSTALL.md. If Docker Desktop is installed but stopped, open it and retry after it is ready. Keep the folder for subsequent agent use.
- Let the user enter NordVPN service credentials in **Set up NordVPN** and choose **Save setup**. If the dialog is closed, use the menu bar. Never request credentials in chat. Use `python3 scripts/agent.py check` after the user finishes. The states **off** and **on** confirm configuration.
- For a status request or bare invocation, only run `python3 scripts/agent.py check`. For development, see CONTRIBUTING.md. On a new library, help the user add the folders shown by **Media folders** in Plex. Keep existing settings, shortcuts and transfers unchanged.

## Everyday use

- To open Plex, run `python3 scripts/agent.py open`. Existing media plays with transfers off. The Mac window contains **Downloads** and **Activity**.
- For a direct session request, use the verified app in Applications or the user's Applications. Its `Contents/MacOS/BeerVolcano` executable lists menu controls with `--action actions`. Read `--action status` first. Only on explicit request, use `--action start` or `--action stop` once and verify status again. Keep the menu running. Starting may resume the queue and uploads. If rights are unclear, leave transfers off.
- Report download protection separately from the Mac VPN. If the app cannot confirm protection, stop the workflow and use INSTALL.md. Never bypass the firewall.
- For a movie or season, open Downloads, find the title and check the year. A click on Download can submit immediately. Only click after an explicit request for that movie or season. Do not add unverified sources. Check Activity before retrying.
- Use **Guide** for the optional local invitation editor. Saving and sharing stay with the organizer.
