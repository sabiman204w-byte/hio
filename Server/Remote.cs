using System.Diagnostics;
using System.IO;
using System.Net;
using System.Text;
using System.Text.Json;

namespace LumaServer;

public sealed record Entry(string Name,string Key,bool Dir,long Size,long Modified,string Location = "")
{
    public string When => DateTimeOffset.FromUnixTimeSeconds(Modified).LocalDateTime.ToString("dd.MM.yyyy   HH:mm");
    public string SizeText => Dir ? "–" : Remote.Bytes(Size);
    public string Kind => Dir ? "Ordner" : Path.GetExtension(Name).Trim('.').ToUpperInvariant() is {Length: >0} t ? t : "Datei";
    public string Glyph => Dir ? "\uE8B7" : Kind switch {
        "ZIP" or "GZ" or "RAR" or "7Z" => "\uF012",
        "JS" or "CSS" or "HTML" or "PY" or "RS" or "CS" or "TS" or "JSON" => "\uE943",
        "JPG" or "PNG" or "WEBP" or "SVG" => "\uEB9F", _=>"\uE8A5"};
    public string Color => Dir ? "#78C4FF" : Kind switch {
        "ZIP" or "GZ" or "RAR" => "#FED08B", "PNG" or "JPG" => "#CAADFF", _=>"#77E3CE" };
}
public sealed record Listing(List<Entry> Items,long Total,long Free,int Projects,int Live,int Staging,long Uptime);
record Part(string Full,string Name,bool Dir,long Size);
record Transfer(long Sent,long Total,string Name);
record Plan(string[] Roots,List<Part> Files,long Size,int Skipped);

