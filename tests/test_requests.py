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
    def test_direct_download_requires_unique_title_and_year(self):
        movie=dict(title="Sample",year=1990,kind="movie",id=9)
        for matches,term,year,partial,expected in [
            ([movie],"Sample",1990,False,movie),
            ([movie],"Sample",1991,False,None),
            ([movie],"Sample",0,False,None),
            ([movie],"Different",1990,False,None),
            ([movie],"Sample",1990,True,None),
            ([movie,dict(movie,id=8)],"Sample",1990,False,None),
            ([movie,dict(movie,kind="show")],"Sample",1990,False,None),
            ([dict(movie,state="Imported")],"Sample",1990,False,None),
            ([dict(movie,kind="show")],"Sample",1990,False,None)]:
            self.assertEqual(bridge.direct_match(matches,term,year,partial),expected)
        self.assertFalse(self.calls)

    def test_single_season(self):
        msg=dict(action="add",id=7,title="Sample",year=1990,kind="show")
        with self.assertRaises(ValueError):bridge.dispatch(self.fake,dict(msg,scope="season:9"))
        bridge.dispatch(self.fake,dict(msg,scope="season:2"))
        self.assertEqual([s["monitored"] for s in self.calls[-1]["seasons"]],[False,False,True])

    def test_matching_progress_and_import(self):
        item=dict(kind="movie",id=9,title="Sample",year=1990)
        row=dict(kind="movie",id=9,title="Sample",year=1990,status="Downloading",percent=61)
        self.assertEqual(bridge.progress(self.fake,item,[row])["percent"],61)
        def imported(kind,path):
            return [dict(tmdbId=9,hasFile=True)]
        self.assertEqual(bridge.progress(imported,item,[dict(row,id=1)])["status"],"Imported")
        self.assertFalse(self.calls)

    def test_lookup_never_submits_and_partial_search_never_autoselects(self):
        def lookup(kind,path):
            return self.fake(kind,path) if kind=="movie" else []
        def partial(kind,path):
            if kind=="show":raise TimeoutError()
            return self.fake(kind,path)
        msg=dict(action="search",term="Sample",year=1990)
        self.assertIsNone(bridge.dispatch(lookup,msg)["direct"])
        msg["fromTitle"]=True
        self.assertEqual(bridge.dispatch(lookup,msg)["direct"]["id"],9)
        self.assertIsNone(bridge.dispatch(partial,msg)["direct"])
        self.assertIsNone(bridge.dispatch(self.fake,msg)["direct"])
        self.assertFalse(self.calls)

    def test_existing_show_extension_targets_one_unmonitored_season(self):
        show=dict(title="Sample",year=1990,tvdbId=7,id=13,monitored=True,
                  seasons=[dict(seasonNumber=n,monitored=(n==1)) for n in [1,2,3]])
        def existing(kind,path,body=None,method=None):
            if not body:return [show]
            self.calls.append((path,method,body))
            return {}
        msg=dict(action="add",id=7,title="Sample",year=1990,kind="show",scope="season:2",extend=True)
        bridge.dispatch(existing,msg)
        bridge.dispatch(existing,msg)
        self.assertEqual(len(self.calls),2)
        self.assertEqual(self.calls[0][:2],("series/13","PUT"))
        self.assertEqual(self.calls[1][2],dict(name="SeasonSearch",seriesId=13,seasonNumber=2))
        self.assertEqual([s["monitored"] for s in show["seasons"]],[True,True,False])

    def test_show_progress_does_not_mix_seasons(self):
        item=dict(kind="show",id=7,scope="season:2")
        rows=[dict(kind="show",id=7,season=n,episode="Episode",status="Downloading",percent=n*10) for n in [1,2]]
        self.assertEqual(bridge.progress(self.fake,item,rows)["percent"],20)

    def test_arbitrary_action_denied(self):
        with self.assertRaises(ValueError):bridge.dispatch(self.fake,dict(action="stop"))
        self.assertFalse(self.calls)
if __name__=="__main__":unittest.main()
