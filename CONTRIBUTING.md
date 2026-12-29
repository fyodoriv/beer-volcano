# Contributing

Start with [installation](INSTALL.md) and the [project rules](AGENTS.md). Keep changes small. Say what you checked and how to repeat it.

Mac comes first, and Windows gets the same features. Follow the [design rules](PLAN.md#vision-and-design). Use simple words.

## Verify a build

### Mac

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a full Git checkout with Gitleaks 8.30.1 or newer. Review [the pinned images](resources/Dockerfile) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, run `scripts/bv pins` and pull the printed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. It checks the app, permission and cancellation controls, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

### Windows

On Windows 11 x64, run `./windows/check.ps1` from PowerShell with the [Windows prerequisites](INSTALL.md#windows). It tests a staged app using fictional settings. The workflow also exercises the service controller on Linux x64 in a sealed project. Run `dotnet run --project windows/tests/Checks.csproj` for the simulated connection tests alone.

## Documentation checks

Run `cargo test --locked --test requests --test delivery` to replay the README examples, compare the saved measurements and verify links and headings. If request rules change, review the fixture results before updating the README and saved measurements together.

For screenshots, use the isolated WebKit test views on Mac. On Windows, run `./windows/check.ps1` and use the WebView2 and native controls in `build/proof/`. Use only fictional records. Capture the rendered panels without a desktop, browser profile or personal account. Review every image and its metadata before staging it. Update the public file list in [the privacy check](tests/privacy.rs) for any new asset.

## Report problems and ideas

Report suspected security issues [privately](SECURITY.md). For other issues, use the [issue tracker](https://github.com/fyodoriv/beer-volcano/issues). Include the app version, a short reproducer and what you expected. Leave out credentials, logs and library contents.

An agent can preview a draft with `agentbrew report --title "Short summary" --body-file draft.md`. Check the scrubbed text and safety result before sharing. Never post after a failed check. Get explicit permission for the exact public report before using `--yes`. Ask separately before opening a fix PR. Without a published destination, keep the draft local. Use `agentbrew report --off` to opt out.
