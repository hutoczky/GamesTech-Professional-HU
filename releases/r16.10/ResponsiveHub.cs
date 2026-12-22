using System;
using System.IO;
using System.Text;
using System.Diagnostics;
using System.Threading;
using System.Drawing;
using System.Threading.Tasks;

namespace GamesTech.Hub {
 public sealed class Worker {
  private readonly object gate=new object();
  private string output="", error="";
  private volatile bool done, cancel;
  private int exit=-1;
  public bool Done { get {return done;} }
  public int ExitCode {get{return exit;} }
  public string Output {get{lock(gate){return output;}}}
  public string Error {get{lock(gate){return error;}}}
  public void Cancel(){cancel=true;}
  static string Quote(string s){
   var b=new StringBuilder("\""); int slashes=0;
   foreach(char c in s){if(c=='\\'){slashes++;continue;} if(c=='"'){b.Append('\\',slashes*2+1).Append(c);}else{b.Append('\\',slashes).Append(c);}slashes=0;}
   b.Append('\\',slashes*2).Append('"');return b.ToString();
  }
  public Worker(string script,string root,string logs,string label,string[] args){
   var thread=new Thread(()=>Run(script,root,logs,label,args));thread.IsBackground=true;thread.Start();
  }
  void Append(bool err,string s){lock(gate){
   string t=(err?error:output)+s;if(t.Length>16384)t=t.Substring(t.Length-16384);
   if(err)error=t;else output=t;
  }}
  void Pump(StreamReader r,string file,bool err){
   StreamWriter log=null;
   try{log=new StreamWriter(file,false,new UTF8Encoding(false));}catch(Exception e){Append(true,"Log: "+e.Message+"\n");}
   try{
    char[] buffer=new char[2048];int n;
    while((n=r.Read(buffer,0,buffer.Length))>0){string text=new string(buffer,0,n);Append(err,text);if(log!=null){try{log.Write(text);log.Flush();}catch{log.Dispose();log=null;}}}
   }catch(Exception e){if(!cancel)Append(true,e.Message+"\n");}finally{if(log!=null)log.Dispose();}
  }
  void Run(string script,string root,string logs,string label,string[] args){
   try{
    Directory.CreateDirectory(logs);
    string stamp=DateTime.UtcNow.ToString("yyyyMMdd_HHmmss_fff")+"_"+Guid.NewGuid().ToString("N");
    var a=new StringBuilder("-NoProfile -NonInteractive -STA -ExecutionPolicy Bypass -File ").Append(Quote(script));
    foreach(string s in args)a.Append(' ').Append(Quote(s));
    if(cancel){exit=125;return;}
    using(var p=new Process()){
     p.StartInfo=new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"WindowsPowerShell","v1.0","powershell.exe"),a.ToString()){
      WorkingDirectory=root,UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,
      StandardOutputEncoding=new UTF8Encoding(false),StandardErrorEncoding=new UTF8Encoding(false)};
     p.Start(); p.StandardInput.Close();
     var o=Task.Factory.StartNew(()=>Pump(p.StandardOutput,Path.Combine(logs,label+"_"+stamp+".out.log"),false),TaskCreationOptions.LongRunning);
     var e=Task.Factory.StartNew(()=>Pump(p.StandardError,Path.Combine(logs,label+"_"+stamp+".err.log"),true),TaskCreationOptions.LongRunning);
     while(!p.WaitForExit(100)){if(cancel){try{p.Kill();}catch{}break;}}
     if(cancel){p.WaitForExit(3000);exit=125;}else exit=p.ExitCode;
     Task.WaitAll(new[]{o,e},2000);
    }
   }catch(Exception e){Append(true,e.Message+"\n");exit=126;}
   finally{done=true;}
  }
 }
 public sealed class ImageJob {
  private readonly object gate=new object();
  private Image result;private bool done,abandoned;
  public bool Done {get{lock(gate){return done;}}}
  public ImageJob(string path,string fallback){
   var t=new Thread(()=>{
    Image image=null;
    foreach(string name in new[]{path,fallback}){
     if(String.IsNullOrEmpty(name))continue;
     try{using(var fp=new FileStream(name,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete))using(var src=Image.FromStream(fp,false,true)){image=new Bitmap(src);}break;}catch{}
    }
    lock(gate){if(abandoned&&image!=null)image.Dispose();else result=image;done=true;}
   });t.IsBackground=true;t.Start();
  }
  public Image Take(){lock(gate){var r=result;result=null;return r;}}
  public void Abandon(){lock(gate){abandoned=true;if(result!=null){result.Dispose();result=null;}}}
 }
}
