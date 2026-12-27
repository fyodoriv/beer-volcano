import Foundation
umask(0o077)
let root=FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/PastafarianPlayTests-"+UUID().uuidString)
let trial=Session(home:root,trial:"pastafariantest"+String(getpid()))
func check() throws {
    defer {try? FileManager.default.removeItem(at:root)}
    precondition(trial.invoke("status")["state"]=="setup")
    precondition(trial.invoke("start")["state"]=="error")
    try trial.save(user:"test-only",password:"test-only")
    for name in ["user","password"] {
        let attr=try FileManager.default.attributesOfItem(atPath:trial.path("secrets/"+name).path)
        precondition(attr[.posixPermissions] as? Int == 0o600)
    }
    let spec=try trial.spec(false)
    precondition(!String(decoding:spec,as:UTF8.self).contains("test-only"))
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
