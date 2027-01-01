using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;

namespace LumaServer;

// All panes sample the same window-space photograph. The fine detail is only
// visible through the thin, refracted meniscus. Resizing reuses both bitmaps.
public sealed class Glass : FrameworkElement
{
    static BitmapSource Decode(int width)
    {
        var image=new BitmapImage();
        image.BeginInit();
        image.UriSource=new Uri("pack://application:,,,/Brandung.png");
        image.CacheOption=BitmapCacheOption.OnLoad;
        image.DecodePixelWidth=width;
        image.EndInit();
        image.Freeze();
        return image;
    }
    static readonly Lazy<BitmapSource> Photo=new(()=>Decode(2048));
    static readonly Lazy<BitmapSource> Haze=new(()=>Decode(46));
    public double Radius {get;set;}=30;
    public bool Dense {get;set;}
    public bool CanvasOnly {get;set;}
    public Glass()
    {
        IsHitTestVisible=false;
        RenderOptions.SetBitmapScalingMode(this,BitmapScalingMode.Linear);
        Loaded+=(_,_)=>InvalidateVisual();
    }
    static Color C(string value)=>(Color)ColorConverter.ConvertFromString(value);
    static LinearGradientBrush Blend(params (string color,double at)[] stops)
    {
        var b=new LinearGradientBrush{StartPoint=new Point(.1,0),EndPoint=new Point(.86,1)};
        foreach(var (color,at) in stops)b.GradientStops.Add(new GradientStop(C(color),at));
        b.Freeze();
        return b;
    }
    static readonly Brush Rim=Blend(("#EAFFFFFF",0),("#56E0F5FF",.2),("#25ECFFFF",.44),("#56CCF9FF",.85),("#BCFFFFFF",1));
    static readonly Brush Tint=Blend(("#7B183348",0),("#98132135",.45),("#AC0A172C",1));
    static readonly Brush Ink=Blend(("#A312253B",0),("#B50E1D2D",.46),("#BE0A1627",1));
    static readonly Brush Shade=Blend(("#64102135",0),("#22051425",.48),("#75071828",1));
    static readonly Brush Light=Blend(("#35EEFFFF",0),("#09CBEBFF",.26),("#02DCFAFF",.72),("#17D1F8FF",1));
    static readonly Brush Inner=Blend(("#66FFFFFF",0),("#10FFFFFF",.3),("#09FFFFFF",.76),("#45AAFFEE",1));
    protected override void OnRender(DrawingContext dc)
    {
        base.OnRender(dc);
        var viewport=Window.GetWindow(this)?.Content as FrameworkElement;
        if(viewport==null||ActualWidth<4||ActualHeight<4)return;
        var origin=TranslatePoint(new Point(),viewport);
        var size=new Rect(0,0,ActualWidth,ActualHeight);
        var photo=Photo.Value;
        double scale=Math.Max(viewport.ActualWidth/photo.PixelWidth,viewport.ActualHeight/photo.PixelHeight);
        double w=photo.PixelWidth*scale, h=photo.PixelHeight*scale;
        if(w<=0||h<=0)return;
        var bg=new Rect((viewport.ActualWidth-w)/2-origin.X,(viewport.ActualHeight-h)/2-origin.Y,w,h);
        if(CanvasOnly){
            dc.PushClip(new RectangleGeometry(size));
            dc.DrawImage(photo,bg);
            dc.DrawRectangle(Shade,null,size);
            dc.Pop();
            return;
        }
        // Draw the edge in concentric strips. Refraction falls towards the
        // centre. Clip the strips to avoid painting the full image repeatedly.
        RectangleGeometry Inside(double inset){
            var q=size;q.Inflate(-inset,-inset);
            return new RectangleGeometry(q,Radius-inset,Radius-inset);
        }
        var body=Inside(.6);
        for(int i=1;i<=5;i++){
            var bounds=size;bounds.Inflate(1.3*i,1.3*i);bounds.Offset(0,1.6*i);
            dc.DrawRoundedRectangle(new SolidColorBrush(Color.FromArgb((byte)(13-i*2),0,8,18)),null,bounds,Radius+1.3*i,Radius+1.3*i);
        }
        double bevel=Math.Min(8,Math.Min(ActualHeight,ActualWidth)/8);
        for(int i=0;i<5;i++){
            double d=.6+i*(bevel-.6)/5, t=1-i/5.0;
            var edge=new CombinedGeometry(GeometryCombineMode.Exclude,Inside(d),Inside(d+(bevel-.6)/5+.35));
            var area=bg;
            var zoom=1+.14*t*t*t;
            area.Scale(zoom,zoom);
            area.Offset((1-zoom)*ActualWidth/2,(1-zoom)*ActualHeight/2);
            dc.PushClip(edge);
            dc.DrawImage(photo,area);
            dc.DrawGeometry(new SolidColorBrush(Color.FromArgb((byte)(80+26*i),12,32,49)),null,edge);
            dc.Pop();
        }
        var interior=Inside(bevel-.55);
        dc.PushClip(interior);
        dc.DrawImage(Haze.Value,bg);
        dc.DrawGeometry(Dense?Ink:Tint,null,interior);
        dc.Pop();
        dc.DrawGeometry(Light,new Pen(Rim,1.15),body);
        dc.DrawGeometry(null,new Pen(Inner,1.25),Inside(2.4));
    }
}

