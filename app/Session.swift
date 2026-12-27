import Foundation
import AppKit

struct Failure: Error {
    let text: String
    init(_ text:String) { self.text=text }
}

typealias JSON = [String:Any]

// One private project per macOS user. Docker owns running jobs across menu launches.
struct Session {
    let root:URL
    let media:URL
    let project:String
    let files=FileManager.default
    let docker="/Applications/Docker.app/Contents/Resources/bin/docker"
    let workers=["transmission","sonarr","radarr","prowlarr","bazarr"]
    let ports=["transmission":9091,"sonarr":8989,"radarr":7878,"prowlarr":9696,"bazarr":6767]
    let links=["movies":("Add a movie","radarr","/add/new"),"shows":("Add a show","sonarr","/add/new"),
               "queue":("Downloads","transmission","/transmission/web/"),"subs":("Subtitles","bazarr","/"),
               "search":("Search sources","prowlarr","/"),"plex":("Open Plex","plex","/web/")]
    var actions:[String:String] {
        links.mapValues{$0.0}.merging(["start":"Start media apps","stop":"Stop media apps","status":"Refresh",
            "setup":"Set up NordVPN","library":"Media folders","help":"Guide"]) {a,_ in a}
    }
    init(home:URL = FileManager.default.homeDirectoryForCurrentUser, trial:String?=nil) {
        // Keep an existing installation together. Compose mounts depend on these paths.
        let support=home.appendingPathComponent("Library/Application Support")
        let movies=home.appendingPathComponent("Movies")
        let previous="Pastafarian Play", current="Noodly Play"
        let legacy=files.fileExists(atPath:support.appendingPathComponent(previous).path) ||
            (!files.fileExists(atPath:support.appendingPathComponent(current).path) &&
             files.fileExists(atPath:movies.appendingPathComponent(previous).path))
        let folder=legacy ? previous : current
        root=support.appendingPathComponent(folder)
        media=movies.appendingPathComponent(folder)
        project=trial ?? "pastafarianplay\(getuid())"
    }
    func path(_ name:String)->URL { root.appendingPathComponent(name) }
    var ready:Bool { files.fileExists(atPath:path("compose.json").path) }
    var initialized:Bool { files.fileExists(atPath:path("initialized").path) }
    func folder(_ url:URL)throws {
        try files.createDirectory(at:url,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
        guard try url.resourceValues(forKeys:[.isSymbolicLinkKey]).isSymbolicLink != true else {throw Failure("Choose a local folder.")}
    }
    func write(_ data:Data,_ name:String)throws {
        let file=path(name)
        try data.write(to:file,options:.atomic)
        try files.setAttributes([.posixPermissions:0o600],ofItemAtPath:file.path)
    }
    func configure(user:String,password:String)throws {
        try folder(root)
        let fd=open(path("lock").path,O_CREAT|O_WRONLY,0o600)
        guard fd>=0 else {throw Failure("Cannot access settings.")}
        defer {close(fd)}
        guard flock(fd,LOCK_EX|LOCK_NB)==0 else {throw Failure("Please wait until the current action finishes.")}
        if ready, try !running().isEmpty {throw Failure("Stop media apps before changing credentials.")}
        try save(user:user,password:password)
    }
    func save(user:String,password:String)throws {
        guard [user,password].allSatisfy({!$0.isEmpty && $0.count<=256 && $0.rangeOfCharacter(from:.whitespacesAndNewlines)==nil}) else {
            throw Failure("Enter both NordVPN service credentials.")
        }
        try folder(root)
        try folder(path("secrets"))
        try folder(media)
        for name in ["Incoming/complete","Incoming/incomplete","Movies","TV Shows"] {try folder(media.appendingPathComponent(name))}
        for name in workers {try folder(path("config/"+name))}
        try write(Data(user.utf8),"secrets/user")
        try write(Data(password.utf8),"secrets/password")
        try write(Data("nameserver 127.0.0.1\noptions attempts:1 timeout:2\n".utf8),"resolv.conf")
        try write(Data(("iptables -I OUTPUT "+dropRule+"\n").utf8),"post-rules.txt")
        if !files.fileExists(atPath:path("config/transmission/settings.json").path) {
            let settings:JSON=["rpc-bind-address":"0.0.0.0","rpc-enabled":true,"rpc-port":9091,
                "watch-dir-enabled":false,"port-forwarding-enabled":false,"rpc-whitelist-enabled":false,
                "rpc-host-whitelist-enabled":true,"rpc-host-whitelist":"127.0.0.1,localhost",
                "download-dir":"/downloads/complete","incomplete-dir":"/downloads/incomplete",
                "incomplete-dir-enabled":true,"ratio-limit-enabled":true,"ratio-limit":0,
                "download-queue-enabled":true,"download-queue-size":1]
            try write(try JSONSerialization.data(withJSONObject:settings),"config/transmission/settings.json")
        }
        for offline in [true,false] {
            try write(try spec(offline),offline ? "offline.json":"compose.json")
        }
    }
    var dropRule:String {"-o eth0 -m owner --uid-owner \(getuid()) -m conntrack --ctdir ORIGINAL -j DROP"}
    func images()throws->[String:String] {
        try JSONDecoder().decode([String:String].self,from:Data(contentsOf:Bundle.main.url(forResource:"images",withExtension:"json")!))
    }
    func spec(_ offline:Bool)throws->Data {
        let pins=try images()
        let zone=TimeZone.current.identifier
        var services=[String:JSON]()
        var spec:JSON=["name":project]
        if offline {
            services["vpn"]=["image":pins["bazarr"]!,"restart":"no","network_mode":"none","entrypoint":["sleep","infinity"],"stop_grace_period":"1s","healthcheck":["disable":true]]
        } else {
            let secrets=["openvpn_user":["file":"./secrets/user"],"openvpn_password":["file":"./secrets/password"]]
            spec["secrets"]=secrets
            services["vpn"]=["image":pins["vpn"]!,"restart":"no","cap_add":["NET_ADMIN"],"devices":["/dev/net/tun:/dev/net/tun"],
               "volumes":["./post-rules.txt:/iptables/post-rules.txt:ro"],"secrets":secrets.keys.sorted(),
               "sysctls":["net.ipv6.conf.all.disable_ipv6":"1","net.ipv6.conf.default.disable_ipv6":"1"],
               "ports":ports.values.sorted().map{"127.0.0.1:\($0+20000):\($0)"},
               "environment":["VPN_SERVICE_PROVIDER":"nordvpn","VPN_TYPE":"openvpn","OPENVPN_PROTOCOL":"udp",
                  "SERVER_COUNTRIES":"Canada","FIREWALL":"on","VERSION_INFORMATION":"off","TZ":zone,
                  "FIREWALL_INPUT_PORTS":ports.values.sorted().map(String.init).joined(separator:",")]]
        }
        for name in workers {
            var volumes=["./config/\(name):/config","./resolv.conf:/etc/resolv.conf:ro"]
            let base=media.path.replacingOccurrences(of:"$",with:"$$")
            if name=="transmission" {volumes.append(base+"/Incoming:/downloads")}
            if ["radarr","sonarr"].contains(name) {volumes.append(base+"/Incoming/complete:/downloads/complete")}
            if ["radarr","bazarr"].contains(name) {volumes.append(base+"/Movies:/movies")}
            if ["sonarr","bazarr"].contains(name) {volumes.append(base+"/TV Shows:/tv")}
            services[name]=["image":pins[name]!,"restart":"no","network_mode":"service:vpn",
                 "depends_on":["vpn":["condition":offline ? "service_started":"service_healthy"]],
                 "cap_drop":["NET_RAW"],"volumes":volumes,
                 "environment":["PUID":String(getuid()),"PGID":String(getgid()),"TZ":zone,"UMASK":"022"]]
        }
        spec["services"]=services
        return try JSONSerialization.data(withJSONObject:spec,options:[.sortedKeys,.withoutEscapingSlashes])
    }
    @discardableResult
    func run(_ args:[String],_ timeout:Double=15,_ executable:String?=nil)throws->String {
        let p=Process(), pipe=Pipe()
        p.executableURL=URL(fileURLWithPath:executable ?? docker)
        p.arguments=args
        let home=files.homeDirectoryForCurrentUser.path
        p.environment=["HOME":home,"PATH":"/Applications/Docker.app/Contents/Resources/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
                       "DOCKER_HOST":"unix://"+home+"/.docker/run/docker.sock","COMPOSE_DISABLE_ENV_FILE":"1"]
        p.standardError=FileHandle.nullDevice
        p.standardInput=FileHandle.nullDevice
        p.standardOutput=pipe
        let timer=DispatchWorkItem { if p.isRunning {p.terminate()} }
        try p.run()
        DispatchQueue.global().asyncAfter(deadline:.now()+timeout,execute:timer)
        defer {timer.cancel()}
        let data=pipe.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        #if TEST
        if p.terminationStatus != 0, let safe=String(data:data,encoding:.utf8),safe.hasPrefix("Setup failed on line ") {print(safe.prefix(80))}
        #endif
        guard p.terminationStatus==0 else {throw Failure("Check Docker Desktop and retry.")}
        return String(decoding:data,as:UTF8.self).trimmingCharacters(in:.whitespacesAndNewlines)
    }
    func compose(_ args:[String],offline:Bool=false,limit:Double=135)throws {
        try run(["compose","-p",project,"-f",path(offline ? "offline.json":"compose.json").path]+args,limit)
    }
    func running()throws->Set<String> {
        let output=try run(["ps","--filter","label=com.docker.compose.project="+project,"--format","{{.Label \"com.docker.compose.service\"}}"])
        return Set(output.split(separator:"\n").map(String.init))
    }
    var gateway:String {project+"-vpn-1"}
    func verify(_ probe:Bool=false)throws {
        let issue=Failure("VPN or firewall check failed.")
        guard try run(["inspect","-f","{{.State.Health.Status}}",gateway])=="healthy" else {throw issue}
        let rules=try run(["exec",gateway,"iptables","-S","OUTPUT"]).components(separatedBy:"\n")
        guard rules.prefix(2).elementsEqual(["-P OUTPUT DROP","-A OUTPUT "+dropRule]),
              try run(["exec",gateway,"ip","route","get","1.1.1.1"]).contains("dev tun0 ") else {throw issue}
        if probe {
            let result=try run(["run","--rm","--pull","never","--network","container:"+gateway,"--user","\(getuid()):\(getgid())",
                "--cap-drop","ALL","-v",path("resolv.conf").path+":/etc/resolv.conf:ro","--entrypoint","curl",
                try images()["radarr"]!,"-fsS","--max-time","16","https://api.nordvpn.com/v1/helpers/ips/insights"],30)
            guard let info=try JSONSerialization.jsonObject(with:Data(result.utf8)) as? JSON,
                  info["protected"] as? Bool == true,info["country_code"] as? String=="CA" else {throw issue}
        }
    }
    func verifyWorkers()throws {
        let id=try run(["inspect","-f","{{.Id}}",gateway])
        let modes=try run(["inspect","-f","{{.HostConfig.NetworkMode}}"]+workers.map{project+"-"+$0+"-1"}).components(separatedBy:"\n")
        guard !id.isEmpty, modes==Array(repeating:"container:"+id,count:workers.count) else {throw Failure("A media app is outside the VPN.")}
    }
    func stop()throws {
        if !(try running()).isDisjoint(with:workers) {try compose(["stop","-t","45"]+workers)}
        guard try running().isDisjoint(with:workers) else {throw Failure("Apps still running. Retry Stop.")}
        if try running().contains("vpn") {try compose(["stop","-t","30","vpn"])}
        guard try running().isEmpty else {throw Failure("Stop incomplete. Retry Stop.")}
    }
    func helper(_ mode:String)throws {
        let source=Bundle.main.url(forResource:"setup",withExtension:"py")!
        let script=path("setup.py")
        try write(try Data(contentsOf:source),"setup.py")
        try run(["run","--rm","--pull","never","--user","\(getuid()):\(getgid())","--cap-drop","ALL",
                 "--network",mode=="connect" ? "container:"+gateway:"none","-v",path("config").path+":/settings",
                 "-v",script.path+":/setup.py:ro","--entrypoint","/lsiopy/bin/python3",try images()["bazarr"]!,"/setup.py",mode],150)
    }
    // The first-run network has loopback only. Remove it before creating the real gateway.
    func prepare()throws {
        guard !initialized,try running().isEmpty else {return}
        do {
            try compose(["up","-d","--pull","never"],offline:true)
            try verifyWorkers()
            guard try run(["inspect","-f","{{.HostConfig.NetworkMode}}",gateway])=="none" else {throw Failure("Offline setup failed.")}
            try helper("connect")
            try compose(["down"],offline:true)
            try helper("subtitles")
            try write(Data(),"initialized")
        } catch {
            try? compose(["down"],offline:true)
            throw Failure("Offline setup failed. Check Docker and retry.")
        }
    }
    func start()throws {
        guard ready else {throw Failure("Set up NordVPN first.")}
        guard try running().isEmpty else {throw Failure("Stop the existing session first.")}
        guard try Data(contentsOf:path("compose.json"))==spec(false),try Data(contentsOf:path("offline.json"))==spec(true),
              try String(contentsOf:path("post-rules.txt"),encoding:.utf8)=="iptables -I OUTPUT "+dropRule+"\n",
              try String(contentsOf:path("resolv.conf"),encoding:.utf8)=="nameserver 127.0.0.1\noptions attempts:1 timeout:2\n" else {
            throw Failure("Settings changed. Repeat setup.")
        }
        try compose(["pull","--policy","missing"],limit:900)
        try prepare()
        do {
            try compose(["up","-d","--wait","--wait-timeout","95","vpn"])
            try verify(true)
            try compose(["up","-d","--no-deps","--wait"]+workers)
            try verifyWorkers()
            try verify()
        } catch {
            try stop()
            throw Failure("Start blocked. Check NordVPN service credentials and Docker.")
        }
    }
    func macVPN()->String {
        guard let services=try? run(["--nc","list"],3,"/usr/sbin/scutil") else {return "Unknown"}
        let nord=services.components(separatedBy:"\n").filter{$0.lowercased().contains("[vpn:com.nordvpn.")}
        for value in ["Connected","Connecting","Disconnecting","Disconnected"] where nord.contains(where:{$0.contains("("+value+")")}) {return value}
        return "Unknown"
    }
    func status(_ action:String)throws->(String,String) {
        guard ready else {return ("setup","Use your own NordVPN service credentials. Setup leaves downloads off.")}
        guard let live=try? running() else {return ("unavailable","Open Docker Desktop, then refresh.")}
        if live.isEmpty {return ("off",initialized ? "Queue saved. Plex playback stays available.":"First start installs the services. Allow several minutes.")}
        do {
            guard live==Set(workers+["vpn"]) else {throw Failure("Incomplete session.")}
            try verify()
            try verifyWorkers()
        } catch {
            if action=="guard" {
                try stop()
                return ("blocked","VPN check failed. Downloads stopped.")
            }
            return ("partial","Check failed. Stop and retry.")
        }
        return ("on","Downloads use a separate VPN. Your Mac connection stays independent.")
    }
    func perform(_ action:String)throws->(String,String) {
        if action=="start" {try start()}
        if action=="stop" {try stop()}
        let current=try status(action)
        if let (_,service,suffix)=links[action] {
            guard service=="plex" || current.0=="on" else {throw Failure("Start the media apps first.")}
            let port=service=="plex" ? 32400:ports[service]!+20000
            try run(["http://127.0.0.1:\(port)"+suffix],8,"/usr/bin/open")
        }
        if action=="library",ready {try run([media.path],8,"/usr/bin/open")}
        if action=="help" {try run([Bundle.main.url(forResource:"Guide",withExtension:"html")!.path],8,"/usr/bin/open")}
        return current
    }
    func invoke(_ action:String)->[String:String] {
        if action=="actions" {return actions}
        func reply(_ state:String,_ message:String)->[String:String] {["state":state,"message":message,"macVPN":macVPN()]}
        do {
            try folder(root)
            let fd=open(path("lock").path,O_CREAT|O_WRONLY,0o600)
            guard fd>=0 else {throw Failure("Cannot access the settings folder.")}
            defer {close(fd)}
            guard flock(fd,LOCK_EX|LOCK_NB)==0 else {return reply("busy","A session change is in progress.")}
            let (state,detail)=try perform(action)
            return reply(state,detail)
        } catch let issue as Failure {return reply("error",issue.text)}
        catch {return reply("error","Cannot verify settings. Check Docker and folder access.")}
    }
}
