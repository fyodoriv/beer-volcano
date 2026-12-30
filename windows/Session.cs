using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace BeerVolcano;

internal sealed record Preferences(string Audio = "en", string Subtitles = "en");
internal sealed record Status(string State, string Message, string? VerifiedMode=null)
{
    internal string Connection(string preference) =>
        State=="on" && VerifiedMode!=preference ? "unknown":preference;
}
internal sealed record Folders(string Downloads, string Library);

// One Windows account owns this directory. The tray process serializes service changes.
// Docker owns the queue across app restarts. Logs never receive process input or output.
internal sealed class Session
{
    internal const string Nord = "nordvpn", Own = "self-managed";
    internal static readonly Dictionary<string, int> Ports = new()
    {
        ["radarr"] = 7878, ["sonarr"] = 8989, ["prowlarr"] = 9696,
        ["transmission"] = 9091, ["bazarr"] = 6767
    };
    readonly string root, project, uid, docker, core;
    readonly Dictionary<string, string> images = new();
    readonly Func<string[], string>? simulated;
    readonly string defaultMedia;
    readonly string[] restricted;
    // Library root with Movies and TV Shows. Downloads root with complete and incomplete.
    internal string Media => TrySaved()?.Library ?? defaultMedia;
    internal string DownloadFolder => TrySaved()?.Downloads ?? Path.Combine(defaultMedia,"Incoming");
    internal string At(string name) => Path.Combine(root, name);
    string Gateway => project + "-vpn-1";
    string Rule => $"-o eth0 -m owner --uid-owner {uid} -m conntrack --ctdir ORIGINAL -j DROP";
    const string Resolver = "nameserver 127.0.0.1\noptions attempts:1 timeout:2\n";
    internal bool Ready => File.Exists(At("connection"));
    internal string Mode => !Ready ? Nord : File.ReadAllText(At("connection")) switch
    {
        Own => Own, Nord => Nord, _ => throw new InvalidDataException()
    };

    internal Session(string root, string media, string project, string uid = "1000",
                     Func<string[], string>? simulated = null, string[]? restricted = null)
    {
        this.root = root;
        this.project = project;
        this.uid = uid;
        this.simulated = simulated;
        defaultMedia = media;
        // Folders that must not be shared with containers: the profile itself, then system and app data.
        this.restricted = restricted ?? new[] {
            Environment.SpecialFolder.UserProfile, Environment.SpecialFolder.LocalApplicationData,
            Environment.SpecialFolder.ApplicationData, Environment.SpecialFolder.CommonApplicationData,
            Environment.SpecialFolder.Windows, Environment.SpecialFolder.ProgramFiles, Environment.SpecialFolder.ProgramFilesX86
        }.Select(f => Environment.GetFolderPath(f,Environment.SpecialFolderOption.DoNotVerify)).ToArray();
        docker = OperatingSystem.IsWindows() ? @"C:\Program Files\Docker\Docker\resources\bin\docker.exe" : "/usr/bin/docker";
        core = Path.Combine(AppContext.BaseDirectory, OperatingSystem.IsWindows() ? "bv-core.exe" : "bv-core");
        foreach (var line in File.ReadLines(Path.Combine(AppContext.BaseDirectory, "Dockerfile")))
        {
            if (line.StartsWith('#') || line.Length == 0) continue;
            var m = Regex.Match(line, @"^FROM ([a-z./]+):latest@(sha256:[a-f0-9]{64}) AS ([a-z]+)$");
            var name = m.Groups[3].Value;
            Require(m.Success && (name == "vpn" || Ports.ContainsKey(name)));
            Require(m.Groups[1].Value == (name == "vpn" ? "qmcgaw/gluetun" : "lscr.io/linuxserver/" + name));
            images.Add(name, m.Groups[1].Value + "@" + m.Groups[2].Value);
        }
        Require(images.Count == 6);
    }

    static void Require(bool ok, string message = "Service check failed.")
    {
        if (!ok) throw new InvalidDataException(message);
    }

