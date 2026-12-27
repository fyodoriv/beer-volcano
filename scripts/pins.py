"""Generate the bundle manifest only from reviewed, digest-pinned service images."""
import json
from pathlib import Path
import re

LOCK = Path(__file__).resolve().parents[1] / "resources/Dockerfile"
SERVICES = ("vpn", "radarr", "sonarr", "transmission", "prowlarr", "bazarr")


def pins(source=LOCK):
    result = {}
    for line in source.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        match = re.fullmatch(r"FROM ([a-z./]+):latest@(sha256:[0-9a-f]{64}) AS ([a-z]+)", line)
        if not match:
            raise ValueError("Every service must use a fixed SHA-256 digest")
        image, digest, name = match.groups()
        expected = "qmcgaw/gluetun" if name == "vpn" else "lscr.io/linuxserver/" + name
        if name not in SERVICES or name in result or image != expected:
            raise ValueError("Unexpected image mapping")
        result[name] = image + "@" + digest
    if set(result) != set(SERVICES):
        raise ValueError("Missing service")
    return result


if __name__ == "__main__":
    print(json.dumps(pins(), indent=2))
