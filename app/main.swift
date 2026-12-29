import Cocoa
import WebKit

// The menu process owns one nonmodal editor. Dismissing it discards unsaved choices.
// Leaving the run loop free keeps the connection guard active while the user decides.
final class LanguagePicker:NSObject {
    static let notification=Notification.Name("dev.fyodoriv.BeerVolcano.showLanguages")
    let window=NSPanel(contentRect:NSRect(x:0,y:0,width:436,height:404),styleMask:[.titled,.closable],backing:.buffered,defer:false)
    let audio=NSPopUpButton(), subtitles=NSPopUpButton()
    let message=NSTextField(wrappingLabelWithString:"")
    let heading=NSTextField(labelWithString:"")
    let save=NSButton(title:"Save languages",target:nil,action:nil)
    var onSave:((Languages)throws->Void)?
    let codes=Languages.names.keys.sorted{Languages.names[$0]! < Languages.names[$1]!}
    override init(){
        super.init()
        window.title="Beer Volcano"
        window.titleVisibility = .hidden
        window.isReleasedWhenClosed=false
        window.hidesOnDeactivate=false
        let content=window.contentView!
        func add(_ view:NSView,_ x:Int,_ top:Int,_ width:Int,_ height:Int) {
            view.frame=NSRect(x:x,y:404-top-height,width:width,height:height)
            content.addSubview(view)
        }
        func label(_ value:String,_ x:Int,_ top:Int,_ width:Int,_ height:Int,strong:Bool=false) {
            let text=NSTextField(wrappingLabelWithString:value)
            text.font = .systemFont(ofSize:14,weight:strong ? .semibold:.regular)
            text.textColor=strong ? .labelColor:.secondaryLabelColor
            add(text,x,top,width,height)
        }
        heading.font = .systemFont(ofSize:22,weight:.bold)
        add(heading,24,7,390,32)
        let group=NSBox()
        group.boxType = .custom
        group.cornerRadius=16
        group.borderColor = .separatorColor
        group.fillColor = .controlBackgroundColor
        add(group,22,52,392,114)
        let line=NSBox()
        line.boxType = .separator
        add(line,66,109,335,1)
        for (box,title,symbol,top) in [(audio,"Audio","speaker.wave.2",59),(subtitles,"Subtitles","captions.bubble",115)] {
            let image=NSImageView()
            image.image=NSImage(systemSymbolName:symbol,accessibilityDescription:nil)
            image.contentTintColor = .controlAccentColor
            add(image,35,top+10,23,23)
            label(title,66,top+12,100,22,strong:true)
            box.addItems(withTitles:codes.map{Languages.names[$0]!})
            box.setAccessibilityLabel("Preferred "+title.lowercased())
            box.controlSize = .large
            box.font = .systemFont(ofSize:14)
            add(box,182,top,218,44)
        }
        label("New titles favor your audio language, then English. Subtitle searches always include English.",24,176,388,42)
        let link=NSButton(title:"Plex playback settings",target:self,action:#selector(openPlex))
        link.image=NSImage(systemSymbolName:"arrow.up.right",accessibilityDescription:nil)
        link.imagePosition = .imageTrailing
        link.bezelStyle = .rounded
        link.controlSize = .large
        link.toolTip="Open Plex account settings in your browser"
        add(link,20,221,225,44)
        message.font = .systemFont(ofSize:14)
        message.textColor = .secondaryLabelColor
        add(message,24,276,388,44)
        let divider=NSBox()
        divider.boxType = .separator
        add(divider,22,326,392,1)
        let cancel=NSButton(title:"Cancel",target:self,action:#selector(cancelChanges))
        cancel.keyEquivalent="\u{1b}"
        save.keyEquivalent="\r"
        save.bezelColor = .controlAccentColor
        save.target=self
        save.action = #selector(commitChanges)
        for button in [cancel,save] {button.controlSize = .large;button.bezelStyle = .rounded}
        add(cancel,127,343,106,44)
        add(save,238,343,180,44)
        window.defaultButtonCell=save.cell as? NSButtonCell
        window.initialFirstResponder=audio
        window.center()
    }
    func load(_ prefs:Languages,setup:Bool,detail:String) {
        heading.stringValue=setup ? "Choose your languages":"Audio and subtitles"
        audio.selectItem(at:codes.firstIndex(of:prefs.audio)!)
        subtitles.selectItem(at:codes.firstIndex(of:prefs.subtitles)!)
        message.stringValue=detail
    }
    @objc func cancelChanges(){window.orderOut(nil)}
    @objc func openPlex(){NSWorkspace.shared.open(URL(string:"https://app.plex.tv/desktop/#!/settings/account")!)}
    @objc func commitChanges(){
        let prefs=Languages(audio:codes[audio.indexOfSelectedItem],subtitles:codes[subtitles.indexOfSelectedItem])
        do {try onSave?(prefs); window.orderOut(nil)}
        catch {message.stringValue="Could not save. Check folder access and retry."}
    }
}

// Application-instance state lives until the menu quits. The Docker stack owns queue data.
final class PlexMenu: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
    static let seedNotification=Notification.Name("dev.fyodoriv.BeerVolcano.showSeeding")
    @objc func seedingRequested(_ note:Notification){request("seeding")}
    let session = Session()
    let panel = NSPopover()
    var bar: NSStatusItem!
    var web: WKWebView!
    var actions = [String:String]()
    lazy var plexWindow=PlexWindow(settings:session.root,project:session.project){[weak self] in
        for _ in 0..<4 {
            guard let self=self else {return nil}
            let reply=self.worker.sync {self.invoke("status")}
            guard reply["state"] != nil else {return nil}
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
    // The status item is an alpha mask. AppKit tints it for each menu bar and selection.
    lazy var menuIcon: NSImage? = {
        let icon=NSImage(size:NSSize(width:18,height:18),flipped:false) { _ in
            NSColor.black.setFill()
            let cone=NSBezierPath()
            cone.move(to:NSPoint(x:1.45,y:1.75))
            cone.curve(to:NSPoint(x:0.8,y:3.2),controlPoint1:NSPoint(x:0.5,y:1.75),controlPoint2:NSPoint(x:0.25,y:2.6))
            cone.curve(to:NSPoint(x:6,y:11),controlPoint1:NSPoint(x:3.1,y:5.8),controlPoint2:NSPoint(x:4.4,y:8))
            cone.curve(to:NSPoint(x:7.35,y:11.8),controlPoint1:NSPoint(x:6.3,y:11.6),controlPoint2:NSPoint(x:6.7,y:11.8))
            cone.line(to:NSPoint(x:10.65,y:11.8))
            cone.curve(to:NSPoint(x:12,y:11),controlPoint1:NSPoint(x:11.3,y:11.8),controlPoint2:NSPoint(x:11.7,y:11.6))
            cone.curve(to:NSPoint(x:17.2,y:3.2),controlPoint1:NSPoint(x:13.6,y:8),controlPoint2:NSPoint(x:14.9,y:5.8))
            cone.curve(to:NSPoint(x:16.55,y:1.75),controlPoint1:NSPoint(x:17.75,y:2.6),controlPoint2:NSPoint(x:17.5,y:1.75))
            cone.close()
            cone.windingRule = .evenOdd
            cone.move(to:NSPoint(x:7.3,y:3.65))
            cone.line(to:NSPoint(x:11.9,y:6.25))
            cone.line(to:NSPoint(x:7.3,y:8.85))
            cone.close()
            cone.fill()
            let spray=NSBezierPath()
            spray.lineWidth=1.65
            spray.lineCapStyle = .round
            for (x,y,dx,dy) in [(9.0,14.0,0.0,2.0),(5.5,13.4,-1.5,1.4),(12.5,13.4,1.5,1.4)] {
                spray.move(to:NSPoint(x:x,y:y))
                spray.relativeLine(to:NSPoint(x:dx,y:dy))
            }
            NSColor.black.setStroke()
            spray.stroke()
            return true
        }
        icon.isTemplate=true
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
    private lazy var editor=LanguagePicker()
    private let syncWorker=DispatchQueue(label:"dev.fyodoriv.beervolcano.languages")
    private var attempted:Languages?
    private var syncing=false
    private var syncMessage=""
    private var languageDetail:String {
        if session.savedLanguages==nil && session.files.fileExists(atPath:session.path("languages.json").path) {
            return "Couldn’t read preferences. Choose both languages and save again."
        }
        if state != "on" {return "Saved choices apply when the media apps start."}
        return syncMessage
    }
    @objc func languageRequested(_ note:Notification){showLanguages()}
    func showLanguages(setup:Bool=false){
        panel.performClose(nil)
        if !editor.window.isVisible {
            editor.load(session.languages,setup:setup,detail:languageDetail)
            editor.onSave={ [weak self] value in
                guard let self=self else {return}
                try self.session.choose(value)
                self.attempted=nil
                self.syncLanguages()
                self.render()
            }
        }
        editor.window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps:true)
    }
    func syncLanguages(){
        guard state=="on" else {attempted=nil;syncMessage="";return}
        guard let prefs=session.savedLanguages,
              !syncing,attempted != prefs else {return}
        syncing=true
        attempted=prefs
        syncMessage="Applying subtitle preferences…"
        syncWorker.async {
            // Serialize only the connection check with Stop. Bazarr can still be starting.
            func apply() -> Bool {
                for delay in [0.0,3,8] {
                    if delay>0 {Thread.sleep(forTimeInterval:delay)}
                    guard self.session.savedLanguages==prefs,
                          self.worker.sync(execute:{self.invoke("status")["state"]=="on"}) else {return false}
                    do {try self.session.syncSubtitles(prefs);return true} catch {continue}
                }
                return false
            }
            let applied=apply()
            DispatchQueue.main.async {
                self.syncing=false
                self.syncMessage=applied ? "Subtitle preferences applied.":"Saved locally. Check Bazarr, then save again to retry."
                self.syncLanguages()
                self.render()
                if self.editor.window.isVisible {self.editor.message.stringValue=self.languageDetail}
            }
        }
    }

    func setup() {
        let askLanguages = !session.ready || session.savedLanguages==nil
        var configured=false
        panel.performClose(nil)
        let alert=NSAlert()
        alert.icon=NSImage(systemSymbolName:"lock.shield.fill",accessibilityDescription:"Connection security")
        alert.messageText="Choose a download connection"
        alert.informativeText="NordVPN blocks transfers if verification fails. Find your service credentials in Nord Account under Manual setup. They’re saved unencrypted in private files.\n\nFor another network, leave both fields blank. Saving keeps transfers off."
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
            field.bezelStyle = .roundedBezel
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
                configured=true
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
        if configured && askLanguages {render();showLanguages(setup:true)} else {toggle()}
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
            DistributedNotificationCenter.default().addObserver(self,selector:#selector(languageRequested(_:)),name:LanguagePicker.notification,object:nil)
            DistributedNotificationCenter.default().addObserver(self,selector:#selector(seedingRequested(_:)),name:Self.seedNotification,object:nil)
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
        web = WKWebView(frame:NSRect(x:0,y:0,width:356,height:256),configuration:config)
        web.navigationDelegate = self
        let vc=NSViewController()
        vc.view=web
        panel.contentViewController=vc
        panel.contentSize=NSSize(width:356,height:256)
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
        // Only the fixture closure receives simulated choices.
        var result:Languages?
        editor.onSave={result=$0}
        editor.load(Languages(),setup:true,detail:"Saved choices apply when the media apps start.")
        guard editor.window.defaultButtonCell === editor.save.cell, editor.heading.stringValue=="Choose your languages", editor.audio.title=="English",
              editor.subtitles.title=="English" else {print("Setup language defaults");exit(3)}
        editor.audio.selectItem(withTitle:"French")
        editor.subtitles.selectItem(withTitle:"Ukrainian")
        editor.cancelChanges()
        guard result==nil else {print("Cancel changed languages");exit(3)}
        editor.commitChanges()
        guard result==Languages(audio:"fr",subtitles:"uk") else {print("Independent languages");exit(3)}
        editor.load(result!,setup:false,detail:"Subtitle preferences applied.")
        guard editor.audio.title=="French",editor.subtitles.title=="Ukrainian" else {exit(3)}
        print("PASS language setup, cancel, independent audio and subtitles, saved choices")
        handling=true
        request("guard")
        guard guardPending else { print("Guard dropped during status refresh"); exit(7) }
        handling=false
        guardPending=false
        guard let icon = menuIcon, icon.isValid, icon.isTemplate,
              icon.size == NSSize(width:18,height:18) else {exit(6)}
        print("PASS adaptive template status icon at 18 points")
        let sample=NSButton(title:"Beer Volcano",target:nil,action:nil)
        configureIcon(sample)
        guard sample.title.isEmpty, sample.imagePosition == .imageOnly,
              sample.image != nil, sample.toolTip?.contains(message) == true else {exit(6)}
        let json=String(data:try! JSONEncoder().encode(actions),encoding:.utf8)!
        let script="""
        (() => {
          const actions=\(json), seen=new Set();
          if(!document.documentElement.classList.contains('mac'))return 'missing Mac menu';
          for(const state of ["setup","off","on","partial","blocked","unavailable","error"]){
            const message="Downloads use a separate VPN. Your Mac connection stays independent.";
            const size=render({actions,state,message,macVPN:"Disconnected"});
            if(state==="off" && !q("[data-action=seeding]")?.textContent.includes("Off"))return "seeding default";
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
            if(size>510||document.body.scrollWidth>356||buttons.some(b=>b.offsetHeight<44||parseFloat(getComputedStyle(b).fontSize)<14))return state+" height="+size+" width="+document.body.scrollWidth;
            if(['off','blocked'].includes(state)&&!document.querySelector('#detail').textContent.includes('uploads'))return 'missing transfer warning';
            if(state==='blocked'&&!document.querySelector('nav [data-action=start]'))return 'missing retry';
            const want=["setup","blocked"].includes(state)?"setup":["on","partial","error"].includes(state)?"stop":"start";
            if(!buttons.some(b=>b.dataset.action===want))return "session control";
            for(const b of buttons){seen.add(b.dataset.action);b.click()}
            if(state==="on"){
              const height=render({actions,state,message,tools:true,macVPN:"Disconnected"});
              const services=Array.from(document.querySelectorAll("nav button"));
              if(services.length!==5||height>510||document.body.scrollWidth>356||services.some(b=>b.offsetHeight<44))return "tools layout";
              for(const b of services){seen.add(b.dataset.action);b.click()}
              q("#main button").click();
              document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
            }
          }
          for(const state of ["on","off"]){
            const height=render({actions,state,message:"Ready",connection:"self-managed",macVPN:"Disconnected"});
            if(height>510 || q("#media-vpn").dataset.ok==="true" || q("#media-vpn").textContent!=="Not checked" || !q("#detail").textContent.includes("normal connection"))return "self-managed warning "+state+" height="+height;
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
        if action=="languages" {showLanguages();return}
        if handling {
            if action=="guard" {guardPending=true}
            if working.isEmpty && !["guard","status"].contains(action) {pendingTap=action}
            return
        }
        handling=true
        if action=="setup" {setup();return}
        var choice:Bool?
        if action=="seeding" {
            guard state=="off" else {handling=false;if !panel.isShown {toggle()};return}
            panel.performClose(nil)
            let enable = !session.seeding
            let alert=NSAlert()
            alert.messageText=enable ? "Seed after downloads finish?":"Stop seeding after downloads finish?"
            alert.informativeText=enable ? "Completed files can keep uploading without a ratio limit. Only share files you have permission to distribute." : "Active downloads can still upload. This applies the next time you start the media apps."
            alert.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
            alert.addButton(withTitle:enable ? "Enable seeding":"Disable seeding")
            guard alert.runModal() == .alertSecondButtonReturn else {handling=false;toggle();return}
            choice=enable
            working="Saving…"
            render()
        }
        if ["start","stop"].contains(action) {
            working=action=="start" ? "Starting…" : "Stopping…"
            let starting=connection=="self-managed" ? "Using your network without VPN checks." : "Preparing apps and checking NordVPN. First start can take several minutes."
            message=action=="start" ? starting : "Saving the queue and closing the media apps."
            render()
        }
        worker.async { [choice] in
            let reply=self.session.invoke(action,seedingChoice:choice)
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
                self.syncLanguages()
                self.render()
                if action=="seeding" && !self.panel.isShown {self.toggle()}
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
        plexWindow.languageDetail=languageDetail
        plexWindow.update(state:state,working:working,connection:connection)
        if let button=bar.button {configureIcon(button)}
        guard ready else {return}
        if state != "on" || !working.isEmpty {showingTools=false}
        let data:[String:Any]=["actions":actions,"seeding":session.seeding,"state":state,"message":message,"busy":working,"macVPN":macVPN,"tools":showingTools,"connection":connection]
        guard let output=try? JSONSerialization.data(withJSONObject:data),let json=String(data:output,encoding:.utf8) else{return}
        web.evaluateJavaScript("render(\(json))"){ result,_ in
            if let h=result as? NSNumber {self.panel.contentSize=NSSize(width:356,height:h.doubleValue)}
        }
    }
}
umask(0o077)
if CommandLine.arguments.count==3, CommandLine.arguments[1]=="--action" {
    let action=CommandLine.arguments[2], service=Session()
    guard action=="actions" || service.actions[action] != nil else {exit(2)}
    if action=="languages" || action=="seeding" {
        guard NSRunningApplication.runningApplications(withBundleIdentifier:Bundle.main.bundleIdentifier!).contains(where:{$0.processIdentifier != getpid()}) else {print("Open the menu first.");exit(2)}
        DistributedNotificationCenter.default().postNotificationName(action=="seeding" ? PlexMenu.seedNotification:LanguagePicker.notification,object:nil,userInfo:nil,deliverImmediately:true)
        print(action=="seeding" ? "Use Settings while stopped to confirm seeding." : "Choose audio and subtitles in the Mac window.")
        exit(0)
    }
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
