"""Build a clean archive from one signed app and a standalone local guide."""
import base64
from pins import pins
import json
import plistlib
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

if not __debug__:
    raise SystemExit("Run checks without Python optimization")

root = Path(__file__).resolve().parents[1]
app = Path((root / "build/latest").read_text().strip())
dist = root / "dist"
dist.mkdir(exist_ok=True)
files = {"Info.plist", "MacOS/PastafarianPlay", "_CodeSignature/CodeResources"}
files |= {"Resources/" + name for name in (
    "PastafarianPlay.icns", "panel.html", "Guide.html", "images.json", "setup.py",
    "Requests.html", "title.js", "requests_bridge.py",
    "SwitchOff.png", "SwitchOn.png", "SwitchOff@2x.png", "SwitchOn@2x.png")}
assert app.name == "Pastafarian Play.app" and not app.is_symlink()
assert {str(p.relative_to(app / "Contents")) for p in app.rglob("*") if p.is_file()} == files
assert all(not p.is_symlink() for p in app.rglob("*"))
for resource in ("panel.html", "images.json", "setup.py", "Requests.html", "title.js", "requests_bridge.py", "Guide.html"):
    data=(app / "Contents/Resources" / resource).read_bytes()
    if resource=="images.json":
        assert json.loads(data)==pins()
        continue
    if resource in ("Guide.html","panel.html"):
        icon = re.search(rb'data:image/png;base64,([A-Za-z0-9+/=]+)',data)
        assert icon and base64.b64decode(icon[1],validate=True).startswith(b"\x89PNG")
        data=data[:icon.start()]+b"../art/PastafarianPlay.png"+data[icon.end():]
    assert data == (root / "resources" / resource).read_bytes()
subprocess.run(["codesign", "--verify", "--strict", str(app)], check=True)
version = plistlib.loads((app / "Contents/Info.plist").read_bytes())["CFBundleShortVersionString"]
name = f"Pastafarian-Play-{version}-beta-arm64.zip"
def clean(data):
    assert str(Path.home()).encode() not in data
    assert not re.search(rb"/Users/[^/\s\x00]+/|-----BEGIN [A-Z ]*PRIVATE KEY-----|github_pat_[A-Za-z0-9_]+|ghp_[A-Za-z0-9]{30,}|X-Plex-Token=.", data)
with tempfile.TemporaryDirectory(dir=dist) as tmp:
    archive = Path(tmp) / name
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as out:
        for file in sorted(files):
            source = app / "Contents" / file
            clean(source.read_bytes())
            out.write(source, app.name + "/Contents/" + file)
        out.write(app / "Contents/Resources/Guide.html", "Start Here.html")
    with zipfile.ZipFile(archive) as packed:
        assert packed.testzip() is None
        assert len(packed.namelist()) == len(files) + 1
    subprocess.run(["ditto", "-x", "-k", str(archive), tmp], check=True)
    restored = Path(tmp) / app.name
    subprocess.run(["codesign", "--verify", "--strict", "--deep", str(restored)], check=True)
    binary = restored / "Contents/MacOS/PastafarianPlay"
    actions = json.loads(subprocess.check_output([str(binary), "--action", "actions"]))
    assert {"setup", "start", "stop", "status", "help", "library"} <= actions.keys()
    assert not any(b"/Users/" in x for x in subprocess.check_output(["otool", "-L", str(binary)]).splitlines()[1:])
    subprocess.run([str(binary), "--check-ui"], check=True)
    subprocess.run([str(binary), "--check-requests"], check=True)
    archive.replace(dist / name)
print("PASS extracted ZIP, signature, registry, packaged paths and privacy checks")
print(dist / name)
