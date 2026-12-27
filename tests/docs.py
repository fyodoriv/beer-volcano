"""Replay the public examples using the request tests' in-memory media services."""
from base64 import b64encode
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from test_requests import Requests, bridge

root = Path(__file__).resolve().parents[1]
readme = root / "README.md"
metrics = root / "docs/proof/metrics.json"


def measure():
    fixture = Requests()
    fixture.setUp()
    bridge.dispatch(fixture.fake, dict(action="search", term="Sample"))
    searches = len(fixture.calls)
    movie = dict(action="add", kind="movie", title="Sample", year=1990, id=9)
    season = dict(movie, kind="show", id=7, scope="season:2")
    for item in (movie, season):
        try:
            bridge.dispatch(fixture.fake, item)
        except ValueError:
            continue
        raise SystemExit("A request without confirmation was accepted")
    unconfirmed = len(fixture.calls) - searches
    for item in (movie, season):
        bridge.dispatch(fixture.fake, dict(item, rightsConfirmed=True))
    confirmed = len(fixture.calls) - searches - unconfirmed
    fixture.duplicate = True
    bridge.dispatch(fixture.fake, dict(movie, rightsConfirmed=True))
    duplicates = len(fixture.calls) - searches - unconfirmed - confirmed
    if (searches, unconfirmed, confirmed, duplicates) != (0, 0, 2, 0):
        raise SystemExit("Unexpected request count")
    return dict(search=searches, unconfirmed=unconfirmed, confirmed=confirmed, duplicate=duplicates)


def proof(data):
    m = data["writes"]
    return f"""We counted requests sent to simulated media services. No live transfers or accounts were used.

| Action | Why | New requests | Evidence |
| --- | --- | ---: | --- |
| Find a title | Search only reads matches | {m['search']} | {data['kind']} |
| Submit a movie and a season without confirmation | Both require permission | {m['unconfirmed']} | {data['kind']} |
| Confirm one movie and one season | Each selection creates one request | {m['confirmed']} | {data['kind']} |
| Request the same movie again | The manager already has it | {m['duplicate']} | {data['kind']} |

<details>
<summary>Request flow and test results · {data['date']}</summary>

```mermaid
flowchart LR
  A[Find a title] --> B{{Confirm permission?}}
  B -->|No| C[{m['unconfirmed']} new requests]
  B -->|Yes| D{{Already added?}}
  D -->|Yes| C
  D -->|No| E[One request per selection]
```

Run `python3 tests/docs.py` to replay [the examples](tests/docs.py) and compare them with the [saved results](docs/proof/metrics.json).

</details>"""


def check_guide():
    guide = (root / "resources/Guide.html").read_text()
    script, = re.findall(r"<script>(.*?)</script>", guide, re.S)
    digest = b64encode(sha256(script.encode()).digest()).decode()
    for expected in ("default-src 'none'", "form-action 'none'", "script-src 'sha256-" + digest + "'",
                     'id="community"', 'id="message"', "beer-volcano-invitation.txt"):
        if expected not in guide:
            raise SystemExit("Check the offline guide and its content security policy")


def check_links():
    for page in root.glob("*.md"):
        text = page.read_text()
        for ref in re.findall(r'(?:\]\(|(?:href|src)=")([^")\s]+)', text):
            if "://" in ref:
                continue
            path, _, anchor = ref.partition("#")
            target = page.parent / path if path else page
            if not target.is_file():
                raise SystemExit(f"Broken link in {page.name}: {ref}")
            if anchor:
                titles = re.findall(r"^#+ (.+)$", target.read_text(), re.M)
                if anchor not in [t.lower().replace(" ", "-") for t in titles]:
                    raise SystemExit(f"Missing heading in {target.name}: {anchor}")


if __name__ == "__main__":
    measured = measure()
    text = readme.read_text()
    start, end = "<!-- proof:start -->", "<!-- proof:end -->"
    before, rest = text.split(start)
    current, after = rest.split(end)
    if sys.argv[1:] == ["--write"]:
        result = dict(date=date.today().isoformat(), kind="local run", writes=measured)
        metrics.parent.mkdir(parents=True, exist_ok=True)
        metrics.write_text(json.dumps(result, indent=2) + "\n")
        readme.write_text(before + start + "\n" + proof(result) + "\n" + end + after)
    result = json.loads(metrics.read_text())
    if result["writes"] != measured or readme.read_text().split(start)[1].split(end)[0].strip() != proof(result):
        raise SystemExit("README examples differ from the saved results")
    check_links()
    check_guide()
    print("PASS README request counts, local links and headings")
