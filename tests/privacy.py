"""Check public inputs without reading live settings or matching secret values."""
from pathlib import Path
import hashlib
import json
import plistlib
import re
import subprocess

if not __debug__:
    raise SystemExit("Run checks without Python optimization")

root = Path(__file__).resolve().parents[1]
allowed = {
    "app/PlexWindow.swift", "resources/Requests.html", "resources/requests_bridge.py", "tests/test_requests.py",
    ".gitignore", "AGENTS.md", "Agentfile.yaml", "CONTRIBUTING.md", "INSTALL.md",
    "PLAN.md", "README.md", "app/Info.plist", "app/Session.swift", "app/main.swift",
    "art/BeerVolcano.png", "commands/beer-volcano.md",
    "resources/Guide.html", "resources/Dockerfile", "resources/panel.html", "resources/setup.py",
    "setup", "scripts/agent.py", "tests/test_onboarding.py", "skills/beer-volcano/SKILL.md",
    "scripts/build.sh", "scripts/check.sh", "scripts/doctor.sh", "scripts/icons.py",
    "scripts/offline.sh", "scripts/package.py", "scripts/setup.sh", "tests/main.swift",
    "tests/privacy.py", ".github/dependabot.yml", ".github/workflows/ci.yml",
    "scripts/update.sh", "scripts/history.sh", "scripts/pins.py", "tests/test_delivery.py",
    "SECURITY.md", "NOTICE.md", "tests/docs.py", "docs/proof/metrics.json",
    "docs/screenshots/session.png", "docs/screenshots/review.png", "docs/screenshots/activity.png",
}
paths = set(subprocess.check_output(["git", "ls-files"], text=True).splitlines())
assert paths == allowed, "Review unexpected or missing files before archiving."
for name in allowed:
    path = root / name
    assert path.is_file() and not path.is_symlink()
    data = path.read_bytes()
    if name.startswith("docs/screenshots/"):
        assert data.startswith(b"\x89PNG\r\n\x1a\n")
        # Reject embedded text, EXIF and other unreviewed metadata.
        offset = 8
        while offset < len(data):
            size = int.from_bytes(data[offset:offset+4], "big")
            chunk = data[offset+4:offset+8]
            assert chunk in {b"IHDR", b"IDAT", b"IEND", b"iCCP", b"cHRM", b"sRGB", b"gAMA", b"pHYs"}
            offset += size + 12
            if chunk == b"IEND":
                break
        assert offset == len(data) and chunk == b"IEND"
        assert name in (root / "README.md").read_text()
    assert str(Path.home()).encode() not in data
    assert b"Library/Application Support/" + b"Plex" + b"VPN" not in data
    assert not re.search(rb"gh[pousr]_[a-zA-Z0-9]{34,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+[.][a-zA-Z]{2,}", data)
bundle = plistlib.loads((root / "app/Info.plist").read_bytes())
assert bundle["CFBundleName"] == bundle["CFBundleDisplayName"] == "Beer Volcano"
assert bundle["CFBundleIdentifier"] == "dev.fyodoriv.BeerVolcano"
assert bundle["CFBundleExecutable"] == "BeerVolcano"
assert bundle["CFBundleIconFile"] == "BeerVolcano.icns"
assert bundle["CFBundleExecutable"] == bundle["CFBundleName"].replace(" ", "")
assert bundle["CFBundleIdentifier"].split(".")[-1] == bundle["CFBundleExecutable"]
assert "commands/" + bundle["CFBundleName"].lower().replace(" ", "-") + ".md" in paths
# I01C is the single approved source for the app, its menu and both guides.
logo = "art/BeerVolcano.png"
assert hashlib.sha256((root / logo).read_bytes()).hexdigest() == (
    "fe79a97f8d1577beec1b22b99d42372e6dc3681fe2fe93114d4e725dec2ae64f"
), "Unexpected Beer Volcano artwork"
assert {name for name in paths if name.startswith("art/")} == {logo}
for page in ("README.md", "resources/Guide.html", "resources/panel.html"):
    assert (root / page).read_text().count(logo) == 1, page
images = json.loads(subprocess.check_output(["python3","scripts/pins.py"]))
assert set(images) == {"vpn","transmission","radarr","sonarr","bazarr","prowlarr"}
assert all(re.fullmatch(r"(qmcgaw/gluetun|lscr.io/linuxserver/[a-z]+)@sha256:[0-9a-f]{64}", pin)
           for pin in images.values())
for name in ("README.md","INSTALL.md"):
    text = (root / name).read_text()
    assert "INSTALL.md" in text or "Install or update" in text
    assert "/beer-volcano" in text and "doctor" in text
print("PASS source inventory, path and credential scans, pinned images and setup docs")
