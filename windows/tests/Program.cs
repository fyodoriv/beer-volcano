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
var fault = "";
string Fake(string[] a)
{
    calls.Add(a[0]);
    switch(a[0])
    {
        case "ps": return string.Join("\r\n",active);
        case "stop":
            foreach(var name in a.Skip(3)) active.Remove(name.Split('-')[1]);
            return "";
        case "inspect":
            if (a[2].Contains("Labels")) return fault=="label" ? "" : Session.Own;
            if (a[2].Contains("Health")) return fault=="health" ? "unhealthy" : "healthy";
            if (a[2].Contains("NetworkMode"))
                return string.Join("\r\n",workers.Select(n => fault=="worker" && n=="radarr" ? "default" : "container:test"));
            return "test";
        case "exec":
            if (a[2]=="ip") return fault=="route" ? "dev eth0 " : "dev tun0 src";
            return fault=="rules" ? "" : "-P OUTPUT DROP\r\n-A OUTPUT -o eth0 -m owner --uid-owner 1000 -m conntrack --ctdir ORIGINAL -j DROP";
        case "run": return fault=="provider" ? "{}" : """{"protected":true,"country_code":"CA"}""";
        case "compose":
            if (a.Contains("up"))
            {
                if (a.Contains("vpn")) active.Add("vpn");
                else { calls.Add("workers"); active.UnionWith(workers); }
            }
            return "";
        default: throw new Exception("Unexpected command");
    }
}
try
{
    var session = new Session(root,media,project,"1000",Fake);
    Check(session.Check(true).State=="setup" && session.Mode==Session.Nord,"safe defaults");
    Refuses(()=>session.Configure(Session.Own,"","",false),"explicit consent");
    session.Configure(Session.Nord,"test-only","test-only",false);
    Check(!session.Seeding,"seeding default");
    var transferPath=session.At("config/transmission/settings.json");
    var defaults=File.ReadAllText(transferPath);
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
    File.Delete(session.At("compose.json"));
    Check(session.Check(false).State=="blocked" && active.Count==0,"guard without compose");
    session.Configure(Session.Own,"","",true);
    calls.Clear();
    session.Start();
    Check(session.Check(true).State=="on" && !calls.Contains("run") && !calls.Contains("exec"),"self-managed");
    fault="label";
    Check(session.Check(false).State=="blocked" && active.Count==0,"mode mismatch");
    Console.WriteLine("PASS Windows setup, languages, consent, worker isolation, failed start and stop");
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
