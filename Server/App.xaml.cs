using System.Windows;
using System.IO;
using System.Globalization;
namespace LumaServer;
public partial class App : Application
{
    protected override async void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        CultureInfo.CurrentCulture=CultureInfo.GetCultureInfo("de-DE");
        bool check=e.Args.Length>0 && e.Args[0] is "--preview" or "--preview-motion";
        if(check && e.Args.Length!=2){Shutdown(2);return;}
        try{
            var window=new MainWindow(check);
            if(check){
                ShutdownMode=ShutdownMode.OnExplicitShutdown;
                Directory.CreateDirectory(e.Args[1]);
                await window.Render(e.Args[1],e.Args[0]=="--preview-motion");
                Shutdown(0);
            }else window.Show();
        }catch(Exception ex){
            if(check)File.WriteAllText(Path.Combine(e.Args[1],"error.log"),ex.ToString());
            else MessageBox.Show(ex.Message,"Luma Server",MessageBoxButton.OK,MessageBoxImage.Warning);
            Shutdown(1);
        }
    }
}
