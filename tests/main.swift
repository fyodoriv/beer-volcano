import Foundation
umask(0o077)
let root=FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/BeerVolcanoTests-"+UUID().uuidString)
let trial=Session(home:root,trial:"beervolcanotest"+String(getpid()))
func checkConnections() throws {
    var app=Session(home:root.appendingPathComponent("modes"),trial:trial.project+"modes")
    for state in ["blocked","unavailable","error","busy","off"] {
        precondition(Session.exitCode("start",["state":state]) != 0)
    }
    precondition(Session.exitCode("start",["state":"on"])==0)
    let defaults=try app.connection()
    precondition(defaults == .nordVPN)
    try app.save(.selfManaged)
    let managed=try app.connection()
    precondition(!app.seeding)
    func checkLimit(_ off:Bool)throws {
        let data=try Data(contentsOf:app.path("config/transmission/settings.json"))
        let settings=try JSONSerialization.jsonObject(with:data) as! JSON
        precondition(settings["ratio-limit-enabled"] as? Bool == off && settings["ratio-limit"] as? Int == 0 && settings["rpc-port"] as? Int == 9091)
    }
    try checkLimit(true)
    precondition(managed == .selfManaged)
    for name in ["secrets","post-rules.txt"] {precondition(!app.files.fileExists(atPath:app.path(name).path))}
    let live=try Data(contentsOf:app.path("compose.json"))
    let doc=try JSONSerialization.jsonObject(with:live) as! JSON
    let services=doc["services"] as! [String:JSON]
    let net=services["vpn"]!
    precondition(doc["secrets"]==nil && net["devices"]==nil && net["cap_add"]==nil && net["volumes"]==nil)
    let text=String(decoding:live,as:UTF8.self)
    precondition(!text.contains("nordvpn") && !text.contains("gluetun") && !text.contains("resolv.conf"))
    let ports=net["ports"] as! [String]
    precondition(ports.count==5 && ports.allSatisfy{$0.hasPrefix("127.0.0.1:")})
    for name in app.workers {
        precondition(services[name]?["network_mode"] as? String=="service:vpn")
        precondition(services[name]?["ports"]==nil)
    }
    let offline=try app.spec(true)
    let saved=try Data(contentsOf:app.path("offline.json"))
    precondition(saved==offline)
    if !CommandLine.arguments.contains("--spec-only") {try app.compose(["config","-q"])}

    // Simulate only Docker's command replies. Never start networked workers in tests.
    let workers=Set(app.workers),rule=app.dropRule,project=app.project
    let manifest=app.path("compose.json")
    var running=Set<String>(),calls=[String](),passed=false,isolated=true,healthy=true
    app.testCommand={args,executable in
        let cmd=args.joined(separator:" ")
        calls.append(cmd)
        if executable != nil {return ""}
        switch args[0] {
        case "ps":return running.sorted().joined(separator:"\n")
        case "stop":
            for name in running where args.contains(project+"-"+name+"-1") {running.remove(name)}
            return ""
        case "compose":
            guard (try? Data(contentsOf:manifest)) != nil else {throw Failure("Missing Compose file.")}
            if args.contains("up") {
                if args.contains("--no-deps") {running.formUnion(workers)}
                else {running.insert("vpn")}
            }
            if args.contains("stop") {running.subtract(args)}
            return ""
        case "inspect":
            if cmd.contains("NetworkMode"){return Array(repeating:isolated ? "container:sample":"outside",count:5).joined(separator:"\n")}
            if cmd.contains("Labels"){return "self-managed"}
            if cmd.contains("Health"){return healthy ? "healthy":"unhealthy"}
            return "sample"
        case "exec":return cmd.contains("iptables") ? "-P OUTPUT DROP\n-A OUTPUT "+rule:"via dev tun0 src sample"
        case "run":return passed ? #"{"protected":true,"country_code":"CA"}"# : #"{"protected":false}"#
        default:throw Failure("Unexpected command")
        }
    }
    try app.write(Data(),"initialized")
    let originalSettings=try Data(contentsOf:app.path("config/transmission/settings.json"))
    let custom=Data(#"{"ratio_limit":1.25,"ratio_limit_enabled":true,"rpc_port":9091}"#.utf8)
    try app.write(custom,"config/transmission/settings.json")
    try app.applySeeding()
    let retained=try Data(contentsOf:app.path("config/transmission/settings.json"))
    guard app.seeding && retained==custom else {throw Failure("Custom ratio changed without consent.")}
    try app.saveSeeding(false)
    try app.applySeeding()
    precondition(!app.seeding)
    try app.write(originalSettings,"config/transmission/settings.json")
    try app.saveSeeding(true)
    precondition(Session(home:root.appendingPathComponent("modes")).seeding)
    let started=app.invoke("start")
    try checkLimit(false)
    do {try app.saveSeeding(false);preconditionFailure()} catch is Failure {}
    precondition(started["state"]=="on" && started["connection"]=="self-managed")
    precondition(app.invoke("guard")["state"]=="on")
    precondition(!calls.contains{$0.contains("nordvpn") || $0.contains("iptables") || $0.contains("Health") || $0.contains("--nc")})
    do {try app.configure(.nordVPN,user:"sample",password:"sample");preconditionFailure()} catch is Failure {}
    isolated=false
    precondition(app.invoke("guard")["state"]=="blocked" && running.isEmpty)
    isolated=true
    try app.saveSeeding(false)
    try app.configure(.nordVPN,user:"sample",password:"sample")
    try app.files.removeItem(at:app.path("connection"))
    calls.removeAll()
    precondition(app.invoke("start")["state"]=="error" && running.isEmpty)
    precondition(calls.contains{$0.contains("api.nordvpn.com")} && !calls.contains{$0.contains("--no-deps")})
    passed=true
    precondition(app.invoke("start")["state"]=="on")
    try checkLimit(true)
    print("PASS seeding defaults off, persists, applies at startup and requires stopped services")
    healthy=false
    guard app.invoke("status")["state"]=="blocked",running.isEmpty else {throw Failure("Refresh left downloads running after a failed tunnel check.")}
    healthy=true
    precondition(app.invoke("start")["state"]=="on")
    passed=false
    precondition(app.invoke("guard")["state"]=="blocked" && running.isEmpty)
    passed=true
    let original=try Data(contentsOf:manifest)
    var failures=[String]()
    for damage in ["missing","unreadable"] {
        precondition(app.invoke("start")["state"]=="on")
        try app.files.removeItem(at:manifest)
        if damage=="unreadable" {try app.folder(manifest)}
        if app.invoke("guard")["state"] != "blocked" || !running.isEmpty {failures.append(damage)}
        running.removeAll()
        if damage=="unreadable" {try app.files.removeItem(at:manifest)}
        try app.write(original,"compose.json")
    }
    if !failures.isEmpty {throw Failure("Safety stop failed with a "+failures.joined(separator:" or ")+" Compose file.")}
    try app.write(Data("unknown".utf8),"connection")
    precondition(app.invoke("start")["state"]=="error")
    try app.write(Data("self-managed".utf8),"connection")
    precondition(app.invoke("start")["state"]=="error" && running.isEmpty)
    print("PASS explicit self-managed mode, live switch refusal, legacy NordVPN gate and safety stops")
}

func check() throws {
    defer {try? FileManager.default.removeItem(at:root)}
    try checkConnections()
    precondition(trial.languages==Languages())
    let picks=Languages(audio:"fr",subtitles:"uk")
    try trial.choose(picks)
    precondition(Session(home:root).languages==picks && !trial.ready)
    do {try trial.choose(Languages(audio:"xx",subtitles:"en"));preconditionFailure()} catch is Failure {}
    let attributes=try trial.files.attributesOfItem(atPath:trial.path("languages.json").path)
    precondition(trial.languages==picks && attributes[.posixPermissions] as? Int==0o600)
    for invalid in ["{",#"{"audio":"xx","subtitles":"fr"}"#] {
        try trial.write(Data(invalid.utf8),"languages.json")
        precondition(trial.savedLanguages==nil)
    }
    try trial.choose(Languages())
    precondition(trial.languages==Languages())
    print("PASS offline language choices, validation, persistence and English reset")
    precondition(trial.root.lastPathComponent=="Beer Volcano" && trial.media.lastPathComponent=="Beer Volcano")
    precondition(Session(home:root).project=="beervolcano\(getuid())")
    let upgrade=root.appendingPathComponent("upgrade")
    let oldRoot=upgrade.appendingPathComponent("Library/Application Support/Beer Volcano")
    let oldMedia=upgrade.appendingPathComponent("Movies/Beer Volcano")
    try FileManager.default.createDirectory(at:oldMedia,withIntermediateDirectories:true)
    precondition(Session(home:upgrade).media.path==oldMedia.path)
    try FileManager.default.createDirectory(at:oldRoot,withIntermediateDirectories:true)
    let marker=oldRoot.appendingPathComponent("marker")
    try Data("keep".utf8).write(to:marker)
    let existing=Session(home:upgrade)
    precondition(existing.root.path==oldRoot.path && existing.media.path==oldMedia.path)
    let preserved=try Data(contentsOf:marker)
    precondition(preserved==Data("keep".utf8))
    print("PASS fresh and existing media paths")
    precondition(trial.invoke("status")["state"]=="setup")
    precondition(trial.invoke("start")["state"]=="error")
    try trial.save(user:"test-only",password:"test-only")
    for name in ["user","password"] {
        let attr=try FileManager.default.attributesOfItem(atPath:trial.path("secrets/"+name).path)
        precondition(attr[.posixPermissions] as? Int == 0o600)
    }
    let spec=try trial.spec(false)
    precondition(!String(decoding:spec,as:UTF8.self).contains("test-only"))
    let liveSpec=try JSONSerialization.jsonObject(with:spec) as! JSON
    let services=liveSpec["services"] as! [String:JSON]
    let gateway=services["vpn"]!
    let env=gateway["environment"] as! [String:String]
    precondition(env["FIREWALL"]=="on" && env["VPN_SERVICE_PROVIDER"]=="nordvpn")
    let ports=gateway["ports"] as! [String]
    precondition(ports.count==trial.workers.count && ports.allSatisfy{$0.hasPrefix("127.0.0.1:")})
    precondition(services.count==6 && services.values.allSatisfy{$0["restart"] as? String=="no"})
    for worker in trial.workers {
        let service=services[worker]!
        precondition(service["network_mode"] as? String=="service:vpn")
        precondition(service["ports"]==nil && service["secrets"]==nil)
        let dependencies=service["depends_on"] as! [String:[String:String]]
        precondition(dependencies["vpn"]?["condition"]=="service_healthy")
    }
    print("PASS VPN firewall, local ports, manual startup and worker isolation")
    if CommandLine.arguments.dropFirst()==["--spec-only"] {
        let data=try trial.spec(true)
        let doc=try JSONSerialization.jsonObject(with:data) as! JSON
        let services=doc["services"] as! [String:JSON]
        precondition(services["vpn"]?["network_mode"] as? String=="none")
        precondition(services.count==6)
        for worker in trial.workers {
            precondition(services[worker]?["network_mode"] as? String=="service:vpn")
            precondition(services[worker]?["ports"]==nil)
        }
        print("PASS isolated service configuration and private settings")
        return
    }
    try trial.compose(["config","-q"])
    precondition(trial.invoke("guard")["state"]=="off")
    try trial.write(Data("{}".utf8),"compose.json")
    precondition(trial.invoke("start")["message"]=="Settings changed. Repeat setup.")
    try trial.save(user:"test-only",password:"test-only")
    print("PASS empty first run, data separation, Compose and tamper checks")
    defer {try? trial.compose(["down","-t","10"],offline:true)}
    try trial.saveSeeding(true)
    try trial.prepare()
    try trial.prepare()
    try trial.applySeeding()
    let live=try trial.running()
    precondition(trial.initialized && live.isEmpty)
    print("PASS isolated first-run setup, app connections, limits and shutdown")
    try trial.compose(["up","-d","--pull","never"],offline:true)
    try trial.verifyWorkers()
    guard try trial.run(["inspect","-f","{{.HostConfig.NetworkMode}}",trial.gateway])=="none" else {throw Failure("Offline network required.")}
    let check=Process()
    check.executableURL=Bundle.main.executableURL?.deletingLastPathComponent().appendingPathComponent("language-test")
    check.arguments=["language-test",trial.project,trial.path("config").path]
    try check.run()
    check.waitUntilExit()
    guard check.terminationStatus==0 else {throw Failure("Offline language check failed.")}
    print("PASS real isolated movie and show audio profiles, English plus French subtitles and reset")
}
do {try check()} catch {print((error as? Failure)?.text ?? "Test failed"); exit(1)}
