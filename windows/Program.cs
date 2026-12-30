using System.Diagnostics;
using System.IO.Pipes;
using System.Security.Principal;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.Win32;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
using Timer = System.Windows.Forms.Timer;

namespace BeerVolcano;

internal sealed class Desktop : Form
{
    static readonly Dictionary<string,string> Actions = new()
    {
        ["plex"]="Open Plex",
        ["languages"]="Languages", ["library"]="Open library folder", ["folders"]="Download and library folders",
        ["start"]="Start media apps", ["stop"]="Stop media apps", ["status"]="Refresh",
        ["movies"]="Add a movie", ["shows"]="Add a show", ["queue"]="Transfer queue",
        ["subs"]="Subtitles", ["search"]="Search sources", ["setup"]="Connection settings",
        ["seeding"]="Seeding", ["help"]="Guide", ["settings"]="Settings"
    };
    static readonly Dictionary<string,string> Tools = new()
    {
        ["movies"]="27878/add/new", ["shows"]="28989/add/new", ["queue"]="29091/transmission/web/",
        ["subs"]="26767/", ["search"]="29696/"
    };

    [STAThread]
    static int Main(string[] args)
    {
        ApplicationConfiguration.Initialize();
        var id = WindowsIdentity.GetCurrent().User!.Value.Replace("-","");
        var project = "beervolcano"+id.ToLowerInvariant();
        string Folder(Environment.SpecialFolder name)
        {
            var path=Environment.GetFolderPath(name,Environment.SpecialFolderOption.DoNotVerify);
            if (!Path.IsPathFullyQualified(path)) throw new IOException("Choose a local user folder.");
            return Path.Combine(path,"Beer Volcano");
        }
        var root = Path.Combine(Folder(Environment.SpecialFolder.LocalApplicationData),"Data");
        var media = Folder(Environment.SpecialFolder.MyVideos);
        var test = args is ["--check-ui"];
        if (test) root = Directory.CreateTempSubdirectory("volcano").FullName;
        var session = new Session(root,media,project);
        if (args is ["--action","actions"]) { Console.WriteLine(JsonSerializer.Serialize(Actions)); return 0; }
        if (args is ["--action","status"])
        {
            // Read only. The running tray checks the network and owns all changes.
            var state = session.At("status.json");
            if (!File.Exists(state)) return 2;
            var snapshot = JsonNode.Parse(File.ReadAllText(state))!;
            if (DateTime.UtcNow-File.GetLastWriteTimeUtc(state)>TimeSpan.FromSeconds(90) ||
                !Process.GetProcessesByName("BeerVolcano").Any(p=>p.Id==(int)snapshot["pid"]!)) return 2;
            Console.WriteLine(snapshot.ToJsonString());
            return 0;
        }
        var action=args is ["--action",var verb] ? verb : "plex";
        if (!Actions.ContainsKey(action)) return 2;
        using var mutex=new Mutex(true,@"Local\"+project+(test?"test":""),out bool first);
        if (!first)
        {
            if (test) return 2;
            using var client=new NamedPipeClientStream(".",project,PipeDirection.Out,PipeOptions.CurrentUserOnly);
            client.Connect(4000);
            using var writer=new StreamWriter(client);
            writer.WriteLine(action);
            return 0;
        }
        Application.Run(new Desktop(session,test,action,project));
        return Environment.ExitCode;
    }

    readonly Session session;
    readonly bool test;
    readonly NotifyIcon tray = new();
    readonly Form settings = new() {Text="Beer Volcano settings", StartPosition=FormStartPosition.CenterScreen,
        ClientSize=new Size(564,640), MinimumSize=new Size(564,610)};
    readonly TabControl settingsTabs = new(){Dock=DockStyle.Fill,Font=new Font("Segoe UI",11),
        SizeMode=TabSizeMode.Fixed,ItemSize=new Size(100,44)};
    readonly TabPage overview = new("Overview"), connectionTab = new("Connection"), foldersTab = new("Folders"),
                     languagesTab = new("Languages"), seedingTab = new("Seeding");
    readonly Label connectionState = new(), seedingState = new(), seedFeedback = new();
    readonly Button configureButton = new(){Text="Change connection…"}, seedButton = new();
    FoldersDialog? folderEditor;
    Dialogs? languageEditor;
    readonly WebView2 menu = new(){Dock=DockStyle.Fill}, side = new(){Dock=DockStyle.Right,Width=370},
                      plex = new(){Dock=DockStyle.Fill};
    readonly Timer guard = new(){Interval=30000}, activity = new(){Interval=6000};
    readonly SemaphoreSlim operations = new(1);
    const string RegularPlex = "http://127.0.0.1:32400/web/";
    readonly Label currentTitle = new(){AutoSize=true,MaximumSize=new Size(520,46),Margin=new Padding(8,14,0,0),Font=new Font("Segoe UI",10.5f)};
    readonly FlowLayoutPanel toolbar = new(){Dock=DockStyle.Top,AutoSize=true,MinimumSize=new Size(0,54)};
    bool playerFull, windowFull;
    (FormBorderStyle Border,FormWindowState State,bool Side)? beforeFull;
    Status status = new("busy","Checking Docker Desktop…");
    string busy="", languageDetail="";
    Preferences? synced;
    bool closing, quitting, tools, dialog, loaded;
    readonly HashSet<string> received = [];
    readonly List<JsonObject> testAdds = [];
    static string Json(object value) => JsonSerializer.Serialize(value);
    static void Open(string path) => Process.Start(new ProcessStartInfo(path){UseShellExecute=true});

    Desktop(Session session,bool test,string action,string project)
    {
        this.session=session;
        this.test=test;
        Text="Beer Volcano";
        WindowState=FormWindowState.Maximized;
        MinimumSize=new Size(850,550);
        Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        settings.Icon=Icon;
        foreach (var (title,verb,glyph) in new[]{("Back","back",'\uE72B'),("Forward","forward",'\uE72A'),
                                                  ("Reload","reload",'\uE72C'),("Downloads","downloads",'\uE896'),
                                                  ("Settings","settings",'\uE713'),("Full screen","fullscreen",'\uE740')})
        {
            var button=new Button{Text=title,Height=46,Width=96,AutoSize=true,Font=new Font("Segoe UI",10.5f),
                Image=Glyphs.Draw(glyph,SystemColors.ControlText),
                TextImageRelation=TextImageRelation.ImageBeforeText};

            button.Click+=(_,_)=>Dispatch(verb);
            toolbar.Controls.Add(button);
        }
        toolbar.Controls.Add(currentTitle);
        plex.KeyDown+=(_,e)=>e.Handled=Shortcut(e.KeyCode);
        side.KeyDown+=(_,e)=>e.Handled=Shortcut(e.KeyCode);
        Controls.AddRange([plex,side,toolbar]);
        Resize+=(_,_)=>PositionPicker();
        overview.Controls.Add(menu);
        settingsTabs.TabPages.AddRange([overview,connectionTab,foldersTab,languagesTab,seedingTab]);
        settings.Controls.Add(settingsTabs);
        SettingsPage(connectionTab,connectionState,configureButton,
            "Stop the media apps to change the connection. This keeps every download service on the same network. Saving keeps transfers off.");
        SettingsPage(seedingTab,seedingState,seedButton,
            "Active downloads can still upload. Stop the media apps to change how completed downloads upload. Saving keeps transfers off.");
        seedFeedback.SetBounds(24,188,470,64);
        seedingTab.Controls.Add(seedFeedback);
        configureButton.Click+=async (_,_)=>await Setup();
        seedButton.Click+=async (_,_)=>await ChooseSeeding();
        settingsTabs.SelectedIndexChanged+=(_,_)=>LoadSettingsTab();
        FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;playerFull=windowFull=false;Present();Hide();}};
        settings.VisibleChanged+=(_,_)=>{
            if(settings.Visible)return;
            folderEditor?.Dispose();
            folderEditor=null;
            languageEditor?.Dispose();
            languageEditor=null;
        };
        settings.FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;if(folderEditor?.IsSaving!=true) settings.Hide();}};
        FormClosed+=(_,_)=>{SystemEvents.UserPreferenceChanged-=ThemeChanged;tray.Dispose();};
        Shown+=async (_,_)=>{
            try
            {
                Directory.CreateDirectory(session.At(""));
                var env=await CoreWebView2Environment.CreateAsync(null,session.At("Controls"));
                settings.Show();
                await Local(menu,"panel",env);
                await Local(side,"Requests",env);
                loaded=true;
                side.VisibleChanged+=(_,_)=>{
                    if(!quitting && !side.Visible) _=Script(side,"dismiss();keepFiles();closeEpisodes()");
                };
                if(test) { await CheckUI(); return; }
                side.Visible=false;
                ShowTrayIcon();
                SystemEvents.UserPreferenceChanged+=ThemeChanged;
                tray.Text=Text;
                tray.Click+=(_,_)=>Dispatch("overview");
                tray.Visible=true;
                guard.Tick+=(_,_)=>Dispatch("guard");
                activity.Tick+=async (_,_)=>{if(Visible && side.Visible && status.State=="on") await Script(side,"activity()");};
                guard.Start();
                activity.Start();
                _=Listen(project);
                await Refresh(true);
                await PreparePlex();
                titles.Tick+=async (_,_)=>await Follow();
                titles.Start();
                plex.Source=new Uri(RegularPlex);
                Dispatch(!session.Ready && action=="plex" ? "setup":action);
            }
            catch (Exception error)
            {
                if (test) Console.Error.WriteLine(error.GetType().Name+" "+(error is InvalidDataException ? error.Message : "")+" "+error.StackTrace);
                else MessageBox.Show("Check WebView2, Docker Desktop and the app files. If transfers are running, check Docker Desktop now.","Beer Volcano");
                Environment.ExitCode=1;
                Quit();
            }
        };
    }

    readonly Timer titles = new(){Interval=1000};
    readonly string titleReader=File.ReadAllText(Path.Combine(AppContext.BaseDirectory,"ui","resources","PlexTitle.js"));
    bool reading;
    static bool IsPlex(Uri? page)=>page!=null && page.AbsoluteUri.StartsWith(RegularPlex,StringComparison.Ordinal);
    static string SearchLink(string title)=>RegularPlex+"index.html#!/search?query="+Uri.EscapeDataString(title);
    // The picker is the same trusted local WebView2 control as Downloads.
    // Its floating placement lasts only until dismissal or navigation.
    bool picking;
    int dockWidth;
    void PositionPicker()
    {
        if(!picking)return;
        var height=Math.Min(LogicalToDeviceUnits(560),ClientSize.Height-toolbar.Height-32);
        var width=Math.Min(LogicalToDeviceUnits(420),ClientSize.Width-32);
        if(width>0 && height>0)side.SetBounds((ClientSize.Width-width)/2,
            toolbar.Height+(ClientSize.Height-toolbar.Height-height)/2,width,height);
    }
    async Task ShowPicker(JsonObject item)
    {
        if(!picking)
        {
            dockWidth=side.Width;
            picking=true;
            side.Dock=DockStyle.None;
            side.BringToFront();
            PositionPicker();
            side.Visible=true;
        }
        await Script(side,"picker("+item.ToJsonString()+")");
        side.Focus();
    }
    void Downloads(bool show)
    {
        if(picking)
        {
            picking=false;
            _=Script(side,"picker(null)");
            side.Width=dockWidth;
            side.Dock=DockStyle.Right;
            plex.BringToFront();
        }
        side.Visible=show;
    }
    async Task ClearTitle()
    {
        currentTitle.Text="";
        if(picking) Downloads(false);
        else await Script(side,"if(following)followTitle(null)");
    }
    async Task Follow()
    {
        if(reading || !loaded || !Visible || WindowState==FormWindowState.Minimized || playerFull)return;
        var page=plex.Source;
        reading=true;
        try
        {
            var title=IsPlex(page) ? await Script(plex,titleReader) : "null";
            if(page!=plex.Source || !Visible || playerFull)return;
            var item=title.Length<=2048 ? JsonNode.Parse(title) as JsonObject : null;
            if(item==null) {await ClearTitle();return;}
            var open=(bool?)item["openPicker"]==true;
            item.Remove("openPicker");
            if(open || side.Visible) currentTitle.Text="";
            if(open) await ShowPicker(item);
            else if(picking) await Script(side,"checkPicker("+item.ToJsonString()+")");
            else if(!side.Visible)
            {
                var summary=await Script(side,"titleSummary("+item.ToJsonString()+")");
                if(page==plex.Source && !side.Visible)currentTitle.Text=JsonSerializer.Deserialize<string>(summary)??"";
            }
            else await Script(side,"if(following)followTitle("+item.ToJsonString()+")");
        }
        catch(Exception) {await ClearTitle();}
        finally {reading=false;}
    }
    async Task Watch(JsonObject request)
    {
        try
        {
            if(status.State!="on" || busy!="" || !Visible || !side.Visible ||
               (string?)request["title"] is not {Length:>0 and <=280} title)throw new InvalidOperationException();
            var link=SearchLink(title);
            await Script(side,"plexState('')");
            plex.Source=new Uri(link);
            plex.Focus();
        }
        catch {await Script(side,"plexState('Couldn’t open Plex. Start Plex Media Server and try again.',true)");}
    }

    void ShowTrayIcon()
    {
        var old=tray.Icon;
        tray.Icon=Glyphs.Tray(Glyphs.LightTaskbar);
        old?.Dispose();
    }
    void ThemeChanged(object sender,UserPreferenceChangedEventArgs e)
    {
        if(e.Category==UserPreferenceCategory.General && !quitting && IsHandleCreated) BeginInvoke(ShowTrayIcon);
    }

    async Task PreparePlex()
    {
        await plex.EnsureCoreWebView2Async(await CoreWebView2Environment.CreateAsync(null,session.At("Plex")));
        // Plex has its own profile and no native message handler.
        plex.CoreWebView2.Settings.IsWebMessageEnabled=false;
        if(!test)
        {
            // The latest navigation owns the loading message in this window.
            ulong navigation=0;
            plex.CoreWebView2.NavigationStarting+=(sender,e)=>{
                navigation=e.NavigationId;
                if(picking)Downloads(false);
                _=Script(side,"plexState('Opening Plex…')");
            };
            plex.CoreWebView2.NavigationCompleted+=(sender,e)=>{
                if(e.NavigationId!=navigation)return;
                _=Script(side,e.IsSuccess || e.WebErrorStatus==CoreWebView2WebErrorStatus.OperationCanceled
                    ? "plexState('')" : "plexState('Start Plex Media Server and retry.',true)");
            };
        }
        plex.CoreWebView2.Settings.AreHostObjectsAllowed=false;
        plex.CoreWebView2.ContainsFullScreenElementChanged+=(_,_)=>{
            playerFull=plex.CoreWebView2.ContainsFullScreenElement;
            Present();
        };
    }

    // The Plex player asks through WebView2. F11 and the button cover a player that does not.
    void Present()
    {
        var full=playerFull || windowFull;
        if(full==(beforeFull!=null)) return;
        if(picking)Downloads(false);
        if(full)
        {
            beforeFull=(FormBorderStyle,WindowState,side.Visible);
            toolbar.Visible=side.Visible=false;
            // Leave maximized first, so the borderless window also covers the taskbar.
            WindowState=FormWindowState.Normal;
            FormBorderStyle=FormBorderStyle.None;
            WindowState=FormWindowState.Maximized;
        }
        else if(beforeFull is {} before)
        {
            beforeFull=null;
            WindowState=FormWindowState.Normal;
            FormBorderStyle=before.Border;
            WindowState=before.State;
            toolbar.Visible=true;
            side.Visible=before.Side;
        }
    }
    bool Shortcut(Keys key)
    {
        // WebView2 itself leaves the player's full screen on Escape.
        if(playerFull || !(key==Keys.F11 || (key==Keys.Escape && windowFull))) return false;
        windowFull=!windowFull;
        Present();
        return true;
    }
    protected override bool ProcessCmdKey(ref Message message,Keys key)=>Shortcut(key) || base.ProcessCmdKey(ref message,key);
    async Task Listen(string project)
    {
        while(!quitting)
        {
            using var pipe=new NamedPipeServerStream(project,PipeDirection.In,1,PipeTransmissionMode.Byte,
                PipeOptions.Asynchronous|PipeOptions.CurrentUserOnly);
            await pipe.WaitForConnectionAsync();
            using var reader=new StreamReader(pipe);
            var action=await reader.ReadLineAsync();
            if(action!=null && Actions.ContainsKey(action)) Dispatch(action);
        }
    }

    async Task Local(WebView2 view,string page,CoreWebView2Environment env)
    {
        await view.EnsureCoreWebView2Async(env);
        var web=view.CoreWebView2;
        const string host="controls.beer-volcano.invalid";
        var url="https://"+host+"/resources/"+page+".html";
        web.SetVirtualHostNameToFolderMapping(host,Path.Combine(AppContext.BaseDirectory,"ui"),CoreWebView2HostResourceAccessKind.Deny);
        web.Settings.AreDevToolsEnabled=false;
        web.Settings.AreDefaultContextMenusEnabled=false;
        web.Settings.AreHostObjectsAllowed=false;
        web.NewWindowRequested+=(_,e)=>e.Handled=true;
        web.NavigationStarting+=(_,e)=>e.Cancel=e.Uri!=url;
        web.FrameNavigationStarting+=(_,e)=>e.Cancel=true;
        web.WebMessageReceived+=(_,e)=>{
            if(!loaded || e.Source!=url || web.Source!=url || e.WebMessageAsJson.Length>65536) return;
            var data=JsonNode.Parse(e.WebMessageAsJson);
            if(test)
            {
                if(view==side && data is JsonObject obj && (string?)obj["action"] is {} verb)
                {
                    received.Add(verb);
                    if(verb=="add") testAdds.Add(obj);
                }
                return;
            }
            // Return to the WebView2 message pump before opening a modal settings dialog.
            if (view==menu && data is JsonValue value && value.TryGetValue<string>(out var action)) BeginInvoke(()=>Dispatch(action));
            if (view==side && data is JsonObject request) BeginInvoke(()=>HandleRequest(request));
        };
        var ready=new TaskCompletionSource<bool>();
        web.NavigationCompleted+=(_,e)=>ready.TrySetResult(e.IsSuccess);
        web.Navigate(url);
        if(!await ready.Task.WaitAsync(TimeSpan.FromSeconds(30))) throw new IOException();
    }

    static async Task<string> Script(WebView2 view,string script)
    {
        try { return await view.ExecuteScriptAsync(script); }
        catch (InvalidOperationException) {return "null";}
    }
    string Mode {get {try{return session.Mode;} catch{return "unknown";}}}
    string LanguageName(string code)=>Dialogs.Languages[code];
    Preferences? ValidChoices()
    {
        try
        {
            var saved=session.Choices;
            return Dialogs.Languages.ContainsKey(saved.Audio) && Dialogs.Languages.ContainsKey(saved.Subtitles) ? saved : null;
        }
        catch {return null;}
    }
    async Task Render()
    {
        UpdateSettings();
        var state=status.State;
        var choices=ValidChoices() ?? new();
        var connection=status.Connection(Mode);
        var seeding=session.SeedingState;
        var data=new {state,message=status.Message,connection,actions=Actions,platform="windows",busy,tools,seeding};
        await Script(menu,"render("+Json(data)+")");
        await Script(side,$"sessionState({Json(state)},{Json(busy)},{Json(connection)});window.showSeeding?.({JsonSerializer.Serialize(seeding)});showLanguages({Json(LanguageName(choices.Audio))},{Json(LanguageName(choices.Subtitles))},{Json(languageDetail)})");
        if(test) return;
        var snapshot=new {state,connection,audio=choices.Audio,subtitles=choices.Subtitles,seeding=seeding==null?"unknown":seeding==true?"on":"off",pid=Environment.ProcessId};
        session.Snapshot(Json(snapshot));
    }

    async Task Refresh(bool probe)
    {
        await operations.WaitAsync();
        try { status=await Task.Run(()=>session.Check(probe)); }
        finally { operations.Release(); }
        await ShowStatus();
    }
    async Task ShowStatus()
    {
        if (status.State!="on")
        {
            synced=null;
            languageDetail="Saved choices apply when the media apps start.";
            if(status.State is "blocked" or "partial") ShowSettings();
        }
        await Render();
        if (ValidChoices() is not {} choices)
        {
            languageDetail="Check both languages and save again.";
            await Render();
            return;
        }
        if (status.State=="on" && synced!=choices)
        {
            languageDetail="Applying subtitle preferences…";
            await Render();
            try
            {
                await operations.WaitAsync();
                try {await Task.Run(()=>session.Sync(choices));}
                finally {operations.Release();}
                synced=choices;
                languageDetail="Subtitle preferences applied.";
            }
            catch {languageDetail="Saved locally. Check Bazarr, then save again to retry.";}
            await Render();
        }
    }

    bool SettingsStopped=>status.State is "setup" or "off" or "blocked";
    static void SettingsPage(TabPage tab,Label state,Button button,string explanation)
    {
        state.Font=new Font(tab.Font.FontFamily,14,FontStyle.Bold);
        state.SetBounds(24,22,480,52);
        var note=new Label{Text=explanation};
        note.SetBounds(24,78,470,56);
        button.SetBounds(24,138,220,44);
        tab.Controls.AddRange([state,note,button]);
    }
    void UpdateSettings()
    {
        var mode=status.Connection(Mode);
        var connection=mode==Session.Nord ? "Built-in VPN":mode==Session.Own ? "VPN outside Beer Volcano":"Connection";
        var protection=busy!="" ? "Checking…":status.State switch
        {
            "on"=>mode==Session.Nord ? "Download apps protected":mode==Session.Own ? "Download VPN not checked":"Download VPN unverified",
            "setup"=>"Choose a connection",
            "off"=>"Downloads stopped",
            "blocked"=>"Downloads blocked",
            _=>"Download VPN unverified"
        };
        connectionState.Text=connection+" · "+protection;
        configureButton.Enabled=busy=="" && SettingsStopped;
        var enabled=session.SeedingState;
        seedingState.Text=enabled==null?"Seeding status unknown":enabled==true ? "Seeding after completion is on":"Seeding after completion is off";
        seedButton.Text=enabled==true ? "Disable seeding…":"Enable seeding…";
        seedButton.Enabled=enabled!=null && busy=="" && session.Ready && (status.State is "off" or "blocked");
        folderEditor?.SetEditable(busy=="" && SettingsStopped);
    }
    static void Embed(TabPage tab,Form form)
    {
        form.TopLevel=false;
        form.FormBorderStyle=FormBorderStyle.None;
        form.Dock=DockStyle.Fill;
        tab.Controls.Add(form);
        form.Show();
    }
    void LoadSettingsTab()
    {
        if(settingsTabs.SelectedTab==foldersTab && folderEditor==null)
        {
            folderEditor=new FoldersDialog(session.DownloadFolder,session.Media,busy=="" && SettingsStopped,
                async (downloads,library)=>{
                    await operations.WaitAsync();
                    try {await Task.Run(()=>session.SaveFolders(downloads,library));}
                    finally {operations.Release();}
                },()=>settings.Hide());
            Embed(foldersTab,folderEditor);
        }
        if(settingsTabs.SelectedTab==languagesTab && languageEditor==null)
        {
            languageEditor=new Dialogs(false,Mode,ValidChoices() ?? new(),choices=>{
                try
                {
                    session.Choose(choices);
                    synced=null;
                    Dispatch("status");
                }
                catch {MessageBox.Show(settings,"Could not save. Check folder access and retry.","Beer Volcano");}
            },()=>settings.Hide());
            Embed(languagesTab,languageEditor);
        }
    }
    void ShowSettings(TabPage? tab=null)
    {
        if(tab!=null) settingsTabs.SelectedTab=tab;
        if(!settings.Visible) settings.Show();
        LoadSettingsTab();
        UpdateSettings();
        settings.Activate();
    }
    void Quit()
    {
        quitting=true;
        guard.Stop(); activity.Stop(); titles.Stop();
        settings.Close();
        Close();
    }

    async void Dispatch(string action)
    {
        if(!loaded || closing || quitting || test) return;
        try
        {
            switch(action)
            {
                case "back": if(plex.CanGoBack) plex.GoBack(); return;
                case "forward": if(plex.CanGoForward) plex.GoForward(); return;
                case "reload": plex.CoreWebView2?.Reload(); return;
                case "downloads": Downloads(picking || !side.Visible); return;
                case "fullscreen": Shortcut(Keys.F11); return;
                case "settings": tools=false; ShowSettings(connectionTab); await Render(); return;
                case "overview": tools=false; ShowSettings(overview); await Render(); return;
                case "plex": settings.Hide(); Show(); WindowState=FormWindowState.Maximized; Activate(); return;
                case "folders": ShowSettings(foldersTab); return;
                case "tools": tools=!tools; await Render(); return;
                case "library": if(Directory.Exists(session.Media)) Open(session.Media); return;
                case "help": Open(Path.Combine(AppContext.BaseDirectory,"ui","resources","Guide.html")); return;
                case "languages": ShowSettings(languagesTab); return;
                case "seeding": ShowSettings(seedingTab); return;
                case "guard":
                case "status": if(busy=="") await Refresh(true); return;
                case "setup": ShowSettings(connectionTab); return;
                case "quit":
                    if(busy!="" || dialog) return;
                    closing=true;
                    try
                    {
                        await Refresh(false);
                        if(status.State is "setup" or "off" or "blocked") Quit();
                        else MessageBox.Show(settings,"Confirm the media apps are stopped before quitting.");
                    }
                    finally {closing=false;}
                    return;
            }
            if(Tools.TryGetValue(action,out var url))
            {
                await Refresh(false);
                if(status.State=="on") Open("http://127.0.0.1:"+url);
                return;
            }
            if(action is not ("start" or "stop") || busy!="") return;
            busy=action=="start"?"Starting…":"Stopping…";
            Exception? failure=null;
            try
            {
                try { await Render(); } catch { /* Stop must work if the view or disk is unavailable. */ }
                await operations.WaitAsync();
                try
                {
                    if(action=="start") await Task.Run(session.Start);
                    else status=await Task.Run(session.StopAndReport);
                }
                finally {operations.Release();}
            }
            catch(Exception e) {failure=e;}
            finally {busy="";}
            if(action=="stop" && failure==null) await ShowStatus();
            else await Refresh(true);
            if (failure!=null && Retry(this,action=="start"?"Could not start. Check Docker Desktop and connection settings.":"Stop failed. Check Docker Desktop now."))
                Dispatch(action);
        }
        catch { MessageBox.Show("Check Beer Volcano settings and Docker Desktop.","Beer Volcano"); }
    }

    static bool Retry(IWin32Window owner,string text)=>
        MessageBox.Show(owner,text,"Beer Volcano",MessageBoxButtons.RetryCancel,MessageBoxIcon.Warning)==DialogResult.Retry;

    async Task ChooseSeeding()
    {
        if(dialog || busy!="") return;
        if(!session.Ready || status.State is not ("off" or "blocked")) return;
        seedFeedback.Text="";
        dialog=true;
        try
        {
            var enable=!session.Seeding;
            var question=enable
                ? "Seed after downloads finish? Completed files can keep uploading without a ratio limit. Only share files you have permission to distribute."
                : "Stop seeding after downloads finish? Active downloads can still upload. This applies the next time you start the media apps.";
            if(MessageBox.Show(settings,question,"Seeding",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
            busy="Saving…";
            await Render();
            await operations.WaitAsync();
            try { await Task.Run(()=>session.SaveSeeding(enable)); }
            finally { operations.Release(); }
            seedFeedback.Text="Saved. Applies when the media apps next start.";
        }
        catch {seedFeedback.Text="Could not save. Check that the media apps are stopped and try again.";}
        finally { dialog=false; busy=""; await Render(); }
    }

    async Task Setup()
    {
        if(dialog || busy!="" || !SettingsStopped) return;
        var askLanguages=!session.Ready || ValidChoices()==null;
        dialog=true;
        try
        {
            ShowSettings();
            using var form=new Dialogs(true,Mode,ValidChoices() ?? new());
            // The form keeps its values, so a retry does not ask again.
            while(true)
            {
                if(form.ShowDialog(settings)!=DialogResult.OK) return;
                var (mode,user,password)=form.Connection;
                Exception? failure=null;
                busy="Saving…";
                await operations.WaitAsync();
                try
                {
                    await Render();
                    await Task.Run(()=>session.Configure(mode,user,password,true));
                }
                catch(Exception error) {failure=error;}
                finally
                {
                    operations.Release();
                    busy="";
                    await Render();
                }
                if(failure==null) break;
                if(!Retry(settings,"Could not save. Start Docker Desktop in Linux mode and stop any running media apps.")) return;
            }
        }
        finally {dialog=false;}
        await Refresh(false);
        if(askLanguages) ShowSettings(languagesTab);
    }
    async void HandleRequest(JsonObject request)
    {
        var action=(string?)request["action"];
        if(action=="close" || action=="downloads"){Downloads(action=="downloads");return;}
        if(action=="reload"){plex.Source=new Uri(RegularPlex);plex.Reload();return;}
        if(action=="watch"){await Watch(request);return;}
        if(action is "start" or "stop" or "setup" or "languages" or "settings"){Dispatch(action);return;}
        if(action is not ("queue" or "local" or "library" or "episodes" or "search" or "add" or "transfer")) return;
        JsonObject result;
        await operations.WaitAsync();
        try
        {
            if (status.State!="on" || busy!="" || ((action is "add" or "transfer") && (!side.Visible || !Visible || WindowState==FormWindowState.Minimized)))
                throw new InvalidOperationException();
            var audio=LanguageName(session.Choices.Audio);
            result=await Task.Run(()=>session.Request(request,audio));
        }
        catch {result=new JsonObject {["error"]="Check the connection and refresh Downloads."};}
        finally {operations.Release();}
        await Script(side,$"response({Json(action)},{result.ToJsonString()})");
        if (!result.ContainsKey("protected")) Dispatch("status");
    }

    async Task CheckFullScreen()
    {
        await PreparePlex();
        var page=plex.CoreWebView2;
        var ready=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        page.NavigationCompleted+=(_,e)=>ready.TrySetResult(e.IsSuccess);
        page.NavigateToString("<!doctype html><title>Offline full screen test</title><main>Sample</main>");
        if(!await ready.Task.WaitAsync(TimeSpan.FromSeconds(10))) throw new InvalidDataException("Offline player");
        async Task Player(bool enter)
        {
            var changed=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
            void Observe(object? sender,object e)=>changed.TrySetResult(page.ContainsFullScreenElement);
            page.ContainsFullScreenElementChanged+=Observe;
            try
            {
                // Simulate a click in this disposable offline page only.
                var expression=enter ? "document.documentElement.requestFullscreen()" : "document.exitFullscreen()";
                await page.CallDevToolsProtocolMethodAsync("Runtime.evaluate",Json(new {expression,userGesture=true}));
                if(await changed.Task.WaitAsync(TimeSpan.FromSeconds(6))!=enter || playerFull!=enter)
                    throw new InvalidDataException("Player event");
            }
            finally {page.ContainsFullScreenElementChanged-=Observe;}
        }
        foreach(var open in new[]{true,false})
        {
            side.Visible=open;
            var (border,state)=(FormBorderStyle,WindowState);
            foreach(var player in new[]{true,false})
            {
                if(player) await Player(true);
                else if(!Shortcut(Keys.F11)) throw new InvalidDataException("F11");
                if(FormBorderStyle!=FormBorderStyle.None || side.Visible || toolbar.Visible) throw new InvalidDataException("Full screen");
                if(!player) await ShowPicker(new JsonObject { ["title"]="Demo" });
                if(player) await Player(false);
                else if(!Shortcut(Keys.Escape)) throw new InvalidDataException("Escape");
                if(picking || side.Dock!=DockStyle.Right || FormBorderStyle!=border || WindowState!=state || side.Visible!=open || !toolbar.Visible)
                    throw new InvalidDataException("Full screen exit");
            }
        }
        side.Visible=true;
        Console.WriteLine("PASS WebView2 player full screen entered and exited");
    }
    async Task CheckTitles(string dir)
    {
        if(SearchLink("A & B#")!=RegularPlex+"index.html#!/search?query=A%20%26%20B%23" ||
            IsPlex(new Uri("https://example.invalid/web/")))
            throw new InvalidDataException("Playback link");
        await Script(plex,"""
            document.body.innerHTML='<main><div data-testid="preplay-mainTitle"><a data-testid="metadataTitleLink">Field Notes</a></div><div data-testid="preplay-secondTitle">Season 2 · Episode 3</div></main>'
            """);
        var item=JsonNode.Parse(await Script(plex,titleReader));
        if((string?)item?["title"]!="Field Notes" || (int?)item?["season"]!=2 || (int?)item?["episode"]!=3)
            throw new InvalidDataException("TV title");
        await Script(plex,"document.getElementById('bv-title-download').click()");
        if(JsonNode.Parse(await Script(plex,titleReader))?["openPicker"]!=null)
            throw new InvalidDataException("Synthetic title click");
        // Send a real pointer click only to the disposable offline WebView2.
        var point=JsonNode.Parse(await Script(plex,"""
            (()=>{const r=document.getElementById('bv-title-download').getBoundingClientRect();
                return {x:r.x+r.width/2,y:r.y+r.height/2}})()
            """))!;
        foreach(var type in new[]{"mousePressed","mouseReleased"})
            await plex.CoreWebView2.CallDevToolsProtocolMethodAsync("Input.dispatchMouseEvent",
                Json(new {type,x=(double)point["x"]!,y=(double)point["y"]!,button="left",clickCount=1}));
        var clicked=JsonNode.Parse(await Script(plex,titleReader))!.AsObject();
        if((bool?)clicked["openPicker"]!=true || JsonNode.Parse(await Script(plex,titleReader))?["openPicker"]!=null)
            throw new InvalidDataException("Title click");
        clicked.Remove("openPicker");
        await ShowPicker(clicked);
        Console.WriteLine("PASS trusted Plex click opens picker once");
        if(await Script(side,"""
            (()=>{
              sessionState('on','','self-managed');
              followTitle({title:'Field Notes',season:2});
              response('local',{selfManaged:true,results:[{title:'Field Notes',kind:'show',id:7,year:2026,seasons:[1,2],state:'Added'}]});
              const inventory={1:{have:2,total:10},2:{have:10,total:10}};
              response('queue',{selfManaged:true,count:0,rows:[],progress:{status:'10 episodes imported',available:true,inventory}});
              if(!$('#focus .row').textContent.includes('Season 2 · 10 episodes imported'))return false;
              const complete=$('#focus .season');
              if(!complete.querySelector('.complete')||complete.querySelector('.request')||!$('#focus .watch'))return false;
              $('#focus .request').click();
              if(!reviewing.missingOnly||reviewing.scope!=='season:1'||pending)return false;
              return true
            })()
            """)!="true")throw new InvalidDataException("Season review");
        using(var review=File.Create(Path.Combine(dir,"missing.png")))
            await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,review);
        await Script(side,"dismiss()");
        using(var seasons=File.Create(Path.Combine(dir,"seasons.png")))
            await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,seasons);
        if(await Script(side,"""
            (()=>{
              $('#focus .series').click();
              if(reviewing?.scope!=='series')return false;
              dismiss();
              document.querySelectorAll('#focus .episodeLink')[1].click();
              response('episodes',{selfManaged:true,episodes:[1,2,3].map(number=>({number,have:number===2,aired:true}))});
              const checks=document.querySelectorAll('#choices input');
              checks[0].click();checks[2].click();
              activity();
              response('queue',{selfManaged:true,count:0,rows:[]});
              return $('#numbers').offsetHeight===0 && checks[1].disabled && selectedEpisodes().join()==='1,3' &&
                $('#episodeReview').offsetHeight>=44 && document.body.scrollWidth<=innerWidth
            })()
            """)!="true")throw new InvalidDataException("Episode selection");
        using(var choices=File.Create(Path.Combine(dir,"episodes.png")))
            await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,choices);
        if(await Script(side,"""
            (()=>{
              $('#episodeReview').click();
              const ok=reviewing?.scope==='season:1' && reviewing.episodeNumbers.join()==='1,3';
              dismiss();
              return ok
            })()
            """)!="true")throw new InvalidDataException("Exact episode review");
        await ShowPicker(clicked);
        if(await Script(side,"""
            (()=>{
              response('local',{selfManaged:true,results:[{title:'Field Notes',kind:'show',id:7,year:2026,seasons:[1,2],state:'Added'}]});
              const row={title:'Field Notes',kind:'show',id:7,season:2,episodeNumber:3,episode:'S02 · E03',transfer:'sample',priority:0,remaining:280000000,size:1000000000,paused:false,status:'Downloading',percent:72,rates:{down:8200000,up:124000,eta:121}};
              const other={...row,episodeNumber:1,episode:'S02 · E01'};
              response('queue',{selfManaged:true,count:1,rows:[other],rates:row.rates,progress:other});
              if($('#focus .pause')||$('#focus progress')||$('#focus .remove'))return false;
              response('queue',{selfManaged:true,count:1,rows:[row],rates:row.rates,progress:{...row,available:true,episodes:2,inventory:{2:{have:2,total:10}}}});
              if(!$('#focus .actions select') || !$('#focus .pause') || tracked?.scope!=='season:2'||visibleTitle.episode!==3)return false;
              $('#focus .remove').click();$('#delete').click();
              if(!$('#remove').open||pending)return false;
              $('#keep').click();
              return !$('#remove').open && document.body.scrollWidth<=innerWidth
            })()
            """)!="true")throw new InvalidDataException("Title controls");
        using(var active=File.Create(Path.Combine(dir,"priority.png")))
            await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,active);
        Downloads(true);
        await Script(side,"response('queue',{selfManaged:true,count:1,rows:[{title:'Field Notes',kind:'show',id:7,season:2,transfer:'sample',paused:false,status:'Downloading'}]})");
        using var stream=File.Create(Path.Combine(dir,"title.png"));
        await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,stream);
        await Script(side,"$('#queue .remove').click()");
        side.Visible=false;
        if(await Script(side,"!$('#remove').open && !removing")!="true") throw new InvalidDataException("Hidden delete dialog");
        side.Visible=true;
        if(await Script(side,"""
            (()=>{
              keepFiles();
              picker({title:'Five Seasons'});
              response('local',{selfManaged:true,results:[]});
              $('#focus button').click();
              response('search',{selfManaged:true,results:[{title:'Five Seasons',kind:'show',year:1990,id:575,seasons:[1,2,3,4,5]}]});
              const fifth=document.querySelectorAll('#results .request')[4];
              if(!fifth?.getClientRects().length)return false;
              fifth.click();
              if(reviewing?.scope!=='season:5'||!reviewing.missingOnly||pending)return false;
              dismiss();
              $('#results .series').click();
              $('#cancel').click();
              approveReview();
              if(pending||reviewing)return false;
              $('#results .series').click();
              approveReview();approveReview();
              if(!pending)return false;
              return true
            })()
            """)!="true")throw new InvalidDataException("Later season or show consent");
        await Task.Delay(300);
        if(testAdds.Count!=1 || (int?)testAdds[0]["id"]!=575 || (string?)testAdds[0]["kind"]!="show" ||
           (string?)testAdds[0]["scope"]!="series" || (bool?)testAdds[0]["rightsConfirmed"]!=true ||
           (bool?)testAdds[0]["missingOnly"]!=true || (bool?)testAdds[0]["extend"]!=false || testAdds[0].ContainsKey("episodeNumbers"))
            throw new InvalidDataException("Whole-show submission");
        Console.WriteLine("PASS Season 5 review after a local miss in two actions");
        Console.WriteLine("PASS whole-show consent, no send on cancel and one confirmed series request");
        await Script(side,"sessionState('off','');response('add',{});picker(null)");
        Console.WriteLine("PASS local TV title, season, playback, transfer controls and deletion review");
    }

    async Task CheckSettingsSurfaces(string dir)
    {
        using(var form=new Dialogs(true,Session.Nord,new()))
        {
            if(!form.CredentialsEnabled) throw new InvalidDataException("Built-in VPN fields");
            form.UseOutside();
            if(form.CredentialsEnabled || form.Connection!=(Session.Own,"","")) throw new InvalidDataException("Outside VPN fields");
        }
        var attempts=0;
        (string,string)? saved=null;
        Task Apply(string downloads,string library)
        {
            if(++attempts==1) throw new IOException();
            saved=(downloads,library);
            return Task.CompletedTask;
        }
        using(var running=new FoldersDialog(@"C:\Sample\Downloads",@"C:\Sample\Library",false,Apply))
            if(running.CanSave) throw new InvalidDataException("Folders while running");
        using(var folders=new FoldersDialog(@"C:\Sample\Downloads",@"C:\Sample\Library",true,Apply))
        {
            folders.Show();
            await folders.Commit();
            if(folders.SaveText!="Try again" || !folders.CanSave) throw new InvalidDataException("Folder retry");
            await folders.Commit();
            if(saved!=(@"C:\Sample\Downloads",@"C:\Sample\Library") || !folders.Message.Contains("Plex"))
                throw new InvalidDataException("Folder save");
            using var image=new Bitmap(folders.Width,folders.Height);
            folders.DrawToBitmap(image,new Rectangle(Point.Empty,folders.Size));
            image.Save(Path.Combine(dir,"folders.png"));
            folders.Close();
        }
        using var tile=Glyphs.Volcano(Color.White);
        var burst=tile.GetPixel(7,12).A;
        if(tile.GetPixel(15,20).A>12 || tile.GetPixel(7,26).A<230 || burst<38 || burst>153)
            throw new InvalidDataException("Tray icon shape");
        for(int y=0;y<tile.Height;y++) for(int x=0;x<tile.Width;x++)
        {
            var pixel=tile.GetPixel(x,y);
            if(pixel.A>0 && (pixel.R!=pixel.G || pixel.G!=pixel.B)) throw new InvalidDataException("Tray icon color");
        }
        tile.Save(Path.Combine(dir,"tray.png"));
        if(toolbar.Controls.OfType<Button>().Count()!=6 || !toolbar.Controls.Contains(currentTitle) || toolbar.Controls.OfType<Button>().Any(button=>button.Image==null)) throw new InvalidDataException("Toolbar icons");
        Console.WriteLine("PASS built-in and outside VPN fields, built-in playback toolbar, folder retry, tray and toolbar icons");
    }

    async Task CheckUI()
    {
        // CI uses a disposable user data folder, fictional records and no Plex or Docker connection.
        var dir=Path.Combine(Environment.CurrentDirectory,"proof");
        Directory.CreateDirectory(dir);
        async Task Capture(WebView2 view,string name)
        {
            using var stream=File.Create(Path.Combine(dir,name+".png"));
            await view.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,stream);
        }
        foreach(var connection in new[]{true,false})
        {
            using var form=new Dialogs(connection,Session.Nord,new());
            form.Show();
            await Task.Delay(150);
            if (connection ? form.Connection.mode!=Session.Nord : form.Choice!=new Preferences()) throw new InvalidDataException();
            using var image=new Bitmap(form.Width,form.Height);
            form.DrawToBitmap(image,new Rectangle(Point.Empty,form.Size));
            image.Save(Path.Combine(dir,connection?"connection.png":"languages.png"));
            form.Close();
        }
        await CheckSettingsSurfaces(dir);
        status=new("off","Downloads stopped. Plex is available.");
        await Render();
        if(await Script(menu,"!!q('[data-action=settings]') && q('#mac-row').hidden && document.body.scrollWidth<=innerWidth && q('#main button').textContent==='Open Plex' && q('#seed-state').textContent==='Off'")!="true")
            throw new InvalidDataException("Settings and built-in playback");
        var protection=await Script(menu,"""
            render({actions:{plex:'Open Plex',settings:'Settings'},state:'on',message:'Ready',seeding:true,connection:'nordvpn',platform:'windows',playback:'browser'});
            q('#media-vpn').textContent==='Protected' && q('#seed-state').textContent==='On' && q('#main button').textContent==='Open Plex' &&
                !q('[data-action=playback]') && !q('[data-action=plexApp]')
            """);
        if(protection!="true") throw new InvalidDataException("Running protection and seeding");
        foreach(var tab in new[]{connectionTab,foldersTab,languagesTab,seedingTab})
        {
            ShowSettings(tab);
            if(settingsTabs.SelectedTab!=tab || tab.Controls.Count==0 || tab.FindForm()!=settings)
                throw new InvalidDataException("Unified settings tab "+tab.Text);
        }
        status=new("on","Running");
        UpdateSettings();
        if(configureButton.Enabled || seedButton.Enabled || folderEditor?.CanSave!=false)
            throw new InvalidDataException("Stopped-only settings enabled while running");
        ShowSettings(overview);
        status=new("off","Downloads stopped. Plex is available.");
        await Render();
        await Capture(menu,"settings");
        settings.Hide();
        await CheckFullScreen();
        await CheckTitles(dir);
        using(var strip=new Bitmap(toolbar.Width,toolbar.Height))
        {
            toolbar.DrawToBitmap(strip,new Rectangle(Point.Empty,toolbar.Size));
            strip.Save(Path.Combine(dir,"toolbar.png"));
        }
        await Script(side,"document.querySelector('#languages').click()");
        await Task.Delay(300);
        if(!received.Contains("languages")) throw new InvalidDataException("Language control");
        await Script(side,"""
            $('#settings').click();
            sessionState('on','','nordvpn');
            $('#library').click();
            response('library',{protected:true,results:[]});
            clearBrowse();sessionState('off','')
            """);
        await Task.Delay(300);
        if(!received.IsSupersetOf(["settings","library","episodes"]))
            throw new InvalidDataException("Settings and read-only request messages");
        await Capture(side,"stopped");
        var review=await Script(side,"""
            sessionState('on','','nordvpn');
            response('queue',{protected:true,count:0,rows:[]});
            find('Field Notes');
            response('search',{protected:true,results:[{kind:'movie',id:7,title:'Field Notes',year:2026}]});
            document.querySelector('#results button').click();
            document.querySelector('#approve').click();
            document.querySelector('#review').open && document.activeElement.id==='cancel'
            """);
        if(review!="true") throw new InvalidDataException("Permission review");
        await Capture(side,"review");
        if(await Script(side,"document.querySelector('#cancel').click();!document.querySelector('#review').open")!="true")
            throw new InvalidDataException("Cancel");
        if(await Script(side,"""
            (()=>{
                const sampleQueue={protected:true,count:1,rates:{down:8000000,up:169000},rows:[{title:'Field Notes',status:'Downloading',percent:72,rates:{down:8000000,up:124000,eta:121}}]};
                let expire;
                const schedule=window.setTimeout;
                window.setTimeout=(fn,ms)=>{if(ms===12000)expire=fn;else return schedule(fn,ms)};
                response('queue',sampleQueue);
                window.setTimeout=schedule;
                const visible=()=>$('#queue').innerText.includes('3 min left') && $('#queue').innerText.includes('124 kB/s') && $('#rates').innerText.includes('169 kB/s');
                if(!visible()||typeof expire!=='function')return false;
                expire();
                if($('#queue').innerText.includes('3 min left')||$('#queue').innerText.includes('124 kB/s')||$('#rates').innerText.includes('169 kB/s'))return false;
                response('queue',{...sampleQueue,measuredAt:Date.now()-17000});
                if($('#queue').innerText.includes('3 min left')||$('#queue').innerText.includes('124 kB/s')||$('#rates').innerText.includes('169 kB/s'))return false;
                response('queue',{...sampleQueue,measuredAt:Date.now()});
                return visible()
            })()
            """)!="true") throw new InvalidDataException("Transfer speeds");
        await Capture(side,"activity");
        Console.WriteLine("PASS delayed expired sample stays unavailable");
        Console.WriteLine("PASS fresh identical sample restores rates and ETA");
        Console.WriteLine("PASS stale transfer speeds and ETA expire before a delayed refresh returns");
        Console.WriteLine("PASS fresh reply restores transfer speeds and ETA");
        if(await Script(side,"sessionState('unavailable','','nordvpn');$('#next').textContent.includes('system tray')")!="true")
            throw new InvalidDataException("Docker offline help");
        Console.WriteLine("PASS Docker offline help points to the Windows system tray");
        Console.WriteLine("PASS native Windows preferences, WebView2 Downloads, permission and cancellation");
        Quit();
    }
}
