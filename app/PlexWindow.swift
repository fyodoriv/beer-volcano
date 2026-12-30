import Cocoa
import WebKit

// WebKit can consume key equivalents before the toolbar sees them.
// Reserve the Downloads and full screen shortcuts in the window that owns the sidebar.
private final class PlexHostWindow:NSWindow {
    override func performKeyEquivalent(with event:NSEvent)->Bool {
        let flags=event.modifierFlags.intersection([.command,.shift,.control,.option,.function])
        if event.type == .keyDown, flags == [.command,.shift],
           event.charactersIgnoringModifiers?.lowercased()=="r",
           let controller=delegate as? PlexWindow, controller.panelWidth != nil {
            if !event.isARepeat {controller.toggleSide()}
            return true
        }
        if event.type == .keyDown, flags == [.command,.control],
           event.charactersIgnoringModifiers?.lowercased()=="f" {
            if !event.isARepeat {toggleFullScreen(nil)}
            return true
        }
        return super.performKeyEquivalent(with:event)
    }
}

// One window per menu process. The remote Plex page has no handler on the local panel.
final class PlexWindow:NSObject, WKScriptMessageHandler, WKUIDelegate, WKNavigationDelegate, NSWindowDelegate, NSToolbarDelegate {
    typealias Payload = [String:Any]
    var check:()->Connection?
    let settings:URL
    let project:String
    var window:NSWindow!
    lazy var browser:WKWebView = {
        let config=WKWebViewConfiguration()
        if testing || CommandLine.arguments.contains("--check-plex") {config.websiteDataStore = .nonPersistent()}
        // Lets the Plex player's own full screen button work.
        config.preferences.isElementFullscreenEnabled=true
        return WKWebView(frame:.zero,configuration:config)
    }()
    lazy var side=WKWebView(frame:.zero)
    var panelWidth:NSLayoutConstraint!
    private var dock=[NSLayoutConstraint](), overlay=[NSLayoutConstraint]()
    private var picking=false
    private var preferredPanelOpen=false
    private lazy var downloads = NSButton(title:"Downloads",target:self,action:#selector(toggleSide))
    var loaded=false
    var poll:Timer?
    var popup:NSWindow?
    let worker=DispatchQueue(label:"dev.fyodoriv.beervolcano.requests")
    let testing=CommandLine.arguments.contains("--check-requests")
    var testMessages=[String]()
    var testSeries=[Payload]()
    var inFlight=false
    var control:((String)->Void)?
    var languageDetail=""
    var currentState="off", currentWork="", currentConnection="nordvpn"
    func update(state:String,working:String,connection:String) {
        let changed=state != currentState || working != currentWork || connection != currentConnection
        currentConnection=connection
        currentState=state; currentWork=working
        guard loaded && !testing else {return}
        let session=Session(), prefs=session.languages
        let args:[String:Any]=["seeding":session.seedValue,"state":state,"working":working,"connection":connection,"audio":prefs.audioName,"subs":prefs.subtitleName,"detail":languageDetail]
        side.callAsyncJavaScript("sessionState(state,working,connection);window.showSeeding?.(seeding);showLanguages(audio,subs,detail)",arguments:args,in:nil,in:.page,completionHandler:nil)
        if changed && working.isEmpty && panelWidth.constant>0 {refresh()}
    }

    init(settings:URL,project:String,check:@escaping ()->Connection?) {
        self.settings=settings
        self.project=project
        self.check=check
        super.init()
    }
    func show() {
        if window==nil {makeWindow()}
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps:true)
        if browser.url==nil {browser.load(URLRequest(url:URL(string:"http://127.0.0.1:32400/web/")!))}
        refresh()
    }
    // AppKit owns navigation placement, material, keyboard focus and overflow.
    private typealias ItemID = NSToolbarItem.Identifier
    private let navigation:[(String,String,String,Selector)] = [
        ("back","Back","chevron.left",#selector(backPage)),
        ("forward","Forward","chevron.right",#selector(forwardPage)),
        ("reload","Reload","arrow.clockwise",#selector(reloadPage)),
        ("fullscreen","Full Screen","arrow.up.left.and.arrow.down.right",#selector(toggleFullScreen)),
    ]
    func toolbarDefaultItemIdentifiers(_ toolbar:NSToolbar)->[NSToolbarItem.Identifier] {
        [ItemID("back"),ItemID("forward"),ItemID("reload"),.flexibleSpace,ItemID("title"),.flexibleSpace,ItemID("fullscreen"),.space,ItemID("downloads")]
    }
    func toolbarAllowedItemIdentifiers(_ toolbar:NSToolbar)->[NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar)
    }
    func toolbar(_ toolbar:NSToolbar,itemForItemIdentifier id:NSToolbarItem.Identifier,
                 willBeInsertedIntoToolbar flag:Bool)->NSToolbarItem? {
        let item=NSToolbarItem(itemIdentifier:id)
        if id.rawValue=="title" {
            currentTitle.lineBreakMode = .byTruncatingTail
            currentTitle.setContentCompressionResistancePriority(.defaultLow,for:.horizontal)
            item.view=currentTitle
            item.label="Title status"
            item.visibilityPriority = .low
        } else if id.rawValue=="downloads" {
            downloads.setButtonType(.momentaryPushIn)
            downloads.bezelStyle = .texturedRounded
            downloads.imagePosition = .imageLeading
            let foreground=NSColor(name:nil){ appearance in
                appearance.bestMatch(from:[.aqua,.darkAqua]) == .darkAqua ? .white:.black
            }
            downloads.attributedTitle=NSAttributedString(string:"Downloads",attributes:[.foregroundColor:foreground,.font:NSFont.systemFont(ofSize:13,weight:.medium)])
            downloads.toolTip="Show or hide downloads (⇧⌘R)"
            downloads.keyEquivalent="r"
            downloads.keyEquivalentModifierMask=[.command,.shift]
            downloads.sizeToFit()
            item.view=downloads
            item.label="Downloads"
            item.visibilityPriority = .high
        } else {
            guard let (_,label,symbol,action)=navigation.first(where:{$0.0==id.rawValue}) else {return nil}
            item.label=label
            item.toolTip=label
            item.image=NSImage(systemSymbolName:symbol,accessibilityDescription:label)?.withSymbolConfiguration(.init(paletteColors:[.labelColor]))
            item.target=self
            item.action=action
            item.isBordered=true
            item.isNavigational=["back","forward","reload"].contains(id.rawValue)
            if id.rawValue=="fullscreen" {item.toolTip="Enter or leave full screen (⌃⌘F)"}
        }
        return item
    }
    func makeWindow() {
        window=PlexHostWindow(contentRect:NSRect(x:0,y:0,width:1180,height:760),styleMask:[.titled,.closable,.resizable,.miniaturizable],backing:.buffered,defer:false)
        window.title="Plex"
        window.toolbarStyle = .unified
        window.isReleasedWhenClosed=false
        window.collectionBehavior.insert(.fullScreenPrimary)
        window.minSize=NSSize(width:760,height:480)
        window.delegate=self
        window.center()
        if CommandLine.arguments.contains("--check-plex") {
            browser.navigationDelegate=self
            browser.load(URLRequest(url:URL(string:"http://127.0.0.1:32400/web/")!))
            return
        }
        browser.navigationDelegate=self
        browser.uiDelegate=self
        browser.allowsBackForwardNavigationGestures=true
        side.configuration.userContentController.add(self,name:"requests")
        side.navigationDelegate=self
        let container=window.contentView!
        let toolbar=NSToolbar(identifier:"BeerVolcano.Plex")
        toolbar.delegate=self
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization=false
        window.toolbar=toolbar
        // WebKit moves the player out during full screen and drops its constraints.
        // A plain holder keeps the layout intact when the player returns.
        let stage=NSView()
        browser.frame=stage.bounds
        browser.autoresizingMask=[.width,.height]
        stage.addSubview(browser)
        for v in [stage,side] {v.translatesAutoresizingMaskIntoConstraints=false;container.addSubview(v)}
        panelWidth=side.widthAnchor.constraint(equalToConstant:0)
        NSLayoutConstraint.activate([
            stage.leftAnchor.constraint(equalTo:container.leftAnchor),stage.topAnchor.constraint(equalTo:container.topAnchor),
            stage.bottomAnchor.constraint(equalTo:container.bottomAnchor),panelWidth])
        dock=[stage.rightAnchor.constraint(equalTo:side.leftAnchor),
            side.topAnchor.constraint(equalTo:stage.topAnchor),side.bottomAnchor.constraint(equalTo:container.bottomAnchor),
            side.rightAnchor.constraint(equalTo:container.rightAnchor)]
        let height=side.heightAnchor.constraint(equalToConstant:560)
        height.priority = .defaultHigh
        overlay=[stage.rightAnchor.constraint(equalTo:container.rightAnchor),
            side.centerXAnchor.constraint(equalTo:container.centerXAnchor),
            side.centerYAnchor.constraint(equalTo:container.centerYAnchor),
            side.heightAnchor.constraint(lessThanOrEqualTo:container.heightAnchor,constant:-32),height]
        NSLayoutConstraint.activate(dock)
        setPanel(testing)
        if testing {
            guard toolbar.items.compactMap({$0.action}).count>=4,
                  toolbar.items.last?.view===downloads,downloads.keyEquivalent=="r" else {exit(4)}
            print("PASS native Plex toolbar, navigation and Downloads shortcut")
            guard downloads.image != nil && downloads.accessibilityValue() as? String == "Shown" && panelWidth.constant == 346 else {exit(4)}
            toggleSide()
            guard downloads.accessibilityValue() as? String == "Hidden" && panelWidth.constant == 0 else {exit(4)}
            toggleSide()
            checkFullScreen()
            guard !toolbar.items.contains(where:{$0.itemIdentifier.rawValue=="external"}) else {exit(4)}
            container.layoutSubtreeIfNeeded()
            browser.navigationDelegate=self
            browser.loadHTMLString("<html><body><main><div class=\"PrePlayPrimaryTitle-primaryTitle-sample\">Demo</div><span class=\"PrePlaySecondaryTitle-secondaryTitle-sample\">1990</span></main></body></html>",baseURL:URL(string:"http://127.0.0.1:32400/web/"))
            return
        }
        loadSidebar()
    }
    private func checkFullScreen() {
        let delegate=window.delegate, note=Notification(name:NSWindow.willEnterFullScreenNotification,object:window)
        guard browser.configuration.preferences.isElementFullscreenEnabled,
              window.collectionBehavior.contains(.fullScreenPrimary) else {print("FAIL full screen is unavailable");exit(4)}
        for open in [true,false] {
            setPanel(open)
            delegate?.windowWillEnterFullScreen?(note)
            guard panelWidth.constant==0 else {print("FAIL sidebar covers full screen");exit(4)}
            delegate?.windowWillExitFullScreen?(note)
            guard panelWidth.constant==(open ? 346:0) else {print("FAIL sidebar not restored");exit(4)}
        }
        setPanel(false)
        delegate?.windowWillEnterFullScreen?(note)
        toggleSide()
        delegate?.windowWillExitFullScreen?(note)
        guard panelWidth.constant==346 else {print("FAIL lost Downloads change in full screen");exit(4)}
        delegate?.windowWillEnterFullScreen?(note)
        toggleSide()
        setPanel(false) // Close button and Escape both use the panel's close action.
        delegate?.windowWillExitFullScreen?(note)
        guard panelWidth.constant==0 else {print("FAIL closed Downloads reopened after full screen");exit(4)}
        setPanel(true)
        print("PASS Plex player and native full screen, sidebar hidden and restored")
    }
    func loadSidebar() {
        let url=Bundle.main.url(forResource:"Requests",withExtension:"html")!
        side.loadFileURL(url,allowingReadAccessTo:url)
    }
    private static let regularPlex=URL(string:"http://127.0.0.1:32400/web/")!
    private lazy var titleReader = Bundle.main.url(forResource:"PlexTitle",withExtension:"js")
        .flatMap {try? String(contentsOf:$0,encoding:.utf8)}
    private var following:Timer?
    private var reading=false
    private lazy var currentTitle=NSTextField(labelWithString:"")
    private func setSummary(_ value:String="") {
        guard currentTitle.stringValue != value else {return}
        currentTitle.stringValue=value
        currentTitle.toolTip=value
        currentTitle.sizeToFit()
    }
    private var plexMessage="", plexFailure=false
    private static func isPlex(_ url:URL?)->Bool {
        guard let url=url else {return false}
        return url.absoluteString.hasPrefix(regularPlex.absoluteString)
    }
    private func clearTitle() {
        setSummary()
        if picking {setPanel(false)}
        else {side.evaluateJavaScript("if(following)followTitle(null)")}
    }
    // The page can ask to open a picker. Only the local view can review
    // a title, start a search or submit a confirmed request.
    private func follow() {
        guard loaded,!reading,window.isVisible,!window.isMiniaturized else {return}
        let page=browser.url
        guard Self.isPlex(page),let script=titleReader,!browser.isLoading else {
            clearTitle()
            return
        }
        reading=true
        browser.evaluateJavaScript(script,in:nil,in:.defaultClient){[weak self] result in
            guard let self=self else{return}
            self.reading=false
            guard self.browser.url==page,self.window.isVisible else {return}
            guard case .success(var item as Payload)=result else {
                self.clearTitle()
                return
            }
            if item.removeValue(forKey:"openPicker") as? Bool == true {
                self.showPicker(item)
            } else if self.picking {
                self.side.callAsyncJavaScript("checkPicker(item)",arguments:["item":item],in:nil,in:.page,completionHandler:nil)
            } else if self.panelWidth.constant==0 {
                self.side.callAsyncJavaScript("return titleSummary(item)",arguments:["item":item],in:nil,in:.page){[weak self] reply in
                    guard let self=self,self.browser.url==page,self.panelWidth.constant==0 else{return}
                    if case .success(let value as String)=reply {self.setSummary(value)}
                    else {self.setSummary()}
                }
            } else {
                self.side.callAsyncJavaScript("if(following)followTitle(item)",arguments:["item":item],in:nil,in:.page,completionHandler:nil)
            }
        }
    }
    private func showPicker(_ item:Payload) {
        setSummary()
        if !picking {
            picking=true
            NSLayoutConstraint.deactivate(dock)
            panelWidth.constant=420
            NSLayoutConstraint.activate(overlay)
            side.wantsLayer=true
            side.layer?.cornerRadius=18
            side.layer?.masksToBounds=true
            window.contentView?.layoutSubtreeIfNeeded()
        }
        side.callAsyncJavaScript("picker(item)",arguments:["item":item],in:nil,in:.page,completionHandler:nil)
        window.makeFirstResponder(side)
        refresh()
    }
    private func message(_ text:String,failed:Bool=false) {
        plexMessage=text;plexFailure=failed
        if loaded {
            side.callAsyncJavaScript("plexState(text,failed)",arguments:["text":text,"failed":failed],in:nil,in:.page,completionHandler:nil)
        }
    }
    func webView(_ view:WKWebView,didStartProvisionalNavigation navigation:WKNavigation!) {
        if view===browser {clearTitle();message("Opening Plex…")}
    }
    func webView(_ view:WKWebView,didFailProvisionalNavigation navigation:WKNavigation!,withError error:Error) {
        if view===browser && (error as NSError).code != NSURLErrorCancelled {
            message("Plex didn’t open. Start Plex Media Server and retry.",failed:true)
        }
    }
    func webView(_ view:WKWebView,didFail navigation:WKNavigation!,withError error:Error) {
        webView(view,didFailProvisionalNavigation:navigation,withError:error)
    }
    func webViewWebContentProcessDidTerminate(_ view:WKWebView) {
        if view===browser {message("Plex stopped responding.",failed:true)}
        if view===side {loaded=false;loadSidebar()}
    }
    static func searchURL(_ title:String)->URL? {
        guard (1...140).contains(title.count),
              let query=title.addingPercentEncoding(withAllowedCharacters:.alphanumerics) else{return nil}
        return URL(string:regularPlex.absoluteString+"index.html#!/search?query="+query)
    }
    private func watch(_ title:String) {
        guard let url=Self.searchURL(title) else{return}
        message("")
        browser.load(URLRequest(url:url))
        window.makeFirstResponder(browser)
    }
    @objc func toggleFullScreen(){window.toggleFullScreen(nil)}
    func windowWillEnterFullScreen(_ note:Notification){setPanel(false,remember:false)}
    func windowWillExitFullScreen(_ note:Notification){setPanel(preferredPanelOpen)}
    func windowDidFailToEnterFullScreen(_ window:NSWindow){setPanel(preferredPanelOpen)}
    func window(_ window:NSWindow,willUseFullScreenPresentationOptions options:NSApplication.PresentationOptions)->NSApplication.PresentationOptions {
        [.fullScreen,.autoHideMenuBar,.autoHideDock,.autoHideToolbar]
    }
    @objc func backPage(){browser.goBack()}
    @objc func forwardPage(){browser.goForward()}
    @objc func reloadPage(){
        if Self.isPlex(browser.url) {browser.reload()} else {browser.load(URLRequest(url:Self.regularPlex))}
    }
    @objc func toggleSide(){setPanel(picking || panelWidth.constant==0)}
    func setPanel(_ open:Bool,remember:Bool=true) {
        // Only the automatic hide on entry is temporary.
        setSummary()
        if remember {preferredPanelOpen=open}
        if picking {
            picking=false
            NSLayoutConstraint.deactivate(overlay)
            NSLayoutConstraint.activate(dock)
            side.layer?.cornerRadius=0
            side.evaluateJavaScript("picker(null)")
            window.makeFirstResponder(browser)
        }
        panelWidth.constant=open ? 346:0
        downloads.image=NSImage(systemSymbolName:open ? "sidebar.right" : "arrow.down.circle",accessibilityDescription:nil)?
            .withSymbolConfiguration(.init(paletteColors:[open ? .controlAccentColor : .labelColor]))
        downloads.sizeToFit()
        downloads.setAccessibilityValue(open ? "Shown":"Hidden")
        window.contentView?.layoutSubtreeIfNeeded()
        if open {refresh()} else {poll?.invalidate();poll=nil;if loaded {side.evaluateJavaScript("dismiss();keepFiles();closeEpisodes()")}}
    }
    func windowWillClose(_ note:Notification){setPanel(false);following?.invalidate();following=nil;popup?.close();popup=nil}
    func refresh() {
        guard loaded && !testing && window.isVisible else {return}
        if following==nil {
            follow()
            following=Timer.scheduledTimer(withTimeInterval:1,repeats:true){[weak self] _ in self?.follow()}
        }
        guard panelWidth.constant>0 else {return}
        side.evaluateJavaScript("activity()")
        if poll==nil {
            poll=Timer.scheduledTimer(withTimeInterval:8,repeats:true){[weak self] _ in
                guard let self=self,self.window.isVisible,!self.window.isMiniaturized else{return}
                if self.panelWidth.constant==0 {
                    self.poll?.invalidate();self.poll=nil;return
                }
                self.side.evaluateJavaScript("activity()")
            }
        }
    }
    func webView(_ webView:WKWebView,didFinish navigation:WKNavigation!) {
        if webView===browser && CommandLine.arguments.contains("--check-plex") {
            DispatchQueue.main.asyncAfter(deadline:.now()+4) {
                self.browser.evaluateJavaScript("document.readyState==='complete' && document.title.toLowerCase().includes('plex') && document.body.children.length>0"){ value,_ in
                    guard value as? Bool==true else {print("Plex sign-in shell not verified");exit(5)}
                    print("PASS fresh WebKit profile opened local Plex Web");exit(0)
                }
            }
            return
        }
        if webView===browser {message("");follow()}
        if webView===browser && testing {
            guard browser.configuration.userContentController.userScripts.isEmpty else {exit(5)}
            print("PASS Plex browser has no persistent user scripts")
            guard window.makeFirstResponder(browser),
                  let shortcut=NSEvent.keyEvent(with:.keyDown,location:.zero,modifierFlags:[.command,.shift],
                      timestamp:ProcessInfo.processInfo.systemUptime,windowNumber:window.windowNumber,
                      context:nil,characters:"R",charactersIgnoringModifiers:"R",isARepeat:false,keyCode:15),
                  window.performKeyEquivalent(with:shortcut),panelWidth.constant==0,
                  window.performKeyEquivalent(with:shortcut),panelWidth.constant==346
                else {print("FAIL Downloads shortcut with WebKit focused");exit(4)}
            print("PASS Downloads shortcut with WebKit focused")
            guard let reader=titleReader,
                  Self.searchURL("A & B#")?.absoluteString.hasSuffix("query=A%20%26%20B%23")==true
                else {print("FAIL Plex link routing");exit(4)}
            browser.evaluateJavaScript(reader,in:nil,in:.defaultClient){result in
                guard case .success(let title as Payload)=result,title["title"] as? String=="Demo",title["year"] as? Int==1990 else {
                    print("FAIL reading visible Plex heading");exit(4)
                }
                self.browser.evaluateJavaScript("document.getElementById('bv-title-download').click();"+reader,in:nil,in:.defaultClient){result in
                    guard case .success(let sample as Payload)=result,sample["openPicker"]==nil else {exit(4)}
                    print("PASS Plex title action ignores synthetic clicks")
                    // Simulate the trusted branch of the listener in the offline fixture.
                    let click="document.getElementById('bv-title-download').onclick({isTrusted:true,preventDefault(){},stopPropagation(){}});"
                    self.browser.evaluateJavaScript(click+reader,in:nil,in:.defaultClient){result in
                        guard case .success(let clicked as Payload)=result,clicked["openPicker"] as? Bool==true else {exit(4)}
                        self.browser.evaluateJavaScript(reader,in:nil,in:.defaultClient){result in
                            guard case .success(let next as Payload)=result,next["openPicker"]==nil else {exit(4)}
                            print("PASS Plex title listener requests the picker once")
                            self.loadSidebar()
                        }
                    }
                }
                print("PASS local Plex title and safe playback links")
            }
            return
        }
        guard webView===side else{return}
        loaded=true
        message(plexMessage,failed:plexFailure)
        if testing {
            showPicker(["title":"Demo","year":1990])
            guard side.frame.width==420,browser.frame.width==window.contentView!.frame.width else {exit(4)}
            checkPanelLayout(picker:true)
        } else {update(state:currentState,working:currentWork,connection:currentConnection);refresh()}
    }
    func webView(_ view:WKWebView,createWebViewWith configuration:WKWebViewConfiguration,for action:WKNavigationAction,windowFeatures:WKWindowFeatures)->WKWebView? {
        guard view===browser,action.targetFrame==nil else{return nil}
        let child=WKWebView(frame:.zero,configuration:configuration)
        child.uiDelegate=self
        popup=NSWindow(contentRect:NSRect(x:0,y:0,width:650,height:700),styleMask:[.titled,.closable,.resizable],backing:.buffered,defer:false)
        popup?.isReleasedWhenClosed=false
        popup?.contentView=child
        popup?.center()
        popup?.makeKeyAndOrderFront(nil)
        return child
    }
    func webViewDidClose(_ view:WKWebView){if view===popup?.contentView {popup?.close();popup=nil}}
    func userContentController(_ ctl:WKUserContentController,didReceive m:WKScriptMessage){
        guard m.frameInfo.isMainFrame,let body=m.body as? Payload else{return}
        guard m.webView===side,m.name=="requests",
              let page=Bundle.main.url(forResource:"Requests",withExtension:"html"),
              m.frameInfo.request.url?.standardizedFileURL==page.standardizedFileURL,
              let action=body["action"] as? String,["search","local","library","episodes","add","transfer","queue","close","downloads","setup","start","stop","languages","settings","watch","reload"].contains(action) else{return}
        if action=="add" || action=="transfer" {
            guard body[action=="add" ? "rightsConfirmed":"confirmed"] as? Bool==true,body["automatic"]==nil else{return}
            if !testing && (currentState != "on" || !window.isVisible || panelWidth.constant==0) {
                side.evaluateJavaScript("response('"+action+"',{error:'Open Downloads and check the title again.'})")
                return
            }
        }
        if testing {
            testMessages.append(action)
            if action=="add",body["scope"] as? String=="series" {testSeries.append(body)}
            return
        }
        if action=="reload" {reloadPage();return}
        if action=="watch" {
            guard currentState=="on",currentWork.isEmpty,window.isVisible,panelWidth.constant>0,
                  let title=body["title"] as? String else{return}
            watch(title);return
        }
        if action=="downloads" {setPanel(true);return}
        if action=="close" {setPanel(false);return}
        if action=="languages" || action=="settings" {control?(action);return}
        if action=="setup" {
            if currentState=="blocked" && currentWork.isEmpty {control?(action)}
            return
        }
        if action=="start" || action=="stop" {
            if currentWork.isEmpty && (action=="start" ? ["off","blocked"].contains(currentState):["on","partial"].contains(currentState)) {
                control?(action)
            }
            return
        }
        if !currentWork.isEmpty {
            side.evaluateJavaScript("response('"+action+"',{error:'Wait for the session change to finish.'})")
            return
        }
        guard !inFlight else {
            side.evaluateJavaScript("response('"+action+"',{error:'Please try again when this check finishes.'})")
            return
        }
        inFlight=true
        runRequest(body,action)
    }
    func runRequest(_ body:Payload,_ action:String) {
        worker.async {
            let reply=self.request(body)
            DispatchQueue.main.async {
                self.inFlight=false
                let result:Payload = self.currentWork.isEmpty && self.currentState=="on" ? reply : ["error":"Press Start to use Downloads."]
                guard let encoded=try? JSONSerialization.data(withJSONObject:result) else{return}
                self.side.evaluateJavaScript("response('\(action)',\(String(decoding:encoded,as:UTF8.self)))")
            }
        }
    }

    // The API credentials travel on a private stdin pipe. No HTTP listener or page token.
    func request(_ body:Payload)->Payload {
        guard let mode=check() else {return ["error":"Start media apps in Beer Volcano and wait for Running."]}
        do {
            var keys=[String:String]()
            for (kind,app) in [("movie","radarr"),("show","sonarr")] {
                let file=settings.appendingPathComponent("config/\(app)/config.xml")
                let xml=try String(contentsOf:file,encoding:.utf8)
                guard let range=xml.range(of:"<ApiKey>[A-Za-z0-9-]+</ApiKey>",options:.regularExpression) else {throw CocoaError(.fileReadCorruptFile)}
                keys[kind]=String(xml[range].dropFirst(8).dropLast(9))
            }
            let p=Process(),input=Pipe(),output=Pipe()
            p.executableURL=Bundle.main.executableURL?.deletingLastPathComponent().appendingPathComponent("bv-core")
            let home=FileManager.default.homeDirectoryForCurrentUser.path
            p.environment=["HOME":home,"DOCKER_HOST":"unix://"+home+"/.docker/run/docker.sock","PATH":"/usr/local/bin:/usr/bin:/bin"]
            p.arguments=["request",project]
            p.standardInput=input;p.standardOutput=output;p.standardError=FileHandle.nullDevice
            var message=body
            if body["action"] as? String=="add" {message["preferredAudio"]=Session().languages.audioName}
            let payload=try JSONSerialization.data(withJSONObject:["keys":keys,"message":message])
            try p.run()
            let timeout=DispatchWorkItem{if p.isRunning {p.terminate()}}
            DispatchQueue.global().asyncAfter(deadline:.now()+65,execute:timeout)
            defer {timeout.cancel()}
            try input.fileHandleForWriting.write(contentsOf:payload)
            try input.fileHandleForWriting.close()
            let data=output.fileHandleForReading.readDataToEndOfFile()
            p.waitUntilExit()
            guard p.terminationStatus==0,var result=try JSONSerialization.jsonObject(with:data) as? Payload else {throw CocoaError(.fileReadCorruptFile)}
            result["protected"]=mode == .nordVPN
            result["selfManaged"]=mode == .selfManaged
            return result
        } catch {return ["error":"Could not check the media apps. Try Refresh."]}
    }
    // WebKit delivers viewport changes to its content process after AppKit
    // changes the frame. Check both layouts before measuring touch targets.
    private func checkPanelLayout(picker:Bool, remaining:Int=50) {
        let width=picker ? 420:346
        side.evaluateJavaScript("[innerWidth,Number(document.documentElement.classList.contains('picker'))]"){value,error in
            if let layout=value as? [Int],layout==[width,picker ? 1:0] {
                print("PASS WebKit content width",width)
                if picker {
                    self.setPanel(true)
                    self.checkPanelLayout(picker:false)
                } else {self.testPanel()}
                return
            }
            if remaining==50 {print("Waiting for WebKit width and picker mode",width,value ?? "nil")}
            guard remaining>0 else {print("FAIL WebKit layout",width,value ?? "nil",error?.localizedDescription ?? "");exit(4)}
            DispatchQueue.main.asyncAfter(deadline:.now()+0.05){
                self.checkPanelLayout(picker:picker,remaining:remaining-1)
            }
        }
    }
    func testPanel(){
        let script="""
        (() => {
          if(typeof followTitle!=='function')return 'Plex title following missing';
          sessionState('unavailable','');
          if(!$('#next').textContent.includes('menu bar'))return 'Docker offline help';
          sessionState('off','');
          showLanguages('French','Ukrainian','Saved choices apply when the media apps start.');
          if($('#languages').disabled||!$('#languages').innerText.includes('French')||!$('#languages').innerText.includes('Ukrainian'))return 'language access';
          $('#languages').click();
          sessionState('on','','self-managed');
          response('queue',{protected:false,selfManaged:true,count:0,rows:[]});
          if(!document.documentElement.classList.contains('mac')||
             ['#close','#session','#languages','#term','#search','#refresh'].some(id=>$(id).offsetHeight<44)||
             document.body.scrollWidth>346)return 'Mac sidebar controls '+document.body.scrollWidth+' '+['#close','#session','#languages','#term','#search','#refresh'].map(id=>$(id).offsetHeight).join();
          if($('#status').dataset.verified!=='false'||$('#networkWarning').hidden||$('#search').disabled)return 'self-managed availability';
          sessionState('on','','nordvpn');
          response('queue',{protected:false,selfManaged:true,count:0,rows:[]});
          if(!$('#search').disabled||!$('#networkWarning').hidden)return 'unexpected downgrade';
          sessionState('blocked','');
          if($('#session').dataset.action!=='setup'||$('#retry').offsetHeight<44||!$('#next').textContent.includes('uploads'))return 'blocked recovery';
          $('#session').click();$('#retry').click();
          sessionState('blocked','Starting…');
          if(!$('#session').disabled||!$('#retry').hidden)return 'busy retry';
          sessionState('off','');
          if(!$('#retry').hidden||!$('#next').textContent.includes('uploads'))return 'resume warning';
          if(!document.querySelector('#refresh').disabled||!document.querySelector('#search').disabled)return 'inactive controls';
          find('Stopped title');
          if(!document.querySelector('#alerts').textContent.includes('Start'))return 'offline click';
          document.querySelector('#session').click();
          sessionState('on','');
          document.querySelector('#session').click();
          find('Sample');
          response('search',{protected:true,results:[{title:'Sample',kind:'movie',id:123,year:1990},{title:'Sample',kind:'show',id:222,year:1990}]});
          if(document.querySelector('select').value!=='firstSeason')return 'scope';
          if(Array.from(document.querySelectorAll('button:not(dialog button):not(#retry):not([hidden]),select,input:not(dialog input):not(#filter)')).some(b=>b.offsetHeight<44))return Array.from(document.querySelectorAll('button:not(dialog button):not(#retry):not([hidden]),select,input:not(dialog input):not(#filter)')).map(b=>b.offsetHeight).join();
          const first=document.querySelector('#results button');
          first.click();
          if($('#approve').offsetHeight<44||$('#cancel').offsetHeight<44||!$('#review').open||!$('#selection').textContent.includes('Sample')||!$('#terms').textContent.includes('upload'))return 'permission';
          $('#cancel').click();$('#approve').click();
          if($('#review').open||pending)return 'cancel';
          first.click();$('#approve').click();
          if(!$('#review').open||pending)return 'synthetic confirmation';
          approveReview();approveReview();
          response('add',{protected:true,notice:'Searching'});
          const sampleQueue={protected:true,count:1,rates:{down:8000000,up:169000},rows:[{title:'Sample',status:'Downloading',percent:43,rates:{down:8000000,up:124000,eta:121}}]};
          let expire;
          const schedule=window.setTimeout;
          window.setTimeout=(fn,ms)=>{if(ms===16000)expire=fn;else return schedule(fn,ms)};
          response('queue',sampleQueue);
          window.setTimeout=schedule;
          if(!$('#queue').innerText.includes('3 min left') || !$('#queue').innerText.includes('124 kB/s') || !$('#rates').innerText.includes('169 kB/s'))return 'transfer speeds';
          if($('#queue').scrollWidth>$('#queue').clientWidth)return 'activity overflow';
          if(typeof expire!=='function')return 'stale transfer speeds';
          expire();
          if($('#queue').innerText.includes('3 min left')||$('#queue').innerText.includes('124 kB/s')||$('#rates').innerText.includes('169 kB/s'))return 'stale transfer speeds';
          response('queue',{...sampleQueue,measuredAt:Date.now()-17000});
          if($('#queue').innerText.includes('3 min left')||$('#queue').innerText.includes('124 kB/s')||$('#rates').innerText.includes('169 kB/s'))return 'stale transfer speeds';
          response('queue',{...sampleQueue,measuredAt:Date.now()});
          if(!$('#queue').innerText.includes('3 min left')||!$('#queue').innerText.includes('124 kB/s')||!$('#rates').innerText.includes('169 kB/s'))return 'missing refreshed speeds';
          if(document.querySelector('progress').value!==43||document.body.scrollWidth>346)return 'width '+document.body.scrollWidth;
          response('queue',{error:'Offline'});
          sessionState('on','');
          if(!document.querySelector('#search').disabled||document.querySelector('#refresh').disabled)return 'failed verification controls';
          if(document.querySelector('progress')||$('#rates').textContent)return 'offline progress still visible';
          // WebKit can include a paragraph break before the policy footer.
          const offline=$('#queue > p');
          if(!offline?.getClientRects().length)return 'offline message hidden';
          if(offline.textContent!=='Offline'||$('#queue').textContent.trim()!=='Offline')return 'offline message mismatch';
          find('Demo');
          response('search',{protected:true,results:[{title:'Demo',year:1990,id:99,kind:'show',seasons:[1,2]}]});
          if(document.querySelectorAll('option').length!==2)return 'all seasons';
          document.querySelector('select').value='season:2';
          document.querySelector('#results button').click();
          if(!$('#selection').textContent.includes('Season 2'))return 'season review';
          sessionState('off','');sessionState('on','');$('#approve').click();
          if($('#review').open||pending)return 'expired review';
          find('Demo');
          response('search',{protected:true,results:[{title:'Demo',year:1990,id:99,kind:'show',seasons:[2]}]});
          document.querySelector('#results button').click();approveReview();
          response('add',{protected:true,notice:'Searching'});
          response('queue',{protected:true,rows:[],count:0,progress:{status:'Downloading',percent:64}});
          if(document.querySelector('#focus progress')?.value!==64||!$('#focus').textContent.includes('Time left unknown'))return 'pinned progress';
          response('queue',{protected:true,rows:[],count:0,progress:{status:'Imported'}});
          if($('#alerts').textContent||!$('#focus').textContent.includes('Imported')||$('#focus progress'))return 'import failed';
          followTitle({title:'Demo',year:1990,season:2});
          response('local',{protected:true,results:[{title:'Demo',year:1990,id:99,kind:'show',state:'Added',seasons:[1,2]}]});
          const inventory={1:{have:2,total:10},2:{have:10,total:10},3:{have:1,total:null},4:{have:0,total:8}};
          const library={protected:true,rows:[],count:0,progress:{status:'10 episodes imported',available:true,inventory,monitored:[1,2]}};
          response('queue',library);
          if(!$('#focus .row').textContent.includes('Season 2 · 10 episodes imported'))return 'unscoped count';
          const complete=$('#focus .season');
          if(!complete.innerText.includes('Season 2')||!complete.innerText.includes('10 of 10')||complete.querySelector('.request')||
             document.querySelectorAll('#focus .complete').length!==1||!$('#focus .watch'))return 'complete season';
          const missing=$('#focus .request');
          if(missing.offsetHeight<44||document.body.scrollWidth>346||!missing.textContent.includes('missing'))return 'missing action';
          missing.click();
          if(!$('#review').open||!reviewing.missingOnly||reviewing.scope!=='season:1'||pending||!$('#terms').innerText.includes('aired'))return 'single tap review';
          dismiss();
          $('#focus details').open=true;
          inventory[2].have=4;
          response('queue',library);
          if(!$('#focus details').open||$('#focus .complete'))return 'season refresh';
          $('#focus .request').click();
          if(!reviewing.missingOnly||reviewing.scope!=='season:2')return 'partial second season';
          dismiss();
          showResults([{title:'Demo',year:1990,id:99,kind:'show',state:'Added',inventory,monitored:[1,2]}]);
          $('#results .request').click();
          if(!reviewing.missingOnly||reviewing.scope!=='season:2')return 'search missing';
          dismiss();$('#results').replaceChildren();
          const row={kind:'show',id:99,season:2,title:'Demo',transfer:'sample',status:'Downloading',paused:false};
          tracked.scope='season:1';
          response('queue',{protected:true,rows:[row],count:1,progress:{status:'Waiting for a release'}});
          if($('#focus .pause'))return 'wrong season control';
          tracked.scope='season:2';
          response('queue',{protected:true,rows:[row],count:1,progress:{status:'Downloading',available:true,episodes:2}});
          if(!$('#focus .watch')||!$('#focus .pause')||!$('#queue .remove')||tracked?.scope!=='season:2')return 'title controls';
          $('#queue .remove').click();
          if(!$('#remove').open||document.activeElement!==$('#keep'))return 'delete confirmation';
          $('#delete').click();
          if(!$('#remove').open||pending)return 'synthetic delete';
          $('#keep').click();
          if($('#remove').open)return 'cancel delete';
          response('queue',{protected:true,rows:[{...row,paused:true,canResume:true}],count:1});
          if(!$('#queue .resume')||$('#queue .pause'))return 'resume';
          response('queue',{protected:true,rows:[{...row,paused:true,remaining:0,canResume:false}],count:1});
          if($('#queue .resume')||!$('#queue .remove'))return 'resume after completion';
          followTitle({title:'Another movie',year:2023});
          followTitle(null);
          response('local',{protected:true,results:[{title:'Another movie',year:2023,id:1,kind:'movie'}]});
          if(tracked||$('#focus').textContent||$('#review').open||$('#remove').open)return 'stale title';
          find('Earlier title');
          response('search',{protected:true,results:[{title:'Earlier title',year:2000,id:53,kind:'movie'}]});
          $('#results button').click();approveReview();
          followTitle({title:'Next title'});
          response('add',{protected:true,error:'Check the previous request.'});
          response('local',{protected:true,results:[]});
          if(!$('#actionError').textContent.includes('previous request')||!$('#actionError').textContent.includes('Earlier title'))return 'missing error after navigating';
          $('#actionError button').click();
          if($('#actionError').textContent)return 'dismiss error';
          find('Original movie');
          response('search',{protected:true,results:[{title:'Original movie',year:2024,id:54,kind:'movie'}]});
          $('#results button').click();approveReview();
          followTitle({title:'Other movie'});
          response('add',{protected:true,notice:'Request accepted.'});
          response('local',{protected:true,results:[]});
          if(!$('#actionError').textContent.includes('Original movie')||!$('#actionError').textContent.includes('accepted'))return 'missing confirmation after navigating';
          const unchanged={protected:true,rows:[row],count:1};
          response('queue',unchanged);
          changeTransfer(row,'delete');
          followTitle({title:'Different movie'});
          response('transfer',{protected:true,error:'Could not delete.'});
          if($('#queue [aria-busy]')||!$('#actionError').textContent.includes('Demo · Could not delete.'))return 'stale delete';
          response('local',{protected:true,results:[]});
          if(!fetching)return 'missing transfer refresh';
          response('queue',unchanged);
          if($('#queue .remove')?.textContent!=='Delete download')return 'failed delete label';
          picker({title:'Demo'});
          response('local',{protected:true,results:[]});
          $('#focus button').click();
          if(!$('form').offsetHeight)return 'edit missing title';
          response('search',{protected:true,results:[{title:'Demo',kind:'show',year:1990,id:99,seasons:[1,2]}]});
          document.querySelectorAll('#results .request')[1].click();
          if(reviewing?.scope!=='season:2'||!reviewing.missingOnly||reviewing.extend||pending)return 'new season review';
          dismiss();
          $('#results .episodeLink').click();
          const shortcuts=document.querySelectorAll('.shortcuts button');
          shortcuts[0].click();shortcuts[2].click();$('#episodeReview').click();
          if(reviewing?.episodeNumbers.join()!=='1,3')return 'new show shortcuts';
          dismiss();
          chooseEpisodes({kind:'show',title:'Demo',inventory:{2:{total:3}}},2);
          if(document.querySelectorAll('#choices input').length!==3||!$('#manual').hidden)return 'lookup episode count';
          closeEpisodes();
          find('Demo');
          if($('#refresh').offsetHeight<44)return 'missing picker refresh';
          const show={kind:'show',id:99,title:'Demo',scope:'season:2'};
          following=true;pin(show,{status:'Status unavailable'});
          if($('#focus button'))return 'external search on queue failure';
          following=false;
          pin(show,{status:'Downloading'},[row,{...row,transfer:'second'}]);
          if(document.querySelectorAll('#focus .pause').length!==2)return 'multiple picker transfers';
          picker(null);
          response('search',{protected:true,results:[{title:'Demo',kind:'movie',year:1990,id:123}]});
          if($('#results').textContent||pending)return 'stale picker search';
          showSeeding(false);
          if($('#seeding').textContent!=='Seeding after completion · off')return 'seeding';
          $('#settings').click();
          $('#library').click();
          const demo={...show,state:'Added',year:1990,inventory};
          response('library',{protected:true,results:[demo]});
          if(!$('#shelf button')?.innerText.includes('Demo'))return 'local library';
          $('#shelf button').click();
          response('queue',library);
          const mixed={...row,group:0,remaining:1000000,sharedCount:2,transfer:null};
          if(transferSummary([mixed,{...mixed,season:3}])!=='Downloading · 1 MB left')return 'read-only pack counted twice';
          const testCard=node('article');
          seasonList(testCard,demo,{2:{have:0,total:5}},[row]);
          testCard.querySelector('.request').click();
          if(!reviewing?.missingOnly||reviewing.scope!=='season:2')return 'partly queued season';
          dismiss();
          $('#focus .series').click();
          if(reviewing?.scope!=='series'||!reviewing.missingOnly||!$('#selection').innerText.includes('Entire show'))return 'series';
          dismiss();
          $('#focus .episodeLink').click();
          response('episodes',{protected:true,episodes:[1,2,3,4].map(number=>({number,have:number===2,aired:number!==4}))});
          const checks=document.querySelectorAll('#choices input');
          if($('#numbers').offsetHeight||!checks[1].disabled||!checks[3].disabled)return 'episode eligibility';
          checks[0].click();checks[2].click();
          activity();response('queue',library);
          if(selectedEpisodes().join()!=='1,3')return 'episode selection lost during refresh';
          $('#episodeReview').click();
          if(reviewing?.scope!=='season:1'||reviewing.episodeNumbers.join()!=='1,3'||!$('#selection').textContent.includes('1, 3'))return 'exact episode review';
          dismiss();
          const pack={...row,sharedCount:2,priority:0,remaining:1000000,size:2000000,percent:50};
          response('queue',{protected:true,rows:[pack,pack],count:2,progress:pack});
          if(!$('#focus .actions select')||!$('#queue').innerText.includes('1 MB left')||$('#count').innerText!=='1'||!$('#queue .pack'))return 'pack controls';
          if($('#queue .actions select').options.length!==3)return 'priority choices';
          const priority=$('#queue .actions select');
          priority.value='1';priority.onchange({isTrusted:true});
          if(!pending||!$('#queue .actions').hasAttribute('aria-busy'))return 'priority update';
          response('transfer',{protected:true});
          response('queue',{protected:true,rows:[{...pack,priority:1}],count:1,progress:pack});
          if($('#queue .actions select').value!=='1')return 'priority saved';
          const page={title:'Demo',season:2,episode:3};
          titleSummary(page);response('local',{protected:true,results:[demo]});
          response('queue',library);
          response('episodes',{protected:true,episodes:[{number:3,have:true,aired:true}]});
          if(!titleSummary(page).includes('S2 E3 · Downloaded'))return 'in-window episode status';
          pin(tracked,{...pack,episode:'S02 E01'},[{...pack,episodeNumber:1}]);
          if($('#focus .pause')||$('#focus progress')||$('#focus .row').textContent.includes('E01'))return 'wrong episode controls';
          updateSummary(tracked,{status:'Downloading'},[{...pack,episodeNumber:1}]);
          if(titleSummary(page).includes('Downloading'))return 'wrong episode summary';
          const selection={...tracked,missingOnly:true,episodeNumbers:[1,4]};
          pin(selection,{status:'Waiting'});
          if($('#focus .episodeStatus'))return 'episode preview over submission';
          pin(selection,pack,[{...pack,episodeNumber:1}]);
          if(!$('#focus .row').textContent.includes('E1 · Downloading')||$('#focus .row').textContent.includes('E4'))return 'transfer scope';
          summary='Downloading · 42%';expireRates();
          if(titleSummary(page))return 'expired toolbar';
          response('queue',{protected:true,count:0,rows:[]});
          picker({title:'Five Seasons'});
          response('local',{protected:true,results:[]});
          $('#focus button').click();
          response('search',{protected:true,results:[{title:'Five Seasons',kind:'show',year:1990,id:575,seasons:[1,2,3,4,5]}]});
          const fifth=document.querySelectorAll('#results .request')[4];
          if(!fifth?.getClientRects().length)return 'later season or show consent';
          fifth.click();
          if(reviewing?.scope!=='season:5'||!reviewing.missingOnly||pending)return 'later season or show consent';
          dismiss();
          $('#results .series').click();
          $('#cancel').click();
          approveReview();
          if(pending||reviewing)return 'later season or show consent';
          $('#results .series').click();
          approveReview();approveReview();
          if(!pending)return 'later season or show consent';
          sessionState('off','');
          if(titleSummary(page)||$('#episodes').open||libraryItems)return 'stale status';
          return !$('#actionError').textContent;
        })()
        """
        side.evaluateJavaScript(script){value,err in
            DispatchQueue.main.asyncAfter(deadline:.now()+0.3){
                guard value as? Bool==true,self.testMessages==["languages","setup","start","start","stop","search","add","queue","search","search","add","queue","local","queue","local","search","add","local","search","add","local","transfer","local","queue","local","search","search","settings","library","queue","episodes","queue","transfer","queue","local","queue","episodes","local","search","add"] else {print("FAIL request panel",value ?? "nil",self.testMessages,err?.localizedDescription ?? "");exit(4)}
                guard self.testSeries.count==1,let request=self.testSeries.first,
                      request["id"] as? Int==575,request["kind"] as? String=="show",
                      request["missingOnly"] as? Bool==true,request["episodeNumbers"]==nil,
                      request["extend"] as? Bool==false else {print("FAIL whole-show submission");exit(4)}
                print("PASS Season 5 review after a local miss in two actions")
                print("PASS whole-show consent, no send on cancel and one confirmed series request")
                print("PASS Plex episode status, library selection, entire show, episodes 1 and 3, shared pack and priority")
                print("PASS Season 2 review within two actions after a local miss")
                print("PASS complete season, one tap to review missing episodes, refresh and manual search")
                print("PASS title tracking, season status, playback, pause, resume, deletion review and stale replies")
                print("PASS delayed expired sample stays unavailable")
                print("PASS fresh identical sample restores rates and ETA")
                print("PASS stale transfer speeds and ETA expire before a delayed refresh returns")
                print("PASS fresh reply restores transfer speeds and ETA")
                print("PASS movie and season review, cancellation, synthetic click rejection, single submission, progress and offline reset");exit(0)
            }
        }
    }
}
