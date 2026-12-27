"""Run once inside the pinned, network-isolated setup containers."""
import json
import sqlite3
import sys
import time
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

root = Path("/settings")
ports = {"sonarr": 8989, "radarr": 7878, "prowlarr": 9696}
local = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def key(name):
    value = ET.parse(root / name / "config.xml").findtext("ApiKey")
    if not value:
        raise ValueError(name)
    return value


def api(name, route, data=None, method=None):
    base = f"http://127.0.0.1:{ports[name]}/api/v{1 if name == 'prowlarr' else 3}/"
    req = urllib.request.Request(base + route, method=method,
        headers={"X-Api-Key": key(name), "Content-Type": "application/json"},
        data=json.dumps(data).encode() if data is not None else None)
    with local.open(req, timeout=12) as reply:
        return json.loads(reply.read() or b"{}")


def update(app, route, data):
    api(app, route + "/" + str(data["id"]), data, "PUT")


def fields(model, values):
    for field in model["fields"]:
        if field["name"] in values:
            field["value"] = values[field["name"]]


def connect():
    deadline = time.monotonic() + 95
    while True:
        try:
            for app in ports:
                api(app, "system/status")
            assert (root / "bazarr/db/bazarr.db").exists()
            break
        except Exception:
            if time.monotonic() > deadline:
                raise RuntimeError("startup")
            time.sleep(2)
    for app, folder, cap in [("radarr", "/movies", 100), ("sonarr", "/tv", 20)]:
        if not api(app, "rootfolder"):
            api(app, "rootfolder", {"path": folder})
        settings = api(app, "config/indexer")
        settings["maximumSize"] = cap * 1024
        update(app, "config/indexer", settings)
        profile = api(app, "qualityprofile/1")
        profile.update(name="4K first - 1080p fallback", upgradeAllowed=True, cutoff=16)
        for item in profile["items"]:
            nodes = item.get("items") or [item]
            use = all(n["quality"]["resolution"] in (1080, 2160) and
                      n["quality"]["name"] not in ("Raw-HD", "BR-DISK") for n in nodes)
            for n in [item, *nodes]:
                n["allowed"] = use
        profile["items"].sort(key=lambda i: (i.get("items") or [i])[0]["quality"]["resolution"] if i["allowed"] else 0)
        update(app, "qualityprofile", profile)
        if not api(app, "downloadclient"):
            client = next(x for x in api(app, "downloadclient/schema") if x["implementation"] == "Transmission")
            client.update(name="Transmission", enable=True, priority=1)
            fields(client, dict(host="127.0.0.1", port=9091, movieCategory=app, tvCategory=app,
                                movieDirectory="", tvDirectory="", addPaused=False))
            api(app, "downloadclient", client)
        if not any(x["name"] == app.title() for x in api("prowlarr", "applications")):
            model = next(x for x in api("prowlarr", "applications/schema") if x["implementation"].lower() == app)
            model.update(name=app.title(), syncLevel="fullSync")
            fields(model, dict(prowlarrUrl="http://127.0.0.1:9696",
                              baseUrl=f"http://127.0.0.1:{ports[app]}", apiKey=key(app)))
            api("prowlarr", "applications", model)
        assert api(app, "config/indexer")["maximumSize"] == cap * 1024
        assert api(app, "downloadclient")[0]["enable"]
        assert api(app, "qualityprofile/1")["name"] == profile["name"]


def subtitles():
    config = root / "bazarr/config/config.yaml"
    changes = {"analytics": {"enabled": False}, "radarr": {"apikey": key("radarr")},
               "sonarr": {"apikey": key("sonarr")},
               "general": dict(use_radarr=True, use_sonarr=True, enabled_providers=["embeddedsubtitles"],
                               serie_default_enabled=True, movie_default_enabled=True,
                               serie_default_profile="1", movie_default_profile="1")}
    lines = config.read_text().splitlines()
    section = ""
    count = 0
    for idx, line in enumerate(lines):
        if line and line[0].isalpha():
            section = line.split(":")[0]
        field = line.split(":")[0].strip()
        if line.startswith("  ") and field in changes.get(section, {}):
            lines[idx] = "  " + field + ": " + json.dumps(changes[section][field])
            count += 1
    assert count == sum(map(len, changes.values()))
    with sqlite3.connect(root / "bazarr/db/bazarr.db") as db:
        db.execute("UPDATE table_settings_languages SET enabled=1 WHERE code2='en'")
        items = [dict(id=1, language="en", forced="False", hi="False", audio_exclude="False")]
        db.execute('INSERT OR IGNORE INTO table_languages_profiles ("profileId",cutoff,"originalFormat",items,name,"mustContain","mustNotContain",tag) VALUES (1,1,0,?,"English","[]","[]","")', (json.dumps(items),))
        assert db.execute("SELECT name FROM table_languages_profiles WHERE profileId=1").fetchone() == ("English",)
    config.write_text("\n".join(lines) + "\n")
    settings = json.loads((root / "transmission/settings.json").read_text())
    assert settings.get("ratio-limit-enabled", settings.get("ratio_limit_enabled"))
    assert settings.get("ratio-limit", settings.get("ratio_limit")) == 0


if __name__ == "__main__":
    try:
        {"connect": connect, "subtitles": subtitles}[sys.argv[1]]()
    except Exception as error:
        # Never include the response, path, or service key in diagnostics.
        frame = error.__traceback__
        while frame.tb_next and frame.tb_next.tb_frame.f_code.co_filename == __file__:
            frame = frame.tb_next
        print(f"Setup failed on line {frame.tb_lineno} ({type(error).__name__})")
        sys.exit(1)
