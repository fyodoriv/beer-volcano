"""Exercise release boundaries with local files and a simulated GitHub client."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from pins import LOCK, pins


class Delivery(unittest.TestCase):
    def test_pins(self):
        lines = [line for line in LOCK.read_text().splitlines() if line.startswith("FROM ")]
        self.assertEqual(len(pins()), 6)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "Dockerfile"
            for invalid in [lines[1:], lines + lines[:1], ["FROM example:latest"] + lines[1:],
                            [lines[0].replace("gluetun", "other")] + lines[1:],
                            [lines[0].split("@")[0] + " AS vpn"] + lines[1:]]:
                path.write_text("\n".join(invalid))
                with self.assertRaises(ValueError):
                    pins(path)

    def test_publication(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        checks, publish = workflow.split("\n  publish:\n")
        self.assertNotIn(": write", checks)
        self.assertNotIn("pull_request_target", workflow)
        self.assertIn("needs: [privacy, mac, services]", publish)
        self.assertIn("github.event_name == 'push' && github.ref == 'refs/heads/main'", publish)
        for action in re.findall(r"uses: (\S+)", workflow):
            self.assertRegex(action, r"^actions/(checkout|attest)@[0-9a-f]{40}$")
        self.assertEqual(workflow.count("actions/checkout@"), workflow.count("persist-credentials: false"))

    def test_named_source_archive(self):
        for name in ("scripts/update.sh", ".github/workflows/ci.yml", "INSTALL.md"):
            self.assertIn('Beer-Volcano-$tag-source.zip', (ROOT / name).read_text())

    def test_image_pull_retries(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        commands = workflow.split("for ref in ", 1)[1].split("; do\n", 1)[1].split("\n          done", 1)[0]
        # Simulate registry rate limits. This shell never calls a real registry.
        fixture = """
set -euo pipefail
ref=lscr.io/linuxserver/bazarr@sha256:fixture
attempts=0
sleep() { true; }
docker() {
  if [[ $1 == pull ]]; then
    attempts=$((attempts+1))
    if [[ $limit == -1 && ${!#} != docker.io/linuxserver/bazarr@sha256:fixture ]]; then return 1; fi
    if ((attempts <= limit)); then echo toomanyrequests >&2; return 1; fi
  elif [[ $1 == image ]]; then echo arm64
  else return 1; fi
}
"""
        for failures, expected in [(0, 0), (2, 0), (10, 1), (-1, 0)]:
            result = subprocess.run(["bash", "-c", fixture + commands], timeout=3, capture_output=True,
                                    env={"limit": str(failures)})
            self.assertEqual(result.returncode, expected, result.stderr)

    def test_verification(self):
        for fault in ("checksum", "commit", "path", "attestation", "asset", "none"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                tag = "v1.0.0-build.1"
                out = folder / ("Beer-Volcano-" + tag)
                asset = folder / (out.name + "-source.zip")
                with zipfile.ZipFile(asset, "w") as archive:
                    archive.comment = b"b" * 40 if fault == "commit" else b"a" * 40
                    archive.writestr("../escape" if fault == "path" else "README.md", "fixture")
                digest = hashlib.sha256(asset.read_bytes()).hexdigest()
                (folder / "SHA256SUMS").write_text(("0"*64 if fault == "checksum" else digest) + "  " + asset.name + "\n")
                client = folder / "gh"
                client.write_text("""#!/bin/bash
case "$1 $2" in
  "api "*/latest) echo v1.0.0-build.1 ;;
  "api "*/commits/*) printf '%040d' 0 | tr 0 a ;;
  "release download") cp "$FIXTURE"/*.zip "$FIXTURE"/SHA256SUMS "$7/" ;;
  "release verify-asset") test "$FAULT" != asset ;;
  "attestation verify") test "$FAULT" != attestation ;;
  *) exit 2 ;;
esac
""")
                client.chmod(0o700)
                result = subprocess.run(["bash", "scripts/update.sh", tmp], cwd=ROOT,
                    env=dict(HOME=tmp, PATH=tmp+":"+os.environ["PATH"], FIXTURE=tmp, FAULT=fault),
                    capture_output=True)
                self.assertEqual(result.returncode == 0, fault == "none", result.stderr)
                self.assertEqual((out / "README.md").exists(), fault == "none")
                self.assertFalse((folder / "escape").exists())


if __name__ == "__main__":
    unittest.main()
