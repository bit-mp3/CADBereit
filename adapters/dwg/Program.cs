// Optional out-of-process AC1032 encoder and read-only DWG converter.
// Only stdin and stdout carry drawing data. No document paths are accepted.
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Buffers.Binary;
using ACadSharp;
using ACadSharp.IO;
using ACadSharp.Entities;

internal static class Program
{
    static void Check(bool valid, string message)
    {
        if (!valid) throw new InvalidDataException(message);
    }

    // Standard DWG section directory header. The pinned encoder includes
    // the map page in LastPageId and in the page array, but skips it in
    // SectionAmount. Correct both copies only for this exact invariant.
    static uint Crc(ReadOnlySpan<byte> data)
    {
        uint result=uint.MaxValue;
        foreach(byte b in data)
        {
            result ^= b;
            for (var i=0;i<8;i++)
                result=(result>>1)^((result&1)==1 ? 0xedb88320u : 0u);
        }
        return ~result;
    }
    static void Mask(Span<byte> header)
    {
        uint state=1;
        for(var i=0;i<header.Length;i++)
        {
            state=unchecked(state*214013u+2531011u);
            header[i]^=(byte)(state>>16);
        }
    }
    static void NormalizePageCount(byte[] bytes)
    {
        const int length=108;
        Check(bytes.Length>512 && bytes.AsSpan(0,6).SequenceEqual("AC1032"u8),"Expected R2018");
        var first=bytes.AsSpan(128,length);
        var last=bytes.AsSpan(bytes.Length-length,length);
        Check(first.SequenceEqual(last),"Mismatching file headers");
        byte[] h=first.ToArray();
        Mask(h);
        uint Read(int offset)=>BinaryPrimitives.ReadUInt32LittleEndian(h.AsSpan(offset));
        void Set(int offset,uint value)=>BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(offset),value);
        Check(h.AsSpan(0,11).SequenceEqual("AcFssFcAJMB"u8) && Read(16)==length,"Unexpected directory header");
        Check(BinaryPrimitives.ReadUInt64LittleEndian(h.AsSpan(52))==(ulong)(bytes.Length-length),"Bad mirror offset");
        uint crc=Read(104);
        Set(104,0);
        Check(Crc(h)==crc,"Directory CRC before normalization");
        uint pages=Read(40);
        Check(Read(60)==0 && pages==Read(80) && pages==Read(96) && pages>0,"Unexpected section map");
        if (Read(64)==pages) return;
        Check(Read(64)+1==pages,"Unrecognized page count");
        Set(64,pages);
        Set(104,Crc(h));
        Mask(h);
        h.AsSpan().CopyTo(first);
        h.AsSpan().CopyTo(last);
    }

    // ACadSharp 3.8.67 reads group 72 for TEXT but drops it on attribute
    // definitions and instances. Restore explicit alignment from AcDbText
    // only. Other subclasses (including embedded MTEXT) reuse this code.
    static void RestoreAttributeAlignment(MemoryStream input, CadDocument doc)
    {
        input.Position = 0;
        using var reader = new StreamReader(input, Encoding.UTF8, true, 4096, leaveOpen:true);
        bool attribute = false, text = false;
        ulong handle = 0;
        while (reader.ReadLine() is string line && reader.ReadLine() is string value)
        {
            if (!int.TryParse(line, out int code)) continue;
            if (code == 0)
            {
                attribute = value.Trim() is "ATTRIB" or "ATTDEF";
                text = false;
                handle = 0;
            }
            else if (attribute && code == 5)
                ulong.TryParse(value, System.Globalization.NumberStyles.HexNumber,
                    System.Globalization.CultureInfo.InvariantCulture, out handle);
            else if (attribute && code == 100)
                text = value.Trim() == "AcDbText";
            else if (text && code == 72 && handle != 0 && int.TryParse(value, out int mode))
            {
                Check(mode >= 0 && mode <= 5, "Invalid DXF attribute alignment");
                if (doc.GetCadObject(handle) is TextEntity item)
                    item.HorizontalAlignment = (TextHorizontalAlignment)mode;
            }
        }
    }

    static void Validate(CadDocument a,CadDocument b)
    {
        Check(b.Header.Version==ACadVersion.AC1032,"DWG version");
        Check(a.Entities.Count==b.Entities.Count && a.Layouts.Count()==b.Layouts.Count(),"Model and layouts");
        foreach(var layout in a.Layouts)
        {
            var other=b.Layouts.Single(x=>x.Name==layout.Name);
            Check(Math.Abs(layout.PaperWidth-other.PaperWidth)<.001 &&
                Math.Abs(layout.PaperHeight-other.PaperHeight)<.001,"Page size");
            Check(layout.AssociatedBlock.Entities.Count==other.AssociatedBlock.Entities.Count,"Layout entity count");
        }
        foreach(var record in a.BlockRecords)
        {
            var other=b.BlockRecords[record.Name];
            Check(other.Entities.Count==record.Entities.Count,"Block content count");
            foreach(var e in record.Entities)
            {
                var t=b.GetCadObject(e.Handle) as Entity;
                Check(t!=null && e.ObjectName==t.ObjectName && e.Layer.Name==t.Layer.Name,"Lost entity or layer");
                if(e is Insert i && t is Insert j)
                {
                    Check(i.Block.Name==j.Block.Name && i.InsertPoint.Equals(j.InsertPoint),"Insert placement");
                    Check(i.Attributes.Select(v=>(v.Tag,v.Value,v.HorizontalAlignment,v.VerticalAlignment)).SequenceEqual(j.Attributes.Select(v=>(v.Tag,v.Value,v.HorizontalAlignment,v.VerticalAlignment))),"Attributes");
                }
                if(e is Dimension d && t is Dimension g)
                    Check(Math.Abs(d.Measurement-g.Measurement)<.001 && d.Block.Name==g.Block.Name,"Native dimension");
                if(e is TextEntity text && t is TextEntity read)
                    Check(text.Value==read.Value && text.HorizontalAlignment==read.HorizontalAlignment,"Text and alignment");
            }
        }
    }
    static void Decode(Stream input, bool inspect)
    {
        // This path is enabled only by a local operator. Do not follow xrefs
        // or use paths, names or URLs embedded in a drawing as input files.
        // The digest belongs to the exact input stream, before any conversion.
        // The original --decode protocol for assets remains a plain DXF.
        var digest=inspect ? System.Security.Cryptography.SHA256.HashData(input) : null;
        input.Position=0;
        var doc=DwgReader.Read(input,new DwgReaderConfiguration{ Failsafe=false, CrcCheck=true },null);
        long total=0;
        foreach(var b in doc.BlockRecords)
        {
            total+=b.Entities.Count;
            Check(total<=(inspect ? 75000 : 25000),"Too many DWG entities");
        }
        doc.Header.Version=ACadVersion.AC1032;
        using var output=new MemoryStream();
        DxfWriter.Write(output,doc,false,new DxfWriterConfiguration(),null);
        var dxf=output.ToArray();
        int maxMiB=inspect ? 16 : 4;
        Check(dxf.Length>0 && dxf.Length<=maxMiB*1024*1024,"Converted DXF exceeds "+maxMiB+" MiB");
        using var target=Console.OpenStandardOutput();
        if(inspect) target.Write(digest);
        target.Write(dxf);
    }
    static int Main(string[] args)
    {
        try
        {
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            using var input=new MemoryStream();
            Console.OpenStandardInput().CopyTo(input);
            Check(input.Length>0 && input.Length<=32*1024*1024,"DXF input size");
            input.Position=0;
            if(args.Length==1 && (args[0]=="--decode" || args[0]=="--inspect"))
            {
                Decode(input,args[0]=="--inspect");
                return 0;
            }
            Check(args.Length==0,"Unknown mode");
            var config=new DxfReaderConfiguration { Failsafe=false,CreateDefaults=true };
            using var source = new MemoryStream(input.GetBuffer(), 0, (int)input.Length, false);
            var model=DxfReader.Read(input,config,null);
            RestoreAttributeAlignment(source, model);
            Check(model.Header.Version==ACadVersion.AC1032,"Expected CADBereit R2018");
            // Only a dummy Normal plot style exists in our files. This writer
            // skips ACDBPLACEHOLDER objects, so leave no dangling pointer.
            model.RootDictionary.Remove("ACAD_PLOTSTYLENAME");
            model.CreateDefaults();
            // No AcDbTable entities are emitted. The generated default table
            // style is incomplete for AutoCAD 2027 and triggers AUDIT repairs.
            model.TableStyles.Remove("Standard");
            model.SummaryInfo.Author="";
            model.SummaryInfo.LastSavedBy="";
            using var encoded=new MemoryStream();
            DwgWriter.Write(encoded,model);
            var bytes=encoded.ToArray();
            NormalizePageCount(bytes);
            using var result=new MemoryStream(bytes,false);
            var check=DwgReader.Read(result,new DwgReaderConfiguration{ Failsafe=false, CrcCheck=true },null);
            Validate(model,check);
            Console.OpenStandardOutput().Write(bytes);
            return 0;
        }
        catch(Exception ex)
        {
            Console.Error.WriteLine(ex.GetType().Name+" "+ex.Message);
            return 1;
        }
    }
}
