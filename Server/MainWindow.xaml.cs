using Microsoft.Win32;
using System.Diagnostics;
using System.IO;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shell;
using System.Windows.Media.Imaging;
using System.ComponentModel;

namespace LumaServer;
public partial class MainWindow:Window
{
    readonly Remote remote;
    string folder="projects";
    string? destination;
    readonly Stack<string> history=new();
    Listing? listing;
    Entry? selection=>Files.SelectedItem as Entry;
    CancellationTokenSource? work;
    (string path,string key)? move;
    bool started;
    bool CanWrite=>folder.Split('/')[0]=="projects";
    bool Bin=>folder=="trash";
    bool Busy=>work!=null;
    static Brush ColorOf(string c)=>(Brush)new BrushConverter().ConvertFromString(c)!;
    static Visibility ShowIf(bool on)=>on?Visibility.Visible:Visibility.Collapsed;
    static string TitleOf(string s)=>s switch{"live"=>"Live-Apps","staging"=>"Quellkopien","projects"=>"Meine Projekte","trash"=>"Papierkorb",_=>s};
    static string Trail(string path)=>string.Join("   ›   ",path.Split('/').Select(TitleOf));
    public MainWindow(bool preview=false)
    {
        sampling=started=preview;
        remote=preview?null!:new Remote();
        InitializeComponent();
        Height=Math.Min(Height,SystemParameters.WorkArea.Height-35);
        Width=Math.Min(Width,SystemParameters.WorkArea.Width-35);
        InitializeGlass();
        Host.Text=preview?"SSH":remote.Host+"   ·   SSH";
        if(preview)Machine.Text="Linux   ·   Demo";
        Host.ToolTip=preview?"Testdaten":remote.Host;
        BrowserBody.SizeChanged+=(_,_)=>Art.Height=Math.Clamp(BrowserBody.ActualHeight-165,55,151);
        Loaded+=async (_,_)=>{if(!started){started=true;await Load("projects",false);}};
        StateChanged+=(_,_)=>MaxButton.Content=WindowState==WindowState.Maximized?"\uE923":"\uE922";
        Track.SizeChanged+=(_,_)=>StorageText();
        Files.ContextMenu=new ContextMenu{Style=(Style)FindResource("FrostMenu")};
        Files.ContextMenuOpening+=(_,e)=>{
            if(selection is null||Busy){e.Handled=true;return;}
            var m=Files.ContextMenu;m.Items.Clear();
            foreach(var b in new[]{Enter,DownloadBtn,CopySource,Cut,Rename,Delete,Restore}){
                if(b.Visibility!=Visibility.Visible)continue;
                var item=new MenuItem{Header=b.Content,Style=(Style)FindResource("FrostItem")};
                item.Click+=(_,_)=>b.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                m.Items.Add(item);
            }
        };
        RefreshUi();
    }
    void StorageText()
    {
        if(listing is null)return;
        double used=Math.Clamp(1.0-(double)listing.Free/Math.Max(listing.Total,1),0,1);
        Disk.Width=Track.ActualWidth;
        Used.Text=used.ToString("P0");
        Go(FillScale,ScaleTransform.ScaleXProperty,used,550,false,FillScale.ScaleX==1?0:FillScale.ScaleX);
        Storage.Text=$"{Remote.Bytes(listing.Free)} von {Remote.Bytes(listing.Total)} frei";
    }
    void RefreshUi()
    {
        var root=folder.Split('/')[0];
        Highlight();
        Heading.Text=TitleOf(folder.Split('/').Last());
        Title=$"{Heading.Text} — Luma Server";
        Subtitle.Text=folder.Contains('/')?Trail(folder):root switch{
            "live"=>"Quellordner der laufenden Anwendungen",
            "staging"=>"Gesicherte Quellordner auf dem KVM",
            "trash"=>"Gelöschte Dateien und Projekte wiederherstellen",
            _=>"Dateien und Ordner auf deinem KVM"};
        Subtitle.ToolTip=Subtitle.Text;
        Back.IsEnabled=history.Count>0;
        Up.IsEnabled=folder.Contains('/');
        UploadFiles.Visibility=UploadFolder.Visibility=Folder.Visibility=ShowIf(CanWrite);
        ReadOnlyMark.Visibility=ShowIf(!Bin&&!CanWrite);
        Paste.Visibility=ShowIf(CanWrite&&move!=null);
        ClearCut.Visibility=ShowIf(move!=null&&!Busy);
        // Keep the action row compact on smaller displays while moving a file.
        if(move!=null)UploadFiles.Visibility=UploadFolder.Visibility=Visibility.Collapsed;
        DateLabel.Text=Bin?"Gelöscht":"Geändert";
        Toolbar.IsEnabled=Sidebar.IsEnabled=Actions.IsEnabled=Files.IsEnabled=Search.IsEnabled=!Busy;
        Folder.IsEnabled=UploadFiles.IsEnabled=UploadFolder.IsEnabled=listing!=null;
        CancelWork.Visibility=ShowIf(Busy);
        Bar.Visibility=Busy?Visibility.Visible:Visibility.Hidden;
        if(listing!=null){
            ProjectCount.Text=listing.Projects.ToString();LiveCount.Text=listing.Live.ToString();
            StageCount.Text=listing.Staging.ToString();
            StorageText();
        }
        UpdateActions();
        EmptyState();
    }
    void UpdateActions()
    {
        Actions.Visibility=ShowIf(selection!=null);
        if(selection is not Entry f)return;
        SelectionName.Text=Bin?Trail(f.Location)+ "  ›  "+f.Name:f.Name;
        SelectionName.ToolTip=SelectionName.Text;
        Enter.Content=f.Dir?"Öffnen":CanWrite?"Bearbeiten":"Vorschau";
        CopySource.Visibility=ShowIf(!CanWrite&&!Bin);
        Enter.Visibility=DownloadBtn.Visibility=ShowIf(!Bin);
        Cut.Visibility=Rename.Visibility=Delete.Visibility=ShowIf(CanWrite);
        Restore.Visibility=ShowIf(Bin);
    }
    void EmptyState()
    {
        bool empty=Files.Items.Count==0;
        Headers.Visibility=ShowIf(!empty);
        Empty.Visibility=ShowIf(empty&&!Busy);
        bool filter=Search.Text.Length>0, missing=listing==null;
        Choose.Visibility=ShowIf(!filter&&!missing&&CanWrite);
        Art.Visibility=ShowIf(!filter&&!missing&&CanWrite);
        EmptyTitle.Text=missing?"Keine Ordnerliste":filter?"Keine Treffer":Bin?"Papierkorb ist leer":
            folder=="projects"?"Dein erstes Projekt":"Dieser Ordner ist leer";
        EmptyText.Text=missing?"Mit F5 erneut verbinden.":filter?"Versuche einen anderen Suchbegriff.":Bin?"Entfernte Elemente erscheinen hier.":
            CanWrite?"Ziehe Dateien oder einen ganzen Projektordner hierher.":"Keine sichtbaren Dateien.";
        ItemCount.Text=listing==null?"":Files.Items.Count==1?"1 Element":$"{Files.Items.Count} Elemente";
    }
    void Display()
    {
        var q=Search.Text.Trim();
        Files.ItemsSource=listing?.Items.Where(f=>f.Name.Contains(q,StringComparison.CurrentCultureIgnoreCase)).ToList();
        Hint.Visibility=ShowIf(Search.Text.Length==0);
        EmptyState();
    }
    void Say(string s,bool error=false){Status.Text=s;Status.Foreground=ColorOf(error?"#FFB398":"#ADC5D3");}
    void Link(bool online)
    {
        Led.Fill=ColorOf(online?"#67E8BE":"#FFAD89");
        Fade(Connection,1,230,.38);
        Connection.Text=online?"Verbunden":"Verbindung prüfen";
    }
    async Task Run(string message,Func<CancellationToken,Task> job)
    {
        if(Busy)return;
        using var cts=new CancellationTokenSource();
        work=cts;Bar.IsIndeterminate=true;Say(message);RefreshUi();
        try{await job(cts.Token);}
        catch(Exception ex){
            if(cts.IsCancellationRequested)Say("Vorgang abgebrochen. F5 aktualisiert die Ansicht.");
            else{
                if(ex.Message.Contains("SSH")||ex.Message.Contains("Server-Schlüssel"))Link(false);
                Say(ex.Message,true);
            }
        }finally{work=null;RefreshUi();}
    }
    async Task Fetch(string path,CancellationToken ct,bool remember,string? notice=null)
    {
        var result=await Task.Run(()=>remote.List(path,ct),ct);
        ct.ThrowIfCancellationRequested();
        if(path!=folder){
            if(remember)history.Push(folder);
            Search.Clear();folder=path;
        }
        listing=result;Display();Link(true);
        Reveal(TitleGroup,8,255);Reveal(BrowserBody,16,345);
        Say(notice??(move is {} m?$"{m.key}  ·  Zielordner wählen und einfügen":
            CanWrite?"Dateien per Drag & Drop hinzufügen":Bin?"Wähle ein Element zum Wiederherstellen.":"Lesemodus   ·   Öffnen oder auf den PC herunterladen"));
    }
    async Task Load(string path,bool remember=true)
    {
        if(Busy)return;
        destination=path;
        try{await Run("Ordner wird geladen …",ct=>Fetch(path,ct,remember));}
        finally{destination=null;Highlight();}
    }
    async void Navigate(object s,RoutedEventArgs e)
    {
        var dest=(string)((Button)s).Tag;
        if(dest is "LUMA_DASHBOARD_URL" or "LUMA_SITE_URL"){
            if(!Uri.TryCreate(Environment.GetEnvironmentVariable(dest),UriKind.Absolute,out var link)
                || link.Scheme!=Uri.UriSchemeHttps || link.UserInfo.Length!=0 || link.Host.Length==0){
                Say($"Bitte eine HTTPS-Adresse in {dest} hinterlegen.",true);
                return;
            }
            try{Process.Start(new ProcessStartInfo(link.AbsoluteUri){UseShellExecute=true});}
            catch{Say("Browser konnte nicht geöffnet werden.",true);}return;
        }
        await Load(dest);
    }
    async void GoBack(object? s,RoutedEventArgs? e)
    {
        if(!Busy&&history.TryPeek(out var prev)){
            await Load(prev,false);if(folder==prev)history.Pop();RefreshUi();
        }
    }
    async void GoUp(object? s,RoutedEventArgs? e){if(folder.LastIndexOf('/') is int i && i>0)await Load(folder[..i]);}
    async void Reload(object? s,RoutedEventArgs? e)=>await Load(folder,false);
    void Filter(object s,TextChangedEventArgs e){if(Files!=null)Display();}
    void Selected(object s,SelectionChangedEventArgs e)=>UpdateActions();
    void SelectRight(object s,MouseButtonEventArgs e)
    {
        if(ItemsControl.ContainerFromElement(Files,e.OriginalSource as DependencyObject) is ListBoxItem row)row.IsSelected=true;
        else Files.UnselectAll();
    }
    void DoubleClick(object s,MouseButtonEventArgs e){
        if(e.ChangedButton==MouseButton.Left && ItemsControl.ContainerFromElement(Files,e.OriginalSource as DependencyObject) is ListBoxItem)
            OpenSelected(s,e);
    }
    async void OpenSelected(object? s,RoutedEventArgs? e)
    {
        if(Busy||selection is not Entry f)return;
        if(Bin){RestoreClick(s,e);return;}
        if(f.Dir){await Load(folder+"/"+f.Key);return;}
        await Run("Lade Vorschau …",async ct=>{
            var data=await Task.Run(()=>remote.Query(new{op="preview",path=folder,name=f.Key},ct));
            var original=data.GetProperty("text").GetString()??"";
            var edited=Prompt(f.Name,CanWrite?"UTF-8   ·   Die vorherige Version landet beim Speichern im Papierkorb.":"Textvorschau   ·   Schreibgeschützt",null,CanWrite?"Speichern":"Schließen",original,CanWrite);
            if(CanWrite&&edited!=null&&edited.ReplaceLineEndings()!=original.ReplaceLineEndings()){
                Say("Speichere Datei …");
                await Task.Run(()=>remote.SaveText(folder,f.Key,data,edited,ct),ct);
                await Fetch(folder,ct,false,"Gespeichert. Die vorherige Version liegt im Papierkorb.");
            }else Say("Datei unverändert.");
        });
    }
    string? Prompt(string title,string text,string? value,string action,string? preview=null,bool edit=false)
    {
        var dlg=new Window{Owner=this,Width=preview==null?490:Math.Min(ActualWidth-60,850),Height=preview==null?294:Math.Min(ActualHeight-60,605),MinHeight=265,MinWidth=405,
            Background=ColorOf("#172632"),Foreground=Brushes.White,Title=title,ShowInTaskbar=false,WindowStartupLocation=WindowStartupLocation.CenterOwner,
            ResizeMode=preview==null?ResizeMode.NoResize:ResizeMode.CanResize,FontFamily=FontFamily,FontSize=14};
        WindowChrome.SetWindowChrome(dlg,new WindowChrome{CaptionHeight=58,GlassFrameThickness=new Thickness(0),ResizeBorderThickness=new Thickness(preview==null?0:6),UseAeroCaptionButtons=false});
        var root=new Grid{ClipToBounds=true};
        root.Children.Add(new Glass{CanvasOnly=true});
        var surface=new Glass{Dense=true,Radius=25,Margin=new Thickness(10)};
        root.Children.Add(surface);
        var dock=new DockPanel{Margin=new Thickness(34,24,34,29)};
        var caption=new DockPanel{Margin=new Thickness(0,0,0,12)};
        var close=new Button{Content="\uE8BB",Style=(Style)FindResource("IconBtn"),ToolTip="Schließen"};
        WindowChrome.SetIsHitTestVisibleInChrome(close,true);
        close.Click+=(_,_)=>dlg.DialogResult=false;
        DockPanel.SetDock(close,Dock.Right);caption.Children.Add(close);
        caption.Children.Add(new TextBlock{Text=title,FontSize=21,FontWeight=FontWeights.SemiBold,TextTrimming=TextTrimming.CharacterEllipsis,VerticalAlignment=VerticalAlignment.Center,ToolTip=title});
        DockPanel.SetDock(caption,Dock.Top);dock.Children.Add(caption);
        var buttons=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right};
        var ok=new Button{Content=action,IsDefault=true,Style=(Style)FindResource("MainBtn")};
        var cancel=new Button{Content="Abbrechen",IsCancel=true,Style=(Style)FindResource("Plain"),Margin=new Thickness(0,0,9,0)};
        if(preview==null||edit)buttons.Children.Add(cancel);buttons.Children.Add(ok);
        dock.Children.Add(buttons);DockPanel.SetDock(buttons,Dock.Bottom);
        var label=new TextBlock{Text=text,TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,0,0,12),FontSize=14,Foreground=ColorOf("#DFEDFA"),MaxHeight=80,ToolTip=text,TextTrimming=TextTrimming.CharacterEllipsis};
        dock.Children.Add(label);DockPanel.SetDock(label,Dock.Top);
        var input=new TextBox{Text=preview??value??"",IsReadOnly=preview!=null,Foreground=Brushes.White,Background=Brushes.Transparent,SelectionBrush=ColorOf("#35CAB9"),
            BorderThickness=new Thickness(0),Padding=new Thickness(11),CaretBrush=Brushes.White,VerticalAlignment=preview==null?VerticalAlignment.Top:VerticalAlignment.Stretch};
        if(preview!=null){
            input.IsReadOnly=!edit;input.AcceptsTab=true;ok.IsDefault=false;
            input.FontFamily=new FontFamily("Consolas");input.FontSize=13;input.AcceptsReturn=true;
            input.HorizontalScrollBarVisibility=input.VerticalScrollBarVisibility=ScrollBarVisibility.Auto;
        }
        if(value!=null||preview!=null){
            var field=new Border{Child=input,CornerRadius=new CornerRadius(14),BorderThickness=new Thickness(1),Margin=new Thickness(0,0,0,14),BorderBrush=(Brush)FindResource("Edge"),Background=ColorOf("#6F091827"),VerticalAlignment=input.VerticalAlignment};
            input.GotKeyboardFocus+=(_,_)=>field.BorderBrush=(Brush)FindResource("Mint");
            input.LostKeyboardFocus+=(_,_)=>field.BorderBrush=(Brush)FindResource("Edge");
            dock.Children.Add(field);
        }
        ok.Click+=(_,_)=>{if(value==null||!string.IsNullOrWhiteSpace(input.Text))dlg.DialogResult=true;};
        if(edit)dlg.PreviewKeyDown+=(_,e)=>{if(e.Key==Key.S&&Keyboard.Modifiers.HasFlag(ModifierKeys.Control)){e.Handled=true;dlg.DialogResult=true;}};
        root.Children.Add(dock);dlg.Content=root;
        dlg.Loaded+=(_,_)=>{Reveal(dock,16,280);if(value!=null){input.Focus();input.SelectAll();}else if(preview==null)cancel.Focus();};
        if(sampling){
            dlg.WindowStartupLocation=WindowStartupLocation.Manual;dlg.Left=-20000;dlg.Top=-20000;dlg.ShowActivated=false;
            dlg.ContentRendered+=(_,_)=>dlg.DialogResult=false;
        }
        return dlg.ShowDialog()==true?(edit?input.Text:input.Text.Trim()):null;
    }
    async void CopySourceClick(object? s,RoutedEventArgs? e)
    {
        if(CanWrite||Bin||Busy||selection is not Entry f)return;
        var to=Prompt("Arbeitskopie erstellen","Name der Kopie in „Meine Projekte“. Die laufende Anwendung bleibt unverändert. Abhängigkeiten und ausgeblendete Dateien werden ausgelassen.",f.Name,"Kopieren");
        if(to!=null)await Change(new{op="copy",path=folder,name=f.Key,to},"Kopie in „Meine Projekte“ erstellt.");
    }
    Task Change(object request,string notice,bool justPasted=false)=>Run("Speichere Änderung …",async ct=>{
        var result=await Task.Run(()=>remote.Query(request,ct),ct);
        if(!result.GetProperty("ok").GetBoolean())throw new IOException("Änderung nicht bestätigt.");
        if(justPasted)move=null;
        Search.Clear();
        var go=result.TryGetProperty("folder",out var place)?place.GetString()!:folder;
        await Fetch(go,ct,true,notice);
    });
    async void MakeFolder(object? s,RoutedEventArgs? e)
    {
        if(!CanWrite||Busy||listing==null)return;
        var name=Prompt("Neuer Ordner","Wie soll der neue Ordner heißen?","Neuer Ordner","Erstellen");
        if(name is not null)await Change(new{op="mkdir",path=folder,name},"Ordner erstellt.");
    }
    async void RenameClick(object? s,RoutedEventArgs? e)
    {
        if(!CanWrite||Busy||selection is not Entry f)return;
        var to=Prompt("Umbenennen","Neuer Name",f.Name,"Umbenennen");
        if(to!=null&&to!=f.Name)await Change(new{op="rename",path=folder,name=f.Key,to},"Umbenannt.");
    }
    async void TrashClick(object? s,RoutedEventArgs? e)
    {
        if(!CanWrite||Busy||selection is not Entry f)return;
        if(Prompt("Papierkorb",$"„{f.Name}“ in den Papierkorb verschieben? Du kannst das Element später wiederherstellen.",null,"Verschieben")!=null)
            await Change(new{op="trash",path=folder,name=f.Key},"In den Papierkorb verschoben.");
    }
    async void RestoreClick(object? s,RoutedEventArgs? e)
    {
        if(Bin&&!Busy&&selection is Entry f)await Change(new{op="restore",path=folder,name=f.Key},"Wiederhergestellt.");
    }
    void CutClick(object? s,RoutedEventArgs? e)
    {
        if(CanWrite&&!Busy&&selection is Entry f){
            move=(folder,f.Key);Say(f.Name+"   ·   Zielordner wählen und einfügen");RefreshUi();
        }
    }
    async void PasteClick(object? s,RoutedEventArgs? e)
    {
        if(CanWrite&&!Busy&&move is {} m)await Change(new{op="move",path=folder,name=m.key,from=m.path},"Verschoben.",true);
    }
    void ClearClick(object? s,RoutedEventArgs? e){move=null;Say("Verschieben abgebrochen.");RefreshUi();}
    void CancelClick(object? s,RoutedEventArgs? e)=>work?.Cancel();
    IProgress<Transfer> ProgressFor(CancellationToken ct)=>new Progress<Transfer>(p=>{
        if(ct.IsCancellationRequested||work?.Token!=ct)return;
        Bar.IsIndeterminate=p.Total==0;
        if(p.Total>0)Bar.Value=100.0*p.Sent/p.Total;
        Say($"{Remote.Bytes(p.Sent)}{(p.Total>0?" / "+Remote.Bytes(p.Total):"")}    ·    {p.Name}");
    });
    async void FilesClick(object s,RoutedEventArgs e)
    {
        var picker=new OpenFileDialog{Title="Dateien hochladen",Multiselect=true,CheckFileExists=true};
        if(picker.ShowDialog(this)==true)await Upload(picker.FileNames);
    }
    async void FolderClick(object s,RoutedEventArgs e)
    {
        var picker=new OpenFolderDialog{Title="Projektordner hochladen",Multiselect=true};
        if(picker.ShowDialog(this)==true)await Upload(picker.FolderNames);
    }
    void Dragging(object s,DragEventArgs e)
    {
        bool can=CanWrite&&!Busy&&listing!=null&&e.Data.GetDataPresent(DataFormats.FileDrop);
        e.Effects=can?DragDropEffects.Copy:DragDropEffects.None;e.Handled=true;
        DropZone.Visibility=ShowIf(can);
    }
    void Leaving(object s,DragEventArgs e)=>DropZone.Visibility=Visibility.Collapsed;
    async void Dropped(object s,DragEventArgs e)
    {
        DropZone.Visibility=Visibility.Collapsed;e.Handled=true;
        if(e.Data.GetData(DataFormats.FileDrop) is string[] paths)await Upload(paths);
    }
    Task Upload(string[] paths)=>Run("Bereite Upload vor …",async ct=>{
        if(!CanWrite||listing==null)throw new IOException("Bitte zuerst „Meine Projekte“ öffnen.");
        var plan=await Task.Run(()=>Remote.Prepare(paths,true,ct),ct);
        bool hasEnv=plan.Files.Any(i=>Path.GetFileName(i.Full).StartsWith(".env",StringComparison.OrdinalIgnoreCase));
        var intro=plan.Roots.Length==1?"„"+plan.Roots[0]+"“":plan.Roots.Length+" Elemente";
        var warn=hasEnv?" Enthält .env-Dateien. Der Serverbesitzer kann sie lesen.":"";
        var skip=plan.Skipped>0?$" {plan.Skipped} lokale Abhängigkeitsordner oder Verweise übersprungen.":"";
        if(Prompt("Upload bestätigen",$"{intro} ({Remote.Bytes(plan.Size)}) nach {Trail(folder)} kopieren?{warn}{skip}",null,"Hochladen")==null){
            Say("Upload abgebrochen.");return;
        }
        var progress=ProgressFor(ct);
        Say("Übertrage Dateien …");
        await Task.Run(()=>remote.Upload(folder,plan,progress,ct),ct);
        Search.Clear();
        await Fetch(folder,ct,false,$"Hochgeladen   ·   {plan.Files.Count} Elemente   ·   {Remote.Bytes(plan.Size)}"+skip);
    });
    async void DownloadClick(object? s,RoutedEventArgs? e)
    {
        if(Bin||Busy||selection is not Entry f)return;
        var picker=new OpenFolderDialog{Title="Speicherort für "+f.Name};
        if(picker.ShowDialog(this)!=true)return;
        var target=picker.FolderName;
        await Run("Lade auf den PC …",async ct=>{
            var progress=ProgressFor(ct);
            await Task.Run(()=>remote.Download(folder,f,target,progress,ct),ct);
            Say("Gespeichert in "+target);
        });
    }
    void KeyPressed(object s,KeyEventArgs e)
    {
        if(e.Key==Key.Escape){
            if(Busy)work?.Cancel();
            else if(move!=null)ClearClick(null,null);
            else{Search.Clear();Files.UnselectAll();Files.Focus();}
            e.Handled=true;return;
        }
        if(Busy)return;
        var ctrl=Keyboard.Modifiers.HasFlag(ModifierKeys.Control);
        if(ctrl&&e.Key==Key.F){Search.Focus();Search.SelectAll();e.Handled=true;return;}
        if(e.Key==Key.F5){Reload(null,null);e.Handled=true;return;}
        if(Search.IsKeyboardFocusWithin)return;
        switch(e.Key){
            case Key.Back:GoUp(null,null);break;
            case Key.Enter:OpenSelected(null,null);break;
            case Key.F2:RenameClick(null,null);break;
            case Key.Delete:TrashClick(null,null);break;
            case Key.N when ctrl&&Keyboard.Modifiers.HasFlag(ModifierKeys.Shift):MakeFolder(null,null);break;
            case Key.X when ctrl:CutClick(null,null);break;
            case Key.V when ctrl:PasteClick(null,null);break;
            default:return;
        }
        e.Handled=true;
    }
    void Minimize(object s,RoutedEventArgs e)=>WindowState=WindowState.Minimized;
    void Maximize(object s,RoutedEventArgs e)=>WindowState=WindowState==WindowState.Maximized?WindowState.Normal:WindowState.Maximized;
    void CloseWindow(object s,RoutedEventArgs e)=>Close();
    void ClosingApp(object? s,CancelEventArgs e)
    {
        if(Busy){work?.Cancel();e.Cancel=true;Say("Der laufende Vorgang wird abgebrochen.");}
    }
}
