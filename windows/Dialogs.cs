using System.Diagnostics;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.Win32;

namespace BeerVolcano;

// No service credential or login form lives in a web page.
internal sealed class Dialogs : Form
{
    internal static readonly Dictionary<string,string> Languages =
        JsonSerializer.Deserialize<Dictionary<string,string>>(File.ReadAllText(Path.Combine(AppContext.BaseDirectory,"languages.json")))!;
    readonly ComboBox audio = new(), subtitles = new();
    readonly TextBox user = new(), password = new();
    readonly RadioButton nord = new() { Text = "Built-in VPN (NordVPN)", AutoSize = false };
    readonly RadioButton own = new() { Text = "VPN outside Beer Volcano", AutoSize = false };
    readonly Button save = new() { Text = "Save languages" };
    readonly bool connection;
    int top = 18;
    readonly string[] codes = Languages.OrderBy(pair=>pair.Value).Select(pair=>pair.Key).ToArray();

    internal (string mode,string user,string password) Connection =>
        own.Checked ? (Session.Own,"","") : (Session.Nord,user.Text,password.Text);
    internal Preferences Choice => new(codes[audio.SelectedIndex],codes[subtitles.SelectedIndex]);
    internal bool CredentialsEnabled => user.Enabled && password.Enabled;
    internal void UseOutside() => own.Checked=true;

    internal Dialogs(bool connection, string mode, Preferences choices)
    {
        this.connection = connection;
        Text = "Beer Volcano";
        AutoScaleMode = AutoScaleMode.Dpi;
        AutoScaleDimensions = new SizeF(96,96);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        StartPosition = FormStartPosition.CenterParent;
        Font = new Font("Segoe UI",11);
        MaximizeBox = MinimizeBox = false;
        ShowInTaskbar = false;
        void Row(Control control,int height, int gap=8)
        {
            control.SetBounds(24,top,416,height);
            Controls.Add(control);
            top += height+gap;
        }
        void Label(string text,int height=26) => Row(new Label { Text=text },height,2);
        Row(new Label {Text=connection ? "Choose your VPN" : "Audio and subtitles",
            Font=new Font(Font.FontFamily,17,FontStyle.Bold)},38);
        if (connection)
        {
            Label("NordVPN is the only built-in provider. Find your service credentials in Nord Account under Manual setup. They are saved unencrypted in private files.",84);
            Row(nord,44,0);
            var fields = new List<Control>();
            foreach (var (box, title) in new[] {(user,"VPN service username"),(password,"VPN service password")})
            {
                var label = new Label { Text=title };
                Row(label,26,2);
                box.AccessibleName=title;
                box.AutoSize=false;
                box.UseSystemPasswordChar=true;
                box.MaxLength=256;
                Row(box,44);
                fields.AddRange([label,box]);
            }
            Row(own,44,0);
            own.CheckedChanged += (_,_) => fields.ForEach(field=>field.Enabled=!own.Checked);
            own.Checked = mode==Session.Own;
            nord.Checked = !own.Checked;
            Label("Needs no credentials. Beer Volcano checks no VPN and blocks nothing, so transfers may use your normal connection.",62);
            save.Text="Save connection";
        }
        else
        {
            foreach(var (box,title,code) in new[] {(audio,"Preferred audio",choices.Audio),(subtitles,"Preferred subtitles",choices.Subtitles)})
            {
                Label(title);
                box.AccessibleName=title;
                box.DropDownStyle=ComboBoxStyle.DropDownList;
                box.DrawMode=DrawMode.OwnerDrawFixed;
                box.ItemHeight=38;
                box.DrawItem+=(_,e)=>{
                    if(e.Index<0) return;
                    e.DrawBackground();
                    TextRenderer.DrawText(e.Graphics,box.Items[e.Index]!.ToString(),Font,e.Bounds,e.ForeColor,
                        TextFormatFlags.VerticalCenter | TextFormatFlags.Left);
                    e.DrawFocusRectangle();
                };
                box.Items.AddRange(codes.Select(c=>Languages[c]).ToArray());
                box.SelectedIndex=Array.IndexOf(codes,code);
                Row(box,46);
            }
            Label("New titles favor your audio language, then English. Subtitle searches always include English.",58);
            var plex = new Button {Text="Open Plex playback settings ↗"};
            plex.Click+=(_,_)=>Process.Start(new ProcessStartInfo("https://app.plex.tv/desktop/#!/settings/account"){UseShellExecute=true});
            Row(plex,44,18);
        }
        var cancel = new Button {Text="Cancel",DialogResult=DialogResult.Cancel};
        cancel.SetBounds(112,top,128,46);
        save.SetBounds(248,top,192,46);
        Controls.AddRange([cancel,save]);
        AcceptButton=save;
        CancelButton=cancel;
        save.Click+=Save;
        ClientSize = new Size(464,top+66);
    }

