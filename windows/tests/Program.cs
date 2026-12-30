using System.Text.Json.Nodes;
using BeerVolcano;

static void Check(bool ok, string name) { if (!ok) throw new Exception(name); }
static void Refuses(Action action, string name)
{
    try { action(); } catch (InvalidDataException) { return; }
    throw new Exception(name);
}
var root = Directory.CreateTempSubdirectory("Beer Volcano ").FullName;
var media = Path.Combine(root,"Test $ Library");
var project = "beervolcanotest"+Environment.ProcessId;
var workers = Session.Ports.Keys.ToList();
var active = new HashSet<string>();
var calls = new List<string>();
var commands = new List<string[]>();
var fault = "";
var delay = 0;
Action? onWorkersStarted=null;
string Fake(string[] a)
{
    calls.Add(a[0]);
    commands.Add(a);
    Thread.Sleep(delay);
    if (a[0]=="desktop-request") return "{}";
    switch(a[0])
    {
        case "ps": return string.Join("\r\n",active);
        case "stop":
            foreach(var name in a.Skip(a[1]=="-t" ? 3 : 1)) active.Remove(name.Split('-')[1]);
            return "";
        case "inspect":
            if (a[2].Contains("Labels")) return fault=="label" ? "" : Session.Own;
            if (a[2].Contains("Health")) return fault=="health" ? "unhealthy" : "healthy";
            if (a[2].Contains("{{.Id}} "))
                return "test bridge\r\n"+string.Join("\r\n",workers.Select(n => fault=="worker" && n=="radarr" ? "other default" : "other container:test"));
            if (a[2].Contains("NetworkMode"))
                return string.Join("\r\n",workers.Select(n => fault=="worker" && n=="radarr" ? "default" : "container:test"));
            return "test";
        case "exec":
            if (a[2]=="ip") return fault=="route" ? "dev eth0 " : "dev tun0 src";
            return fault=="rules" ? "" : "-P OUTPUT DROP\r\n-A OUTPUT -o eth0 -m owner --uid-owner 1000 -m conntrack --ctdir ORIGINAL -j DROP";
        case "run": return fault=="provider" ? "{}" : """{"protected":true,"country_code":"CA"}""";
        case "compose":
            if (fault=="image" && a.Contains("up")) throw new InvalidDataException("Missing image");
            if (a.Contains("up"))
            {
                if (a.Contains("vpn")) active.Add("vpn");
                else { calls.Add("workers"); active.UnionWith(workers); onWorkersStarted?.Invoke(); }
            }
            return "";
        default: throw new Exception("Unexpected command");
    }
}
try
{
    if (args is ["--timing"])
    {
        delay=50;
        foreach (var mode in new[]{Session.Nord,Session.Own})
        {
            var timed=new Session(Path.Combine(root,mode),media,project,"1000",Fake);
            timed.Configure(mode,"test-only","test-only",true);
            File.WriteAllText(timed.At("initialized"),"");
            var samples=new Dictionary<string,List<(double Ms,int Calls)>> { ["start"]=[], ["stop"]=[] };
            for (var round=0; round<=5; round++)
                foreach (var action in new[]{"start","stop"})
                {
                    commands.Clear();
                    var watch=System.Diagnostics.Stopwatch.StartNew();
                    // Before: the tray checks again after both actions. After: stop reports its own proof.
                    Status Finish()
                    {
                        if (action=="start") { timed.Start(); return timed.Check(true); }
#if BASELINE
                        timed.Stop();
                        return timed.Check(true);
#else
                        return timed.StopAndReport();
#endif
                    }
                    Check(Finish().State==(action=="start"?"on":"off"),"timing "+action);
                    if (round>0) samples[action].Add((watch.Elapsed.TotalMilliseconds,commands.Count));
                }
            foreach (var (action,list) in samples)
                Console.WriteLine($"TIMING windows {mode} {action} calls={list[0].Calls} median_ms={list.Select(x=>x.Ms).Order().ElementAt(2):0} samples=5");
        }
        return;
    }
    var session = new Session(root,media,project,"1000",Fake);
    Check(session.Check(true).State=="setup" && session.Mode==Session.Nord,"safe defaults");
    Refuses(()=>session.Configure(Session.Own,"","",false),"explicit consent");
    session.Configure(Session.Nord,"test-only","test-only",false);
    Check(!session.Seeding,"seeding default");
    var transferPath=session.At("config/transmission/settings.json");
    var defaults=File.ReadAllText(transferPath);
    File.WriteAllText(transferPath,"broken");
    Check(session.SeedingState==null,"unknown seeding");
    const string custom="""{"ratio_limit":1.25,"ratio_limit_enabled":true,"rpc_port":9091}""";
    File.WriteAllText(transferPath,custom);
    session.ApplySeeding();
    Check(session.Seeding && File.ReadAllText(transferPath)==custom,"custom ratio");
    session.SaveSeeding(false);
    session.ApplySeeding();
    Check(!session.Seeding,"disable custom ratio");
    File.WriteAllText(transferPath,defaults);
    session.SaveSeeding(true);
    Check(new Session(root,media,project).Seeding,"saved seeding");
    void Limit(bool off)
    {
        var value=JsonNode.Parse(File.ReadAllText(session.At("config/transmission/settings.json")))!;
        Check((bool)value["ratio-limit-enabled"]! == off && (double)value["ratio-limit"]! == 0 && (int)value["rpc-port"]! == 9091,"seeding limit");
    }
    session.ApplySeeding();
    Limit(false);
    session.SaveSeeding(false);
    session.Choose(new("fr","uk"));
    Check(new Session(root,media,project).Choices==new Preferences("fr","uk"),"saved languages");
    Check(!calls.Contains("compose") && session.Check(true).State=="off","setup cannot start downloads");
    var offline = File.ReadAllText(session.At("offline.json"));
    Check(offline.Contains("\"network_mode\":\"none\"") && !offline.Contains("ports") && !offline.Contains("secrets"),"sealed setup");
    var spec = File.ReadAllText(session.At("compose.json"));
    Check(!spec.Contains("test-only") && !spec.Contains("0.0.0.0") && spec.Contains("127.0.0.1:29091:9091"),"private bindings");
    File.WriteAllText(session.At("initialized"),"");
    File.AppendAllText(session.At("compose.json")," ");
    Refuses(session.Start,"modified settings");
    session.Configure(Session.Nord,"test-only","test-only",false);
    foreach(var problem in new[]{"health","rules","route","provider","worker"})
    {
        fault = problem;
        calls.Clear();
        Refuses(session.Start,"start "+fault);
        Check(active.Count==0 && (fault=="worker" || !calls.Contains("workers")),"failed start cleanup");
        active.UnionWith(workers.Append("vpn"));
        Check(session.Check(true).State=="blocked" && active.Count==0,"guard "+fault);
    }
    fault="";
    session.Start();
    Limit(true);
    Refuses(()=>session.SaveSeeding(true),"cannot edit active seeding");
    Directory.CreateDirectory(session.At("status.json"));
    session.Snapshot("{}");
    Check(session.Check(true).State=="on","verified start");
    Refuses(()=>session.Configure(Session.Own,"","",true),"live mode changes");
    Refuses(()=>session.Request(new JsonObject { ["action"]="add" },"English"),"missing consent");
    foreach(var confirmed in new JsonNode?[]{null,JsonValue.Create(false)})
        Refuses(()=>session.Request(new JsonObject { ["action"]="transfer", ["confirmed"]=confirmed },"English"),"unconfirmed transfer");
    foreach(var allowed in new[]{new JsonObject { ["action"]="local" },new JsonObject { ["action"]="transfer", ["confirmed"]=true }})
        Check(session.Request(allowed,"English")["protected"]!.GetValue<bool>(),"library requests");
    File.Delete(session.At("compose.json"));
    Check(session.Check(false).State=="blocked" && active.Count==0,"guard without compose");
    session.Configure(Session.Own,"","",true);
    calls.Clear();
    session.Start();
    Check(session.Check(false).Connection(Session.Nord)=="unknown","unchecked mode cannot claim protection");
    Check(session.Check(true).State=="on" && !calls.Contains("run") && !calls.Contains("exec"),"self-managed");
    fault="label";
    Check(session.Check(false).State=="blocked" && active.Count==0,"mode mismatch");
    Console.WriteLine("PASS Windows setup, languages, consent, worker isolation, failed start and stop");
#if !BASELINE
    fault="";
    active.Clear();
    var home=Path.Combine(root,"home");
    var standard=Path.Combine(home,"Videos","Beer Volcano");
    var box=new Session(Path.Combine(home,"Data"),standard,project,"1000",Fake,[home]);
    string Dir(params string[] parts) => Directory.CreateDirectory(Path.Combine([home,..parts])).FullName;
    void Put(string file) { Directory.CreateDirectory(Path.GetDirectoryName(file)!); File.WriteAllText(file,"keep"); }
    string Text(string name) => File.Exists(box.At(name)) ? File.ReadAllText(box.At(name)) : "";
    void Keeps(string downloads,string library,string why)
    {
        var before=(box.Media,box.DownloadFolder,Text("compose.json"),Text("folders.json"));
        Refuses(()=>box.SaveFolders(downloads,library),why);
        Check(before==(box.Media,box.DownloadFolder,Text("compose.json"),Text("folders.json")),why);
    }
    Check(box.Media==standard && box.DownloadFolder==Path.Combine(standard,"Incoming"),"default folders");
    box.Configure(Session.Own,"","",true);
    Check(!Directory.Exists(box.At("secrets")) && !File.Exists(box.At("folders.json")),"external setup");
    var stock=Text("compose.json");
    Check(stock.Contains(standard.Replace('\\','/')+"/Incoming:/downloads\""),"default mounts");
    box.SaveFolders(box.DownloadFolder,box.Media);
    Check(Text("compose.json")==stock,"unchanged defaults");
    var disk=Dir("Disk $ One","Incoming");
    var shelf=Dir("Shelf");
    box.SaveFolders(disk,box.Media);
    Check(box.DownloadFolder==disk && box.Media==standard,"downloads alone");
    box.SaveFolders(box.DownloadFolder,shelf);
    Check(box.Media==shelf && box.DownloadFolder==disk,"library alone");
    var slash=(string s)=>s.Replace('\\','/').Replace("$","$$");
    var mounted=JsonNode.Parse(Text("compose.json"))!["services"]!;
    bool Mounts(string service,string mount)=>mounted[service]!["volumes"]!.AsArray().Any(v=>(string?)v==mount);
    Check(Mounts("transmission",slash(disk)+":/downloads") && Mounts("radarr",slash(disk)+"/complete:/downloads/complete")
        && Mounts("radarr",slash(shelf)+"/Movies:/movies") && Mounts("sonarr",slash(shelf)+"/TV Shows:/tv"),"actual mounts");
    Check(Text("offline.json")==box.Spec(true,Session.Nord),"offline mounts");

    var other=Dir("Other");
    Keeps(shelf,shelf,"same folder");
    Keeps(Dir("Shelf","Movies","new"),shelf,"downloads inside library");
    Directory.Delete(Path.Combine(shelf,"Movies","new"));
    Keeps(other,Dir("Other","library"),"library inside downloads");
    Keeps(Path.GetPathRoot(home)!,shelf,"drive root");
    Keeps(home,shelf,"home");
    Keeps(Dir("Data","config","inside"),shelf,"settings");
    Keeps(Dir(".hidden"),shelf,"hidden");
    Keeps("relative",shelf,"relative");
    Keeps(Path.Combine(home,"absent"),shelf,"missing");
    Keeps(@"\\server\share\folder",shelf,"network share");
    if (!OperatingSystem.IsWindows())
    {
        Keeps(Dir("colon:name"),shelf,"colon");
        Directory.CreateSymbolicLink(Path.Combine(home,"link"),other);
        Keeps(Path.Combine(home,"link"),shelf,"link");
        Directory.CreateSymbolicLink(Path.Combine(home,"alias"),shelf);
        Keeps(Path.Combine(home,"alias","Movies"),shelf,"linked overlap");
    }
    var part=Path.Combine(disk,"incomplete","part");
    Put(part);
    Keeps(other,shelf,"pending files");
    Check(File.Exists(part),"pending kept");
    File.Delete(part);
    var torrent=box.At("config/transmission/torrents/sample.torrent");
    Put(torrent);
    Keeps(other,shelf,"queued transfer");
    File.Delete(torrent);
    var film=Path.Combine(shelf,"Movies","Film","film.mkv");
    Put(film);
    var newShelf=Dir("New Shelf");
    Directory.Move(shelf,shelf+" disconnected");
    Keeps(disk,newShelf,"missing library is not empty");
    Directory.Move(shelf+" disconnected",shelf);
    Keeps(disk,newShelf,"library left behind");
    Put(Path.Combine(newShelf,"Movies","Film","film.mkv"));
    box.SaveFolders(disk,newShelf);
    Check(File.Exists(film),"no deletes");
    active.Add("radarr");
    Keeps(other,newShelf,"running");
    active.Clear();

    box.Configure(Session.Nord,"test-only","test-only",false);
    box.SaveFolders(other,newShelf);
    Check(Text("secrets/password")=="test-only" && Text("compose.json").Contains("gluetun") && Text("compose.json").Contains(slash(other)),"credentials kept");
    File.WriteAllText(box.At("initialized"),"");
    box.Start(); box.Stop();
    box.Configure(Session.Own,"","",true);
    Check(!Text("compose.json").Contains("gluetun") && Text("compose.json").Contains(slash(other)),"switch keeps folders");
    box.Start(); box.Stop();
    Directory.Move(other,other+" unplugged");
    commands.Clear();
    try { box.Start(); throw new Exception("Started with a disconnected folder"); }
    catch (InvalidDataException error) { Check(error.Message.Contains("Reconnect"),"Missing drive needs recovery instructions"); }
    Check(!commands.Any(c=>c.Contains("up")) && !Directory.Exists(other),"no phantom folder");
    Directory.Move(other+" unplugged",other);
    File.WriteAllText(box.At("folders.json"),"{");
    Refuses(box.Start,"damaged folders");
    File.Delete(box.At("folders.json"));
    box.Configure(Session.Own,"","",true);

    box.Start(); box.Stop();
    commands.Clear();
    box.Start();
    Check(!commands.Any(c=>c.Contains("pull")),"warm pull");
    commands.Clear();
    Check(box.StopAndReport().State=="off" && commands.Count==5 && commands[^1][0]=="ps","stop reports its own proof");
    Check(commands.Last(c=>c[0]=="stop").SequenceEqual(["stop",project+"-vpn-1"]),"gateway grace");
    var seen=commands.Count;
    Check(box.Check(true).State=="off" && commands.Count==seen+1,"later checks look again");
    fault="image";
    Refuses(box.Start,"missing image");
    fault=""; commands.Clear();
    box.Start();
    Check(commands.Count(c=>c.Contains("pull"))==1,"pull after failure");
    box.Stop();
    // An unwritable pull marker must not prevent the safety stop.
    var marker=box.At("pulled");
    onWorkersStarted=()=>{
        File.Delete(marker);
        Directory.CreateDirectory(marker);
        fault="worker";
    };
    try { box.Start(); } catch (Exception e) when (e is IOException or UnauthorizedAccessException or InvalidDataException) {}
    Check(active.Count==0,"stop workers even when the pull marker cannot be cleared");
    onWorkersStarted=null;
    fault="";
    Console.WriteLine("PASS Windows folders, switching and warm session reductions");
#endif
    if (args is ["--offline",var uid])
    {
        if (!OperatingSystem.IsLinux() || !int.TryParse(uid,out var id) || id<1) throw new Exception("Linux test only");
        var testRoot = Path.Combine(root,"offline");
        var real = new Session(testRoot,media,project+"offline",uid);
        real.Configure(Session.Nord,"test-only","test-only",false);
        real.SaveSeeding(true);
        real.Prepare();
        real.ApplySeeding();
        Check(File.Exists(real.At("initialized")) && real.Check(false).State=="off","service setup");
        Console.WriteLine("PASS Windows controller and Rust core with isolated Linux services");
    }
}
finally { Directory.Delete(root,true); }
