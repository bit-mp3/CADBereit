#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.CSharp.RuntimeBinder;

// Operates only on the caller's disposable drawing database. No commands,
// document activation, disk access, or expressions from the patch.
internal static class Edits
{
    const double MaxDistance = 1e9;
    const string NewEntity = "layer layout color ";
    static readonly HashSet<string> AllowedTypes = new(StringComparer.Ordinal)
    {
        "AcDbLine", "AcDbArc", "AcDbCircle", "AcDbEllipse", "AcDbPolyline",
        "AcDb2dPolyline", "AcDb3dPolyline", "AcDbPoint", "AcDbSpline",
        "AcDbHatch", "AcDbSolid", "AcDbTrace", "AcDbText", "AcDbMText",
        "AcDbBlockReference", "AcDbLeader", "AcDbMLeader",
        "AcDbAlignedDimension", "AcDbRotatedDimension", "AcDbRadialDimension",
        "AcDbDiametricDimension", "AcDbOrdinateDimension", "AcDb2LineAngularDimension",
        "AcDb3PointAngularDimension", "AcDbArcDimension"
    };

    static void Check(bool condition, string message)
    {
        if (!condition) throw new ArgumentException(message);
    }

    static JsonElement Field(JsonElement j, string key)
    {
        Check(j.TryGetProperty(key, out var value), "Нужно поле " + key);
        return value;
    }

    static string Str(JsonElement j, string key, bool empty = false)
    {
        JsonElement element = Field(j, key);
        Check(element.ValueKind == JsonValueKind.String, "Ожидается строка " + key);
        string value = element.GetString()!;
        int max = key is "old" or "value" ? 4096 : 255;
        Check(value.Length <= max && (empty || !string.IsNullOrWhiteSpace(value)),
            "Недопустимая длина строки " + key);
        foreach (char c in value) Check(!char.IsControl(c), "Управляющий символ в " + key);
        if (key == "value")
            Check(!value.Contains("%<", StringComparison.Ordinal), "Автоматические поля не поддерживаются");
        return value;
    }

    static string Symbol(JsonElement j, string key)
    {
        string s = Str(j, key);
        Check(s == s.Trim() && s.IndexOfAny("<>/\\\":;?*|=,`".ToCharArray()) < 0,
            "Недопустимое имя " + key);
        return s;
    }

    static double Number(JsonElement e, double min = -MaxDistance, double max = MaxDistance)
    {
        if (e.ValueKind != JsonValueKind.Number || !e.TryGetDouble(out double n) ||
            !double.IsFinite(n) || n < min || n > max)
            throw new ArgumentException("Число вне допустимого диапазона");
        return n;
    }

    static int Color(JsonElement e, bool layer = false)
    {
        if (e.ValueKind != JsonValueKind.Number || !e.TryGetInt32(out int n) ||
            n < 1 || n > (layer ? 255 : 256))
            throw new ArgumentException("Требуется индекс цвета ACI");
        return n;
    }

    static double[] Point(JsonElement e, bool flat = false)
    {
        Check(e.ValueKind == JsonValueKind.Array && (e.GetArrayLength() == 2 ||
            (!flat && e.GetArrayLength() == 3)), "Ожидаются координаты точки");
        return new[] { Number(e[0]), Number(e[1]), e.GetArrayLength() == 3 ? Number(e[2]) : 0d };
    }

    static (double[] Start, double[] End) Segment(JsonElement j)
    {
        double[] a = Point(Field(j, "start")), b = Point(Field(j, "end"));
        Check(a[0] != b[0] || a[1] != b[1] || a[2] != b[2], "Нулевая длина линии");
        return (a, b);
    }

    static double Size(JsonElement j, string key) => Number(Field(j, key), double.Epsilon);
    static double Factor(JsonElement j) => Number(Field(j, "factor"), 1e-6, 1e6);
    static double Angle(JsonElement j, string key = "degrees") => Number(Field(j, key), -360000, 360000);

