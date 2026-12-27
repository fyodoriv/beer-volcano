"""Check public inputs without reading live settings or matching secret values."""
from pathlib import Path
import json
import plistlib
import re
import subprocess

root = Path(__file__).resolve().parents[1]
allowed = {
    "setup", "scripts/agent.py", "tests/test_onboarding.py", "skills/beer-volcano/SKILL.md",
    ".github/workflows/ci.yml", "scripts/history.sh",
    "app/PlexWindow.swift", "resources/Requests.html", "resources/title.js", "resources/requests_bridge.py", "tests/test_requests.py",
    ".gitignore", "AGENTS.md", "Agentfile.yaml", "CONTRIBUTING.md", "INSTALL.md",
    "PLAN.md", "README.md", "app/Info.plist", "app/Session.swift", "app/main.swift",
    "art/Menu.svg", "art/BeerVolcano.png", "commands/beer-volcano.md",
    "resources/Guide.html", "resources/images.json", "resources/panel.html", "resources/setup.py",
    "scripts/build.sh", "scripts/check.sh", "scripts/doctor.sh", "scripts/icons.py",
    "scripts/offline.sh", "scripts/package.py", "scripts/setup.sh", "tests/main.swift",
    "tests/privacy.py",
}
paths = set(subprocess.check_output(["git", "ls-files"], text=True).splitlines())
assert paths == allowed, "Review unexpected or missing files before archiving."
for name in allowed:
    path = root / name
    assert path.is_file() and not path.is_symlink()
    data = path.read_bytes()
    assert str(Path.home()).encode() not in data
    assert b"Library/Application Support/" + b"Plex" + b"VPN" not in data
    data = data.replace(b"SwitchOn@2x.png",b"").replace(b"SwitchOff@2x.png",b"")
    assert not re.search(rb"gh[pousr]_[a-zA-Z0-9]{34,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+[.][a-zA-Z]{2,}", data)
bundle = plistlib.loads((root / "app/Info.plist").read_bytes())
assert bundle["CFBundleName"] == bundle["CFBundleDisplayName"] == "Beer Volcano"
assert bundle["CFBundleIdentifier"] == "dev.fyodoriv.BeerVolcano"
assert bundle["CFBundleExecutable"] == "BeerVolcano"
assert bundle["CFBundleIconFile"] == "BeerVolcano.icns"
assert bundle["CFBundleExecutable"] == bundle["CFBundleName"].replace(" ", "")
assert bundle["CFBundleIdentifier"].split(".")[-1] == bundle["CFBundleExecutable"]
assert "commands/" + bundle["CFBundleName"].lower().replace(" ", "-") + ".md" in paths
assert "art/BeerVolcano.png" in (root / "README.md").read_text()
images = json.loads((root / "resources/images.json").read_text())
assert set(images) == {"vpn","transmission","radarr","sonarr","bazarr","prowlarr"}
assert all(re.fullmatch(r"(qmcgaw/gluetun|lscr.io/linuxserver/[a-z]+)@sha256:[0-9a-f]{64}", pin)
           for pin in images.values())
for name in ("README.md","INSTALL.md"):
    text = (root / name).read_text()
    assert "INSTALL.md" in text or "Install or update" in text
    assert "/beer-volcano" in text and "doctor" in text
print("PASS source inventory, path and credential scans, pinned images and setup docs")
