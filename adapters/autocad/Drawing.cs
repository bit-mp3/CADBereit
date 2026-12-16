using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Runtime.CompilerServices;
using Microsoft.CSharp.RuntimeBinder;
using Row=System.Collections.Generic.Dictionary<string,object>;

internal static class Drawing {
    static bool Eq(string a,string b)=>String.Equals(a,b,StringComparison.OrdinalIgnoreCase);
    static string Kind(string type)=>type switch {
        "AcDbBlockReference" => "INSERT",
        "AcDbMInsertBlock" => "MINSERT",
        "AcDbPolyline" => "LWPOLYLINE",
        "AcDb2dPolyline" or "AcDb3dPolyline" => "POLYLINE",
        "AcDbAttributeDefinition" => "ATTDEF",
        "AcDbRasterImage" => "IMAGE",
        _ when type.EndsWith("Dimension") => "DIMENSION",
        _ => (type.StartsWith("AcDb")?type.Substring(4):type).ToUpperInvariant()
    };
    public static string[] Layouts(object db) {
        var names=new List<string>();
        foreach(dynamic page in ((dynamic)db).Layouts) names.Add((string)page.Name);
        return names.ToArray();
    }
    static string[] Layers(object db) {
        var names=new List<string>();
        foreach(dynamic layer in ((dynamic)db).Layers) names.Add((string)layer.Name);
        return names.ToArray();
    }
    static double[] Point(object point) => ((Array)point).Cast<double>().Select(x=>Math.Round(x,8)).ToArray();
    static double Degrees(double radians) => Math.Round(radians*180/Math.PI,8);
    static Row Describe(object entity,string layout,bool verify=false) {
        dynamic e=entity;
        string type=Kind((string)e.ObjectName);
        var r=new Row {{"handle",(string)e.Handle},{"layout",layout},{"type",type},
            {"layer",(string)e.Layer},{"color",(int)e.Color}};
        switch(type) {
        case "INSERT":
            r["block"]=(string)e.Name;
            r["point"]=Point((object)e.InsertionPoint);
            r["degrees"]=Degrees((double)e.Rotation);
            r["scale"]=new double[]{e.XScaleFactor,e.YScaleFactor,e.ZScaleFactor};
            var attrs=new List<object>();
            if(e.HasAttributes)
                foreach(dynamic a in (Array)e.GetAttributes())
                    attrs.Add(new {tag=(string)a.TagString,text=(string)a.TextString});
            r["attributes"]=attrs;
            break;
        case "TEXT": case "MTEXT":
            r["point"]=Point((object)e.InsertionPoint);
            r["degrees"]=Degrees((double)e.Rotation);
            r["text"]=(string)e.TextString;
            r["height"]=Math.Round((double)e.Height,8);
            r["style"]=(string)e.StyleName;
            break;
        case "CIRCLE": case "ARC":
            r["point"]=Point((object)e.Center);
            r["radius"]=Math.Round((double)e.Radius,8);
            if(type=="ARC"){
                r["start_angle"]=Degrees((double)e.StartAngle);
                r["end_angle"]=Degrees((double)e.EndAngle);
            }
            break;
        case "LINE":
            r["start"]=Point((object)e.StartPoint);
            r["end"]=Point((object)e.EndPoint);
            break;
        case "LWPOLYLINE":
            var pts=(double[])e.Coordinates;
            r["vertices"]=pts.Length/2;
            r["coordinates"]=pts.Take(verify?pts.Length:512).Select(x=>Math.Round(x,8)).ToArray();
            r["closed"]=(bool)e.Closed;
            r["truncated"]=!verify && pts.Length>512;
            break;
        case "DIMENSION":
            r["text"]=(string)e.TextOverride;
            r["measurement"]=Math.Round((double)e.Measurement,8);
            r["point"]=Point((object)e.TextPosition);
            break;
        case "POINT":r["point"]=Point((object)e.Coordinates);break;
        default:
            if(verify){
                e.GetBoundingBox(out object min,out object max);
                r["min"]=Point(min);
                r["max"]=Point(max);
            }
            break;
        }
        return r;
    }
    // HandleToObject can return non-graphical records, block members, attributes,
    // and even the BLOCK/ENDBLK markers of model space. A scan only exposes
    // entities that a layout's Block collection would enumerate.
    static object Find(object doc,string handle) {
        object item;
        try {item=((dynamic)doc).HandleToObject(handle);}
        // AutoCAD eUnknownHandle. Busy/disconnected servers must still report errors.
        catch(COMException e) when(e.HResult==unchecked((int)0x8020000C)) {return null;}
        if(item==null)return null;
        dynamic entity=item;
        if(!Eq(handle,(string)entity.Handle) ||
           (string)entity.ObjectName is "AcDbBlockBegin" or "AcDbBlockEnd")return null;
        try { _=(string)entity.Layer; }
        catch(RuntimeBinderException) {return null;}
        return item;
    }