    // Enumerate the legal fields per operation. A typo must fail the patch.
    static string Operation(JsonElement j)
    {
        Check(j.ValueKind == JsonValueKind.Object, "Операция должна быть объектом JSON");
        string op = Str(j, "op");
        string keys = op switch
        {
            "create_layer" => "name color",
            "line" => NewEntity + "start end",
            "circle" => NewEntity + "center radius",
            "arc" => NewEntity + "center radius start_degrees end_degrees",
            "dimension" => NewEntity + "start end at factor",
            "polyline" => NewEntity + "points closed",
            "text" => NewEntity + "at height value degrees style",
            "insert" => NewEntity + "at block degrees factor",
            "move" or "copy" => "handle delta",
            "rotate" => "handle base degrees",
            "scale" => "handle base factor",
            "delete" => "handle",
            "set_text" or "set_dimension_text" => "handle old value",
            "set_text_height" => "handle height",
            "set_polyline" => "handle points closed",
            "set_attribute" => "handle tag old value",
            "set_line" => "handle start end",
            "set_radius" => "handle radius",
            "set_color" => "handle color",
            "set_layer" => "handle layer",
            _ => throw new ArgumentException("Неизвестная операция")
        };
        var fields = new HashSet<string>(keys.Split(' '), StringComparer.Ordinal) { "op" };
        foreach (var p in j.EnumerateObject())
            Check(fields.Remove(p.Name), "Лишнее или повторное поле операции");
        return op;
    }

    static string Layer(dynamic db, string name)
    {
        Check(!name.Contains('|'), "Слой внешней ссылки");
        dynamic layer = db.Layers.Item(name);
        Check(name.Equals((string)layer.Name, StringComparison.OrdinalIgnoreCase),
            "Слой не найден");
        Check(!(bool)layer.Lock, "Слой заблокирован");
        return (string)layer.Name;
    }

    // Resolve only local block definitions. InsertBlock also accepts DWG file
    // paths, so never pass the raw argument through to AutoCAD.
    static string Block(dynamic db, string name, bool insert)
    {
        Check(!name.Contains('|'), "Внешняя ссылка");
        dynamic b = db.Blocks.Item(name);
        string found = (string)b.Name;
        Check(found.Equals(name, StringComparison.OrdinalIgnoreCase) && !(bool)b.IsXRef &&
            !(bool)b.IsLayout, "Требуется локальный блок");
        if (insert)
            Check(!found.StartsWith('*') && !found.Contains("..") &&
                !found.EndsWith(".dwg", StringComparison.OrdinalIgnoreCase) &&
                !found.EndsWith(".dxf", StringComparison.OrdinalIgnoreCase) &&
                !found.EndsWith(".dwt", StringComparison.OrdinalIgnoreCase),
                "Нельзя загружать внешний или анонимный блок");
        return found;
    }

    static (double[] XY, bool Closed) Vertices(JsonElement j, bool closed)
    {
        JsonElement points = Field(j, "points");
        if (j.TryGetProperty("closed", out var flag))
        {
            Check(flag.ValueKind is JsonValueKind.True or JsonValueKind.False, "closed должно быть логическим");
            closed = flag.GetBoolean();
        }
        Check(points.ValueKind == JsonValueKind.Array && points.GetArrayLength() >= (closed ? 3 : 2)
            && points.GetArrayLength() <= 4096, "Неверное количество вершин");
        double[] xy = new double[points.GetArrayLength() * 2];
        int cursor = 0;
        foreach (var point in points.EnumerateArray())
        {
            double[] p = Point(point, true);
            Check(cursor == 0 || p[0] != xy[cursor - 2] || p[1] != xy[cursor - 1],
                "Две соседние вершины совпадают");
            xy[cursor++] = p[0];
            xy[cursor++] = p[1];
        }
        Check(!closed || xy[0] != xy[^2] || xy[1] != xy[^1],
            "При closed=true не повторяйте начальную вершину");
        return (xy, closed);
    }