    string Run(string file, string[] args, int seconds, string? input = null)
    {
        if (simulated != null) return simulated(args);
        var start = new ProcessStartInfo(file)
        {
            UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true,
            RedirectStandardError = true, RedirectStandardInput = true, WorkingDirectory = root,
            StandardInputEncoding = new UTF8Encoding(false), StandardOutputEncoding = Encoding.UTF8
        };
        foreach (var key in start.Environment.Keys.ToArray())
            if (key.StartsWith("DOCKER_") || key.StartsWith("COMPOSE_")) start.Environment.Remove(key);
        start.Environment["COMPOSE_DISABLE_ENV_FILE"] = "1";
        start.Environment["DOCKER_HOST"] = OperatingSystem.IsWindows()
            ? "npipe:////./pipe/dockerDesktopLinuxEngine" : "unix:///var/run/docker.sock";
        foreach (var arg in args) start.ArgumentList.Add(arg);
        using var p = Process.Start(start) ?? throw new IOException();
        var output = p.StandardOutput.ReadToEndAsync();
        var errors = p.StandardError.BaseStream.CopyToAsync(Stream.Null);
        if (input != null) p.StandardInput.Write(input);
        p.StandardInput.Close();
        if (!p.WaitForExit(seconds * 1000))
        {
            p.Kill(true);
            throw new TimeoutException();
        }
        Require(p.ExitCode == 0);
        errors.GetAwaiter().GetResult();
        return output.GetAwaiter().GetResult().Trim();
    }

    string Docker(params string[] args) => Run(docker, args, 30);
    void Compose(bool offline, params string[] args) =>
        Run(docker, ["compose", "-p", project, "-f", At(offline ? "offline.json" : "compose.json"), ..args],
            args[0] == "pull" ? 900 : 180);

    // Generate from pinned source again at every start. Never trust an old Compose file.
    internal string Spec(bool offline, string mode)
    {
        var own = mode == Own;
        var services = new Dictionary<string, object>();
        var doc = new Dictionary<string, object> { ["name"] = project, ["services"] = services };
        var ports = Ports.Values.Order().ToArray();
        var published = ports.Select(p => $"127.0.0.1:{20000+p}:{p}").ToArray();
        if (offline || own)
        {
            var gateway = new Dictionary<string, object>
            {
                ["image"] = images["bazarr"], ["restart"] = "no", ["entrypoint"] = new[] {"sleep","infinity"},
                ["stop_grace_period"] = "1s", ["healthcheck"] = new { disable = true }, ["cap_drop"] = new[] {"ALL"}
            };
            if (offline) gateway["network_mode"] = "none";
            else
            {
                gateway["ports"] = published;
                gateway["labels"] = new[] { "dev.fyodoriv.beervolcano.connection=" + Own };
            }
            services["vpn"] = gateway;
        }
        else
        {
            doc["secrets"] = new { openvpn_user = new {file = "./secrets/user"}, openvpn_password = new {file = "./secrets/password"} };
            services["vpn"] = new
            {
                image = images["vpn"], restart = "no", cap_add = new[] {"NET_ADMIN"},
                devices = new[] {"/dev/net/tun:/dev/net/tun"}, ports = published,
                secrets = new[] {"openvpn_user", "openvpn_password"},
                volumes = new[] {"./post-rules.txt:/iptables/post-rules.txt:ro"},
                sysctls = new[] {"net.ipv6.conf.all.disable_ipv6=1","net.ipv6.conf.default.disable_ipv6=1"},
                environment = new { VPN_SERVICE_PROVIDER = "nordvpn", VPN_TYPE = "openvpn",
                    OPENVPN_PROTOCOL = "udp", SERVER_COUNTRIES = "Canada", FIREWALL = "on",
                    VERSION_INFORMATION = "off", FIREWALL_INPUT_PORTS = string.Join(",", ports) }
            };
        }
        var chosen = Saved();
        var downloads = chosen.Downloads.Replace('\\','/').Replace("$","$$");
        var library = chosen.Library.Replace('\\','/').Replace("$","$$");
        foreach (var (name, _) in Ports)
        {
            var mounts = new List<string> { $"./config/{name}:/config" };
            if (offline || !own) mounts.Add("./resolv.conf:/etc/resolv.conf:ro");
            if (name == "transmission") mounts.Add(downloads + ":/downloads");
            if (name is "radarr" or "sonarr") mounts.Add(downloads + "/complete:/downloads/complete");
            if (name is "radarr" or "bazarr") mounts.Add(library + "/Movies:/movies");
            if (name is "sonarr" or "bazarr") mounts.Add(library + "/TV Shows:/tv");
            services[name] = new
            {
                image = images[name], restart = "no", network_mode = "service:vpn",
                depends_on = new { vpn = new { condition = offline || own ? "service_started" : "service_healthy" } },
                cap_drop = new[] {"NET_RAW"}, volumes = mounts,
                environment = new { PUID = uid, PGID = uid, TZ = "Etc/UTC", UMASK = "022" }
            };
        }
        return JsonSerializer.Serialize(doc);
    }

