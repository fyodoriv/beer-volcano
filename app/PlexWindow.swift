import Cocoa
import WebKit

// One window per menu process. The remote Plex page has no handler on the local panel.
final class PlexWindow:NSObject, WKScriptMessageHandler, WKUIDelegate, WKNavigationDelegate, NSWindowDelegate {
    typealias Payload = [String:Any]
    var check:()->Bool
    let settings:URL
    let project:String
    var window:NSWindow!
    lazy var browser:WKWebView = {
        let config=WKWebViewConfiguration()
        if testing || CommandLine.arguments.contains("--check-plex") {config.websiteDataStore = .nonPersistent()}
        return WKWebView(frame:.zero,configuration:config)
    }()
    lazy var side=WKWebView(frame:.zero)
    var panelWidth:NSLayoutConstraint!
    var loaded=false
    var selected:Payload?
    // Only a trusted click in this window can authorize the next exact movie match.
    let titleWorld=WKContentWorld.world(name:"BeerVolcanoTitle")
    var titleClick:String?
    var tracking=false
    var poll:Timer?
    var popup:NSWindow?
    let worker=DispatchQueue(label:"dev.fyodoriv.beervolcano.requests")
    let testing=CommandLine.arguments.contains("--check-requests")
    var testMessages=[String]()
    var inFlight=false
    var control:((String)->Void)?
    var currentState="off", currentWork=""
    func update(state:String,working:String) {
        let changed=state != currentState || working != currentWork
        currentState=state; currentWork=working
        guard loaded && !testing else {return}
        let args=["state":state,"working":working]
        side.callAsyncJavaScript("sessionState(state,working)",arguments:args,in:nil,in:.page,completionHandler:nil)
        if changed && working.isEmpty && panelWidth.constant>0 {refresh()}
    }