    static object SetPolyline(dynamic entity, JsonElement j, string handle)
    {
        bool wasClosed = entity.Closed;
        var (xy, closed) = Vertices(j, wasClosed);
        double[] normal = (double[])entity.Normal;
        Check(normal.Length == 3 && normal[0] == 0 && normal[1] == 0 && normal[2] == 1 &&
            (double)entity.Thickness == 0, "Нужна плоская полилиния с нормалью +Z");
        double[] original = (double[])entity.Coordinates;
        int n = original.Length / 2;
        Check(n is >= 2 and <= 4096, "Число исходных вершин вне диапазона");
        // Replacing Coordinates alone cannot preserve per-segment widths or bulges.
        Check((double)entity.ConstantWidth == 0, "У полилинии задана ширина");
        for (int i = 0; i < (wasClosed ? n : n - 1); i++)
        {
            Check((double)entity.GetBulge(i) == 0, "У полилинии есть дуги");
            entity.GetWidth(i, out double startWidth, out double endWidth);
            Check(startWidth == 0 && endWidth == 0, "У сегмента задана ширина");
        }
        double elevation = entity.Elevation;
        entity.Coordinates = xy;
        entity.Closed = closed;
        Check(((double[])entity.Coordinates).AsSpan().SequenceEqual(xy) &&
            (bool)entity.Closed == closed && (double)entity.Elevation == elevation,
            "Не удалось записать все вершины");
        return new { op = "set_polyline", handle, vertices = xy.Length / 2, closed };
    }

    static object Dimension(dynamic space, JsonElement j)
    {
        var (a, b) = Segment(j);
        double[] at = Point(Field(j, "at"));
        Check(a[2] == b[2] && b[2] == at[2], "Размер должен лежать в одной горизонтальной плоскости");
        Check((b[0] - a[0]) * (at[1] - a[1]) != (b[1] - a[1]) * (at[0] - a[0]),
            "Вынесите размерную линию за пределы измеряемой прямой");
        dynamic d = space.AddDimAligned(a, b, at);
        if (j.TryGetProperty("factor", out _))
        {
            double f = Factor(j);
            d.ScaleFactor = f;
            Check((double)d.ScaleFactor == f, "Масштаб размера не изменён");
        }
        return d;
    }

    static object Arc(dynamic space, JsonElement j)
    {
        double a = Angle(j, "start_degrees"), b = Angle(j, "end_degrees");
        Check(Math.Abs(Math.IEEERemainder(b - a, 360)) > 1e-9, "Лучам дуги нужны разные направления");
        static double Radians(double d) => ((d % 360 + 360) % 360) * Math.PI / 180;
        return space.AddArc(Point(Field(j, "center")), Size(j, "radius"), Radians(a), Radians(b));
    }