    void Save(string name, string text)
    {
        var temp = At(Guid.NewGuid().ToString("N"));
        try { File.WriteAllText(temp, text); File.Move(temp, At(name), true); }
        finally { File.Delete(temp); }
    }

    bool CustomFolders => File.Exists(At("folders.json"));
    // A damaged choice must stop the caller. Only a missing file means the defaults.
    Folders Saved()
    {
        if (!CustomFolders) return new(Path.Combine(defaultMedia,"Incoming"),defaultMedia);
        Folders? saved;
        try { saved = JsonSerializer.Deserialize<Folders>(File.ReadAllText(At("folders.json"))); }
        catch (JsonException) { saved = null; }
        Require(saved?.Downloads is {} d && saved.Library is {} l && Path.IsPathFullyQualified(d) && Path.IsPathFullyQualified(l),
            "Check folder settings.");
        return saved!;
    }
    Folders? TrySaved()
    {
        try { return Saved(); }
        catch (Exception e) when(e is IOException or InvalidDataException or UnauthorizedAccessException) { return null; }
    }
    // Follow links in every part of the path, so two names for one folder compare equal.
    // Preserve the real spelling while looking up links on case-sensitive volumes.
    static string Resolved(string path) => FollowLinks(path).ToLowerInvariant();
    static string FollowLinks(string path)
    {
        var full = Path.TrimEndingDirectorySeparator(Path.GetFullPath(path));
        var parent = Path.GetDirectoryName(full);
        if (parent == null) return full;
        var here = Path.Combine(FollowLinks(parent),Path.GetFileName(full));
        var target = new DirectoryInfo(here).LinkTarget == null ? null : Directory.ResolveLinkTarget(here,true);
        return target == null ? here : FollowLinks(target.FullName);
    }
    static bool Within(string a, string b) =>
        a == b || a.StartsWith(Path.EndsInDirectorySeparator(b) ? b : b + Path.DirectorySeparatorChar);
    static bool IsFolder(string path) => new DirectoryInfo(path) is { Exists: true, LinkTarget: null };
    static string[] Inside(Folders f) => [Path.Combine(f.Downloads,"complete"), Path.Combine(f.Downloads,"incomplete"),
        Path.Combine(f.Library,"Movies"), Path.Combine(f.Library,"TV Shows")];

    void ValidateFolders(Folders chosen)
    {
        const string separate = "Choose a separate media folder.";
        foreach (var path in new[] {chosen.Downloads,chosen.Library})
        {
            Require(Path.IsPathFullyQualified(path) && !path.StartsWith(@"\\") && !path.StartsWith("//"), "Choose a folder on this computer.");
            Require(IsFolder(path), "Choose a folder you can read and change.");
            var full = Path.GetFullPath(path);
            var drive = Path.GetPathRoot(full)!;
            // Compose splits mounts at colons. Only the drive letter may have one.
            Require(!full[drive.Length..].Contains(':') && !full.Any(char.IsControl), separate);
            if (OperatingSystem.IsWindows()) Require(new DriveInfo(drive).DriveType != DriveType.Network, "Choose a folder on this computer.");
            var place = Resolved(full);
            Require(place != Resolved(drive) && !place.Split(Path.DirectorySeparatorChar).Any(p => p.StartsWith('.')), separate);
            var own = Resolved(root);
            Require(!Within(place,own) && !Within(own,place) && !Within(place,Resolved(AppContext.BaseDirectory)), separate);
            for (var i = 0; i < restricted.Length; i++)
            {
                if (restricted[i].Length == 0) continue;
                var other = Resolved(restricted[i]);
                // The first entry is the profile: its subfolders are fine, itself and its parents are not.
                Require(i == 0 ? !Within(other,place) : !Within(place,other), separate);
            }
            try { _ = Directory.EnumerateFileSystemEntries(full).Any(); }
            catch (UnauthorizedAccessException) { Require(false, "Choose a folder you can read and change."); }
        }
        var d = Resolved(chosen.Downloads);
        var l = Resolved(chosen.Library);
        // The original layout keeps downloads in Incoming inside the library.
        Require(d == Path.Combine(l,"incoming") || !Within(d,l) && !Within(l,d), "Choose folders that do not overlap.");
        foreach (var path in Inside(chosen))
            Require(!Path.Exists(path) || IsFolder(path), "Check the folders inside your media folders.");
    }
    // A missing folder is empty. An unreadable one throws, which keeps the old choice.
    static HashSet<string> Entries(string path) => !Directory.Exists(path) ? [] :
        Directory.EnumerateFileSystemEntries(path).Select(p => Path.GetFileName(p)).Where(n => !n.StartsWith('.')).ToHashSet();

