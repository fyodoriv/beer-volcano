# Contributing

Start with [installation](INSTALL.md) and the [project rules](AGENTS.md). Keep changes focused. Include the behavior you checked and how to repeat it.

## Verify a build

Run `bash scripts/doctor.sh` for a quick check. For the full gate, use a full Git checkout with Gitleaks 8.30.1 or newer. Review [the pinned images](resources/Dockerfile) and ensure Docker has each one locally. The first session fetches missing images. To prepare an offline test without signing in, run `python3 scripts/pins.py` and pull the printed image references with Docker Desktop.

~~~sh
bash scripts/check.sh
~~~

If your development machine uses heavy-run, run `heavy-run --browser bash scripts/check.sh` instead. The gate uses empty test data and an isolated network. It checks the app, permission and cancellation controls, queue UI, icon sizes and ZIP contents. Find the resulting archive in `dist/`.

## Documentation checks

Run `python3 tests/docs.py` to replay the README examples, check the saved measurements and verify the local links. If a request rule changes, review the fixture results before running `python3 tests/docs.py --write`. Inspect the changes to the README and the saved results together.

For screenshots, use only the isolated WebKit test views with fictional records. Capture the rendered panels without a desktop, browser profile or personal account. Review every image and its metadata before staging it. Update the public file list in [the privacy check](tests/privacy.py) for any new asset.

## Report problems and ideas

Report suspected security issues [privately](SECURITY.md). For other issues, use the [issue tracker](https://github.com/fyodoriv/pastafarian-play/issues). Include the app version, a short reproducer and what you expected. Leave out credentials, logs and library contents.

An agent can preview a draft with `agentbrew report --title "Short summary" --body-file draft.md`. Check the scrubbed text and safety result before sharing. Never post after a failed check. Get explicit permission for the exact public report before using `--yes`. Ask separately before opening a fix PR. Without a published destination, keep the draft local. Use `agentbrew report --off` to opt out.
