# Beer Volcano
For “Set up Beer Volcano”, follow [the setup skill](skills/beer-volcano/SKILL.md). Check the operating system first. Run `./setup` on Mac or `.\setup.ps1` on Windows 11 x64. Leave transfers unchanged.

Run `heavy-run --browser bash scripts/check.sh` on macOS and `./windows/check.ps1` on Windows. Keep test projects offline. Never package user data or print credentials. See [Report problems and ideas](CONTRIBUTING.md#report-problems-and-ideas) before offering a report.

Land a pull request only with `bash scripts/land.sh <pr> <reviewed-sha>`, after review. Pass the full commit SHA that was reviewed. Never use GitHub's merge buttons or auto-merge. Run it with `--dry-run` first. See [Land a change](CONTRIBUTING.md#land-a-change).

Read [VISION.md](VISION.md) before you propose a feature. New work serves one of its two goals.