    void Save(object? sender,EventArgs e)
    {
        if (connection && own.Checked &&
            MessageBox.Show(this,"Beer Volcano will not check a VPN or block unprotected transfers. Use a VPN outside Beer Volcano?",
                "Use outside VPN",MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
        if (connection && !own.Checked && new[]{user.Text,password.Text}.Any(s=>s.Length==0 || s.Any(char.IsWhiteSpace)))
        {
            MessageBox.Show(this,"Enter both NordVPN service credentials.");
            return;
        }
        if (!connection && (audio.SelectedIndex<0 || subtitles.SelectedIndex<0)) return;
        DialogResult=DialogResult.OK;
    }
}

// Where "Open Plex" goes. Saved per Windows user.
internal static class Playback
{
    internal const string App="app", Browser="browser";

    internal static string Load(Session session)
    {
        try { return File.ReadAllText(session.At("playback"))==Browser ? Browser : App; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return App; }
    }

    internal static void Save(Session session,string value)
    {
        if(value is not (App or Browser)) throw new ArgumentException("Playback");
        Directory.CreateDirectory(session.At(""));
        var temp=session.At(Guid.NewGuid().ToString("N"));
        try { File.WriteAllText(temp,value); File.Move(temp,session.At("playback"),true); }
        finally { File.Delete(temp); }
    }

    // Null means cancel.
    internal static string? Ask(IWin32Window owner,string current)
    {
        var app=new TaskDialogCommandLinkButton("Open in Beer Volcano","The built-in Plex window.");
        var browser=new TaskDialogCommandLinkButton("Open in browser","Your default browser.");
        var page=new TaskDialogPage
        {
            Caption="Beer Volcano",
            Heading="Where should Open Plex go?",
            Text="Now: "+(current==Browser ? "your default browser." : "the Plex window in Beer Volcano.")+
                " You can always open Plex in Beer Volcano.",
            AllowCancel=true,
            Buttons={app,browser,TaskDialogButton.Cancel}
        };
        var choice=TaskDialog.ShowDialog(owner,page);
        return choice==app ? App : choice==browser ? Browser : null;
    }
}

// Both media folders in one native window.
internal sealed class FoldersDialog : Form
{
    readonly TextBox downloads=new(){ReadOnly=true,AccessibleName="Downloads folder"},
                     library=new(){ReadOnly=true,AccessibleName="Library folder"};
    readonly Button save=new(){Text="Save folders"};
    readonly Label message=new();
    readonly Func<string,string,Task> apply;
    readonly List<Button> choosers=[];
    bool saving;
    // The native folder picker. Tests replace it.
    internal Func<string,string,string?> Pick=(title,start)=>
    {
        using var browser=new FolderBrowserDialog{Description=title,UseDescriptionForTitle=true,SelectedPath=start};
        return browser.ShowDialog()==DialogResult.OK ? browser.SelectedPath : null;
    };
    internal string Message=>message.Text;
    internal string SaveText=>save.Text;
    internal bool CanSave=>save.Enabled;

    internal FoldersDialog(string downloadFolder,string libraryFolder,bool stopped,Func<string,string,Task> apply)
    {
        this.apply=apply;
        Text="Download and library folders";
        AutoScaleMode=AutoScaleMode.Dpi;
        AutoScaleDimensions=new SizeF(96,96);
        FormBorderStyle=FormBorderStyle.FixedDialog;
        StartPosition=FormStartPosition.CenterParent;
        Font=new Font("Segoe UI",11);
        MaximizeBox=MinimizeBox=false;
        ShowInTaskbar=false;
        var top=18;
        foreach(var (box,title,path) in new[]{(downloads,"Downloads",downloadFolder),
                                             (library,"Library (Movies and TV Shows)",libraryFolder)})
        {
            var label=new Label{Text=title};
            label.SetBounds(24,top,472,26);
            box.Text=path;
            box.SetBounds(24,top+37,352,30);
            var choose=new Button{Text="Choose…",AccessibleName="Choose "+title+" folder",Enabled=stopped};
            choose.SetBounds(388,top+30,108,44);
            choose.Click+=(_,_)=>{if(Pick("Choose the "+title+" folder",box.Text) is {} chosen) box.Text=chosen;};
            Controls.AddRange([label,box,choose]);
            choosers.Add(choose);
            top+=92;
        }
        var note=new Label{Text="Stop the media apps before changing folders. Copy your library first. Beer Volcano leaves your files in place."};
        note.SetBounds(24,top,472,72);
        message.SetBounds(24,top+78,472,96);
        message.Text=stopped ? "" : "Stop the media apps to change these folders.";
        var close=new Button{Text="Close",DialogResult=DialogResult.Cancel};
        close.SetBounds(212,top+182,108,46);
        save.SetBounds(332,top+182,164,46);
        save.Enabled=stopped;
        save.Click+=async (_,_)=>await Commit();
        Controls.AddRange([note,message,close,save]);
        AcceptButton=save;
        CancelButton=close;
        ClientSize=new Size(520,top+246);
        FormClosing+=(_,e)=>e.Cancel=saving;
    }

    internal async Task Commit()
    {
        if(saving || !save.Enabled) return;
        saving=true;
        foreach(var button in choosers) button.Enabled=false;
        save.Enabled=false;
        save.Text="Saving…";
        message.Text="Saving folders…";
        try
        {
            await apply(downloads.Text,library.Text);
            save.Text="Save folders";
            message.Text="Saved. In Plex, point your libraries to Movies and TV Shows inside the library folder above.";
        }
        catch(Exception error)
        {
            save.Text="Try again";
            message.Text=error is InvalidDataException ? error.Message :
                "Could not save. Stop the media apps and check folder access. Nothing was moved.";
        }
        finally
        {
            saving=false;
            save.Enabled=true;
            foreach(var button in choosers) button.Enabled=true;
        }
    }
}

// Toolbar symbols from the Windows icon font, and the one-color tray volcano.
internal static class Glyphs
{
    static readonly string Family=Installed("Segoe Fluent Icons") ? "Segoe Fluent Icons" : "Segoe MDL2 Assets";
    static bool Installed(string name) { using var font=new Font(name,12); return font.Name==name; }

    internal static Bitmap Draw(char glyph,Color color,int size=20)
    {
        var image=new Bitmap(size,size);
        using var canvas=Graphics.FromImage(image);
        canvas.TextRenderingHint=TextRenderingHint.AntiAliasGridFit;
        using var font=new Font(Family,size*0.8f,GraphicsUnit.Pixel);
        using var brush=new SolidBrush(color);
        using var format=new StringFormat{Alignment=StringAlignment.Center,LineAlignment=StringAlignment.Center};
        canvas.DrawString(glyph.ToString(),font,brush,new RectangleF(0,0,size,size),format);
        return image;
    }

    // Same 18-unit drawing as the Mac menu bar, with y pointing up.
    internal static Bitmap Volcano(Color color,int size=32)
    {
        var image=new Bitmap(size,size);
        using var canvas=Graphics.FromImage(image);
        canvas.SmoothingMode=SmoothingMode.AntiAlias;
        canvas.ScaleTransform(size/18f,-size/18f);
        canvas.TranslateTransform(0,-18);
        using var solid=new SolidBrush(color);
        using var faint=new SolidBrush(Color.FromArgb(87,color));
        using var clear=new SolidBrush(Color.Transparent);
        canvas.FillPolygon(faint,Enumerable.Range(0,24).Select(step=>
        {
            var angle=step*Math.PI/12;
            var radius=step%2==0 ? 8.6 : 5.6;
            return new PointF((float)(9+radius*Math.Cos(angle)),(float)(10+radius*Math.Sin(angle)*0.92));
        }).ToArray());
        using var cone=new GraphicsPath();
        cone.AddBezier(1.45f,1.75f, 0.5f,1.75f, 0.25f,2.6f, 0.8f,3.2f);
        cone.AddBezier(0.8f,3.2f, 3.1f,5.8f, 4.4f,8, 6,11);
        cone.AddBezier(6,11, 6.3f,11.6f, 6.7f,11.8f, 7.35f,11.8f);
        cone.AddLine(7.35f,11.8f,10.65f,11.8f);
        cone.AddBezier(10.65f,11.8f, 11.3f,11.8f, 11.7f,11.6f, 12,11);
        cone.AddBezier(12,11, 13.6f,8, 14.9f,5.8f, 17.2f,3.2f);
        cone.AddBezier(17.2f,3.2f, 17.75f,2.6f, 17.5f,1.75f, 16.55f,1.75f);
        cone.CloseFigure();
        canvas.CompositingMode=CompositingMode.SourceCopy;
        using var rim=new Pen(Color.Transparent,1.5f);
        canvas.DrawPath(rim,cone);
        canvas.CompositingMode=CompositingMode.SourceOver;
        canvas.FillPath(solid,cone);
        canvas.CompositingMode=CompositingMode.SourceCopy;
        canvas.FillPolygon(clear,new PointF[]{new(7.3f,3.65f),new(11.9f,6.25f),new(7.3f,8.85f)});
        canvas.CompositingMode=CompositingMode.SourceOver;
        using var spray=new Pen(color,1.65f){StartCap=LineCap.Round,EndCap=LineCap.Round};
        canvas.DrawLine(spray,9,14,9,16);
        canvas.DrawLine(spray,5.5f,13.4f,4,14.8f);
        canvas.DrawLine(spray,12.5f,13.4f,14,14.8f);
        return image;
    }

    [DllImport("user32.dll",ExactSpelling=true)]
    static extern bool DestroyIcon(IntPtr icon);

    internal static bool LightTaskbar =>
        Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","SystemUsesLightTheme",0) is 1;

    internal static Icon Tray(bool light)
    {
        using var image=Volcano(light ? Color.Black : Color.White);
        var handle=image.GetHicon();
        try { using var borrowed=Icon.FromHandle(handle); return (Icon)borrowed.Clone(); }
        finally { DestroyIcon(handle); }
    }
}