    static IEnumerable<(object entity,string name)> Candidates(object doc,string layout,string handle) {
        object item=handle==""?null:Find(doc,handle);
        if(handle!="" && item==null)yield break;
        long owner=item==null?0:(long)((dynamic)item).OwnerID;
        foreach(dynamic paper in ((dynamic)doc).Layouts){
            string name=paper.Name;
            if(layout!="" && !Eq(layout,name))continue;
            if(item!=null){
                if(owner!=(long)paper.Block.ObjectID)continue;
                yield return (item,name);
                yield break;
            }
            foreach(object entity in paper.Block)yield return (entity,name);
        }
    }

    public static object Scan(object doc,JsonElement q,string hash) {
        int first=q.TryGetProperty("offset",out var a)?a.GetInt32():0;
        int limit=q.TryGetProperty("limit",out var b)?b.GetInt32():50;
        int total=0,visited=0;
        string layout=Program.Str(q,"layout"),layer=Program.Str(q,"layer"),type=Program.Str(q,"type"),
            handle=Program.Str(q,"handle"),block=Program.Str(q,"block"),text=Program.Str(q,"text");
        var entities=new List<Row>();
        foreach(var (entity,name) in Candidates(doc,layout,handle)){
            dynamic e=entity;
            if(++visited>200000)throw new Failure("LIMIT","Больше 200 000 объектов. Укажите лист.");
            if(layer!="" && !Eq(layer,(string)e.Layer))continue;
            if(type!="" && !Eq(type,Kind((string)e.ObjectName)))continue;
            if(block!="" && ((string)e.ObjectName!="AcDbBlockReference"||!Eq(block,(string)e.Name)))continue;
            if(text!=""){
                bool match=false;
                switch((string)e.ObjectName){
                case "AcDbText": case "AcDbMText":
                    match=((string)e.TextString).Contains(text,StringComparison.OrdinalIgnoreCase);break;
                case "AcDbBlockReference":
                    if(e.HasAttributes)
                        foreach(dynamic attr in (Array)e.GetAttributes())
                            if(((string)attr.TextString).Contains(text,StringComparison.OrdinalIgnoreCase))match=true;
                    break;
                }
                if(!match) continue;
            }
            if(total++<first || entities.Count>=limit)continue;
            entities.Add(Describe(entity,name));
        }
        var styles=new List<string>();
        foreach(dynamic style in ((dynamic)doc).TextStyles)styles.Add((string)style.Name);
        return new {sha256=hash,layouts=Layouts(doc),layers=Layers(doc),text_styles=styles,entities,total,offset=first,
            next=first+entities.Count<total?(int?)(first+entities.Count):null};
    }