public partial class MainWindow
{
    static bool Still(){
        try{
            var file=System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"LumaDesktop","desktop.ini.txt");
            return System.IO.File.Exists(file)&&System.IO.File.ReadLines(file).FirstOrDefault() is {Length:>=3} line&&line[2]=='1';
        }catch(System.IO.IOException){return false;}catch(UnauthorizedAccessException){return false;}
    }
    readonly bool reduceMotion=Still();
    bool motion=>SystemParameters.ClientAreaAnimation&&!SystemParameters.HighContrast&&!reduceMotion;
    bool sampling;
    bool animate=>motion&&!sampling;
    static readonly IEasingFunction Ease=new CubicEase{EasingMode=EasingMode.EaseOut};
    static readonly IEasingFunction Spring=new BackEase{Amplitude=.52,EasingMode=EasingMode.EaseOut};
    void Go(Animatable target,DependencyProperty key,double end,int ms,bool spring=false,double? from=null)
    {
        var start=from??(double)target.GetValue(key);
        target.BeginAnimation(key,null);
        target.SetValue(key,end);
        if(!animate||Math.Abs(end-start)<.001)return;
        target.BeginAnimation(key,new DoubleAnimation(start,end,TimeSpan.FromMilliseconds(ms)){
            EasingFunction=spring?Spring:Ease,FillBehavior=FillBehavior.Stop
        });
    }
    void Fade(UIElement el,double end,int ms,double? start=null)
    {
        double old=start??el.Opacity;
        el.BeginAnimation(OpacityProperty,null);
        el.Opacity=end;
        if(!animate||Math.Abs(end-old)<.002)return;
        el.BeginAnimation(OpacityProperty,new DoubleAnimation(old,end,TimeSpan.FromMilliseconds(ms)){
            EasingFunction=Ease,FillBehavior=FillBehavior.Stop
        });
    }
    void Reveal(FrameworkElement el,double offset,int duration)
    {
        var shift=new TranslateTransform();
        el.RenderTransform=shift;
        Go(shift,TranslateTransform.YProperty,0,duration,true,offset);
        Fade(el,1,duration*3/4,0);
    }
    void InitializeGlass()
    {
        Loaded+=(_,_)=>{
            Reveal(Rail,22,400);
            Reveal(StorageTile,30,485);
            Reveal(Workspace,34,450);
            Highlight();
        };
        Desk.SizeChanged+=(_,_)=>{
            foreach(var pane in new[]{Backdrop,NavGlass,StorageGlass,MainGlass})pane.InvalidateVisual();
        };
        Desk.MouseMove+=(_,e)=>{
            if(!animate)return;
            var p=e.GetPosition(Desk);
            if(Math.Abs(p.X-LightPos.X-200)+Math.Abs(p.Y-LightPos.Y-150)<1.5)return;
            LightPos.X=p.X-200;LightPos.Y=p.Y-150;
        };
        Desk.MouseEnter+=(_,_)=>{if(animate)Fade(Glow,.85,180);};
        Desk.MouseLeave+=(_,_)=>Fade(Glow,0,240);
        Actions.IsVisibleChanged+=(_,_)=>{if(Actions.IsVisible)Reveal(Actions,16,285);};
        DropZone.IsVisibleChanged+=(_,_)=>{if(DropZone.IsVisible)Reveal(DropZone,10,205);};
        Empty.IsVisibleChanged+=(_,_)=>{if(Empty.IsVisible)Reveal(Empty,14,330);};
        Choose.MouseEnter+=(_,_)=>Go(FolderLift,TranslateTransform.YProperty,-8,300,true);
        Choose.MouseLeave+=(_,_)=>Go(FolderLift,TranslateTransform.YProperty,0,350,true);
        Search.GotKeyboardFocus+=(_,_)=>Fade(SearchLight,1,145);
        Search.LostKeyboardFocus+=(_,_)=>Fade(SearchLight,0,220);
    }
    string? lastRoot;
    void Highlight()
    {
        var root=(destination??folder).Split('/')[0];
        var current=root switch{"live"=>Live,"staging"=>Staging,"trash"=>TrashNav,_=>Projects};
        foreach(var b in new[]{Projects,Live,Staging,TrashNav})
            b.Foreground=ColorOf(b==current?"#D6FFF7":"#EEF6FF");
        if(lastRoot==root)return;
        int idx=Array.IndexOf(new[]{Projects,Live,Staging,TrashNav},current);
        Go(NavShift,TranslateTransform.YProperty,idx*48,320,true);
        Go(NavScale,ScaleTransform.ScaleXProperty,1,330,true,.91);
        lastRoot=root;
    }
    // Opacity and transforms leave the layout and scroll virtualization intact.
    void PressButton(object sender,MouseButtonEventArgs e)
    {
        if(sender is not Button button)return;
        var down=e.ButtonState==MouseButtonState.Pressed;
        Respond(button,down);
    }
    void React(object sender,MouseEventArgs e)
    {
        if(sender is Control c)Respond(c,c is Button b&&b.IsPressed);
    }
    void Respond(Control c,bool pressed)
    {
        if(c.Template==null)return;
        var hover=c.IsMouseOver&&c.IsEnabled;
        var down=pressed&&hover;
        if(c.Template.FindName("hover",c) is FrameworkElement wash)
            Fade(wash,hover?1:0,hover?135:210);
        if(c.Template.FindName("spring",c) is ScaleTransform s && !s.IsFrozen){
            var zoom=down?.955:hover?1.025:1;
            Go(s,ScaleTransform.ScaleXProperty,zoom,down?85:245,!down);
            Go(s,ScaleTransform.ScaleYProperty,zoom,down?85:245,!down);
        }
        if(c.Template.FindName("drift",c) is TranslateTransform t && !t.IsFrozen)
            Go(t,TranslateTransform.XProperty,hover?3:0,200,true);
    }
}
