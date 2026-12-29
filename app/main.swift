import Cocoa
import WebKit

// Application-instance state lives until the menu quits. The Docker stack owns queue data.
final class PlexMenu: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
    let session = Session()
    let panel = NSPopover()
    var bar: NSStatusItem!
    var web: WKWebView!
    var actions = [String:String]()
    lazy var plexWindow=PlexWindow(settings:session.root,project:session.project){[weak self] in
        for _ in 0..<4 {
            guard let reply=self?.invoke("status") else {return nil}
            if reply["state"] != "busy" {
                guard reply["state"]=="on",let mode=reply["connection"] else {return nil}
                return Connection(rawValue:mode)
            }
            Thread.sleep(forTimeInterval:0.35)
        }
        return nil
    }
    var connection = Connection.nordVPN.rawValue
    var state = "off"
    var message = "Checking the local apps…"
    var working = ""
    var macVPN = "Checking…"
    var handling = false
    var guardPending = false
    var showingTools = false
    var ready = false
    var pendingTap: String?
    var bridged = Set<String>()
    var toolsTaps = 0
    let testing = CommandLine.arguments.contains("--check-ui")
    let backgroundLaunch = CommandLine.arguments.contains("--menu-only")
    var showOnLaunch = true
    // The menu keeps its own small copy so the app and setup dialog stay full size.
    lazy var menuIcon: NSImage? = {
        guard let path = Bundle.main.path(forResource:"BeerVolcano",ofType:"icns"),
              let icon = NSImage(contentsOfFile:path) else { return nil }
        icon.size = NSSize(width:18,height:18)
        icon.accessibilityDescription = "Beer Volcano"
        return icon
    }()

    let worker = DispatchQueue(label:"dev.fyodoriv.beervolcano.operations", qos:.userInitiated)

    func invoke(_ action: String) -> [String:String] {
        session.invoke(action)
    }
    func startFailure(_ reason:String) -> NSAlert {
        let notice=NSAlert()
        notice.messageText="Media apps could not start"
        notice.informativeText=reason+"\n\nCheck Download apps in the Beer Volcano menu. Open the guide for troubleshooting before you retry."
        notice.addButton(withTitle:"Open guide")
        notice.addButton(withTitle:"Dismiss").keyEquivalent="\u{1b}"
        return notice
    }
    func setup() {
        panel.performClose(nil)
        let alert=NSAlert()
        alert.messageText="Download connection"
        alert.informativeText="Require NordVPN to block downloads if verification fails. Enter service credentials from Nord Account → Manual setup. These are stored unencrypted in private files.\n\nFor another VPN or network, leave the fields empty and choose Use my own network. Saving leaves transfers off."
        let user=NSSecureTextField(), password=NSSecureTextField()
        let userTitle=NSTextField(labelWithString:"Service username")
        let passwordTitle=NSTextField(labelWithString:"Service password")
        for label in [userTitle,passwordTitle] {label.font = .systemFont(ofSize:14,weight:.medium)}
        user.placeholderString="Paste username"
        password.placeholderString="Paste password"
        user.setAccessibilityLabel("Service username")
        password.setAccessibilityLabel("Service password")
        let fields=NSStackView(views:[userTitle,user,passwordTitle,password])
        fields.alignment = .leading
        fields.orientation = .vertical
        fields.spacing=8
        fields.frame=NSRect(x:0,y:0,width:310,height:148)
        for field in [user,password] {
            field.widthAnchor.constraint(equalToConstant:310).isActive=true
            field.heightAnchor.constraint(equalToConstant:44).isActive=true
            field.font = .systemFont(ofSize:15)
        }
        alert.accessoryView=fields
        alert.addButton(withTitle:"Require NordVPN")
        alert.addButton(withTitle:"Use my own network…")
        alert.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
        alert.window.initialFirstResponder=user
        user.nextKeyView=password
        NSApp.activate(ignoringOtherApps:true)
        let choice=alert.runModal()
        var selected:Connection?
        if choice == .alertFirstButtonReturn {selected = .nordVPN}
        if choice == .alertSecondButtonReturn {
            let warning=NSAlert()
            warning.alertStyle = .warning
            warning.messageText="Skip NordVPN protection?"
            warning.informativeText="Beer Volcano will not create a VPN tunnel, check your VPN or stop transfers if it drops. Downloads and uploads may use your normal internet connection. Check that your own setup covers Docker traffic before starting. This choice stays on until you change it."
            warning.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
            warning.addButton(withTitle:"Use my own network")
            if warning.runModal() == .alertSecondButtonReturn {selected = .selfManaged}
        }
        if let mode=selected {
            do {
                try session.configure(mode,user:user.stringValue,password:password.stringValue)
                connection=mode.rawValue
                state="off"
                message="Connection saved. Transfers are off."
            }
            catch {
                let notice=NSAlert()
                notice.messageText="Could not save setup"
                notice.informativeText=(error as? Failure)?.text ?? "Check access to your Movies folder."
                notice.runModal()
            }
        }
        user.stringValue="";password.stringValue=""
        handling=false
        toggle()
    }
    func applicationDidFinishLaunching(_ notification:Notification) {
        NSApp.setActivationPolicy(.accessory)
        if CommandLine.arguments.contains("--check-requests") || CommandLine.arguments.contains("--check-plex") {
            DispatchQueue.main.asyncAfter(deadline:.now()+20){exit(8)}
            plexWindow.makeWindow()
            return
        }
        if CommandLine.arguments.contains("--read-queue") {
            let response=plexWindow.request(["action":"queue"])
            if let count=response["count"] as? Int {
                print("PASS guarded queue read, \(count) records");exit(0)
            }
            print("Queue unavailable");exit(1)
        }
        actions = invoke("actions")
        guard actions["start"] != nil else { exit(2) }
        if !testing {
            let menu=NSMenu()
            let edit=NSMenu(title:"Edit")
            edit.addItem(withTitle:"Paste",action:#selector(NSText.paste(_:)),keyEquivalent:"v")
            edit.addItem(withTitle:"Select All",action:#selector(NSText.selectAll(_:)),keyEquivalent:"a")
            menu.addItem(NSMenuItem())
            menu.addItem(withTitle:"Edit",action:nil,keyEquivalent:"").submenu=edit
            NSApp.mainMenu=menu
            bar = NSStatusBar.system.statusItem(withLength:NSStatusItem.squareLength)
            bar.button?.target = self
            bar.button?.action = #selector(toggle)
            if let button=bar.button {configureIcon(button)}
        }
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.userContentController.add(self, name:"plex")
        web = WKWebView(frame:NSRect(x:0,y:0,width:332,height:256),configuration:config)
        web.navigationDelegate = self
        let vc=NSViewController()
        vc.view=web
        panel.contentViewController=vc
        panel.contentSize=NSSize(width:332,height:256)
        panel.behavior = .transient
        let url=Bundle.main.url(forResource:"panel",withExtension:"html")!
        web.loadFileURL(url,allowingReadAccessTo:url.deletingLastPathComponent())
        if testing {
            DispatchQueue.main.asyncAfter(deadline:.now()+15) { exit(4) }
            return
        }
        render()
        request("guard")
        Timer.scheduledTimer(withTimeInterval:4,repeats:true) { [weak self] _ in
            guard let self=self, self.panel.isShown else {return}
            self.request("status")
        }
        Timer.scheduledTimer(withTimeInterval:30,repeats:true) { [weak self] _ in
            guard let self=self else { return }
            if ["on","busy","partial","error"].contains(self.state) || self.panel.isShown ||
                self.session.ready {
                self.request("guard")
            }
        }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        ready=true
        if testing { testPanel(); return }
        render()
        if showOnLaunch && CommandLine.arguments.contains("--setup") && !session.ready {
            request("setup")
        } else if showOnLaunch && !backgroundLaunch && !panel.isShown {
            openPlayer()
        }
        showOnLaunch = false
    }
    func webViewWebContentProcessDidTerminate(_ webView:WKWebView) {
        ready=false
        webView.reload()
    }
    func testPanel() {
        handling=true
        request("guard")
        guard guardPending else { print("Guard dropped during status refresh"); exit(7) }
        handling=false
        guardPending=false
        guard let icon = menuIcon, icon.isValid, !icon.isTemplate,
              icon.size == NSSize(width:18,height:18) else {exit(6)}
        let sample=NSButton(title:"Beer Volcano",target:nil,action:nil)
        configureIcon(sample)
        guard sample.title.isEmpty, sample.imagePosition == .imageOnly,
              sample.image != nil, sample.toolTip?.contains(message) == true else {exit(6)}
        let json=String(data:try! JSONEncoder().encode(actions),encoding:.utf8)!
        let script="""
        (() => {
          const actions=\(json), seen=new Set();
          for(const state of ["setup","off","on","partial","blocked","unavailable","error"]){
            const message="Downloads use a separate VPN. Your Mac connection stays independent.";
            const size=render({actions,state,message,macVPN:"Disconnected"});
            if(state==="on" && (q("#main button").dataset.action!=="plex" || !q("[data-action=tools]") || q("[data-action=queue]")))return "settings hierarchy";
            if(state==="on" && !q("#detail").textContent.includes("Downloads in Plex"))return "missing Plex hint";
            const media=document.querySelector('#media-vpn');
            const mac=document.querySelector('#mac-vpn');
            if(mac.textContent!=="Disconnected" || (media.textContent==="Protected")!==(state==="on"))return false;
            for(const macVPN of ["Connected","Connecting","Disconnecting","Unknown"]){
              render({actions,state,message,macVPN});
              if(mac.textContent!==macVPN || (media.dataset.ok==="true")!==(state==="on"))return false;
              if((mac.dataset.ok==="true")!==(macVPN==="Connected"))return false;
            }
            const buttons=Array.from(document.querySelectorAll('button'));
            if(size>510||document.body.scrollWidth>332||buttons.some(b=>b.offsetHeight<44||parseFloat(getComputedStyle(b).fontSize)<14))return state+" height="+size+" width="+document.body.scrollWidth;
            if(['off','blocked'].includes(state)&&!document.querySelector('#detail').textContent.includes('uploads'))return 'missing transfer warning';
            if(state==='blocked'&&!document.querySelector('nav [data-action=start]'))return 'missing retry';
            const want=["setup","blocked"].includes(state)?"setup":["on","partial","error"].includes(state)?"stop":"start";
            if(!buttons.some(b=>b.dataset.action===want))return "session control";
            for(const b of buttons){seen.add(b.dataset.action);b.click()}
            if(state==="on"){
              const height=render({actions,state,message,tools:true,macVPN:"Disconnected"});
              const services=Array.from(document.querySelectorAll("nav button"));
              if(services.length!==5||height>510||document.body.scrollWidth>332||services.some(b=>b.offsetHeight<44))return "tools layout";
              for(const b of services){seen.add(b.dataset.action);b.click()}
              q("#main button").click();
              document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
            }
          }
          for(const state of ["on","off"]){
            const height=render({actions,state,message:"Ready",connection:"self-managed",macVPN:"Disconnected"});
            if(height>510 || q("#media-vpn").dataset.ok==="true" || q("#media-vpn").textContent!=="Not checked" || !q("#detail").textContent.includes("normal connection"))return "self-managed warning";
          }
          return Object.keys(actions).every(k=>seen.has(k))
        })()
        """
        web.evaluateJavaScript(script) { result,error in
            guard result as? Bool == true else {print(result as? String ?? "Menu layout test failed");exit(3)}
            DispatchQueue.main.asyncAfter(deadline:.now()+0.3) {
                guard self.toolsTaps==3, self.bridged.isSuperset(of:self.actions.keys) else {
                    print("Menu actions did not reach the native bridge");exit(5)
                }
                print("PASS WebKit controls, button clicks, target sizes and action parity")
                exit(0)
            }
        }
    }
    func applicationShouldHandleReopen(_ sender:NSApplication,hasVisibleWindows flag:Bool)->Bool{
        openPlayer()
        return true
    }
    func openPlayer() {
        if !session.ready {if !panel.isShown {toggle()};return}
        if panel.isShown {panel.performClose(nil)}
        plexWindow.control={ [weak self] verb in self?.request(verb) }
        plexWindow.update(state:state,working:working,connection:connection)
        plexWindow.show()
        request("status")
    }
    @objc func toggle() {
        guard let button=bar.button else {return}
        if panel.isShown {panel.performClose(nil);return}
        if showingTools {showingTools=false;render()}
        macVPN="Checking…"
        if ready {web.evaluateJavaScript("updateVPN('#mac-vpn','Checking…',false);updateVPN('#media-vpn','Checking…',false)")}
        NSApp.activate(ignoringOtherApps:true)
        panel.show(relativeTo:button.bounds,of:button,preferredEdge:.minY)
        panel.contentViewController?.view.window?.makeKey()
        request("status")
    }
    func userContentController(_ controller:WKUserContentController,didReceive m:WKScriptMessage){
        guard m.frameInfo.isMainFrame, m.frameInfo.request.url?.isFileURL==true,
              let action=m.body as? String else {return}
        if testing {bridged.insert(action);if action=="tools" {toolsTaps+=1};return}
        if action=="close" {panel.performClose(nil);return}
        if action=="tools" && state=="on" && working.isEmpty {showingTools.toggle();render();return}
        if action=="quit" && ["setup","off","blocked","unavailable"].contains(state) && !handling {
            NSApp.terminate(nil);return
        }
        if action=="plex" {openPlayer();return}
        if actions[action] != nil {request(action)}
    }
    func request(_ action:String){
        if handling {
            if action=="guard" {guardPending=true}
            if working.isEmpty && !["guard","status"].contains(action) {pendingTap=action}
            return
        }
        handling=true
        if action=="setup" {setup();return}
        if ["start","stop"].contains(action) {
            working=action=="start" ? "Starting…" : "Stopping…"
            let starting=connection=="self-managed" ? "Using your network without VPN checks." : "Preparing apps and checking NordVPN. First start can take several minutes."
            message=action=="start" ? starting : "Saving the queue and closing the media apps."
            render()
        }
        worker.async {
            let reply=self.invoke(action)
            DispatchQueue.main.async {
                self.handling=false
                self.working=""
                self.macVPN=reply["macVPN"] ?? "Unknown"
                self.connection=reply["connection"] ?? "unknown"
                // Keep the reason for a safety stop visible across idle status checks.
                if self.state != "blocked" || reply["state"] != "off" || ["start","stop"].contains(action) {
                    self.state=reply["state"] ?? "error"
                    self.message=reply["message"] ?? "Please refresh."
                }
                if action=="start",self.state=="error" {
                    if self.startFailure(self.message).runModal() == .alertFirstButtonReturn {
                        self.request("help")
                    }
                }
                if !["status","guard","start","stop"].contains(action) && self.state != "error" {
                    self.panel.performClose(nil)
                }
                self.render()
                if self.guardPending {
                    self.guardPending=false
                    self.request("guard")
                } else if let next=self.pendingTap {
                    self.pendingTap=nil
                    self.request(next)
                }
            }
        }
    }
    func configureIcon(_ button:NSButton){
        let label = working.isEmpty ? message : working
        button.title = ""
        button.image = menuIcon
        button.imagePosition = .imageOnly
        button.toolTip = "Beer Volcano · \(label)"
        button.setAccessibilityLabel("Beer Volcano")
        button.setAccessibilityValue(label)
    }
    func render(){
        if testing {return}
        plexWindow.update(state:state,working:working,connection:connection)
        if let button=bar.button {configureIcon(button)}
        guard ready else {return}
        if state != "on" || !working.isEmpty {showingTools=false}
        let data:[String:Any]=["actions":actions,"state":state,"message":message,"busy":working,"macVPN":macVPN,"tools":showingTools,"connection":connection]
        guard let output=try? JSONSerialization.data(withJSONObject:data),let json=String(data:output,encoding:.utf8) else{return}
        web.evaluateJavaScript("render(\(json))"){ result,_ in
            if let h=result as? NSNumber {self.panel.contentSize=NSSize(width:332,height:h.doubleValue)}
        }
    }
}
umask(0o077)
if CommandLine.arguments.count==3, CommandLine.arguments[1]=="--action" {
    let action=CommandLine.arguments[2], service=Session()
    guard action=="actions" || service.actions[action] != nil else {exit(2)}
    if action=="setup" {
        print("Open Connection settings in the menu. Choose Require NordVPN or explicitly confirm Use my own network.")
        exit(2)
    }
    if action=="start", !NSRunningApplication.runningApplications(withBundleIdentifier:Bundle.main.bundleIdentifier!).contains(where:{$0.processIdentifier != getpid()}) {
        print("Open the menu app before starting so its safety checks stay active.")
        exit(2)
    }
    let result=service.invoke(action)
    print(String(decoding:try! JSONEncoder().encode(result),as:UTF8.self))
    exit(Session.exitCode(action,result))
}
let application=NSApplication.shared
application.setActivationPolicy(.accessory)
let delegate=PlexMenu()
application.delegate=delegate
application.run()
