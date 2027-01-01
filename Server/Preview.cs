using System.Windows;
using System.IO;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace LumaServer;
public partial class MainWindow
{
    // Preview uses only local sample entries. Never contact SSH, show the host
    // address, or include names from a real remote directory in a visual test.
    internal async Task Render(string output,bool movie)
    {
        if(!sampling)throw new InvalidOperationException();
        WindowStartupLocation=WindowStartupLocation.Manual;
        ShowInTaskbar=false;ShowActivated=false;
        Left=-20000;Top=-20000;Width=1096;Height=706;Show();
        void Sample(string page,params string[] items)
        {
            folder=page;
            listing=new Listing(items.Select((n,i)=>new Entry(n,n,!n.Contains('.'),32100+i*218674,1797878740-18578*i)).ToList(),
                256L<<30,158L<<30,5,2,18,30560);
            Link(true);Display();RefreshUi();
            Say(CanWrite?"Dateien per Drag & Drop hinzufügen":"Lesemodus   ·   Öffnen oder auf den PC herunterladen");
        }
        async Task Shot(string name){
            await Dispatcher.InvokeAsync(UpdateLayout,System.Windows.Threading.DispatcherPriority.ApplicationIdle);
            var view=(FrameworkElement)Content;
            var target=new RenderTargetBitmap((int)view.ActualWidth,(int)view.ActualHeight,96,96,PixelFormats.Pbgra32);
            target.Render(view);
            var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(target));
            using var png=File.Create(Path.Combine(output,"Server-"+name+".png"));enc.Save(png);
        }
        if(movie)
        {
            // Fixed time steps for the same springs and controls used in the real window.
            Sample("projects");ProjectCount.Text="0";
            var nav=NavShift;
            void Entrance(FrameworkElement el,int frame,int duration,double height){
                var p=Math.Clamp((double)frame/duration,0,1);
                el.RenderTransform=new TranslateTransform(0,(1-Spring.Ease(p))*height);
                el.Opacity=Ease.Ease(Math.Min(1,1.3*p));
            }
            for(int i=0;i<270;i++){
                switch(i){
                    case 75: Sample("projects","Aurora","Luma Studio","Orbit","cover.png","release.zip");break;
                    case 101:Files.SelectedIndex=0;break;
                    case 143:Sample("live","Dashboard","Lobbies");break;
                    case 183:Files.SelectedIndex=1;break;
                    case 218:Sample("staging","Atlas","Beacon","Cloud Studio","Flux","Horizon","Neon","Studio");break;
                }
                Entrance(Rail,i,24,22);Entrance(StorageTile,i,29,30);Entrance(Workspace,i,27,34);
                var elapsed=i>=218?i-218:i>=143?i-143:i>=75?i-75:i;
                if(i>=75){
                    Entrance(TitleGroup,elapsed,16,8);
                    Entrance(BrowserBody,elapsed,21,16);
                }
                if(i>=101)Entrance(Actions,i>=183?i-183:i-101,17,16);
                FillScale.ScaleX=(98.0/256)*Ease.Ease(Math.Min(1,i/33.0));
                FolderLift.Y=-8*Spring.Ease(Math.Clamp((i-24)/18.0,0,1))+8*Spring.Ease(Math.Clamp((i-53)/21.0,0,1));
                if(i>=143){
                    nav.Y=(i>=218?48:0)+48*Spring.Ease(Math.Min(1,elapsed/19.0));
                    NavScale.ScaleX=.91+.09*Spring.Ease(Math.Min(1,elapsed/20.0));
                }
                Glow.Opacity=.82;
                LightPos.X=375+372*Math.Sin(i*.034);LightPos.Y=140+148*Math.Cos(i*.048);
                await Shot(i.ToString("D3"));
            }
            return;
        }
        Sample("projects");ProjectCount.Text="0";await Shot("Start");
        Sample("projects","Aurora","Luma Studio","Orbit","cover.png","release.zip");Files.SelectedIndex=0;
        await Shot("Projekte");
        Search.Text="orbit";if(Files.Items.Count!=1)throw new Exception("Filter");Search.Clear();
        Sample("live","Dashboard","Lobbies");Files.SelectedIndex=0;await Shot("Live");
        Sample("staging",Enumerable.Range(1,18).Select(i=>$"Studio {i:D2}").ToArray());
        Files.SelectedIndex=3; Width=912;Height=600;await Shot("Kompakt");
        Sample("trash");await Shot("Papierkorb");
        Sample("projects");await Shot("Leer-klein");
        // Exercise real WPF template transforms and spring clocks on the hidden UI.
        sampling=false;
        Respond(Projects,true);
        if(Projects.Template.FindName("spring",Projects) is not ScaleTransform zoom||zoom.IsFrozen)throw new Exception("Inaktive Glasanimation");
        Highlight();Reveal(Workspace,25,240);Sample("live","Dashboard");
        await Task.Delay(420);
        if(Math.Abs(NavShift.Y-48)>.1||Workspace.Opacity<.999)throw new Exception("Übergang nicht abgeschlossen");
        sampling=true;
        Prompt("Neuer Ordner","Wie soll der neue Ordner heißen?","Neuer Ordner","Erstellen");
        Prompt("Editor","UTF-8",null,"Speichern","Test",true);
    }
}
