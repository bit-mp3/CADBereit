// Standalone, short-lived STA client. Never runs a command string, starts
// AutoCAD, saves the active document, or changes security/system settings.
using System;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Collections.Generic;
using System.Globalization;
using Microsoft.CSharp.RuntimeBinder;

internal sealed class Failure : Exception {
    public readonly string Code;
    public Failure(string code,string message):base(message){Code=code;}
}

internal static class Program {
    [DllImport("oleaut32.dll", PreserveSig=false)]
    static extern void GetActiveObject(ref Guid id, IntPtr reserved, [MarshalAs(UnmanagedType.IUnknown)] out object value);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr handle, out uint pid);

    static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant();
    internal static string Str(JsonElement q,string key,string def="") =>
        q.TryGetProperty(key,out var v) ? v.GetString() : def;
    static object ActiveApp() {
        var t=Type.GetTypeFromProgID("AutoCAD.Application");
        if(t!=null){
            try {
                var clsid=t.GUID;
                GetActiveObject(ref clsid,IntPtr.Zero,out object value);
                return value;
            } catch(COMException) {}
        }
        throw new Failure("AUTOCAD_OFFLINE","Запустите AutoCAD в текущем сеансе Windows, дождитесь загрузки и повторите.");
    }

    // Do not expose absolute document paths in status responses.
    static string Token(object app, object doc) {
        dynamic a=app, d=doc;
        GetWindowThreadProcessId(new IntPtr((long)a.HWND),out uint pid);
        string data=$"{pid}|{a.HWND}|{d.HWND}|{d.FullName}|{d.Name}";
        return Hash(Encoding.UTF8.GetBytes(data));
    }
    static object State(object app,object doc) {
        dynamic d=doc;
        return new { document=Token(app,doc), name=(string)d.Name, saved=(bool)d.Saved,
            read_only=(bool)d.ReadOnly, layout=(string)d.ActiveLayout.Name,
            layouts=Drawing.Layouts(doc), model_count=(int)d.ModelSpace.Count };
    }
    static object RequireActive(object app,JsonElement q) {
        dynamic a=app;
        if(a.Documents.Count==0) throw new Failure("NO_DOCUMENT","Нет открытого чертежа.");
        object doc=a.ActiveDocument;
        if(Token(app,doc)!=Str(q,"document"))
            throw new Failure("DOCUMENT_CHANGED","Активный чертёж сменился. Запросите status.");
        return doc;
    }
    static object View(object app,JsonElement q) {
        dynamic a=app, d=RequireActive(app,q);
        string name=Str(q,"layout");
        if(name.Length>0) {
            var match=Drawing.Layouts((object)d).SingleOrDefault(x=>string.Equals(x,name,StringComparison.OrdinalIgnoreCase));
            if(match==null) throw new Failure("LAYOUT","Нет указанного листа.");
            if(!string.Equals((string)d.ActiveLayout.Name,match,StringComparison.OrdinalIgnoreCase)) {
                d.ActiveLayout=d.Layouts.Item(match);
                if(!string.Equals((string)d.ActiveLayout.Name,match,StringComparison.OrdinalIgnoreCase))
                    throw new Failure("LAYOUT","AutoCAD не переключил лист.");
            }
        }
        var zoom=Str(q,"zoom");
        RequireActive(app,q);
        if(zoom!="" && Convert.ToInt32(d.GetVariable("TILEMODE"))==0 && Convert.ToInt32(d.GetVariable("CVPORT"))!=1)
            throw new Failure("PAPER_VIEWPORT","Внутри видового экрана изменение масштаба запрещено. Перейдите в пространство листа.");
        RequireActive(app,q);
        if(zoom=="extents") a.ZoomExtents();
        if(zoom=="window"){
            var xy=q.GetProperty("window").EnumerateArray().Select(p=>p.GetDouble()).ToArray();
            a.ZoomWindow(new[]{xy[0],xy[1],0d},new[]{xy[2],xy[3],0d});
        }
        if(q.TryGetProperty("regen",out var regen)&&regen.GetBoolean()){
            RequireActive(app,q);
            d.Regen(1);
        }
        RequireActive(app,q);
        return new {active=State(app,(object)d),zoom,view_height=(double)d.GetVariable("VIEWSIZE")};
    }

    static object Show(object app, byte[] raw, string hash) {
        // Keep only the isolated, explicitly requested read-only preview.
        // Neither the project path nor the source directory is passed to AutoCAD.
        var cache=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"CADBereit","Views");
        Directory.CreateDirectory(cache);
        string name="AP-"+hash.Substring(0,20)+".dwg";
        var file=Path.Combine(cache,name);
        if(!File.Exists(file)) {
            using var s=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None);
            s.Write(raw);
        }
        using var check=new FileStream(file,FileMode.Open,FileAccess.Read,FileShare.Read);
        if(!SHA256.HashData(check).SequenceEqual(SHA256.HashData(raw)))
            throw new Failure("PREVIEW_CHANGED","Копия просмотра изменилась. Открытие отменено.");
        dynamic a=app;
        if(a.Documents.Count!=0 && Convert.ToInt32(a.ActiveDocument.GetVariable("SDI"))!=0)
            throw new Failure("SINGLE_DOCUMENT","Для открытия копии нужен многооконный режим AutoCAD.");
        foreach(dynamic existing in a.Documents){
            if(String.Equals(existing.FullName,file,StringComparison.OrdinalIgnoreCase)){
                if(!existing.ReadOnly || !existing.Saved) throw new Failure("PREVIEW_CHANGED","Открытая копия изменена.");
                existing.Activate();
                return new {active=State(app,(object)existing),sha256=hash};
            }
        }
        dynamic doc=a.Documents.Open(file,true);
        if(!doc.ReadOnly || !String.Equals(doc.FullName,file,StringComparison.OrdinalIgnoreCase))
            throw new Failure("OPEN_FAILED","Не подтверждено открытие копии только для просмотра.");
        return new {active=State(app,(object)doc),sha256=hash};
    }

    static object Run(JsonElement q,byte[] raw,out byte[] output) {
        output=Array.Empty<byte>();
        var action=Str(q,"action");
        string hash=raw.Length>0 ? Hash(raw) : "";
        if(q.TryGetProperty("source_sha256",out var guard)&&!string.Equals(guard.GetString(),hash,StringComparison.OrdinalIgnoreCase))
            throw new Failure("SOURCE_CHANGED","Контрольная сумма DWG изменилась. Повторите scan.");
        dynamic a=ActiveApp();
        bool idle=a.GetAcadState().IsQuiescent;
        string version=a.Version;
        if(action=="status"){
            int count=a.Documents.Count;
            return new { connected=true,version,idle,documents=count,
                active=count>0 && idle ? State((object)a,(object)a.ActiveDocument) : null };
        }
        if(!idle) throw new Failure("AUTOCAD_BUSY","Завершите текущую команду или диалог в AutoCAD.");
        if(action=="view") return View((object)a,q);
        if(action=="open"){
            if(raw.Length<64 || !raw.AsSpan(0,4).SequenceEqual("AC10"u8))throw new Failure("DWG_FORMAT","Некорректный заголовок DWG.");
            return Show((object)a,raw,hash);
        }
        if(action=="scan" && q.TryGetProperty("document",out _)){
            object doc=RequireActive((object)a,q);
            object result=Drawing.Scan(doc,q,null);
            RequireActive((object)a,q);
            return result;
        }
        if(raw.Length<64 || !raw.AsSpan(0,4).SequenceEqual("AC10"u8)) throw new Failure("DWG_FORMAT","Некорректный заголовок DWG.");
        int major=int.Parse(version.Split('.')[0],CultureInfo.InvariantCulture);
        string prog="ObjectDBX.AxDbDocument."+major;
        return Drawing.FileAction((object)a,prog,q,hash,raw,out output);
    }

    static void Write(object value,byte[] bytes) {
        var json=JsonSerializer.SerializeToUtf8Bytes(value);
        if(json.Length>4*1024*1024) throw new Failure("LIMIT","Уменьшите объём страницы.");
        using var bw=new BinaryWriter(Console.OpenStandardOutput());
        bw.Write(json.Length);
        bw.Write(json);
        bw.Write(bytes);
    }
    [STAThread]
    static void Main() {
        CultureInfo.CurrentCulture=CultureInfo.InvariantCulture;
        string code="AUTOCAD_ERROR",message="AutoCAD не завершил операцию.";
        try {
            using var reader=new BinaryReader(Console.OpenStandardInput());
            int n=reader.ReadInt32();
            if(n<2 || n>1048576) throw new Failure("LIMIT","Размер запроса вне диапазона.");
            using var q=JsonDocument.Parse(reader.ReadBytes(n),new JsonDocumentOptions{MaxDepth=20});
            int length=reader.ReadInt32();
            if(length<0 || length>64*1024*1024) throw new Failure("LIMIT","Размер файла вне диапазона.");
            var raw=reader.ReadBytes(length);
            if(raw.Length!=length) throw new Failure("IO","Неполный входной файл.");
            var answer=Run(q.RootElement,raw,out var bytes);
            Write(answer,bytes);
            return;
        }catch(Failure e){code=e.Code;message=e.Message;}
        catch(ArgumentException e){code="INVALID_OPERATION";message=e.Message;}
        catch(COMException e){
            code=e.HResult==unchecked((int)0x80010001) || e.HResult==unchecked((int)0x8001010A) ? "AUTOCAD_BUSY" : "AUTOCAD_COM";
            message=$"AutoCAD не выполнил запрос (0x{e.HResult:X8}). Проверьте документ, занятость приложения и поддержку объекта.";
        }
        catch(RuntimeBinderException e){code="AUTOCAD_API";message=e.Message;}
        catch(Exception e){message+=" "+e.GetType().Name;}
        Write(new {error=new {code,message}},Array.Empty<byte>());
    }
}
