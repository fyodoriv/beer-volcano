"""Agent entry point. Setup never starts or stops the media services."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parents[1]
HOME=Path.home()
SYSTEM=Path("/Applications")
NAME="Beer Volcano.app"
ENTRY="Contents/MacOS/BeerVolcano"


class Problem(Exception):
    pass


def run(*args,timeout=20):
    return subprocess.run(args,cwd=ROOT,check=True,capture_output=True,text=True,
                          stdin=subprocess.DEVNULL,timeout=timeout).stdout


def installed():
    locations=(SYSTEM,HOME/"Applications")
    found=[d/NAME for d in locations if (d/NAME).exists() or (d/NAME).is_symlink()]
    if len(found)>1:
        raise Problem("Two copies found. Keep the one you use and review the other before setup.")
    # Identify earlier installations by their bundled components, even if renamed.
    for location in locations:
        for app in location.glob("*.app"):
            if app in found:
                continue
            resources=app/"Contents/Resources"
            if (resources/"requests_bridge.py").is_file() and (resources/"panel.html").is_file():
                raise Problem("Earlier installation found. Follow the upgrade section of INSTALL.md first.")
    return found[0] if found else None


def validate(app):
    if app.is_symlink() or not (app/ENTRY).is_file():
        raise Problem("Check the existing application. It was left unchanged.")
    info=plistlib.loads((app/"Contents/Info.plist").read_bytes())
    if info.get("CFBundleIdentifier")!="dev.fyodoriv.BeerVolcano" or info.get("CFBundleExecutable")!="BeerVolcano":
        raise Problem("Another edition or app is installed. Use its existing setup. No files were replaced.")
    run("/usr/bin/codesign","--verify","--strict","--deep",str(app))


def build():
    try:
        run("bash","scripts/setup.sh",timeout=900)
    except subprocess.SubprocessError:
        raise Problem("Build failed. Check the build tools and steps in INSTALL.md.")
    source=Path((ROOT/"build/latest").read_text().strip()).resolve()
    if source.parent.parent!=(ROOT/"build").resolve() or source.name!=NAME:
        raise Problem("Unexpected build location. Installation stopped.")
    validate(source)
    folder=HOME/"Applications"
    folder.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder,prefix=".beer-volcano-") as stage:
        staged=Path(stage)/NAME
        run("/usr/bin/ditto",str(source),str(staged),timeout=90)
        validate(staged)
        if installed() is not None:
            raise Problem("An installation appeared during setup. Check it before continuing.")
        staged.rename(folder/NAME)
    return folder/NAME


def link_skills():
    source=ROOT/"skills/beer-volcano"
    conflicts=[]
    for parent in (HOME/".agents/skills",HOME/".claude/skills"):
        dest=parent/source.name
        if dest.resolve()==source:
            continue
        if dest.exists() or dest.is_symlink() or (parent.parent/"commands/beer-volcano.md").exists():
            conflicts.append(parent.parent.name)
            continue
        parent.mkdir(parents=True,exist_ok=True)
        dest.symlink_to(source,target_is_directory=True)
    return conflicts


def guide(mode):
    app=installed()
    if mode=="setup" or not app:
        try:
            run("bash","scripts/doctor.sh")
        except subprocess.CalledProcessError as error:
            raise Problem(error.stdout.strip() or "Run the installation doctor.")
        if not (SYSTEM/"Plex Media Server.app").is_dir():
            raise Problem("Install Plex Media Server in Applications first. See INSTALL.md.")
    if not app:
        if mode!="setup":
            return {"state":"missing","next":"This Mac is ready to build. Ask for setup."}
        app=build()
    validate(app)
    state=json.loads(run(str(app/ENTRY),"--action","status"))
    progress=state["state"]
    if progress not in ("setup","off","on"):
        raise Problem("Check the menu status before continuing.")
    if mode=="setup":
        conflicts=link_skills()
        if conflicts:
            state["preserved"]="Existing agent shortcuts kept in "+", ".join(conflicts)
        if progress=="setup":
            run("/usr/bin/open",str(app),"--args","--setup")
        elif progress=="off":
            run("/usr/bin/open","-gj",str(app),"--args","--menu-only")
    elif mode=="open":
        run("/usr/bin/open",str(app))
    state["next"]={
        "setup":"Enter service credentials in Set up NordVPN on the Mac. Choose Save setup. Leave transfers off.",
        "off":"Ready. Open Plex for playback. Transfers stay off until requested.",
        "on":"Beer Volcano is ready. Your protected session is unchanged."
    }[progress]
    return state


if __name__=="__main__":
    os.umask(0o077)
    cli=argparse.ArgumentParser()
    cli.add_argument("mode",nargs="?",default="check",choices=("check","setup","open"))
    cli.add_argument("--human",action="store_true",help="Show the next step in plain text.")
    args=cli.parse_args()
    try:
        result=guide(args.mode)
    except Problem as error:
        result={"state":"blocked","next":str(error)}
    except (OSError,KeyError,ValueError,subprocess.SubprocessError,plistlib.InvalidFileException):
        result={"state":"blocked","next":"Check the app signature, Docker Desktop and menu status. See INSTALL.md."}
    if args.human:
        if result.get("preserved"):
            print(result["preserved"])
        print(result["next"])
    else:
        print(json.dumps(result))
    sys.exit(1 if result["state"]=="blocked" else 0)
