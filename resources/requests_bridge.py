"""Narrow API for the local request panel. Run only inside the verified network."""
import json
import sys
from urllib import parse, request
from concurrent.futures import ThreadPoolExecutor


class NoRedirect(request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def local_api(keys):
    def api(app, path, data=None):
        port = {"movie":7878, "show":8989}[app]
        req = request.Request(f"http://127.0.0.1:{port}/api/v3/" + path,
            data=None if data is None else json.dumps(data).encode(),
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
        rows.append(dict(kind=kind,title=limited(title.get("title")) or ("Movie" if kind=="movie" else "Series"),
                         year=title.get("year"),episode=subtitle,percent=percent,status=status))
    return rows, data["totalRecords"]


def search(api, kind, term):
    route = "movie" if kind=="movie" else "series"
    rows = api(kind,route+"/lookup?term="+parse.quote(term,safe=""))
    result = []
    for item in rows[:6]:
        card = info(item, kind)
        if not card["id"]:
            continue
        if item.get("id"):
            count = (item.get("statistics") or {}).get("episodeFileCount",0)
            card["state"] = "In library" if item.get("hasFile") or count else "Already added"
        result.append(card)
    return result


def submit(api, msg):
    kind = msg["kind"]
    media_id = msg["id"]
    if kind not in ("movie","show") or type(media_id) is not int or not 0 < media_id < 2**31:
        raise ValueError()
    is_movie = kind == "movie"
    path, provider = ("movie","tmdb") if is_movie else ("series","tvdb")
    identity = provider+"Id"
    existing = api(kind,path+"?"+identity+"="+str(media_id))
    if any(x.get(identity)==media_id for x in existing):
        return {"notice":"Already added. No duplicate request."}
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
        if scope not in ("firstSeason","all"):
            raise ValueError()
        match.update(seasonFolder=True,addOptions=dict(monitor=scope,searchForMissingEpisodes=True))
        for season in match.get("seasons",[]):
            n = season["seasonNumber"]
            season["monitored"] = n==1 or (scope=="all" and n>0)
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
            return dict(rows=rows,count=m+s)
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
        return dict(results=results,partial=bool(failures))


if __name__=="__main__":
    try:
        payload = json.load(sys.stdin)
        print(json.dumps(dispatch(local_api(payload["keys"]),payload["message"])))
    except Exception:
        print(json.dumps({"error":"Could not confirm the result. Check Requests before retrying."}))
