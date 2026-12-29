using System.Diagnostics;
using System.IO.Pipes;
using System.Security.Principal;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
using Timer = System.Windows.Forms.Timer;

namespace BeerVolcano;

internal sealed class Desktop : Form
{
    static readonly Dictionary<string,string> Actions = new()
    {
        ["plex"]="Open Plex", ["languages"]="Languages", ["library"]="Media folders",
        ["start"]="Start media apps", ["stop"]="Stop media apps", ["status"]="Refresh",
        ["movies"]="Add a movie", ["shows"]="Add a show", ["queue"]="Transfer queue",
        ["subs"]="Subtitles", ["search"]="Search sources", ["setup"]="Connection settings",
        ["help"]="Guide", ["settings"]="Settings"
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
        ClientSize=new Size(372,530), MinimumSize=new Size(358,500)};
    readonly WebView2 menu = new(){Dock=DockStyle.Fill}, side = new(){Dock=DockStyle.Right,Width=370},
                      plex = new(){Dock=DockStyle.Fill};
    readonly Timer guard = new(){Interval=30000}, activity = new(){Interval=6000};
    readonly SemaphoreSlim operations = new(1);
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
        var toolbar=new FlowLayoutPanel {Dock=DockStyle.Top,Height=54};
        foreach (var (title,verb) in new[]{("Back","back"),("Forward","forward"),("Reload","reload"),
                                            ("Downloads","downloads"),("Settings","settings")})
        {
            var button=new Button{Text=title,Height=46,Width=114,Font=new Font("Segoe UI",10.5f)};
            button.Click+=(_,_)=>Dispatch(verb);
            toolbar.Controls.Add(button);
        }
        Controls.AddRange([plex,side,toolbar]);
        settings.Controls.Add(menu);
        FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;Hide();}};
        settings.FormClosing+=(_,e)=>{if(!quitting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;settings.Hide();}};
        FormClosed+=(_,_)=>tray.Dispose();
        Shown+=async (_,_)=>{
            try
            {
                Directory.CreateDirectory(session.At(""));
                var env=await CoreWebView2Environment.CreateAsync(null,session.At("Controls"));
                settings.Show();
                await Local(menu,"panel",env);
                await Local(side,"Requests",env);
                loaded=true;
                if(test) { await CheckUI(); return; }
                tray.Icon=Icon;
                tray.Text=Text;
                tray.Click+=(_,_)=>Dispatch("settings");
                tray.Visible=true;
                guard.Tick+=(_,_)=>Dispatch("guard");
                activity.Tick+=async (_,_)=>{if(Visible && side.Visible && status.State=="on") await Script(side,"activity()");};
                guard.Start();
                activity.Start();
                _=Listen(project);
                await Refresh(true);
                await plex.EnsureCoreWebView2Async(await CoreWebView2Environment.CreateAsync(null,session.At("Plex")));
                // Plex has its own profile and no native message handler.
                plex.CoreWebView2.Settings.IsWebMessageEnabled=false;
                plex.CoreWebView2.Settings.AreHostObjectsAllowed=false;
                plex.Source=new Uri("http://127.0.0.1:32400/web/");
                if(!session.Ready) Dispatch("setup");
                else Dispatch(action);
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
        var data=new {state,message=status.Message,connection=Mode,actions=Actions,platform="windows",busy,tools};
        await Script(menu,"render("+Json(data)+")");
        await Script(side,$"sessionState({Json(state)},{Json(busy)},{Json(Mode)});showLanguages({Json(LanguageName(choices.Audio))},{Json(LanguageName(choices.Subtitles))},{Json(languageDetail)})");
        if(test) return;
        var snapshot=new {state,connection=Mode,audio=choices.Audio,subtitles=choices.Subtitles,pid=Environment.ProcessId};
        session.Snapshot(Json(snapshot));
    }

    async Task Refresh(bool probe)
    {
        await operations.WaitAsync();
        try { status=await Task.Run(()=>session.Check(probe)); }
        finally { operations.Release(); }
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
        guard.Stop(); activity.Stop();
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
                case "downloads": side.Visible=!side.Visible; return;
                case "settings": tools=false; ShowSettings(); await Render(); return;
                case "plex": settings.Hide(); Show(); WindowState=FormWindowState.Maximized; Activate(); return;
                case "tools": tools=!tools; await Render(); return;
                case "library": if(Directory.Exists(session.Media)) Open(session.Media); return;
                case "help": Open("https://github.com/fyodoriv/beer-volcano/blob/main/INSTALL.md#windows"); return;
                case "languages": Choose(); return;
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
                try {await Task.Run(action=="start"?session.Start:session.Stop);}
                finally {operations.Release();}
            }
            catch(Exception e) {failure=e;}
            finally {busy="";}
            await Refresh(true);
            if (failure!=null)
                MessageBox.Show(this,action=="start"?"Could not start. Check Docker Desktop and connection settings.":"Stop failed. Check Docker Desktop now.","Beer Volcano");
        }
        catch { MessageBox.Show("Check Beer Volcano settings and Docker Desktop.","Beer Volcano"); }
    }

    async Task Setup()
    {
        if(dialog || busy!="") return;
        dialog=true;
        try
        {
            ShowSettings();
            using var form=new Dialogs(true,Mode,ValidChoices() ?? new());
            if(form.ShowDialog(settings)!=DialogResult.OK) return;
            var (mode,user,password)=form.Connection;
            await operations.WaitAsync();
            try {await Task.Run(()=>session.Configure(mode,user,password,true));}
            catch {MessageBox.Show(settings,"Start Docker Desktop in Linux mode and stop any running media apps before saving.");return;}
            finally {operations.Release();}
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
        if(action=="close"){side.Visible=false;return;}
        if(action is "start" or "stop" or "setup" or "languages"){Dispatch(action);return;}
        if(action is not ("queue" or "search" or "add")) return;
        JsonObject result;
        await operations.WaitAsync();
        try
        {
            if (status.State!="on" || busy!="" || (action=="add" && (!side.Visible || !Visible || WindowState==FormWindowState.Minimized)))
                throw new InvalidOperationException();
            var audio=LanguageName(session.Choices.Audio);
            result=await Task.Run(()=>session.Request(request,audio));
        }
        catch {result=new JsonObject {["error"]="Check the connection and refresh Downloads."};}
        finally {operations.Release();}
        await Script(side,$"response({Json(action)},{result.ToJsonString()})");
        if (!result.ContainsKey("protected")) Dispatch("status");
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
        status=new("off","Downloads stopped. Plex is available.");
        await Render();
        if(await Script(menu,"!!q('[data-action=languages]') && q('#mac-row').hidden && document.body.scrollWidth<=innerWidth")!="true")
            throw new InvalidDataException("Settings");
        await Capture(menu,"settings");
        await Script(side,"document.querySelector('#languages').click()");
        await Task.Delay(300);
        if(!received) throw new InvalidDataException("Language control");
        await Capture(side,"stopped");
        var review=await Script(side,"""
            sessionState('on','','nordvpn');
            response('queue',{protected:true,count:0,rows:[]});
            response('search',{protected:true,results:[{kind:'movie',id:7,title:'Field Notes',year:2026}]});
            document.querySelector('#results button').click();
            document.querySelector('#approve').click();
            document.querySelector('#review').open && document.activeElement.id==='cancel'
            """);
        if(review!="true") throw new InvalidDataException("Permission review");
        await Capture(side,"review");
        if(await Script(side,"document.querySelector('#cancel').click();!document.querySelector('#review').open")!="true")
            throw new InvalidDataException("Cancel");
        Console.WriteLine("PASS native Windows preferences, WebView2 Downloads, permission and cancellation");
        Quit();
    }
}