    static object Add(dynamic db, string op, JsonElement j)
    {
        string layer = Layer((object)db, Symbol(j, "layer"));
        string layout = j.TryGetProperty("layout", out _) ? Str(j, "layout") : "Model";
        dynamic space = layout.Equals("Model", StringComparison.OrdinalIgnoreCase)
            ? db.ModelSpace : db.Layouts.Item(layout).Block;
        dynamic entity;
        switch (op)
        {
            case "line":
                var (a, b) = Segment(j);
                entity = space.AddLine(a, b);
                break;
            case "circle":
                entity = space.AddCircle(Point(Field(j, "center")), Size(j, "radius"));
                break;
            case "arc":
                entity = Arc((object)space, j);
                break;
            case "dimension":
                entity = Dimension((object)space, j);
                break;
            case "polyline":
                var (xy, closed) = Vertices(j, false);
                entity = space.AddLightWeightPolyline(xy);
                entity.Closed = closed;
                break;
            case "text":
                entity = space.AddText(Str(j, "value"), Point(Field(j, "at")), Size(j, "height"));
                if (j.TryGetProperty("style", out _))
                {
                    string style = Symbol(j, "style");
                    string localName = db.TextStyles.Item(style).Name;
                    Check(style.Equals(localName, StringComparison.OrdinalIgnoreCase), "Стиль не найден");
                    entity.StyleName = localName;
                    Check((string)entity.StyleName == localName, "Не удалось назначить стиль");
                }
                if (j.TryGetProperty("degrees", out _)) entity.Rotation = Angle(j) * Math.PI / 180;
                break;
            case "insert":
                string block = Block((object)db, Symbol(j, "block"), true);
                double f = j.TryGetProperty("factor", out _) ? Factor(j) : 1;
                double angle = j.TryGetProperty("degrees", out _) ? Angle(j) * Math.PI / 180 : 0;
                entity = space.InsertBlock(Point(Field(j, "at")), block, f, f, f, angle);
                break;
            default:
                throw new ArgumentException("Недопустимый тип объекта");
        }
        entity.Layer = layer;
        if (j.TryGetProperty("color", out var color)) entity.color = Color(color);
        Check((long)entity.OwnerID == (long)space.ObjectID && (string)entity.Layer == layer,
            "Неверное пространство или слой после создания");
        return new { op, handle = (string)entity.Handle, type = (string)entity.ObjectName, layout, layer };
    }

    static object Attribute(dynamic db, dynamic entity, string tag)
    {
        Check((bool)entity.HasAttributes, "У блока нет атрибутов");
        object? target = null;
        foreach (dynamic a in (Array)entity.GetAttributes())
        {
            if (!tag.Equals((string)a.TagString, StringComparison.OrdinalIgnoreCase)) continue;
            Check(target == null, "У блока повторяется заданный тег");
            Check(!(bool)a.Constant, "Постоянный атрибут");
            Layer((object)db, (string)a.Layer);
            target = a;
        }
        return target ?? throw new ArgumentException("Редактируемый атрибут не найден");
    }