    init(settings:URL,project:String,check:@escaping ()->Bool) {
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
        if panelWidth.constant>0 {refresh()}
    }
    func makeWindow() {
        window=NSWindow(contentRect:NSRect(x:0,y:0,width:1180,height:760),styleMask:[.titled,.closable,.resizable,.miniaturizable],backing:.buffered,defer:false)
        window.title="Beer Volcano  ·  Plex"
        window.isReleasedWhenClosed=false
        window.minSize=NSSize(width:760,height:480)
        window.delegate=self
        window.center()
        if CommandLine.arguments.contains("--check-plex") {
            browser.navigationDelegate=self
            browser.load(URLRequest(url:URL(string:"http://127.0.0.1:32400/web/")!))
            return
        }
        let ctl=browser.configuration.userContentController
        let world=titleWorld
        let script=try! String(contentsOf:Bundle.main.url(forResource:"title",withExtension:"js")!,encoding:.utf8)
        ctl.add(self,contentWorld:world,name:"titleRequest")
        ctl.addUserScript(WKUserScript(source:"if(location.origin==='http://127.0.0.1:32400'||location.origin==='https://app.plex.tv'){\n"+script+"\n}",injectionTime:.atDocumentEnd,forMainFrameOnly:true,in:world))
        browser.uiDelegate=self
        browser.allowsBackForwardNavigationGestures=true
        side.configuration.userContentController.add(self,name:"requests")
        side.navigationDelegate=self
        let container=window.contentView!
        let strip=NSStackView()
        strip.orientation = .horizontal
        strip.spacing=10
        let back=NSButton(title:"‹  Back",target:self,action:#selector(backPage))
        let reload=NSButton(title:"Reload",target:self,action:#selector(reloadPage))
        let regular=NSButton(title:"Open in Browser",target:self,action:#selector(openRegularPlex))
        let toggle=NSButton(title:"↓  Downloads",target:self,action:#selector(toggleSide))
        toggle.keyEquivalent="r"
        toggle.keyEquivalentModifierMask=[.command,.shift]
        let space=NSView()
        space.setContentHuggingPriority(.defaultLow,for:.horizontal)
        for item in [back,reload,regular,space,toggle] as [NSView] {strip.addArrangedSubview(item)}
        for button in [back,reload,regular,toggle] {button.font = .systemFont(ofSize:15,weight:.medium); button.bezelStyle = .regularSquare;button.heightAnchor.constraint(equalToConstant:44).isActive=true;button.widthAnchor.constraint(greaterThanOrEqualToConstant:94).isActive=true}
        for v in [strip,browser,side] as [NSView] {v.translatesAutoresizingMaskIntoConstraints=false;container.addSubview(v)}
        panelWidth=side.widthAnchor.constraint(equalToConstant:0)
        NSLayoutConstraint.activate([
            strip.topAnchor.constraint(equalTo:container.topAnchor,constant:4),strip.leftAnchor.constraint(equalTo:container.leftAnchor,constant:10),
            strip.rightAnchor.constraint(equalTo:container.rightAnchor,constant:-10),strip.heightAnchor.constraint(equalToConstant:44),
            browser.leftAnchor.constraint(equalTo:container.leftAnchor),browser.topAnchor.constraint(equalTo:strip.bottomAnchor,constant:4),
            browser.bottomAnchor.constraint(equalTo:container.bottomAnchor),browser.rightAnchor.constraint(equalTo:side.leftAnchor),
            side.topAnchor.constraint(equalTo:browser.topAnchor),side.bottomAnchor.constraint(equalTo:container.bottomAnchor),
            side.rightAnchor.constraint(equalTo:container.rightAnchor),panelWidth])
        if testing {
            panelWidth.constant=346
            container.layoutSubtreeIfNeeded()
            browser.navigationDelegate=self
            browser.loadHTMLString("<html><body><main><div class=\"PrePlayPrimaryTitle-primaryTitle-sample\">Demo</div><span class=\"PrePlaySecondaryTitle-secondaryTitle-sample\">1990</span></main></body></html>",baseURL:URL(string:"http://127.0.0.1:32400/details/"))
            return
        }
        loadSidebar()
    }
    func loadSidebar() {
        let url=Bundle.main.url(forResource:"Requests",withExtension:"html")!
        side.loadFileURL(url,allowingReadAccessTo:url)
    }
    @objc func openRegularPlex(){ NSWorkspace.shared.open(URL(string:"http://127.0.0.1:32400/web/")!) }
    @objc func backPage(){browser.goBack()}
    @objc func reloadPage(){browser.reload()}
    @objc func toggleSide(){setPanel(panelWidth.constant==0)}
    func setPanel(_ open:Bool) {
        panelWidth.constant=open ? 346:0
        window.contentView?.layoutSubtreeIfNeeded()
        if open {refresh()} else if !tracking {poll?.invalidate();poll=nil;selected=nil}
    }
    func windowWillClose(_ note:Notification){titleClick=nil;tracking=false;poll?.invalidate();poll=nil;popup?.close();popup=nil}
    func refresh() {
        guard loaded && !testing && panelWidth.constant>0 else {return}
        if let selection=selected,let term=selection["term"] as? String {
            selected=nil
            let arguments:Payload=["term":term,"year":selection["year"] as? Int ?? 0,
                                   "token":selection["token"] as? String ?? "","show":selection["show"] as? Bool ?? true]
            side.callAsyncJavaScript("find(term,year,token,show)",arguments:arguments,in:nil,in:.page,completionHandler:nil)
        } else {side.evaluateJavaScript("activity()")}
        if poll==nil {
            poll=Timer.scheduledTimer(withTimeInterval:8,repeats:true){[weak self] _ in
                guard let self=self,self.window.isVisible,!self.window.isMiniaturized else{return}
                if self.panelWidth.constant==0 && !self.tracking {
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
        if webView===browser && testing {
            DispatchQueue.main.asyncAfter(deadline:.now()+1.5) {
                self.browser.evaluateJavaScript("document.querySelectorAll('#ps-request').length===1 && document.querySelector('#ps-request').offsetHeight>=44 && document.querySelector('#ps-request').textContent.includes('Download')"){ value,_ in
                    guard value as? Bool==true else {print("FAIL Plex title action");exit(5)}
                    print("PASS title action on isolated WebKit fixture")
                    self.loadSidebar()
                }
            }
            return
        }
        guard webView===side else{return}
        loaded=true
        if testing {testPanel()} else {update(state:currentState,working:currentWork);refresh()}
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
        if m.webView===browser && m.name=="titleRequest" {
            let origin=m.frameInfo.securityOrigin
            guard (origin.protocol=="http" && origin.host=="127.0.0.1" && origin.port==32400) ||
                  (origin.protocol=="https" && origin.host=="app.plex.tv"),
                  let text=body["term"] as? String,!text.isEmpty,text.count<=140 else{return}
            guard let token=body["token"] as? String, UUID(uuidString:token) != nil else{return}
            titleClick=token
            selected=body
            setPanel(true)
            return
        }
        guard m.webView===side,m.name=="requests",m.frameInfo.request.url?.isFileURL==true,
              let action=body["action"] as? String,["search","add","queue","close","setup","start","stop","label"].contains(action) else{return}
        if action=="label" {
            guard let token=body["token"] as? String,let text=body["text"] as? String,text.count<=64 else{return}
            if !testing {
                browser.callAsyncJavaScript("window.psSetProgress?.(token,text)",arguments:["token":token,"text":text],in:nil,in:titleWorld,completionHandler:nil)
            }
            return
        }
        if testing {testMessages.append(action);return}
        if action=="close" {setPanel(false);return}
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
        if action=="add",body["automatic"] as? Bool==true {
            guard let token=body["token"] as? String,token==titleClick,body["kind"] as? String=="movie" else {
                cancelAuto();return
            }
            browser.callAsyncJavaScript("return window.psCheckTitle?.(token)===true",arguments:["token":token],in:nil,in:titleWorld){ [weak self] result in
                guard let self=self else{return}
                guard case .success(let match)=result,match as? Bool==true,self.titleClick==token,
                      self.currentState=="on",self.currentWork.isEmpty,self.panelWidth.constant>0,
                      self.window.isVisible else {self.cancelAuto();return}
                self.titleClick=nil
                self.runRequest(body,action)
            }
            return
        }
        runRequest(body,action)
    }
    func cancelAuto(){
        inFlight=false
        side.evaluateJavaScript("response('add',{error:'Title changed. No download started. Select the title again.'})")
    }
    func runRequest(_ body:Payload,_ action:String) {
        if action=="search" {tracking=false}
        worker.async {
            let reply=self.request(body)
            DispatchQueue.main.async {
                self.inFlight=false
                let result:Payload = self.currentWork.isEmpty && self.currentState=="on" ? reply : ["error":"Press Start to use Downloads."]
                if action=="add" {self.tracking=result["notice"] != nil}
                if action=="queue",let status=(result["progress"] as? Payload)?["status"] as? String {
                    self.tracking = !["Imported","Not added"].contains(status)
                }
                guard let encoded=try? JSONSerialization.data(withJSONObject:result) else{return}
                self.side.evaluateJavaScript("response('\(action)',\(String(decoding:encoded,as:UTF8.self)))")
            }
        }
    }

    // The API credentials travel on a private stdin pipe. No HTTP listener or page token.
    func request(_ body:Payload)->Payload {
        guard check() else {return ["error":"Start media apps in Beer Volcano and wait for Running."]}
        do {
            var keys=[String:String]()
            for (kind,app) in [("movie","radarr"),("show","sonarr")] {
                let file=settings.appendingPathComponent("config/\(app)/config.xml")
                let xml=try String(contentsOf:file,encoding:.utf8)
                guard let range=xml.range(of:"<ApiKey>[A-Za-z0-9-]+</ApiKey>",options:.regularExpression) else {throw CocoaError(.fileReadCorruptFile)}
                keys[kind]=String(xml[range].dropFirst(8).dropLast(9))
            }
            let source=try String(contentsOf:Bundle.main.url(forResource:"requests_bridge",withExtension:"py")!,encoding:.utf8)
            let p=Process(),input=Pipe(),output=Pipe()
            p.executableURL=URL(fileURLWithPath:"/Applications/Docker.app/Contents/Resources/bin/docker")
            let home=FileManager.default.homeDirectoryForCurrentUser.path
            p.environment=["HOME":home,"DOCKER_HOST":"unix://"+home+"/.docker/run/docker.sock","PATH":"/usr/local/bin:/usr/bin:/bin"]
            p.arguments=["exec","-i","--user","\(getuid()):\(getgid())",project+"-bazarr-1","/lsiopy/bin/python3","-c",source]
            p.standardInput=input;p.standardOutput=output;p.standardError=FileHandle.nullDevice
            let payload=try JSONSerialization.data(withJSONObject:["keys":keys,"message":body])
            try p.run()
            let timeout=DispatchWorkItem{if p.isRunning {p.terminate()}}
            DispatchQueue.global().asyncAfter(deadline:.now()+65,execute:timeout)
            defer {timeout.cancel()}
            try input.fileHandleForWriting.write(contentsOf:payload)
            try input.fileHandleForWriting.close()
            let data=output.fileHandleForReading.readDataToEndOfFile()
            p.waitUntilExit()
            guard p.terminationStatus==0,var result=try JSONSerialization.jsonObject(with:data) as? Payload else {throw CocoaError(.fileReadCorruptFile)}
            result["protected"]=true
            return result
        } catch {return ["error":"Could not check the media apps. Try Refresh."]}
    }
    func testPanel(){
        let script="""
        (() => {
          sessionState('blocked','');
          if($('#session').dataset.action!=='setup'||$('#retry').offsetHeight<44||!$('#next').textContent.includes('uploads'))return 'blocked recovery';
          $('#session').click();$('#retry').click();
          sessionState('blocked','Starting…');
          if(!$('#session').disabled||!$('#retry').hidden)return 'busy retry';
          sessionState('off','');
          if(!$('#retry').hidden||!$('#next').textContent.includes('uploads'))return 'resume warning';
          if(!document.querySelector('#refresh').disabled||!document.querySelector('#search').disabled)return 'inactive controls';
          find('Stopped title',2020,'fake',false);
          if(!document.querySelector('#alerts').textContent.includes('Start'))return 'offline click';
          deferredTitle=null;
          document.querySelector('#session').click();
          sessionState('on','');
          document.querySelector('#session').click();
          find('Sample',1990);
          response('search',{protected:true,results:[{title:'Sample',kind:'movie',id:123,year:1990},{title:'Sample',kind:'show',id:222,year:1990}]});
          if(document.querySelector('select').value!=='firstSeason')return 'scope';
          if(Array.from(document.querySelectorAll('button:not(#retry),select,input')).some(b=>b.offsetHeight<44))return Array.from(document.querySelectorAll('button:not(#retry),select,input')).map(b=>b.offsetHeight).join();
          document.querySelector('#results button').click();
          response('add',{protected:true,notice:'Searching'});
          response('queue',{protected:true,count:1,rows:[{title:'Sample',status:'Downloading',percent:43}]});
          if(document.querySelector('progress').value!==43||document.body.scrollWidth>346)return 'width '+document.body.scrollWidth;
          response('queue',{error:'Offline'});
          sessionState('on','');
          if(!document.querySelector('#search').disabled||document.querySelector('#refresh').disabled)return 'failed verification controls';
          if(document.querySelector('progress') || document.querySelector('#queue').innerText!=='Offline')return 'offline';
          find('Demo',1990,'test-selection',false);
          response('search',{protected:true,direct:{title:'Demo',year:1990,id:99,kind:'movie'},results:[]});
          response('add',{protected:true,notice:'Searching'});
          response('queue',{protected:true,rows:[],count:0,progress:{status:'Downloading',percent:64}});
          if(document.querySelector('#focus progress')?.value!==64)return 'pinned progress';
          response('queue',{protected:true,rows:[],count:0,progress:{status:'Imported'}});
          return !document.querySelector('#alerts').textContent && document.querySelector('#focus').textContent.includes('Imported') && !document.querySelector('#focus progress');
        })()
        """
        side.evaluateJavaScript(script){value,err in
            DispatchQueue.main.asyncAfter(deadline:.now()+0.3){
                guard value as? Bool==true,self.testMessages==["setup","start","start","stop","search","add","queue","search","add","queue"] else {print("FAIL request panel",value ?? "nil",self.testMessages,err?.localizedDescription ?? "");exit(4)}
                print("PASS Download, TV selection, pinned progress, import and offline reset");exit(0)
            }
        }
    }
}
