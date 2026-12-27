import Foundation
umask(0o077)
let root=FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/BeerVolcanoTests-"+UUID().uuidString)
let trial=Session(home:root,trial:"pastafariantest"+String(getpid()))
func check() throws {
    defer {try? FileManager.default.removeItem(at:root)}
    precondition(trial.root.lastPathComponent=="Beer Volcano" && trial.media.lastPathComponent=="Beer Volcano")
    let prior=root.appendingPathComponent("prior")
    let priorRoot=prior.appendingPathComponent("Library/Application Support/Noodly Play")
    try FileManager.default.createDirectory(at:priorRoot,withIntermediateDirectories:true)
    let retained=Session(home:prior)
    precondition(retained.root.path==priorRoot.path && retained.media.lastPathComponent=="Noodly Play")
    let upgrade=root.appendingPathComponent("upgrade")
    let oldRoot=upgrade.appendingPathComponent("Library/Application Support/Pastafarian Play")
    let oldMedia=upgrade.appendingPathComponent("Movies/Pastafarian Play")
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
    try trial.prepare()
    try trial.prepare()
    let live=try trial.running()
    precondition(trial.initialized && live.isEmpty)
    print("PASS isolated first-run setup, app connections, limits and shutdown")
}
do {try check()} catch {print((error as? Failure)?.text ?? "Test failed"); exit(1)}