    static object Change(dynamic db, HashSet<long> spaces, string op, JsonElement j)
    {
        string input = Str(j, "handle");
        Check(input.Length <= 16 && ulong.TryParse(input, NumberStyles.AllowHexSpecifier,
            CultureInfo.InvariantCulture, out _), "Нужен шестнадцатеричный handle");
        string handle = input.ToUpperInvariant().TrimStart('0');
        Check(handle.Length > 0, "Нулевой handle");
        dynamic entity = db.HandleToObject(handle);
        if (entity is null || !handle.Equals((string)entity.Handle, StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Объект не найден");
        string type = entity.ObjectName;
        Check(AllowedTypes.Contains(type) && spaces.Contains((long)entity.OwnerID),
            "Можно изменять только поддерживаемые объекты модели или листа");
        Layer((object)db, (string)entity.Layer);
        if (type == "AcDbBlockReference") Block((object)db, (string)entity.Name, false);

        switch (op)
        {
            case "set_text":
            case "set_attribute":
                string? tag = null;
                dynamic target = entity;
                if (op == "set_attribute")
                {
                    Check(type == "AcDbBlockReference", "Требуется вхождение блока");
                    tag = Str(j, "tag");
                    target = Attribute((object)db, (object)entity, tag);
                }
                else Check(type is "AcDbText" or "AcDbMText", "Требуется TEXT или MTEXT");
                string old = Str(j, "old", true), value = Str(j, "value", true);
                Check((string)target.TextString == old, "Текст изменился или не совпадает с old");
                target.TextString = value;
                Check((string)target.TextString == value, "AutoCAD изменил значение при записи");
                return new { op, handle, tag, old, value };
            case "set_dimension_text":
                Check(type.EndsWith("Dimension", StringComparison.Ordinal), "Требуется DIMENSION");
                string prior = Str(j, "old", true), replacement = Str(j, "value", true);
                Check((string)entity.TextOverride == prior, "Подпись размера не совпадает с old");
                entity.TextOverride = replacement;
                Check((string)entity.TextOverride == replacement, "Не удалось изменить подпись размера");
                return new { op, handle, old = prior, value = replacement };
            case "set_text_height":
                Check(type is "AcDbText" or "AcDbMText", "Требуется TEXT или MTEXT");
                double height = Size(j, "height");
                entity.Height = height;
                Check(Math.Abs((double)entity.Height / height - 1) <= 1e-10, "Высота текста не изменена");
                return new { op, handle, height };
            case "set_polyline":
                Check(type == "AcDbPolyline", "Требуется LWPOLYLINE");
                return SetPolyline((object)entity, j, handle);
            case "move":
            case "copy":
                double[] delta = Point(Field(j, "delta"));
                if (op == "copy") entity = entity.Copy();
                entity.Move(new double[3], delta);
                return new { op, handle = (string)entity.Handle, source_handle = handle, delta };
            case "rotate":
                double degrees = Angle(j);
                entity.Rotate(Point(Field(j, "base")), degrees * Math.PI / 180);
                return new { op, handle, degrees };
            case "scale":
                double factor = Factor(j);
                entity.ScaleEntity(Point(Field(j, "base")), factor);
                return new { op, handle, factor };
            case "set_layer":
                string layer = Layer((object)db, Symbol(j, "layer"));
                entity.Layer = layer;
                Check((string)entity.Layer == layer, "Слой не изменён");
                return new { op, handle, layer };
            case "set_color":
                int color = Color(Field(j, "color"));
                entity.color = color;
                Check((int)entity.color == color, "Цвет не изменён");
                return new { op, handle, color };
            case "set_line":
                Check(type == "AcDbLine", "Требуется LINE");
                var (start, end) = Segment(j);
                entity.StartPoint = start;
                entity.EndPoint = end;
                return new { op, handle, start, end };
            case "set_radius":
                Check(type is "AcDbCircle" or "AcDbArc", "Требуется CIRCLE или ARC");
                entity.Radius = Size(j, "radius");
                return new { op, handle, radius = (double)entity.Radius };
            case "delete":
                entity.Delete();
                return new { op, handle, deleted = true };
            default:
                throw new ArgumentException("Недопустимый тип правки");
        }
    }

    static object CreateLayer(dynamic db, JsonElement j)
    {
        string name = Symbol(j, "name");
        dynamic layers = db.Layers;
        int before = layers.Count;
        dynamic layer = layers.Add(name);
        Check((int)layers.Count == before + 1 && (string)layer.Name == name, "Слой уже существует");
        if (j.TryGetProperty("color", out var color)) layer.color = Color(color, true);
        return new { op = "create_layer", handle = (string)layer.Handle, name, color = (int)layer.color };
    }

    public static object Apply(dynamic db, JsonElement operations)
    {
        Check(operations.ValueKind == JsonValueKind.Array && operations.GetArrayLength() is >= 1 and <= 256,
            "Нужен массив от 1 до 256 операций");
        var spaces = new HashSet<long>();
        dynamic layouts = db.Layouts;
        int count = layouts.Count;
        for (int i = 0; i < count; i++) spaces.Add((long)layouts.Item(i).Block.ObjectID);
        var results = new List<object>();
        foreach (var j in operations.EnumerateArray())
        {
            try
            {
                string op = Operation(j);
                results.Add(op switch
                {
                    "create_layer" => CreateLayer((object)db, j),
                    "line" or "circle" or "polyline" or "text" or "insert" or "arc" or "dimension" =>
                        Add((object)db, op, j),
                    _ => Change((object)db, spaces, op, j)
                });
            }
            catch (ArgumentException e)
            {
                throw new ArgumentException($"Операция {results.Count + 1}. {e.Message}");
            }
            catch (Exception e) when (e is COMException or RuntimeBinderException or InvalidCastException)
            {
                throw new ArgumentException($"Операция {results.Count + 1}. AutoCAD отклонил правку. Код {e.HResult:X8}");
            }
        }
        return results;
    }
}
