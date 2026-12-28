"""Run the agent flow in a temporary home without launching a real app."""
import json
import plistlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"scripts"))
import agent


class Onboarding(unittest.TestCase):
    def setUp(self):
        folder=tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home=Path(folder.name).resolve()
        self.source=self.home/"source folder"
        self.system=self.home/"System Applications"
        (self.system/"Plex Media Server.app").mkdir(parents=True)
        (self.source/"skills/beer-volcano").mkdir(parents=True)
        shutil.copy(ROOT/"skills/beer-volcano/SKILL.md",self.source/"skills/beer-volcano")
        self.calls=[]
        self.state="setup"
        change=patch.multiple(agent,ROOT=self.source,HOME=self.home,SYSTEM=self.system,run=self.execute)
        change.start()
        self.addCleanup(change.stop)

    def test_short_command(self):
        # Launch the installer used by both setup paths, even in a path with spaces.
        import os
        command=ROOT/"setup"
        self.assertTrue(os.access(command,os.X_OK))
        shutil.copy(command,self.source/"setup")
        scripts=self.source/"scripts"
        scripts.mkdir()
        (scripts/"agent.py").write_text(
            "import sys; assert sys.argv[1:]==['setup','--human']; print('Ready.')")
        check=subprocess.run(["./setup"],cwd=self.source,capture_output=True,text=True)
        self.assertEqual((check.returncode,check.stdout.strip()),(0,"Ready."))
        bad=subprocess.run(["./setup","start"],cwd=self.source,capture_output=True,text=True)
        self.assertNotEqual(bad.returncode,0)
        self.assertNotIn("Ready.",bad.stdout)

    def test_setup_from_an_empty_folder(self):
        repo="https://github.com/fyodoriv/beer-volcano"
        prompt=f"Clone the feature/authorized-media branch of {repo} and run ./setup on my Mac."
        manual=f"git clone --branch feature/authorized-media {repo}.git && cd beer-volcano && ./setup"
        for name in ("README.md","INSTALL.md"):
            with self.subTest(guide=name):
                lines=(ROOT/name).read_text().splitlines()
                self.assertLess(lines.index(prompt),lines.index(manual))
                self.assertFalse(any("/archive/refs/heads/" in line for line in lines))

    def test_earlier_install_prevents_second_setup(self):
        for location in (self.system,self.home/"Applications"):
            with tempfile.TemporaryDirectory(dir=location.parent) as tmp:
                app=Path(tmp)/"Renamed.app"
                self.bundle(app)
                resources=app/"Contents/Resources"
                resources.mkdir()
                for name in ("requests_bridge.py","panel.html"):
                    (resources/name).touch()
                location.mkdir(exist_ok=True)
                dest=app.rename(location/app.name)
                with self.assertRaisesRegex(agent.Problem,"Earlier installation"):
                    agent.guide("setup")
                self.assertEqual(self.calls,[])
                dest.rename(app)

    def bundle(self,app):
        (app/agent.ENTRY).parent.mkdir(parents=True)
        (app/agent.ENTRY).touch()
        shutil.copy(ROOT/"app/Info.plist",app/"Contents/Info.plist")

    def execute(self,*args,**options):
        self.calls.append(args)
        if args==("bash","scripts/setup.sh"):
            app=self.source/"build/beta.test"/agent.NAME
            self.bundle(app)
            (self.source/"build/latest").write_text(str(app)+"\n")
        elif args[0]=="/usr/bin/ditto":
            shutil.copytree(args[1],args[2])
        elif args[1:]==("--action","status"):
            return json.dumps(dict(state=self.state,macVPN="Disconnected"))
        elif args[0] not in ("/usr/bin/open","/usr/bin/codesign") and args!=("bash","scripts/doctor.sh"):
            self.fail("Unexpected external action")
        return ""

    def test_setup_then_repeat(self):
        self.assertEqual(agent.guide("check")["state"],"missing")
        self.assertIsNone(agent.installed())
        self.assertEqual(agent.guide("setup")["state"],"setup")
        self.assertEqual(self.calls[-1][-1],"--setup")
        self.state="off"
        self.assertEqual(agent.guide("setup")["state"],"off")
        self.assertEqual(self.calls[-1][-1],"--menu-only")
        self.assertEqual(self.calls.count(("bash","scripts/setup.sh")),1)
        for parent in (".agents",".claude"):
            self.assertTrue((self.home/parent/"skills/beer-volcano/SKILL.md").is_file())

    def test_running_and_existing_skill(self):
        self.bundle(self.system/agent.NAME)
        path=self.home/".claude/skills/beer-volcano"
        path.mkdir(parents=True)
        (path/"SKILL.md").write_text("Keep this")
        self.state="on"
        self.assertIn("preserved",agent.guide("setup"))
        self.assertEqual((path/"SKILL.md").read_text(),"Keep this")
        self.assertFalse(any(c[0]=="/usr/bin/open" or "scripts/setup.sh" in c for c in self.calls))

    def test_duplicate_installations(self):
        for d in (self.home/"Applications",self.system):
            self.bundle(d/agent.NAME)
        with self.assertRaises(agent.Problem):
            agent.guide("setup")
        self.assertFalse(self.calls)

    def test_wrong_bundle(self):
        app=self.system/agent.NAME
        self.bundle(app)
        (app/"Contents/Info.plist").write_bytes(plistlib.dumps({}))
        with self.assertRaises(agent.Problem):
            agent.guide("open")
        self.assertFalse(self.calls)

    def test_missing_tools(self):
        with patch.object(agent,"run",side_effect=subprocess.CalledProcessError(1,"doctor",output="Start Docker Desktop.")):
            with self.assertRaisesRegex(agent.Problem,"Start Docker Desktop"):
                agent.guide("setup")
        self.assertIsNone(agent.installed())


if __name__=="__main__":
    unittest.main()
