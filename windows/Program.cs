using System.Diagnostics;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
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
        ["plex"]="Open Plex", ["plexApp"]="Open Plex in Beer Volcano", ["playback"]="Choose where Plex opens",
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
        ClientSize=new Size(372,680), MinimumSize=new Size(358,500)};
    readonly WebView2 menu = new(){Dock=DockStyle.Fill}, side = new(){Dock=DockStyle.Right,Width=370},
                      plex = new(){Dock=DockStyle.Fill};
    readonly Timer guard = new(){Interval=30000}, activity = new(){Interval=6000};
    readonly SemaphoreSlim operations = new(1);
    const string RegularPlex = "http://127.0.0.1:32400/web/";
    readonly FlowLayoutPanel toolbar = new(){Dock=DockStyle.Top,AutoSize=true,MinimumSize=new Size(0,54)};
    readonly Button external = new(){Height=46,Width=96,AutoSize=true,Font=new Font("Segoe UI",10.5f),
        TextImageRelation=TextImageRelation.ImageBeforeText};
    bool playerFull, windowFull;
    (FormBorderStyle Border,FormWindowState State,bool Side)? beforeFull;
    Status status = new("busy","Checking Docker Desktop…");
    string busy="", languageDetail="";
    Preferences? synced;
    bool closing, quitting, tools, dialog, loaded, received;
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
        external.Click+=(_,_)=>Dispatch("browser");
        toolbar.Controls.Add(external);
        ShowDefaultBrowser();
        // The default browser may change while the window is open.
        Activated+=(_,_)=>ShowDefaultBrowser();
        plex.KeyDown+=(_,e)=>e.Handled=Shortcut(e.KeyCode);
        side.KeyDown+=(_,e)=>e.Handled=Shortcut(e.KeyCode);
        Controls.AddRange([plex,side,toolbar]);
        Resize+=(_,_)=>PositionPicker();
        settings.Controls.Add(menu);
        FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;playerFull=windowFull=false;Present();Hide();}};
        settings.FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;settings.Hide();}};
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
                    if(!quitting && !side.Visible) _=Script(side,"dismiss();keepFiles()");
                };
                if(test) { await CheckUI(); return; }
                side.Visible=false;
                ShowTrayIcon();
                SystemEvents.UserPreferenceChanged+=ThemeChanged;
                tray.Text=Text;
                tray.Click+=(_,_)=>Dispatch("settings");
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
                if(!session.Ready) Dispatch("setup");
                else
                {
                    // A browser choice starts in the tray, without the built-in window.
                    if(action=="plex" && Playback.Load(session)==Playback.Browser) Hide();
                    Dispatch(action);
                }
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
    string BrowserTarget()
    {
        return BrowserTarget(plex.Source);
    }
    static string BrowserTarget(Uri? page)
    {
        var route=page?.Fragment.Split('&')[0] ?? "";
        // Copy only a local detail link. Never forward sign-in or session data.
        if(IsPlex(page) && System.Text.RegularExpressions.Regex.IsMatch(route,
            @"^#!/server/[a-zA-Z0-9_-]+/details[?]key=%2Flibrary%2Fmetadata%2F[0-9]+$",
            System.Text.RegularExpressions.RegexOptions.IgnoreCase))
            return RegularPlex+"index.html"+route;
        return RegularPlex;
    }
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
            if(item==null) {if(picking) Downloads(false);return;}
            var open=(bool?)item["openPicker"]==true;
            item.Remove("openPicker");
            if(open) await ShowPicker(item);
            else if(picking) await Script(side,"checkPicker("+item.ToJsonString()+")");
        }
        catch(Exception) {if(picking) Downloads(false);}
        finally {reading=false;}
    }
    async Task Watch(JsonObject request)
    {
        try
        {
            if(status.State!="on" || busy!="" || !Visible || !side.Visible ||
               (string?)request["title"] is not {Length:>0 and <=280} title)throw new InvalidOperationException();
            var link=SearchLink(title);
            if(Playback.Load(session)=="browser")
            {
                Open(link);
                await Script(side,"plexState('')");
            }
            else
            {
                await Script(side,"plexState('')");
                plex.Source=new Uri(link);
                plex.Focus();
            }
        }
        catch {await Script(side,"plexState('Couldn’t open Plex. Check the player in Settings and try again.',true)");}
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
    void ShowDefaultBrowser()
    {
        var (label,icon)=DefaultBrowser.Show(DefaultBrowser.Find());
        var old=external.Image;
        external.Text=label;
        external.Image=icon;
        old?.Dispose();
    }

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
            if (test) { received |= data is JsonObject obj && (string?)obj["action"]=="languages"; return; }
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
        var state=status.State;
        var choices=ValidChoices() ?? new();
        var data=new {state,message=status.Message,connection=Mode,actions=Actions,platform="windows",busy,tools,seeding=session.Seeding,playback=Playback.Load(session)};
        await Script(menu,"render("+Json(data)+")");
        await Script(side,$"sessionState({Json(state)},{Json(busy)},{Json(Mode)});showLanguages({Json(LanguageName(choices.Audio))},{Json(LanguageName(choices.Subtitles))},{Json(languageDetail)})");
        if(test) return;
        var snapshot=new {state,connection=Mode,audio=choices.Audio,subtitles=choices.Subtitles,seeding=session.Seeding?"on":"off",pid=Environment.ProcessId};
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

    void ShowSettings()
    {
        if(!settings.Visible) settings.Show();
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
                case "browser": Open(BrowserTarget()); return;
                case "settings": tools=false; ShowSettings(); await Render(); return;
                case "plex":
                    if(Playback.Load(session)==Playback.Browser) {settings.Hide(); Dispatch("browser"); return;}
                    goto case "plexApp";
                case "plexApp": settings.Hide(); Show(); WindowState=FormWindowState.Maximized; Activate(); return;
                case "playback": await ChoosePlayback(); return;
                case "folders": await ChooseFolders(); return;
                case "tools": tools=!tools; await Render(); return;
                case "library": if(Directory.Exists(session.Media)) Open(session.Media); return;
                case "help": Open(Path.Combine(AppContext.BaseDirectory,"ui","resources","Guide.html")); return;
                case "languages": Choose(); return;
                case "seeding": await ChooseSeeding(); return;
                case "guard":
                case "status": if(busy=="") await Refresh(true); return;
                case "setup": await Setup(); return;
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

    async Task ChoosePlayback()
    {
        if(dialog) return;
        dialog=true;
        try
        {
            ShowSettings();
            if(Playback.Ask(settings,Playback.Load(session)) is not {} choice) return;
            while(true)
            {
                try { Playback.Save(session,choice); break; }
                catch(Exception e) when (e is IOException or UnauthorizedAccessException)
                {
                    if(!Retry(settings,"Could not save. Check access to your settings folder.")) return;
                }
            }
        }
        finally {dialog=false;}
        await Render();
    }

    async Task ChooseFolders()
    {
        if(dialog || busy!="") return;
        dialog=true;
        try
        {
            ShowSettings();
            using var form=new FoldersDialog(session.DownloadFolder,session.Media,status.State is "setup" or "off" or "blocked",
                async (downloads,library)=>{
                    await operations.WaitAsync();
                    try {await Task.Run(()=>session.SaveFolders(downloads,library));}
                    finally {operations.Release();}
                });
            form.ShowDialog(settings);
        }
        finally {dialog=false;}
        await Render();
    }

    async Task ChooseSeeding()
    {
        if(dialog || busy!="") return;
        ShowSettings();
        if(status.State!="off") return;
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
        }
        finally { dialog=false; busy=""; await Render(); }
    }

    async Task Setup()
    {
        if(dialog || busy!="") return;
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
                await operations.WaitAsync();
                try {await Task.Run(()=>session.Configure(mode,user,password,true));break;}
                catch {if(!Retry(settings,"Could not save. Start Docker Desktop in Linux mode and stop any running media apps.")) return;}
                finally {operations.Release();}
            }
        }
        finally {dialog=false;}
        await Refresh(false);
        Choose();
    }
    void Choose()
    {
        if(dialog) return;
        dialog=true;
        try
        {
            using var form=new Dialogs(false,Mode,ValidChoices() ?? new());
            if(form.ShowDialog(settings.Visible?settings:this)!=DialogResult.OK) return;
            session.Choose(form.Choice);
            synced=null;
            Dispatch("status");
        }
        finally {dialog=false;}
    }

    async void HandleRequest(JsonObject request)
    {
        var action=(string?)request["action"];
        if(action=="close" || action=="downloads"){Downloads(action=="downloads");return;}
        if(action=="reload"){plex.Source=new Uri(RegularPlex);plex.Reload();return;}
        if(action=="watch"){await Watch(request);return;}
        if(action is "start" or "stop" or "setup" or "languages"){Dispatch(action);return;}
        if(action is not ("queue" or "local" or "search" or "add" or "transfer")) return;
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
    void CheckBrowser()
    {
        var found=DefaultBrowser.Find();
        if(external.Image==null || external.Text!=(found is {} app ? "Open in "+app.Name : "Open in Browser"))
            throw new InvalidDataException("Default browser");
        // Inject HTTP registration results without changing the machine's associations.
        var path=Application.ExecutablePath;
        var configured=DefaultBrowser.Find(kind=>kind switch {2=>path,4=>"Test browser",_=>null});
        var (label,image)=DefaultBrowser.Show(configured);
        using var actual=(Bitmap)image;
        using var icon=Icon.ExtractAssociatedIcon(path)!;
        using var full=icon.ToBitmap();
        using var expected=new Bitmap(full,24,24);
        if(label!="Open in Test browser" || actual.Size!=expected.Size) throw new InvalidDataException("Browser label");
        for(int y=0;y<24;y++) for(int x=0;x<24;x++)
            if(actual.GetPixel(x,y)!=expected.GetPixel(x,y)) throw new InvalidDataException("Browser icon");
        Console.WriteLine("PASS configured HTTP browser name and icon");
        var (fallback,generic)=DefaultBrowser.Show(DefaultBrowser.Find(_=>null));
        using var fallbackIcon=generic;
        if(fallback!="Open in Browser" || generic.Size!=expected.Size) throw new InvalidDataException("Browser fallback");
        Console.WriteLine("PASS browser fallback");
    }

    async Task CheckTitles(string dir)
    {
        if(SearchLink("A & B#")!=RegularPlex+"index.html#!/search?query=A%20%26%20B%23" ||
            IsPlex(new Uri("https://example.invalid/web/")) || BrowserTarget()!=RegularPlex ||
            !BrowserTarget(new Uri(RegularPlex+"index.html#!/server/test/details?key=%2Flibrary%2Fmetadata%2F1&context=sample")).EndsWith("metadata%2F1"))
            throw new InvalidDataException("Playback link");
        await Script(plex,"""
            document.body.innerHTML='<main><div data-testid="preplay-mainTitle"><a data-testid="metadataTitleLink">Field Notes</a></div><div data-testid="preplay-secondTitle">Season 2 · Episode 3</div></main>'
            """);
        var item=JsonNode.Parse(await Script(plex,titleReader));
        if((string?)item?["title"]!="Field Notes" || (int?)item?["season"]!=2)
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
              if(!complete.querySelector('.complete')||complete.querySelector('button')||!$('#focus .watch'))return false;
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
              const row={title:'Field Notes',kind:'show',id:7,season:2,transfer:'sample',paused:false,status:'Downloading',percent:72,rates:{down:8200000,up:124000,eta:121}};
              response('queue',{selfManaged:true,count:1,rows:[row],rates:row.rates,progress:{...row,available:true,episodes:2}});
              if(!$('#focus .watch') || !$('#focus .pause') || tracked?.scope!=='season:2')return false;
              $('#focus .remove').click();$('#delete').click();
              if(!$('#remove').open||pending)return false;
              $('#keep').click();
              return !$('#remove').open && document.body.scrollWidth<=innerWidth
            })()
            """)!="true")throw new InvalidDataException("Title controls");
        Downloads(true);
        await Script(side,"response('queue',{selfManaged:true,count:1,rows:[{title:'Field Notes',kind:'show',id:7,season:2,transfer:'sample',paused:false,status:'Downloading'}]})");
        using var stream=File.Create(Path.Combine(dir,"title.png"));
        await side.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,stream);
        await Script(side,"$('#queue .remove').click()");
        side.Visible=false;
        if(await Script(side,"!$('#remove').open && !removing")!="true") throw new InvalidDataException("Hidden delete dialog");
        side.Visible=true;
        await Script(side,"followTitle(null);sessionState('off','')");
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
        if(Playback.Load(session)!=Playback.App) throw new InvalidDataException("Playback default");
        Playback.Save(session,Playback.Browser);
        if(Playback.Load(session)!=Playback.Browser) throw new InvalidDataException("Playback persistence");
        Playback.Save(session,Playback.App);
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
        if(toolbar.Controls.OfType<Button>().Any(button=>button.Image==null)) throw new InvalidDataException("Toolbar icons");
        Console.WriteLine("PASS built-in and outside VPN fields, playback choice, folder retry, tray and toolbar icons");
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
        if(await Script(menu,"!!q('[data-action=languages]') && q('#mac-row').hidden && document.body.scrollWidth<=innerWidth")!="true")
            throw new InvalidDataException("Settings");
        if(await Script(menu,"!!q('[data-action=folders]') && !!q('[data-action=playback]') && !q('[data-action=plexApp]') && q('#vpn-title').textContent==='VPN · Built in' && !document.body.textContent.includes('NordVPN')")!="true")
            throw new InvalidDataException("New settings controls");
        if(await Script(menu,"q('[data-action=seeding]').textContent.includes('Off')")!="true") throw new InvalidDataException("Seeding default");
        await Capture(menu,"settings");
        settings.Hide();
        await CheckFullScreen();
        await CheckTitles(dir);
        CheckBrowser();
        using(var strip=new Bitmap(toolbar.Width,toolbar.Height))
        {
            toolbar.DrawToBitmap(strip,new Rectangle(Point.Empty,toolbar.Size));
            strip.Save(Path.Combine(dir,"toolbar.png"));
        }
        await Script(side,"document.querySelector('#languages').click()");
        await Task.Delay(300);
        if(!received) throw new InvalidDataException("Language control");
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

// The name and icon of the browser that Windows uses for web links.
internal static class DefaultBrowser
{
    [DllImport("shlwapi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
    static extern int AssocQueryStringW(int flags,int kind,string association,string? extra,StringBuilder? result,ref int length);

    public static (string Path,string Name)? Find(Func<int,string?>? query=null)
    {
        static string? Query(int kind)
        {
            const int protocol=0x1000;
            var length=1024;
            var result=new StringBuilder(length);
            return AssocQueryStringW(protocol,kind,"http","open",result,ref length)==0 ? result.ToString() : null;
        }
        // 2 is the program path and 4 is its display name. OpenWith means no default is set.
        query??=Query;
        var path=query(2);
        var name=query(4);
        return path!=null && !string.IsNullOrWhiteSpace(name) && File.Exists(path) &&
            !Path.GetFileName(path).Equals("OpenWith.exe",StringComparison.OrdinalIgnoreCase) ? (path,name) : null;
    }

    public static (string label,Image icon) Show((string Path,string Name)? browser)
    {
        if(browser is {} found)
        {
            try
            {
                using var icon=Icon.ExtractAssociatedIcon(found.Path);
                if(icon!=null) { using var full=icon.ToBitmap(); return ("Open in "+found.Name,new Bitmap(full,24,24)); }
            }
            catch(Exception e) when (e is IOException or ArgumentException or UnauthorizedAccessException) {}
        }
        using var generic=SystemIcons.Application.ToBitmap();
        return ("Open in Browser",new Bitmap(generic,24,24));
    }
}
