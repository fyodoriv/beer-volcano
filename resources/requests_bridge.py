"""Narrow API for the local request panel. Run only inside the verified network."""
import json
import sys
import re
from urllib import parse, request
from concurrent.futures import ThreadPoolExecutor


class NoRedirect(request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def local_api(keys):
    def api(app, path, data=None, method=None):
        port = {"movie":7878, "show":8989}[app]
        req = request.Request(f"http://127.0.0.1:{port}/api/v3/" + path,
            method=method,data=None if data is None else json.dumps(data).encode(),
            headers={"X-Api-Key": keys[app], "Content-Type":"application/json"})
        with request.build_opener(request.ProxyHandler({}), NoRedirect()).open(req, timeout=12) as r:
            return json.load(r)
    return api


def limited(value):
    return str(value or "")[:140]


def info(item, kind):
    return {"id":item["tmdbId" if kind=="movie" else "tvdbId"], "kind":kind,
            "title":limited(item["title"]), "year":item.get("year") or 0}


def queue(api, kind):
    field = "movie" if kind=="movie" else "series"
    data = api(kind,"queue?pageSize=250&includeSeries=true&includeMovie=true&includeEpisode=true")
    rows = []
    for row in data["records"]:
        title = row.get(field) or {}
        size = row.get("size") or 0
        pending = row.get("sizeleft")
        percent = None if not size or pending is None else min(100,max(0,int(100*(size-pending)/size)))
        status = {"downloading":"Downloading","queued":"Queued","paused":"Paused","completed":"Importing",
                  "delay":"Waiting","failed":"Failed"}.get(row.get("status"),"Pending")
        if row.get("trackedDownloadStatus") in ("error","warning"):
            status = "Needs attention"
        ep = row.get("episode") or {}
        subtitle = ""
        if kind=="show" and ep.get("episodeNumber") is not None:
            subtitle = "S%02d · E%02d" % (ep.get("seasonNumber",0),ep["episodeNumber"])
        rows.append(dict(kind=kind,id=title.get("tmdbId" if kind=="movie" else "tvdbId"),
                         season=row.get("seasonNumber",ep.get("seasonNumber")),title=limited(title.get("title")) or ("Movie" if kind=="movie" else "Series"),
                         year=title.get("year"),episode=subtitle,percent=percent,status=status))
    return rows, data["totalRecords"]


def search(api, kind, term):
    route = "movie" if kind=="movie" else "series"
    rows = api(kind,route+"/lookup?term="+parse.quote(term,safe=""))
    result = []
    for item in rows:
        card = info(item, kind)
        if not card["id"]:
            continue
        if kind=="show":
            seasons = [x for x in item.get("seasons",[]) if x.get("seasonNumber",0)>0]
            card["seasons"] = sorted(x["seasonNumber"] for x in seasons)
            card["monitored"] = [x["seasonNumber"] for x in seasons if x.get("monitored") and item.get("id")]
        if item.get("id"):
            count = (item.get("statistics") or {}).get("episodeFileCount",0)
            card["state"] = "Imported" if item.get("hasFile") else (f"{count} episodes imported" if count else "Already added")
        result.append(card)
    return result


def direct_match(matches, term, year, partial):
    # A title-page click can only add one exact movie. Search alone never writes.
    if partial or type(year) is not int or not 1888 <= year <= 2200:
        return None
    candidates = [x for x in matches if x["title"].casefold()==term.casefold()
                  and x["year"] in (year,0)]
    if len(candidates)==1:
        item = candidates[0]
        if item["kind"]=="movie" and item["year"]==year and not item.get("state"):
            return item
    return None


def season_scope(scope):
    if scope=="all":
        return None
    if scope=="firstSeason":
        return 1
    if not isinstance(scope,str) or not re.fullmatch(r"season:[1-9][0-9]{0,3}",scope):
        raise ValueError()
    return int(scope.split(":")[1])


def progress(api, item, rows):
    kind, external = item["kind"],item["id"]
    if kind not in ("movie","show") or type(external) is not int or external<=0:
        raise ValueError()
    season = season_scope(item.get("scope","all")) if kind=="show" else None
    active = [x for x in rows if x["kind"]==kind and x["id"]==external and
              (season is None or x.get("season")==season)]
    if active:
        current = next((x for x in active if x["status"]=="Downloading"),active[0])
        return dict(status=current["status"],percent=current["percent"],episode=current.get("episode",""))
    route,key = ("movie","tmdbId") if kind=="movie" else ("series","tvdbId")
    known = next((x for x in api(kind,f"{route}?{key}={external}") if x.get(key)==external),None)
    if not known:
        return dict(status="Not added")
    if kind=="movie" and known.get("hasFile"):
        return dict(status="Imported")
    if kind=="show":
        stats = [s.get("statistics") or {} for s in known.get("seasons",[])
                 if s["seasonNumber"]>0 and season in (None,s["seasonNumber"])]
        files = sum(s.get("episodeFileCount",0) for s in stats)
        if files:
            return dict(status=f"{files} episode"+("s" if files!=1 else "")+" imported")
    return dict(status="Waiting for a release")


def submit(api, msg):
    kind = msg["kind"]
    media_id = msg["id"]
    if kind not in ("movie","show") or type(media_id) is not int or not 0 < media_id < 2**31:
        raise ValueError()
    is_movie = kind == "movie"
    path, provider = ("movie","tmdb") if is_movie else ("series","tvdb")
    identity = provider+"Id"
    existing = api(kind,path+"?"+identity+"="+str(media_id))
    current = next((x for x in existing if x.get(identity)==media_id),None)
    if current:
        if not is_movie and msg.get("extend") is True:
            season = season_scope(msg.get("scope"))
            if season is None or any(info(current,kind)[k] != msg.get(k) for k in ("title","year")):
                raise ValueError()
            target = next(x for x in current["seasons"] if x["seasonNumber"]==season)
            if not target.get("monitored") and current.get("monitored"):
                target["monitored"]=True
                api(kind,"series/"+str(current["id"]),current,method="PUT")
                api(kind,"command",dict(name="SeasonSearch",seriesId=current["id"],seasonNumber=season))
                return {"notice":"Season added. Searching for a release."}
        return {"notice":"Already added. No duplicate download."}
    matches = api(kind,f"{path}/lookup?term={provider}%3A{media_id}")
    match = next(x for x in matches if x.get(identity)==media_id)
    card = info(match,kind)
    if match.get("id") or any(card[k] != msg.get(k) for k in ("title","year")):
        raise ValueError()
    root = "/movies" if is_movie else "/tv"
    if not any(x["path"]==root for x in api(kind,"rootfolder")):
        raise ValueError()
    profile = next(x["id"] for x in api(kind,"qualityprofile") if x["name"]=="4K first - 1080p fallback")
    match.update(qualityProfileId=profile,rootFolderPath=root,monitored=True)
    if is_movie:
        match.update(minimumAvailability="released",addOptions=dict(searchForMovie=True))
    else:
        scope = msg.get("scope")
        number = season_scope(scope)
        if number is not None and not any(s["seasonNumber"]==number for s in match.get("seasons",[])):
            raise ValueError()
        monitor = "all" if number is None else "firstSeason" if number==1 else "skip"
        match.update(seasonFolder=True,monitorNewItems="all" if number is None else "none",
                     addOptions=dict(monitor=monitor,searchForMissingEpisodes=True))
        for season in match.get("seasons",[]):
            n = season["seasonNumber"]
            season["monitored"] = n>0 and (number is None or number==n)
    result = api(kind,path,match)
    if not result.get("id"):
        raise ValueError()
    return {"notice":"Added " + card["title"] + ". Searching for a release."}


def dispatch(api, msg):
    action = msg["action"]
    if action=="add":
        return submit(api,msg)
    if action not in ("queue","search"):
        raise ValueError()
    term = msg.get("term","").strip()
    if action=="search" and not 1<=len(term)<=140:
        raise ValueError()
    with ThreadPoolExecutor(2) as pool:
        calls = [pool.submit(queue,api,k) if action=="queue" else pool.submit(search,api,k,term)
                 for k in ("movie","show")]
        if action=="queue":
            (movies,m),(shows,s) = [f.result() for f in calls]
            rows = movies+shows
            rows.sort(key=lambda row: row["status"]!="Downloading")
            response = dict(rows=rows,count=m+s)
            if msg.get("track"):
                response["progress"] = progress(api,msg["track"],rows)
            return response
        results = []
        failures = 0
        for call in calls:
            try:
                results += call.result()
            except Exception:
                failures += 1
        if failures==2:
            raise ValueError()
        results.sort(key=lambda r:(r["title"].casefold()!=term.casefold(), r["year"]!=msg.get("year")))
        direct = direct_match(results,term,msg.get("year"),failures) if msg.get("fromTitle") else None
        return dict(results=results[:12],partial=bool(failures),direct=direct)


if __name__=="__main__":
    try:
        payload = json.load(sys.stdin)
        print(json.dumps(dispatch(local_api(payload["keys"]),payload["message"])))
    except Exception:
        print(json.dumps({"error":"Could not confirm the result. Check Downloads before retrying."}))