    // Choose new places only. Media and downloads are never moved or deleted here.
    // Caller holds the tray operation lock.
    internal void SaveFolders(string downloads, string library)
    {
        Directory.CreateDirectory(root);
        Require(Running().Count == 0, "Stop media apps before changing folders.");
        ValidateFolders(new(downloads,library));
        var chosen = new Folders(Path.GetFullPath(downloads),Path.GetFullPath(library));
        var old = Saved();
        if (Ready || CustomFolders)
            Require(IsFolder(old.Downloads) && IsFolder(old.Library) && Inside(old).All(IsFolder),
                "Reconnect the current download and library folders before switching.");
        if (Resolved(old.Downloads) != Resolved(chosen.Downloads))
            Require(new[] { Path.Combine(old.Downloads,"complete"), Path.Combine(old.Downloads,"incomplete"),
                At("config/transmission/torrents"), At("config/transmission/resume") }.All(p => Entries(p).Count == 0),
                "Finish or remove pending downloads first.");
        // A title missing from the new library could be downloaded again.
        if (Resolved(old.Library) != Resolved(chosen.Library))
            foreach (var name in new[] {"Movies","TV Shows"})
                Require(Entries(Path.Combine(old.Library,name)).IsSubsetOf(Entries(Path.Combine(chosen.Library,name))),
                    "Copy your movies and shows to the new library folder first.");
        var mode = Ready ? Mode : null;
        foreach (var path in Inside(chosen)) Directory.CreateDirectory(path);
        Save("folders.json",JsonSerializer.Serialize(chosen));
        if (mode != null) WriteSpecs(mode);
    }
    // Docker would create a missing source, hiding an unplugged drive behind an empty folder.
    void CheckFolders()
    {
        if (!CustomFolders) return;
        var chosen = Saved();
        Require(IsFolder(chosen.Downloads) && IsFolder(chosen.Library) && Inside(chosen).All(IsFolder),
            "Reconnect your drive or restore the media folders at their original paths.");
        ValidateFolders(chosen);
    }
    void WriteSpecs(string mode)
    {
        Save("offline.json", Spec(true, Nord));
        Save("compose.json", Spec(false, mode));
    }

    // Per-user opt-in. The tray holds its operations lock during changes.
    const string TransferFile="config/transmission/settings.json", PendingSeed="pending-seeding";
    internal bool Seeding => SeedingState==true;
    internal bool? SeedingState
    {
        get
        {
            try
            {
                if(File.Exists(At(PendingSeed))) return File.ReadAllText(At(PendingSeed)) switch {"on"=>true,"off"=>false,_=>null};
                if(!File.Exists(At(TransferFile))) return false;
                var settings=JsonNode.Parse(File.ReadAllText(At(TransferFile)))!.AsObject();
                var limited=(bool?)(settings["ratio-limit-enabled"] ?? settings["ratio_limit_enabled"]);
                var ratio=(double?)(settings["ratio-limit"] ?? settings["ratio_limit"]);
                if(limited==null || ratio==null || ratio<0)return null;
                return limited==false || ratio>0;
            }
            catch {return null;}
        }
    }
    internal void SaveSeeding(bool enabled)
    {
        Require(Ready && Running().Count==0);
        Save(PendingSeed,enabled?"on":"off");
    }
    // Apply to the stopped service after first-run setup, before going online.
    internal void ApplySeeding()
    {
        if(!File.Exists(At(PendingSeed))) return;
        var choice=File.ReadAllText(At(PendingSeed));
        Require(choice is "on" or "off");
        const string file=TransferFile;
        var settings=JsonNode.Parse(File.ReadAllText(At(file)))!.AsObject();
        var enabled=choice=="on";
        var found=false;
        foreach(var prefix in new[]{"ratio-limit","ratio_limit"})
        {
            if(!settings.ContainsKey(prefix)) continue;
            settings[prefix+(prefix.Contains('-')?"-enabled":"_enabled")]=!enabled;
            if(!enabled) settings[prefix]=0;
            found=true;
        }
        Require(found);
        Save(file,settings.ToJsonString());
        File.Delete(At(PendingSeed));
    }

