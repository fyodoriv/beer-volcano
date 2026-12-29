using System.Diagnostics;
using System.Text.Json;

namespace BeerVolcano;

// No service credential or login form lives in a web page.
internal sealed class Dialogs : Form
{
    internal static readonly Dictionary<string,string> Languages =
        JsonSerializer.Deserialize<Dictionary<string,string>>(File.ReadAllText(Path.Combine(AppContext.BaseDirectory,"languages.json")))!;
    readonly ComboBox audio = new(), subtitles = new();
    readonly TextBox user = new(), password = new();
    readonly CheckBox own = new() { Text = "Use my own network instead", AutoSize = false };
    readonly Button save = new() { Text = "Save languages" };
    readonly bool connection;
    int top = 18;
    readonly string[] codes = Languages.OrderBy(pair=>pair.Value).Select(pair=>pair.Key).ToArray();

    internal (string mode,string user,string password) Connection =>
        own.Checked ? (Session.Own,"","") : (Session.Nord,user.Text,password.Text);
    internal Preferences Choice => new(codes[audio.SelectedIndex],codes[subtitles.SelectedIndex]);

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
        Row(new Label {Text=connection ? "Download connection" : "Audio and subtitles",
            Font=new Font(Font.FontFamily,17,FontStyle.Bold)},38);
        if (connection)
        {
            Label("Require NordVPN by default. Use the service credentials from Nord Account. Saved locally in plain text.",62);
            foreach (var (box, title) in new[] {(user,"Service username"),(password,"Service password")})
            {
                Label(title);
                box.AccessibleName=title;
                box.AutoSize=false;
                box.UseSystemPasswordChar=true;
                box.MaxLength=256;
                Row(box,44);
            }
            Row(own,44);
            own.CheckedChanged += (_,_) => user.Enabled=password.Enabled=!own.Checked;
            own.Checked = mode==Session.Own;
            Label("Your own network skips VPN checks. Transfers may use your normal connection if your VPN drops.",62);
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
            MessageBox.Show(this,"Beer Volcano will not check a VPN or block unprotected transfers. Use your own network?",
                "Confirm network",MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
        if (connection && !own.Checked && new[]{user.Text,password.Text}.Any(s=>s.Length==0 || s.Any(char.IsWhiteSpace)))
        {
            MessageBox.Show(this,"Enter both NordVPN service credentials.");
            return;
        }
        if (!connection && (audio.SelectedIndex<0 || subtitles.SelectedIndex<0)) return;
        DialogResult=DialogResult.OK;
    }
}