sealed class Remote
{
    static readonly JsonSerializerOptions Opt = new(){PropertyNameCaseInsensitive=true};
    public static string Address => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"LumaDesktop","server-ip.txt");
    public string Host {get;}
    public Remote()
    {
        if (!File.Exists(Address) || !IPAddress.TryParse(File.ReadAllText(Address).Trim(),out var ip) ||
            ip.AddressFamily!=System.Net.Sockets.AddressFamily.InterNetwork)
            throw new InvalidOperationException("Die Serveradresse fehlt in LumaDesktop\\server-ip.txt.");
        Host=ip.ToString();
    }
    public static string Bytes(long n)
    {
        int i=0; double v=n;
        while(v>=1024 && i<4){i++;v/=1024;}
        return v.ToString(i==0?"0":"0.#")+" "+new[]{"B","KB","MB","GB","TB"}[i];
    }

    // Only the fixed command goes through the SSH command line. Paths and file data use stdin.
    sealed class Channel : IDisposable
    {
        readonly Process p;
        readonly Task<string> errors;
        readonly CancellationTokenRegistration stop;
        readonly Stream input;
        readonly Stream output;
        public Channel(string host,CancellationToken cancel)
        {
            cancel.ThrowIfCancellationRequested();
            string ssh=Path.Combine(Environment.SystemDirectory,"OpenSSH","ssh.exe");
            string key=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),".ssh","id_ed25519");
            var psi=new ProcessStartInfo(ssh){UseShellExecute=false,CreateNoWindow=true,
                RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true};
            foreach(var arg in new[]{"-T","-oBatchMode=yes","-oStrictHostKeyChecking=yes","-oIdentitiesOnly=yes",
                "-oForwardAgent=no","-oClearAllForwardings=yes","-oConnectTimeout=8","-oServerAliveInterval=10",
                "-oServerAliveCountMax=2","-i",key,"root@"+host,"/usr/bin/python3 -I /opt/luma/files.py"})
                psi.ArgumentList.Add(arg);
            p=Process.Start(psi)??throw new IOException("Windows OpenSSH konnte nicht gestartet werden.");
            errors=p.StandardError.ReadToEndAsync();
            input=new BufferedStream(p.StandardInput.BaseStream,256*1024);
            output=new BufferedStream(p.StandardOutput.BaseStream,256*1024);
            stop=cancel.Register(Kill);
        }
        void Kill(){try{if(!p.HasExited)p.Kill();}catch{}}
        public void Dispose()
        {
            stop.Dispose();
            try{p.StandardInput.Close();if(!p.WaitForExit(600)) Kill();}catch{Kill();}
            p.Dispose();
        }
        public void Send(object body,bool flush=true)
        {
            byte[] data=JsonSerializer.SerializeToUtf8Bytes(body);
            if(data.Length>65534)throw new IOException("Bitte weniger Elemente auf einmal auswählen.");
            input.Write(data);input.WriteByte(10);
            if(flush)input.Flush();
        }
        public void SendBody(byte[] data){input.Write(data);input.Flush();}
        public JsonElement Read()
        {
            using var line=new MemoryStream();
            while(true){
                int b=output.ReadByte();
                if(b<0){
                    p.WaitForExit(500);
                    var msg=errors.IsCompletedSuccessfully?errors.Result:"";
                    throw new IOException(msg.Contains("Permission denied")?"SSH-Schlüssel nicht verfügbar. Bitte den Windows-SSH-Agent prüfen.":
                        msg.Contains("HOST IDENTIFICATION")||msg.Contains("Host key verification")?"Der Server-Schlüssel konnte nicht bestätigt werden.":
                        "SSH-Verbindung unterbrochen. Bitte neu verbinden.");
                }
                if(b==10)break;
                if(line.Length>=32*1024*1024)throw new IOException("Zu viele Dateien für eine Ansicht.");
                line.WriteByte((byte)b);
            }
            var json=JsonSerializer.Deserialize<JsonElement>(line.ToArray());
            if(json.TryGetProperty("error",out var error))throw new IOException(error.GetString());
            return json;
        }
        public void Copy(Stream file,bool upload,long count,Action<int> onChunk,CancellationToken cancel)
        {
            var buf=System.Buffers.ArrayPool<byte>.Shared.Rent(131072);
            try{
                var src=upload?file:output;var dst=upload?input:file;
                while(count>0){
                    cancel.ThrowIfCancellationRequested();
                    int n=src.Read(buf,0,(int)Math.Min(count,buf.Length));
                    if(n==0)throw new IOException("Unvollständige Datei. Bitte erneut versuchen.");
                    dst.Write(buf,0,n);count-=n;onChunk(n);
                }
            }finally{System.Buffers.ArrayPool<byte>.Shared.Return(buf,true);}
        }
    }

    public JsonElement Query(object body,CancellationToken ct)
    {
        using var c=new Channel(Host,ct);c.Send(body);return c.Read();
    }
    public Listing List(string path,CancellationToken ct) =>
        Query(new {op="list",path},ct).Deserialize<Listing>(Opt)??throw new IOException("Keine Ordnerliste erhalten.");
    public void SaveText(string path,string name,JsonElement preview,string text,CancellationToken ct)
    {
        string previous=preview.GetProperty("text").GetString()!;
        var newline=previous.Contains("\r\n")?"\r\n":previous.Contains('\r')?"\r":"\n";
        string content=text.ReplaceLineEndings(newline);
        if(content==previous)return;
        if(preview.GetProperty("bom").GetBoolean())content="\uFEFF"+content;
        var data=new UTF8Encoding(false,true).GetBytes(content);
        if(data.Length>262144)throw new IOException("Diese Textdatei überschreitet 256 KB.");
        using var c=new Channel(Host,ct);
        c.Send(new{op="save",path,name,size=data.Length,version=preview.GetProperty("version").GetString()});
        if(!c.Read().GetProperty("ready").GetBoolean())throw new IOException("Speichern nicht möglich.");
        c.SendBody(data);
        if(!c.Read().GetProperty("ok").GetBoolean())throw new IOException("Speichern nicht bestätigt.");
    }
    public static Plan Prepare(string[] paths,bool slim,CancellationToken ct)
    {
        var items=new List<Part>();long total=0;int skipped=0;
        var roots=paths.Select(v=>Path.GetFileName(Path.TrimEndingDirectorySeparator(v))).ToArray();
        if(roots.Any(string.IsNullOrEmpty)||roots.Length==0||roots.Distinct(StringComparer.OrdinalIgnoreCase).Count()!=roots.Length)
            throw new IOException("Bitte einzelne Ordner oder Dateien mit unterschiedlichen Namen auswählen.");
        void Visit(string f,string name)
        {
            ct.ThrowIfCancellationRequested();
            var a=File.GetAttributes(f);
            if(a.HasFlag(FileAttributes.ReparsePoint)){skipped++;return;}
            var dir=a.HasFlag(FileAttributes.Directory);
            if(slim && name.Contains('/') && dir && Path.GetFileName(f) is ".git" or "node_modules" or ".venv" or "__pycache__"){skipped++;return;}
            var n=dir?0:new FileInfo(f).Length;
            items.Add(new(f,name,dir,n));total+=n;
            if(dir)foreach(var sub in Directory.EnumerateFileSystemEntries(f))Visit(sub,name+"/"+Path.GetFileName(sub));
        }
        for(int i=0;i<paths.Length;i++){
            if(File.GetAttributes(paths[i]).HasFlag(FileAttributes.ReparsePoint))
                throw new IOException("Bitte den echten Ordner statt einer Verknüpfung auswählen.");
            Visit(paths[i],roots[i]);
        }
        return new(roots,items,total,skipped);
    }
    public void Upload(string path,Plan plan,IProgress<Transfer> progress,CancellationToken ct)
    {
        using var c=new Channel(Host,ct);
        c.Send(new{op="upload",path,roots=plan.Roots,size=plan.Size,count=plan.Files.Count});
        if(!c.Read().GetProperty("ready").GetBoolean())throw new IOException("Upload nicht bereit.");
        long sent=0;var timer=Stopwatch.StartNew();
        foreach(var f in plan.Files){
            ct.ThrowIfCancellationRequested();
            c.Send(new{name=f.Name,dir=f.Dir,size=f.Size},false);
            if(f.Dir)continue;
            using var s=File.OpenRead(f.Full);
            if(s.Length!=f.Size)throw new IOException("Datei während des Uploads geändert.");
            c.Copy(s,true,f.Size,n=>{sent+=n;if(timer.ElapsedMilliseconds>90){progress.Report(new(sent,plan.Size,f.Name));timer.Restart();}},ct);
        }
        ct.ThrowIfCancellationRequested();
        c.Send(new{end=true});
        var result=c.Read();
        if(!result.GetProperty("ok").GetBoolean()||result.GetProperty("size").GetInt64()!=plan.Size)
            throw new IOException("Upload unvollständig.");
    }
    public static string LocalPath(string parent,string name)
    {
        foreach(string s in name.Split('/')){
            var first=s.Split('.')[0].ToUpperInvariant();
            if(s is "" or "." or ".." || s.TrimEnd('.',' ')!=s || s.IndexOfAny(Path.GetInvalidFileNameChars())>=0 ||
               first is "CON" or "NUL" or "AUX" or "PRN" || System.Text.RegularExpressions.Regex.IsMatch(first,@"^(COM|LPT)\d$"))
                throw new IOException("Ein Name ist unter Windows nicht zulässig.");
            parent=Path.Combine(parent,s);
        }
        return parent;
    }
    public void Download(string path,Entry entry,string target,IProgress<Transfer> progress,CancellationToken ct)
    {
        var final=LocalPath(target,entry.Name);
        if(Path.Exists(final))throw new IOException("Im Ziel gibt es bereits ein Element mit diesem Namen.");
        var temp=Path.Combine(target,".luma-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(temp);
        try{
            using var c=new Channel(Host,ct);
            c.Send(new {op="download",path,name=entry.Key});
            var timer=Stopwatch.StartNew();long received=0;
            while(true){
                ct.ThrowIfCancellationRequested();
                var frame=c.Read();
                if(frame.TryGetProperty("end",out _))break;
                var name=frame.GetProperty("name").GetString()!;
                if(name.Split('/')[0]!=entry.Name)throw new IOException("Unerwarteter Dateipfad.");
                var dest=LocalPath(temp,name);
                if(Path.Exists(dest))throw new IOException("Doppelte Dateinamen unter Windows.");
                if(frame.GetProperty("dir").GetBoolean())Directory.CreateDirectory(dest);
                else{
                    using var s=new FileStream(dest,FileMode.CreateNew,FileAccess.Write,FileShare.None);
                    c.Copy(s,false,frame.GetProperty("size").GetInt64(),n=>{received+=n;if(timer.ElapsedMilliseconds>100){progress.Report(new(received,entry.Size,name));timer.Restart();}},ct);
                }
            }
            ct.ThrowIfCancellationRequested();
            var staged=LocalPath(temp,entry.Name);
            if(entry.Dir)Directory.Move(staged,final);else File.Move(staged,final);
        }finally{if(Directory.Exists(temp))Directory.Delete(temp,true);}
    }
}