    internal Preferences Choices => File.Exists(At("languages.json"))
        ? JsonSerializer.Deserialize<Preferences>(File.ReadAllText(At("languages.json"))) ?? throw new InvalidDataException()
        : new();

    internal void Snapshot(string text)
    {
        try { Save("status.json",text); }
        catch (Exception e) when(e is IOException or UnauthorizedAccessException) { /* Status is optional. */ }
    }

    internal void Choose(Preferences choices)
    {
        Directory.CreateDirectory(root);
        Save("languages.json", JsonSerializer.Serialize(choices));
    }

    internal void Configure(string mode, string user, string password, bool confirmed)
    {
        Require(mode == Nord ? new[] {user,password}.All(s => s.Length is >0 and <=256 && !s.Any(char.IsWhiteSpace))
                            : mode == Own && confirmed);
        Directory.CreateDirectory(root);
        Require(Running().Count == 0);
        if (CustomFolders) CheckFolders();
        else foreach (var dir in new[] {"Incoming/complete","Incoming/incomplete","Movies","TV Shows"})
            Directory.CreateDirectory(Path.Combine(defaultMedia, dir));
        foreach (var name in Ports.Keys) Directory.CreateDirectory(At("config/" + name));
        if (mode == Nord)
        {
            Directory.CreateDirectory(At("secrets"));
            Save("secrets/user", user);
            Save("secrets/password", password);
            Save("post-rules.txt", "iptables -I OUTPUT " + Rule + "\n");
        }
        Save("resolv.conf", Resolver);
        if (!File.Exists(At("config/transmission/settings.json")))
            Save("config/transmission/settings.json", """
                {"rpc-bind-address":"0.0.0.0","rpc-enabled":true,"rpc-port":9091,
                 "watch-dir-enabled":false,"port-forwarding-enabled":false,"rpc-whitelist-enabled":false,
                 "rpc-host-whitelist-enabled":true,"rpc-host-whitelist":"127.0.0.1,localhost",
                 "download-dir":"/downloads/complete","incomplete-dir":"/downloads/incomplete",
                 "incomplete-dir-enabled":true,"ratio-limit-enabled":true,"ratio-limit":0,
                 "download-queue-enabled":true,"download-queue-size":1}
                """);
        WriteSpecs(mode);
        Save("connection", mode);
    }

    HashSet<string> Running() => Docker("ps","--filter","label=com.docker.compose.project="+project,
        "--format","{{.Label \"com.docker.compose.service\"}}").Split(['\n','\r'],StringSplitOptions.RemoveEmptyEntries).ToHashSet();
    string Inspect(string field) => Docker("inspect","-f","{{"+field+"}}",Gateway);
    void Workers()
    {
        // One call returns the gateway ID, then each worker's network.
        var lines = Docker(["inspect","-f","{{.Id}} {{.HostConfig.NetworkMode}}", Gateway, ..Ports.Keys.Select(n => project+"-"+n+"-1")])
            .Replace("\r","").Split('\n').Select(l => l.Split(' ')).ToArray();
        var id = lines[0][0];
        Require(lines.Length == Ports.Count+1 && id.Length > 0 && lines.Skip(1).All(l => l.Length == 2 && l[1] == "container:"+id));
    }
    void Verify(string mode, bool probe)
    {
        if (mode == Own)
        {
            Require(Inspect("index .Config.Labels \"dev.fyodoriv.beervolcano.connection\"") == Own);
            return;
        }
        Require(Inspect(".State.Health.Status") == "healthy");
        var rules = Docker("exec",Gateway,"iptables","-S","OUTPUT").Replace("\r","").Split('\n');
        Require(rules.Take(2).SequenceEqual(["-P OUTPUT DROP","-A OUTPUT "+Rule]));
        Require(Docker("exec",Gateway,"ip","route","get","1.1.1.1").Contains("dev tun0 "));
        if (!probe) return;
        var info = JsonNode.Parse(Docker("run","--rm","--pull","never","--network","container:"+Gateway,
            "--user",uid+":"+uid,"--cap-drop","ALL","-v",At("resolv.conf")+":/etc/resolv.conf:ro",
            "--entrypoint","curl",images["radarr"],"-q","-fsS","--max-time","16",
            "https://api.nordvpn.com/v1/helpers/ips/insights"));
        Require((bool?)info?["protected"] == true && (string?)info?["country_code"] == "CA");
    }
    void Validate(string mode)
    {
        Require(File.ReadAllText(At("compose.json")) == Spec(false,mode));
        Require(File.ReadAllText(At("offline.json")) == Spec(true,Nord));
        Require(File.ReadAllText(At("resolv.conf")) == Resolver);
        if (mode == Nord) Require(File.ReadAllText(At("post-rules.txt")) == "iptables -I OUTPUT "+Rule+"\n");
    }
    // Stop ends by proving nothing runs. Use this result at once instead of checking again.
    // Later refresh, guard and quit checks must still call Check.
    internal Status StopAndReport()
    {
        Stop();
        return Off();
    }
    internal void Stop()
    {
        var running = Running();
        var workers = Ports.Keys.Where(running.Contains).Select(n => project+"-"+n+"-1").ToArray();
        if (workers.Length > 0) Run(docker,["stop","-t","45",..workers],135);
        running = Running();
        Require(!running.Overlaps(Ports.Keys));
        // Use the container's own grace. The self-managed placeholder ignores signals.
        if (running.Contains("vpn")) Run(docker,["stop",Gateway],135);
        Require(Running().Count == 0);
    }

