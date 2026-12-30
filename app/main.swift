import Cocoa
import WebKit

// The menu process owns one nonmodal editor. Dismissing it discards unsaved choices.
// Leaving the run loop free keeps the connection guard active while the user decides.
final class LanguagePicker:NSObject {
    let view=NSView(frame:NSRect(x:0,y:0,width:520,height:404))
    let audio=NSPopUpButton(), subtitles=NSPopUpButton()
    let message=NSTextField(wrappingLabelWithString:"")
    let heading=NSTextField(labelWithString:"")
    let save=NSButton(title:"Save languages",target:nil,action:nil)
    var onSave:((Languages)throws->Void)?
    var onClose:(()->Void)?
    let codes=Languages.names.keys.sorted{Languages.names[$0]! < Languages.names[$1]!}
    override init(){
        super.init()
        func add(_ view:NSView,_ x:Int,_ top:Int,_ width:Int,_ height:Int) {
            view.frame=NSRect(x:x,y:404-top-height,width:width,height:height)
            self.view.addSubview(view)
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
    }
    func load(_ prefs:Languages,setup:Bool,detail:String) {
        heading.stringValue=setup ? "Choose your languages":"Audio and subtitles"
        audio.selectItem(at:codes.firstIndex(of:prefs.audio)!)
        subtitles.selectItem(at:codes.firstIndex(of:prefs.subtitles)!)
        message.stringValue=detail
    }
    @objc func cancelChanges(){onClose?()}
    @objc func openPlex(){NSWorkspace.shared.open(URL(string:"https://app.plex.tv/desktop/#!/settings/account")!)}
    @objc func commitChanges(){
        let prefs=Languages(audio:codes[audio.indexOfSelectedItem],subtitles:codes[subtitles.indexOfSelectedItem])
        do {try onSave?(prefs)}
        catch {message.stringValue="Could not save. Check folder access and retry."}
    }
}

// One nonmodal editor for both media folders. Drafts are discarded on Cancel.
final class FolderPicker:NSObject {
    let view=NSView(frame:NSRect(x:0,y:0,width:520,height:386))
    let downloadsPath=NSTextField(labelWithString:""), libraryPath=NSTextField(labelWithString:"")
    let message=NSTextField(wrappingLabelWithString:"")
    let save=NSButton(title:"Save folders",target:nil,action:nil)
    private var chooseButtons=[NSButton]()
    private var saving=false
    private var canEdit=false
    var onClose:(()->Void)?
    private var downloads=URL(fileURLWithPath:"/"), library=URL(fileURLWithPath:"/")
    var onSave:((URL,URL,@escaping (Error?)->Void)->Void)?
    // The native folder picker. Tests replace it.
    var pick:(String,URL)->URL? = { title,start in
        let open=NSOpenPanel()
        open.message=title
        open.prompt="Choose"
        open.canChooseFiles=false
        open.canChooseDirectories=true
        open.canCreateDirectories=true
        open.directoryURL=start
        return open.runModal() == .OK ? open.url:nil
    }
    override init(){
        super.init()
        func add(_ view:NSView,_ x:Int,_ top:Int,_ width:Int,_ height:Int) {
            view.frame=NSRect(x:x,y:386-top-height,width:width,height:height)
            self.view.addSubview(view)
        }
        for (title,path,action,top) in [("Downloads",downloadsPath,#selector(chooseDownloads),16),
                                        ("Library (Movies and TV Shows)",libraryPath,#selector(chooseLibrary),94)] {
            let label=NSTextField(labelWithString:title)
            label.font = .systemFont(ofSize:14,weight:.semibold)
            add(label,24,top,460,20)
            path.font = .systemFont(ofSize:14)
            path.textColor = .secondaryLabelColor
            path.lineBreakMode = .byTruncatingMiddle
            add(path,24,top+32,360,18)
            let button=NSButton(title:"Choose…",target:self,action:action)
            button.bezelStyle = .rounded
            button.controlSize = .large
            button.setAccessibilityLabel("Choose "+title+" folder")
            chooseButtons.append(button)
            add(button,396,top+19,106,44)
        }
        let note=NSTextField(wrappingLabelWithString:"Stop the media apps before changing folders. Copy your library first. Beer Volcano leaves your files in place.")
        note.font = .systemFont(ofSize:14)
        add(note,24,178,472,54)
        message.font = .systemFont(ofSize:14)
        message.textColor = .secondaryLabelColor
        add(message,24,240,472,72)
        let cancel=NSButton(title:"Close",target:self,action:#selector(cancelChanges))
        cancel.keyEquivalent="\u{1b}"
        save.keyEquivalent="\r"
        save.target=self
        save.action = #selector(commitChanges)
        for button in [cancel,save] {button.controlSize = .large;button.bezelStyle = .rounded}
        add(cancel,230,326,106,44)
        add(save,342,326,160,44)
    }
    func load(downloads:URL,library:URL,stopped:Bool) {
        self.downloads=downloads
        self.library=library
        show()
        save.title="Save folders"
        setEditable(stopped)
        message.stringValue=stopped ? "":"Stop the media apps to change these folders."
    }
    func setEditable(_ stopped:Bool) {
        if canEdit != stopped, !saving {
            message.stringValue=stopped ? "":"Stop the media apps to change these folders."
        }
        canEdit=stopped
        save.isEnabled=stopped && !saving
        chooseButtons.forEach{$0.isEnabled=save.isEnabled}
    }
    private func show() {
        for (field,url) in [(downloadsPath,downloads),(libraryPath,library)] {
            field.stringValue=url.path
            field.toolTip=url.path
        }
    }
    @objc func chooseDownloads(){
        if let url=pick("Choose the folder for downloads",downloads) {downloads=url;show()}
    }
    @objc func chooseLibrary(){
        if let url=pick("Choose the library folder. Movies and TV Shows go inside it.",library) {library=url;show()}
    }
    @objc func cancelChanges(){onClose?()}
    @objc func commitChanges(){
        guard save.isEnabled else {return}
        saving=true
        setEditable(canEdit)
        save.title="Saving…"
        message.stringValue="Saving folders…"
        onSave?(downloads,library){ [weak self] error in
            guard let self=self else {return}
            self.saving=false
            self.setEditable(self.canEdit)
            if let error=error {
                self.save.title="Try again"
                self.message.stringValue=((error as? Failure)?.text ?? "Check folder access.")+" Nothing was moved. Try again."
            } else {
                self.save.title="Save folders"
                self.message.stringValue="Saved. In Plex, point your libraries to Movies and TV Shows inside the library folder above."
            }
        }
    }
}

// Application-instance state lives until the menu quits. The Docker stack owns queue data.
final class PlexMenu: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
    static let actionNotification=Notification.Name("dev.fyodoriv.BeerVolcano.show")
    // Only actions that open a window or a choice in the running app.
    static let windowActions=["plex","settings","setup","folders","languages","seeding"]
    @objc func actionRequested(_ note:Notification){
        if let action=note.object as? String,Self.windowActions.contains(action) {request(action)}
    }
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
    var connection = "unknown"
    var state = "busy"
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
            let burst=NSBezierPath()
            for step in 0..<24 {
                let angle=Double(step)*Double.pi/12, radius=step%2==0 ? 8.6:5.6
                let point=NSPoint(x:9+radius*cos(angle),y:10+radius*sin(angle)*0.92)
                if step==0 {burst.move(to:point)} else {burst.line(to:point)}
            }
            burst.close()
            NSColor.black.withAlphaComponent(0.34).setFill()
            burst.fill()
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
            // A clear rim keeps the volcano readable on top of the burst.
            let context=NSGraphicsContext.current
            context?.compositingOperation = .destinationOut
            cone.lineWidth=1.5
            cone.stroke()
            context?.compositingOperation = .sourceOver
            cone.fill()
            let play=NSBezierPath()
            play.move(to:NSPoint(x:7.3,y:3.65))
            play.line(to:NSPoint(x:11.9,y:6.25))
            play.line(to:NSPoint(x:7.3,y:8.85))
            play.close()
            context?.compositingOperation = .destinationOut
            play.fill()
            context?.compositingOperation = .sourceOver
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
    private(set) lazy var folders=FolderPicker()
    func resumeQueued() {
        if guardPending {
            guardPending=false
            request("guard")
        } else if let next=pendingTap {
            pendingTap=nil
            request(next)
        }
    }
    func startFailure(_ reason:String) -> NSAlert {
        let notice=NSAlert()
        notice.messageText="Media apps could not start"
        notice.informativeText=reason+"\n\nCheck Download apps in the Beer Volcano menu. Open the guide for troubleshooting before you retry."
        notice.addButton(withTitle:"Try again")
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
    private let settingsTabs=NSTabView()
    private let connectionState=NSTextField(wrappingLabelWithString:"")
    private let seedState=NSTextField(wrappingLabelWithString:"")
    private let seedFeedback=NSTextField(wrappingLabelWithString:"")
    private lazy var connectionButton=NSButton(title:"Change connection…",target:self,action:#selector(configureConnection))
    private lazy var seedButton=NSButton(title:"",target:self,action:#selector(changeSeeding))
    private lazy var settingsWindow:NSPanel = {
        let frame=NSRect(x:0,y:0,width:552,height:450)
        let window=NSPanel(contentRect:frame,styleMask:[.titled,.closable],backing:.buffered,defer:false)
        window.title="Beer Volcano Settings"
        window.isReleasedWhenClosed=false
        window.hidesOnDeactivate=false
        settingsTabs.frame=frame.insetBy(dx:12,dy:8)
        window.contentView?.addSubview(settingsTabs)
        let connection=settingsPage(status:connectionState,explanation:
            "Stop the media apps to change the connection. This keeps every download service on the same network. Saving keeps transfers off.",
            button:connectionButton)
        let seeding=settingsPage(status:seedState,explanation:
            "Active downloads can still upload. Stop the media apps to change how completed downloads upload. Saving keeps transfers off.",
            button:seedButton)
        seedFeedback.frame=NSRect(x:24,y:168,width:470,height:58)
        seedFeedback.font = .systemFont(ofSize:14)
        seeding.addSubview(seedFeedback)
        for (id,label,view) in [("setup","Connection",connection),("folders","Folders",folders.view),
                               ("languages","Languages",editor.view),("seeding","Seeding",seeding)] {
            let tab=NSTabViewItem(identifier:id)
            tab.label=label
            tab.view=view
            settingsTabs.addTabViewItem(tab)
        }
        window.center()
        return window
    }()
    private func settingsPage(status:NSTextField,explanation:String,button:NSButton)->NSView {
        let view=NSView(frame:NSRect(x:0,y:0,width:520,height:404))
        let note=NSTextField(wrappingLabelWithString:explanation)
        status.font = .systemFont(ofSize:18,weight:.semibold)
        status.frame=NSRect(x:24,y:325,width:470,height:60)
        note.font = .systemFont(ofSize:14)
        note.frame=NSRect(x:24,y:255,width:470,height:56)
        button.controlSize = .large
        button.bezelStyle = .rounded
        button.frame=NSRect(x:20,y:214,width:230,height:44)
        for control in [status,note,button] {view.addSubview(control)}
        return view
    }
    private var settingsStopped:Bool {["setup","off","blocked"].contains(state)}
    private var seedEditable:Bool {session.ready && ["off","blocked"].contains(state)}
    @objc private func configureConnection(){request("configure")}
    @objc private func changeSeeding(){
        seedFeedback.stringValue=""
        request("saveSeeding")
    }
    private func updateSettings() {
        let idle=working.isEmpty
        let mode=connection=="nordvpn" ? "Built-in VPN":connection=="self-managed" ? "VPN outside Beer Volcano":"Connection"
        let status:String
        switch state {
        case "on": status=connection=="nordvpn" ? "Download apps protected":connection=="self-managed" ? "Download VPN not checked":"Download VPN unverified"
        case "off": status="Downloads stopped"
        case "setup": status="Choose a connection"
        case "blocked": status="Downloads blocked"
        default: status="Download VPN unverified"
        }
        connectionState.stringValue="\(mode) · \(idle ? status:"Checking…")"
        connectionButton.isEnabled=idle && settingsStopped
        seedState.stringValue=session.seedingState.map{$0 ? "Seeding after completion is on":"Seeding after completion is off"} ?? "Seeding status unknown"
        seedButton.title=session.seeding ? "Disable seeding…":"Enable seeding…"
        seedButton.isEnabled=idle && seedEditable && session.seedingState != nil
        folders.setEditable(idle && settingsStopped)
    }
    func showSettings(_ group:String) {
        panel.performClose(nil)
        let window=settingsWindow
        if !window.isVisible {
            seedFeedback.stringValue=""
            folders.load(downloads:session.downloadFolder,library:session.media,stopped:settingsStopped && working.isEmpty)
            folders.onSave={ [weak self] downloads,library,done in
                guard let self=self,!self.handling else {done(Failure("Another action is running."));return}
                self.handling=true
                self.worker.async {
                    var failure:Error?
                    do {try self.session.saveFolders(downloads:downloads,library:library)} catch {failure=error}
                    DispatchQueue.main.async {
                        self.handling=false
                        done(failure)
                        self.render()
                        self.resumeQueued()
                    }
                }
            }
            folders.onClose={ [weak window] in window?.orderOut(nil)}
            editor.load(session.languages,setup:false,detail:languageDetail)
            editor.onClose={ [weak window] in window?.orderOut(nil)}
            editor.onSave={ [weak self] value in
                guard let self=self else {return}
                try self.session.choose(value)
                self.attempted=nil
                self.syncLanguages()
                self.render()
                self.editor.message.stringValue=self.languageDetail.isEmpty ? "Languages saved.":self.languageDetail
            }
        }
        updateSettings()
        settingsTabs.selectTabViewItem(withIdentifier:group)
        window.makeKeyAndOrderFront(nil)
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
                if self.settingsTabs.window?.isVisible==true {self.editor.message.stringValue=self.languageDetail}
            }
        }
    }

    func connectionAlert(_ current:Connection?)->(alert:NSAlert,user:NSSecureTextField,password:NSSecureTextField) {
        let alert=NSAlert()
        alert.icon=NSImage(systemSymbolName:"lock.shield.fill",accessibilityDescription:"Connection security")
        alert.messageText="Choose your VPN"
        let now=current.map{$0 == .nordVPN ? "You’re using the built-in VPN.\n\n":"You manage the VPN outside Beer Volcano.\n\n"} ?? ""
        alert.informativeText=now+"NordVPN is the only built-in VPN provider. Transfers stop if its check fails. Find your service credentials in Nord Account under Manual setup. They’re saved unencrypted in private files.\n\nTo use a VPN outside Beer Volcano, leave both fields blank. This needs no credentials. Beer Volcano cannot check your VPN. Saving keeps transfers off."
        let user=NSSecureTextField(), password=NSSecureTextField()
        let userTitle=NSTextField(labelWithString:"VPN service username")
        let passwordTitle=NSTextField(labelWithString:"VPN service password")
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
        alert.addButton(withTitle:"Use built-in VPN")
        alert.addButton(withTitle:"Use VPN outside Beer Volcano…")
        alert.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
        alert.window.initialFirstResponder=user
        user.nextKeyView=password
        return (alert,user,password)
    }
    func setup() {
        let askLanguages = !session.ready || session.savedLanguages==nil
        panel.performClose(nil)
        let (alert,user,password)=connectionAlert(session.ready ? (try? session.connection()):nil)
        NSApp.activate(ignoringOtherApps:true)
        let choice=alert.runModal()
        var selected:Connection?
        if choice == .alertFirstButtonReturn {selected = .nordVPN}
        if choice == .alertSecondButtonReturn {
            let warning=NSAlert()
            warning.alertStyle = .warning
            warning.messageText="Use a VPN outside Beer Volcano?"
            warning.informativeText="Beer Volcano will not create a VPN tunnel, check your VPN or stop transfers if it drops. Downloads and uploads may use your normal internet connection. Check that your own setup covers Docker traffic before starting. This choice stays on until you change it."
            warning.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
            warning.addButton(withTitle:"Use outside VPN")
            if warning.runModal() == .alertSecondButtonReturn {selected = .selfManaged}
        }
        guard let mode=selected else {
            user.stringValue="";password.stringValue=""
            handling=false
            resumeQueued()
            return
        }
        let username=mode == .nordVPN ? user.stringValue:""
        let secret=mode == .nordVPN ? password.stringValue:""
        user.stringValue="";password.stringValue=""
        working="Saving…"
        render()
        worker.async {
            var error:Error?
            do {try self.session.configure(mode,user:username,password:secret)} catch let failure {error=failure}
            DispatchQueue.main.async {
                self.working=""
                self.handling=false
                if let error=error {
                    self.render()
                    let notice=NSAlert()
                    notice.messageText="Could not save setup"
                    notice.informativeText=(error as? Failure)?.text ?? "Check access to your library folder."
                    notice.addButton(withTitle:"Try again")
                    notice.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
                    if notice.runModal() == .alertFirstButtonReturn {self.pendingTap="configure"}
                } else {
                    self.connection=mode.rawValue
                    self.state="off"
                    self.message="Connection saved. Transfers are off."
                    self.render()
                    if askLanguages {
                        self.showSettings("languages")
                        self.editor.load(self.session.languages,setup:true,detail:self.languageDetail)
                    }
                }
                self.resumeQueued()
            }
        }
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
            DistributedNotificationCenter.default().addObserver(self,selector:#selector(actionRequested(_:)),name:Self.actionNotification,object:nil)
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
            guard let self=self, self.panel.isShown || self.settingsTabs.window?.isVisible==true else {return}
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
        guard editor.heading.stringValue=="Choose your languages", editor.audio.title=="English",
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
        testSettingsSurfaces()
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
            const size=render({actions,state,message,seeding:false,connection:"nordvpn",macVPN:"Disconnected"});
            if(state==="off" && q("#seed-state").textContent!=="Off")return "seeding default";
            if(state==="on" && (q("#main button").dataset.action!=="plex" || !q("[data-action=tools]") || q("[data-action=queue]")))return "settings hierarchy";
            if(state==="on" && !q("#detail").textContent.includes("Downloads in Plex"))return "missing Plex hint";
            const media=document.querySelector('#media-vpn');
            const mac=document.querySelector('#mac-vpn');
            if(mac.textContent!=="Disconnected" || (media.textContent==="Protected")!==(state==="on"))return false;
            for(const macVPN of ["Connected","Connecting","Disconnecting","Unknown"]){
              render({actions,state,message,connection:"nordvpn",macVPN});
              if(mac.textContent!==macVPN || (media.dataset.ok==="true")!==(state==="on"))return false;
              if((mac.dataset.ok==="true")!==(macVPN==="Connected"))return false;
            }
            const buttons=Array.from(document.querySelectorAll('button'));
            if(size>660||document.body.scrollWidth>356||buttons.some(b=>b.offsetHeight<44||parseFloat(getComputedStyle(b).fontSize)<14))return state+" height="+size+" width="+document.body.scrollWidth;
            if(['off','blocked'].includes(state)&&!document.querySelector('#detail').textContent.includes('uploads'))return 'missing transfer warning';
            if(state==='blocked'&&!document.querySelector('nav [data-action=start]'))return 'missing retry';
            const want=["setup","blocked"].includes(state)?"setup":["on","partial","error"].includes(state)?"stop":"start";
            if(!buttons.some(b=>b.dataset.action===want))return "session control";
            const has=k=>buttons.some(b=>b.dataset.action===k);
            if(['off','on'].includes(state)&&!has('settings'))return 'settings missing '+state;
            if(has('playback')||has('plexApp'))return 'external playback controls '+state;
            if(['unavailable','error','partial'].includes(state)&&!buttons.some(b=>b.textContent==='Try again'))return 'retry '+state;
            for(const b of buttons){seen.add(b.dataset.action);b.click()}
            if(state==="on"){
              const height=render({actions,state,message,connection:"nordvpn",tools:true,macVPN:"Disconnected"});
              const services=Array.from(document.querySelectorAll("nav button"));
              if(services.length!==5||height>660||document.body.scrollWidth>356||services.some(b=>b.offsetHeight<44))return "tools layout";
              for(const b of services){seen.add(b.dataset.action);b.click()}
              q("#main button").click();
              document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
            }
          }
          for(const state of ["on","off"]){
            const height=render({actions,state,message:"Ready",connection:"self-managed",macVPN:"Disconnected"});
            if(height>660 || q("#media-vpn").dataset.ok==="true" || q("#media-vpn").textContent!==(state==="on"?"Not checked":"Stopped") || !q("#detail").textContent.includes("normal connection"))return "self-managed warning "+state+" height="+height;
          }
          render({actions,state:"on",message:"Ready",playback:"browser",seeding:true,connection:"nordvpn",macVPN:"Disconnected"});
          if(q("#vpn-title").textContent!=="VPN · Built in"||document.body.textContent.includes("NordVPN")||q("#main button").textContent!=="Open Plex"||q("#seed-state").textContent!=="On"||q("#media-vpn").textContent!=="Protected")return "running protection and seeding";
          render({actions,state:"on",message:"Ready",connection:"unknown"});
          if(q("#seed-state").textContent!=="Unknown")return "unreadable seeding";
          if(q("#media-vpn").textContent!=="Unverified")return "unknown connection claimed protection";
          render({actions,state:"blocked",message:"Ready",connection:"self-managed"});
          if(q("#media-vpn").textContent!=="Blocked")return "blocked connection status";
          render({actions,state:"off",message:"Ready",connection:"self-managed",macVPN:"Disconnected"});
          if(q("#vpn-title").textContent!=="VPN · Outside Beer Volcano")return "outside VPN heading";
          return Object.keys(actions).filter(k=>!["folders","languages","seeding"].includes(k)).every(k=>seen.has(k))
        })()
        """
        web.evaluateJavaScript(script) { result,error in
            guard result as? Bool == true else {print(result as? String ?? "Menu layout test failed");exit(3)}
            DispatchQueue.main.asyncAfter(deadline:.now()+0.3) {
                guard self.toolsTaps==3, self.bridged.isSuperset(of:self.actions.keys.filter{!["folders","languages","seeding"].contains($0)}) else {
                    print("Menu actions did not reach the native bridge");exit(5)
                }
                print("PASS WebKit controls, button clicks, target sizes and action parity")
                exit(0)
            }
        }
    }
    // Offline fixtures only. Never reads or writes the user's settings.
    func testSettingsSurfaces() {
        func fail(_ text:String)->Never {print("FAIL "+text);exit(3)}
        let bitmap=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:72,pixelsHigh:72,bitsPerSample:8,samplesPerPixel:4,
            hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        bitmap.size=NSSize(width:18,height:18)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:bitmap)
        menuIcon!.draw(in:NSRect(x:0,y:0,width:18,height:18))
        NSGraphicsContext.restoreGraphicsState()
        func alpha(_ x:Double,_ y:Double)->CGFloat {bitmap.colorAt(x:Int(x*4),y:71-Int(y*4))!.alphaComponent}
        guard alpha(8.8,6.25)<0.05 else {fail("play cutout")}
        guard alpha(4,3)>0.9 else {fail("volcano body")}
        guard alpha(4,11)>0.15,alpha(4,11)<0.6 else {fail("subtle explosion behind volcano")}
        print("PASS menu icon explosion, clear play cutout")

        _=settingsWindow
        guard settingsTabs.tabViewItems.map({$0.label})==["Connection","Folders","Languages","Seeding"] else {fail("settings tabs")}
        for key in ["setup","folders","languages","seeding"] {
            settingsTabs.selectTabViewItem(withIdentifier:key)
            guard (settingsTabs.selectedTabViewItem?.identifier as? String) == key else {fail("settings tab "+key)}
        }
        guard actions["plex"]=="Open Plex",actions["playback"]==nil,actions["plexApp"]==nil else {fail("built-in playback")}
        print("PASS single native settings window and built-in playback action")
        let connection=connectionAlert(.selfManaged)
        let words=connection.alert.informativeText
        guard connection.alert.buttons.map({$0.title})==["Use built-in VPN","Use VPN outside Beer Volcano…","Cancel"],
              words.contains("only built-in VPN"),words.contains("no credentials"),words.contains("You manage the VPN outside Beer Volcano") else {fail("connection dialog")}
        print("PASS built-in and outside VPN choices")

        var saved:(URL,URL)?, attempts=0
        folders.onSave={downloads,library,done in
            attempts+=1
            if attempts==1 {done(Failure("Disk unavailable."));return}
            saved=(downloads,library);done(nil)
        }
        let a=URL(fileURLWithPath:"/tmp/a"), b=URL(fileURLWithPath:"/tmp/b"), c=URL(fileURLWithPath:"/tmp/c")
        folders.load(downloads:a,library:b,stopped:false)
        guard !folders.save.isEnabled,folders.message.stringValue.contains("Stop the media apps") else {fail("folders need stopped apps")}
        folders.load(downloads:a,library:b,stopped:true)
        folders.pick={_,_ in c}
        folders.chooseDownloads()
        folders.cancelChanges()
        guard saved==nil else {fail("cancel saved folders")}
        folders.load(downloads:a,library:b,stopped:true)
        guard folders.downloadsPath.stringValue==a.path else {fail("cancel kept a draft")}
        folders.chooseDownloads()
        folders.commitChanges()
        guard folders.message.stringValue.contains("Disk unavailable"),folders.save.title=="Try again",folders.save.isEnabled else {fail("folder retry")}
        folders.commitChanges()
        guard saved?.0==c,saved?.1==b,folders.message.stringValue.contains("Plex") else {fail("independent folders")}
        print("PASS folder pickers, stopped only, cancel, retry and Plex reminder")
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
        if actions[action] != nil {request(action)}
    }
    func request(_ action:String){
        if action=="plex" {openPlayer();return}
        if ["settings","setup","folders","languages","seeding"].contains(action) {
            showSettings(action=="settings" ? "setup":action)
            return
        }
        if handling {
            if action=="guard" {guardPending=true}
            if working.isEmpty && !["guard","status"].contains(action) {pendingTap=action}
            return
        }
        handling=true
        if action=="configure" {
            guard settingsStopped && working.isEmpty else {handling=false;return}
            setup()
            return
        }
        var choice:Bool?
        if action=="saveSeeding" {
            guard seedEditable else {handling=false;return}
            panel.performClose(nil)
            let enable = !session.seeding
            let alert=NSAlert()
            alert.messageText=enable ? "Seed after downloads finish?":"Stop seeding after downloads finish?"
            alert.informativeText=enable ? "Completed files can keep uploading without a ratio limit. Only share files you have permission to distribute." : "Active downloads can still upload. This applies the next time you start the media apps."
            alert.addButton(withTitle:"Cancel").keyEquivalent="\u{1b}"
            alert.addButton(withTitle:enable ? "Enable seeding":"Disable seeding")
            guard alert.runModal() == .alertSecondButtonReturn else {handling=false;resumeQueued();return}
            choice=enable
            working="Saving…"
            render()
        }
        if ["start","stop"].contains(action) {
            working=action=="start" ? "Starting…" : "Stopping…"
            let starting=connection=="self-managed" ? "Using your network without VPN checks." : "Preparing apps and checking the VPN. First start can take several minutes."
            message=action=="start" ? starting : "Saving the queue and closing the media apps."
            render()
        }
        worker.async { [choice] in
            let reply=self.session.invoke(action=="saveSeeding" ? "seeding":action,seedingChoice:choice)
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
                    let choice=self.startFailure(self.message).runModal()
                    if choice == .alertFirstButtonReturn {self.pendingTap="start"}
                    if choice == .alertSecondButtonReturn {self.request("help")}
                }
                if !["status","guard","start","stop"].contains(action) && self.state != "error" {
                    self.panel.performClose(nil)
                }
                self.syncLanguages()
                self.render()
                if action=="saveSeeding" {
                    self.seedFeedback.stringValue=self.state=="error" ? self.message:"Saved. Applies when the media apps next start."
                }
                self.resumeQueued()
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
        if settingsTabs.window?.isVisible==true {updateSettings()}
        plexWindow.languageDetail=languageDetail
        plexWindow.update(state:state,working:working,connection:connection)
        if let button=bar.button {configureIcon(button)}
        guard ready else {return}
        if state != "on" || !working.isEmpty {showingTools=false}
        let data:[String:Any]=["actions":actions,"seeding":session.seedValue,"state":state,"message":message,"busy":working,"macVPN":macVPN,"tools":showingTools,"connection":connection]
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
    let menuRunning=NSRunningApplication.runningApplications(withBundleIdentifier:Bundle.main.bundleIdentifier!).contains(where:{$0.processIdentifier != getpid()})
    if PlexMenu.windowActions.contains(action) {
        guard menuRunning else {
            if action=="plex", NSWorkspace.shared.open(Bundle.main.bundleURL) {exit(0)}
            print("Open the menu first.")
            exit(2)
        }
        DistributedNotificationCenter.default().postNotificationName(PlexMenu.actionNotification,object:action,userInfo:nil,deliverImmediately:true)
        print("Opened in the Beer Volcano app.")
        exit(0)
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
