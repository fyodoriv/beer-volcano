import unittest
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'resources'))
import requests_bridge as bridge

class Requests(unittest.TestCase):
    def setUp(self):
        self.calls=[]
        self.duplicate=False
    def fake(self,kind,path,body=None):
        if body:
            self.calls.append(body)
            return {"id":3}
        if path.startswith("queue?"):
            return {"records":[dict(movie={"title":"Sample"},status="downloading",size=40,sizeleft=10)] if kind=="movie" else [],"totalRecords":int(kind=="movie")}
        if "lookup?" in path:
            return [dict(title="Sample",year=1990,tmdbId=9,tvdbId=7,seasons=[dict(seasonNumber=n) for n in range(3)])]
        if path=="qualityprofile":return [dict(name="4K first - 1080p fallback",id=2)]
        if path=="rootfolder":return [{"path":"/movies"},{"path":"/tv"}]
        return [{"tmdbId":9}] if self.duplicate else []
    def test_read_only(self):
        self.assertEqual(bridge.dispatch(self.fake,dict(action="queue"))["rows"][0]["percent"],75)
        result=bridge.dispatch(self.fake,dict(action="search",term="Sample"))
        self.assertEqual(len(result["results"]),2)
        self.assertFalse(self.calls)
    def test_movie(self):
        msg=dict(action="add",id=9,title="Sample",year=1990,kind="movie")
        bridge.dispatch(self.fake,msg)
        self.assertEqual(self.calls[0]["qualityProfileId"],2)
        self.assertTrue(self.calls[0]["addOptions"]["searchForMovie"])
        self.duplicate=True
        bridge.dispatch(self.fake,msg)
        self.assertEqual(len(self.calls),1)
    def test_series(self):
        msg=dict(action="add",id=7,title="Sample",year=1990,kind="show")
        for invalid in [msg,dict(msg,year=1991,scope="all"),dict(msg,id=-1,scope="all")]:
            with self.assertRaises(ValueError):bridge.dispatch(self.fake,invalid)
        self.assertFalse(self.calls)
        bridge.dispatch(self.fake,dict(msg,scope="firstSeason"))
        self.assertEqual([x["monitored"] for x in self.calls[-1]["seasons"]],[False,True,False])
    def test_arbitrary_action_denied(self):
        with self.assertRaises(ValueError):bridge.dispatch(self.fake,dict(action="stop"))
        self.assertFalse(self.calls)
if __name__=="__main__":unittest.main()