    internal void Prepare()
    {
        if (File.Exists(At("initialized"))) return;
        Validate(Mode);
        Require(Running().Count == 0);
        try
        {
            Compose(true,"up","-d","--pull","never");
            Require(Inspect(".HostConfig.NetworkMode") == "none");
            Workers();
            Run(core,["connect",project,At("config")],180);
        }
        finally { Compose(true,"down"); }
        Run(core,["subtitles",project,At("config")],30);
        Save("initialized","");
    }
    internal void Start()
    {
        Require(Ready && Running().Count == 0);
        var mode = Mode;
        CheckFolders();
        Validate(mode);
        // Pinned images only change with an app update. Skip the pull once these are present.
        var pins = string.Join("\n",images.Values.Order());
        if (!File.Exists(At("initialized")) || !File.Exists(At("pulled")) || File.ReadAllText(At("pulled")) != pins)
        {
            Compose(false,"pull","--policy","missing");
            Save("pulled",pins);
        }
        Prepare();
        ApplySeeding();
        try
        {
            Validate(mode);
            Compose(false,"up","-d","--pull","never","--wait","--wait-timeout","95","vpn");
            Verify(mode,true);
            Compose(false,["up","-d","--pull","never","--no-deps","--wait",..Ports.Keys]);
            Workers();
            Verify(mode,false);
        }
        // Pull again next time in case an image was removed.
        catch
        {
            Stop();
            File.Delete(At("pulled"));
            throw;
        }
    }

    internal Status Check(bool probe)
    {
        Directory.CreateDirectory(root);
        HashSet<string> running;
        try { running = Running(); }
        catch { return new("unavailable","Start Docker Desktop in Linux mode and refresh. Check for running services before quitting."); }
        if (running.Count == 0) return Off();
        try
        {
            Require(Ready && running.SetEquals(Ports.Keys.Append("vpn")));
            var mode = Mode;
            Validate(mode);
            Verify(mode,probe);
            Workers();
            return new("on",mode == Nord ? "Download VPN verified." : "VPN protection is not checked.",mode);
        }
        catch
        {
            try { Stop(); return new("blocked","Connection check failed. Downloads stopped."); }
            catch { return new("partial","Stop incomplete. Retry Stop or check Docker Desktop now."); }
        }
    }

    Status Off() => Ready ? new("off","Downloads stopped. Plex is available.") : new("setup","Choose a download connection first.");

    // Caller holds the tray operation lock. Check the actual network before each service request.
    internal JsonObject Request(JsonObject request, string audio)
    {
        var verified = Check(false);
        var mode = verified.VerifiedMode;
        Require(verified.State == "on" && Ready && mode == Mode);
        var action = (string?)request["action"];
        Require(action is "queue" or "search" or "add" or "local" or "library" or "episodes" or "transfer");
        if (action == "transfer") Require((bool?)request["confirmed"] == true, "Confirm the transfer change.");
        if (action == "add")
        {
            Require((bool?)request["rightsConfirmed"] == true && !request.ContainsKey("automatic"));
            request["preferredAudio"] = audio;
        }
        var output = Run(core,["desktop-request",project,At("config")],65,request.ToJsonString());
        var result = JsonNode.Parse(output)!.AsObject();
        result["protected"] = mode == Nord;
        result["selfManaged"] = mode == Own;
        return result;
    }
    internal void Sync(Preferences saved)
    {
        Require(Choices == saved && Check(false).State == "on");
        Run(core,["languages",project,At("config"),saved.Subtitles],65);
    }
}