    // Compare the post-edit database against a fresh native read. Do not rely
    // on SaveAs returning successfully and do not round-trip via DXF.
    static string Evidence(object db, JsonElement changes) {
        var pages=new SortedDictionary<string,int>(StringComparer.Ordinal);
        foreach(dynamic l in ((dynamic)db).Layouts)pages.Add((string)l.Name,(int)l.Block.Count);
        var names=new SortedDictionary<string,bool>(StringComparer.OrdinalIgnoreCase);
        foreach(var c in changes.EnumerateArray()){
            var op=Program.Str(c,"op");
            if(op=="create_layer")continue;
            var id=Program.Str(c,"handle");
            if(string.IsNullOrEmpty(id))throw new Failure("VERIFY","Операция не вернула идентификатор.");
            names[id]=op!="delete";
        }
        var records=new List<Row>();
        foreach(var pair in names){
            object e=null;
            try {e=((dynamic)db).HandleToObject(pair.Key);}
            catch(COMException) when(!pair.Value){}
            if((e!=null)!=pair.Value)throw new Failure("VERIFY","Состав объектов не совпадает. Handle "+pair.Key);
            if(e!=null)records.Add(Describe(e,"",true));
        }
        var layers=new SortedDictionary<string,int>(StringComparer.Ordinal);
        foreach(dynamic l in ((dynamic)db).Layers)layers.Add((string)l.Name,(int)l.Color);
        return JsonSerializer.Serialize(new{pages,layers,records});
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    static object Modify(object app,string prog,JsonElement q,string hash,string input,string dest,
                         out JsonElement changes,out string evidence) {
        evidence="";changes=default;
        dynamic db=((dynamic)app).GetInterfaceObject(prog);
        try{
            db.Open(input);
            if(Program.Str(q,"action")=="scan") return Scan((object)db,q,hash);
            var ops=q.GetProperty("operations");
            object log=Edits.Apply((object)db,ops);
            changes=JsonSerializer.SerializeToElement(log);
            if(changes.GetArrayLength()!=ops.GetArrayLength())throw new Failure("VERIFY","Неполный журнал правок.");
            evidence=Evidence((object)db,changes);
            db.SaveAs(dest);
            return null;
        }finally{Marshal.FinalReleaseComObject((object)db);}
    }
    static void Release() {
        GC.Collect();
        GC.WaitForPendingFinalizers();
    }
    public static object FileAction(object app,string prog,JsonElement q,string hash,byte[] raw,out byte[] output){
        output=Array.Empty<byte>();
        var folder=Directory.CreateTempSubdirectory("AP-dbx-");
        string input=Path.Combine(folder.FullName,"input.dwg"),dest=Path.Combine(folder.FullName,"changed.dwg");
        try{
            using(var f=new FileStream(input,FileMode.CreateNew,FileAccess.Write,FileShare.None))f.Write(raw);
            object scan=Modify(app,prog,q,hash,input,dest,out var changes,out var proof);
            if(scan!=null)return scan;
            Release();
            if(new FileInfo(dest).Length>64*1024*1024)throw new Failure("LIMIT","DWG больше 64 МиБ.");
            dynamic reopened=((dynamic)app).GetInterfaceObject(prog);
            try {
                reopened.Open(dest);
                if(proof!=Evidence((object)reopened,changes))
                    throw new Failure("VERIFY","Повторное открытие выявило различия в листах, слоях или объектах.");
            }finally{Marshal.FinalReleaseComObject((object)reopened);}
            Release();
            bool dry=q.TryGetProperty("dry_run",out var flag)&&flag.GetBoolean();
            byte[] written=File.ReadAllBytes(dest);
            if(!dry)output=written;
            return new {changes,verified=true,sha256=hash,
                output_sha256=dry?null:Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(written)).ToLowerInvariant()};
        }finally{
            Release();
            // Only our two files. No directory walk or recursive removal.
            try{File.Delete(input);File.Delete(dest);folder.Delete(false);}catch(IOException){}catch(UnauthorizedAccessException){}
        }
    }
}
