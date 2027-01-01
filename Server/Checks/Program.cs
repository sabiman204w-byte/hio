using LumaServer;
using System.Text;
void Check(bool ok,string msg){
    if(!ok)throw new IOException(msg);
    Console.WriteLine("OK  "+msg);
}
var server=new Remote();
var ct=CancellationToken.None;
var progress=new Progress<Transfer>();
string test="Luma-Test-"+Guid.NewGuid().ToString("N");
string path="projects/"+test;
var local=Directory.CreateTempSubdirectory("LumaCheck-").FullName;
var root=Path.Combine(local,test);
Directory.CreateDirectory(Path.Combine(root,"Unterordner"));
Directory.CreateDirectory(Path.Combine(root,"Leer"));
Directory.CreateDirectory(Path.Combine(root,"node_modules"));
string label="Beispiel mit Umlauten äöü und Zeilenumbruch\nZweite Zeile";
File.WriteAllText(Path.Combine(root,"Grüße.txt"),label);
var bytes=new byte[3*1024*1024+53];Random.Shared.NextBytes(bytes);
File.WriteAllBytes(Path.Combine(root,"Unterordner","test.bin"),bytes);
var plan=Remote.Prepare([root],true,ct);
Check(plan.Skipped==1 && plan.Files.Count==5,"Transferliste mit leerem Ordner und Filter");
bool Fails(Action f){try{f();return false;}catch(IOException){return true;}}
void Run(object parameters)=>Check(server.Query(parameters,ct).GetProperty("ok").GetBoolean(),parameters.GetType().GetProperty("op")!.GetValue(parameters)!.ToString()!);
Check(Fails(()=>Remote.LocalPath(local,"../nicht-erlaubt")),"Lokale Pfadgrenze");
Check(Fails(()=>server.List("projects/..",ct)),"Remote Pfadgrenze");
Check(Fails(()=>server.Query(new{op="mkdir",path="live",name=test},ct)),"Live-Apps schreibgeschützt");
server.Upload("projects",plan,progress,ct);
Entry Get(string folder,string key)=>server.List(folder,ct).Items.Single(e=>e.Name==key);
Check(Get("projects",test).Dir,"Upload vollständig");
Check(Fails(()=>server.Upload("projects",plan,progress,ct)),"Zielkonflikt erkannt");
Check(server.Query(new {op="preview",path,name="Grüße.txt"},ct).GetProperty("text").GetString()==label,"Vorschau mit Unicode");
Run(new{op="rename",path,name="Grüße.txt",to="Text.txt"});
Run(new{op="mkdir",path,name="Neuer Ordner"});
Run(new{op="move",path=path+"/Neuer Ordner",from=path,name="Text.txt"});
Run(new{op="trash",path="projects",name=test});
var item=Get("trash",test);
Run(new{op="restore",path="trash",name=item.Key});
string dst=Directory.CreateDirectory(Path.Combine(local,"download")).FullName;
server.Download("projects",Get("projects",test),dst,progress,ct);
Check(File.ReadAllBytes(Path.Combine(dst,test,"Unterordner","test.bin")).SequenceEqual(bytes),"Binärdatei bytegenau");
Check(File.ReadAllText(Path.Combine(dst,test,"Neuer Ordner","Text.txt"))==label,"Textdatei unverändert");
Check(Directory.Exists(Path.Combine(dst,test,"Leer")),"Leerer Ordner erhalten");
Check(Fails(()=>server.Download("projects",new Entry(test,test,true,0,0),dst,progress,ct)),"Download überschreibt nichts");
var editPath=path+"/Neuer Ordner";
var original=server.Query(new{op="preview",path=editPath,name="Text.txt"},ct);
server.SaveText(editPath,"Text.txt",original,"Zeile 1\r\nZeile 2",ct);
Check(server.Query(new{op="preview",path=editPath,name="Text.txt"},ct).GetProperty("text").GetString()=="Zeile 1\nZeile 2","Editor behält LF");
Check(Fails(()=>server.SaveText(editPath,"Text.txt",original,"anderer Inhalt",ct)),"Versionskonflikt blockiert");
var prev=server.List("trash",ct).Items.Single(e=>e.Location==editPath&&e.Name=="Text.txt");
Run(new{op="restore",path="trash",name=prev.Key});
if(Environment.GetEnvironmentVariable("LUMA_TEST_SOURCE") is {Length: > 0} sample){
    Run(new{op="copy",path="live",name=sample,to=test+"-Kopie"});
    Run(new{op="move",path,from="projects",name=test+"-Kopie"});
    var copy=server.List(path+"/"+test+"-Kopie",ct).Items;
    Check(copy.Any(e=>e.Name=="package.json")&&!copy.Any(e=>e.Name==".env"),"Arbeitskopie ohne .env");
}
Console.WriteLine("Testordner "+test);
if(Path.GetDirectoryName(Path.GetFullPath(local))==Path.TrimEndingDirectorySeparator(Path.GetFullPath(Path.GetTempPath())) &&
    Path.GetFileName(local).StartsWith("LumaCheck-",StringComparison.Ordinal))Directory.Delete(local,true);
