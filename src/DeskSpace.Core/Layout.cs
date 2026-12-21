using System.Text.Json;
using System.Text.Json.Serialization;
namespace DeskSpace.Core;

// Source-generated serializer: no reflection-based metadata is built at runtime, and the
// same options object is reused for every save (a new JsonSerializerOptions per call
// rebuilds and caches type metadata each time).
[JsonSourceGenerationOptions(WriteIndented=true)]
[JsonSerializable(typeof(Layout))]
public partial class LayoutJsonContext : JsonSerializerContext{}

public record struct Box(double X, double Y, double W, double H)
{
    public double Right => X + W;
    public double Bottom => Y + H;
    public bool Intersects(Box b) => X < b.Right && Right > b.X && Y < b.Bottom && Bottom > b.Y;
    public Box Clamp(double width, double height)
    {
        width = Math.Max(1, width); height = Math.Max(1, height);
        var w = Math.Clamp(double.IsFinite(W) ? W : 300, 1, width);
        var h = Math.Clamp(double.IsFinite(H) ? H : 220, 1, height);
        return new(Math.Clamp(double.IsFinite(X) ? X : 0, 0, width-w),
            Math.Clamp(double.IsFinite(Y) ? Y : 0, 0, height-h), w, h);
    }
}

public sealed record SpaceAppearance
{
    public const string DefaultColor="#202730";
    public string Color { get; init; } = DefaultColor;
    public const double FillOpacity = 0.15;
    public bool BorderOnly { get; init; }
    public static bool ValidColor(string? value)=>value is {Length:7}&&value[0]=='#'&&value.Skip(1).All(Uri.IsHexDigit);
    public SpaceAppearance Normalize()=>this with {
        Color=ValidColor(Color)?Color.ToUpperInvariant():DefaultColor
    };
}

public sealed class Space
{
    public string Id { get; set; } = Guid.NewGuid().ToString("N");
    public string Name { get; set; } = "New Space";
    public Box Bounds { get; set; } = new(100, 100, 324, 236);
    public List<string> Items { get; set; } = [];
    public string MonitorId { get; set; } = "";
    public SpaceAppearance Appearance {get;set;} = new();
    public MonitorReturn? ReturnTo { get; set; }
    public void SetBounds(Box bounds,bool resize=false)
    {
        var previous=Bounds;Bounds=bounds;
        if(resize&&ReturnTo is MonitorReturn home)
            ReturnTo=home with {Bounds=home.Bounds with {
                W=Math.Abs(bounds.W-previous.W)>.1?bounds.W:home.Bounds.W,
                H=Math.Abs(bounds.H-previous.H)>.1?bounds.H:home.Bounds.H}};
    }
}

public sealed class Layout
{
    public int Version { get; set; } = 1;
    public OverlayGridSettings OverlayGrid { get; set; } = new();
    public bool NativePositionsImported { get; set; }
    public List<Space> Spaces { get; set; } = [];
    public Dictionary<string, Box> LoosePositions { get; set; } = new(StringComparer.OrdinalIgnoreCase);
    public Dictionary<string,string> LooseMonitors {get;set;}=new(StringComparer.OrdinalIgnoreCase);
    public Dictionary<string,MonitorReturn> LooseReturns {get;set;}=new(StringComparer.OrdinalIgnoreCase);
    // Overlay-only consumers never interpret legacy icon membership or coordinates.
    // Keep those serialized fields for older builds and rollback.
    public void NormalizeOverlay()
    {
        OverlayGrid=(OverlayGrid??new()).Normalize();
        Spaces ??= [];
        var ids=new HashSet<string>();
        Spaces=Spaces.Where(s=>s!=null).ToList();
        foreach(var s in Spaces)
        {
            if(string.IsNullOrWhiteSpace(s.Id)||!ids.Add(s.Id)){s.Id=Guid.NewGuid().ToString("N");ids.Add(s.Id);}
            if(string.IsNullOrWhiteSpace(s.Name))s.Name="Space";
            s.Appearance=(s.Appearance??new()).Normalize();
            if(s.ReturnTo!=null&&string.IsNullOrEmpty(s.ReturnTo.MonitorId))s.ReturnTo=null;
        }
    }
    public void Normalize()
    {
        NormalizeOverlay();
        LoosePositions = new(LoosePositions ?? [], StringComparer.OrdinalIgnoreCase);
        LooseMonitors=new(LooseMonitors??[],StringComparer.OrdinalIgnoreCase);
        LooseReturns=new(LooseReturns??[],StringComparer.OrdinalIgnoreCase);
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var s in Spaces)
        {
            s.Items = (s.Items ?? []).Where(p => !string.IsNullOrWhiteSpace(p) && seen.Add(p)).ToList();
        }
    }
    public void ImportLoosePositions(IReadOnlyDictionary<string,Box> nativePositions)
    {
        var grouped=new HashSet<string>(Spaces.SelectMany(s=>s.Items),StringComparer.OrdinalIgnoreCase);
        // v0.1/v0.1.1 generated a left-hand layout; migrate it once, preserving all Spaces.
        if(!NativePositionsImported){LoosePositions.Clear();LooseMonitors.Clear();LooseReturns.Clear();}
        foreach(var (key,pos) in nativePositions)
            if(!grouped.Contains(key)&&!LoosePositions.ContainsKey(key))LoosePositions[key]=pos;
        NativePositionsImported=true;
    }
    public void MoveItems(IEnumerable<string> keys, Space? destination, int? insertAt = null)
    {
        var items = keys.Distinct(StringComparer.OrdinalIgnoreCase).ToList();
        if (destination != null && !Spaces.Contains(destination)) throw new InvalidOperationException("Unknown Space.");
        var set = new HashSet<string>(items, StringComparer.OrdinalIgnoreCase);
        int idx = insertAt ?? destination?.Items.Count ?? 0;
        if (destination != null) idx -= destination.Items.Take(Math.Max(0, idx)).Count(set.Contains);
        foreach (var s in Spaces) s.Items.RemoveAll(set.Contains);
        if (destination != null)
        {
            destination.Items.InsertRange(Math.Clamp(idx, 0, destination.Items.Count), items);
            foreach (var p in items) ForgetLoose(p);
        }
    }
    public void ForgetLoose(string key){LoosePositions.Remove(key);LooseMonitors.Remove(key);LooseReturns.Remove(key);}
    public string LooseMonitor(string key,string primary)=>LooseMonitors.TryGetValue(key,out var id)&&!string.IsNullOrEmpty(id)?id:primary;
    public void PlaceLoose(string key,string monitor,Box bounds,bool explicitMove=false)
    {
        LoosePositions[key]=bounds;LooseMonitors[key]=monitor;
        if(explicitMove)LooseReturns.Remove(key);
    }
    public void RenameItem(string oldKey, string newKey)
    {
        foreach (var s in Spaces)
        {
            for (int i=0; i<s.Items.Count; i++) if (string.Equals(s.Items[i],oldKey,StringComparison.OrdinalIgnoreCase)) s.Items[i]=newKey;
        }
        if (LoosePositions.Remove(oldKey, out var b)) LoosePositions[newKey]=b;
        if(LooseMonitors.Remove(oldKey,out var monitor))LooseMonitors[newKey]=monitor;
        if(LooseReturns.Remove(oldKey,out var home))LooseReturns[newKey]=home;
        Normalize();
    }
}

public static class GridPlacement
{
    public const double CellWidth = 96, CellHeight = 90;
    public static Box? NearestFree(Box desired,double width,double height,IEnumerable<Box> occupied)
    {
        if(desired.W>width||desired.H>height)return null;
        var obstacles=occupied.ToArray();var target=desired.Clamp(width,height);
        var xs=new[]{target.X,0,width-target.W}.Concat(obstacles.SelectMany(o=>new[]{o.X-target.W,o.Right}))
            .Where(x=>x>=0&&x+target.W<=width).Distinct().ToArray();
        var ys=new[]{target.Y,0,height-target.H}.Concat(obstacles.SelectMany(o=>new[]{o.Y-target.H,o.Bottom}))
            .Where(y=>y>=0&&y+target.H<=height).Distinct().ToArray();
        Box? best=null;double distance=double.PositiveInfinity;
        foreach(var x in xs)foreach(var y in ys)
        {
            double d=(x-target.X)*(x-target.X)+(y-target.Y)*(y-target.Y);
            if(d>=distance)continue;
            var b=new Box(x,y,target.W,target.H);
            if(obstacles.Any(b.Intersects))continue;
            best=b;distance=d;
        }
        return best;
    }
    public static Box? FirstFree(double width, double height, IEnumerable<Box> occupied, double startX=8, double startY=8,double cellWidth=CellWidth,double cellHeight=CellHeight)
    {
        var all = occupied.ToArray();
        for (double x=startX; x+cellWidth<=width-4; x+=cellWidth)
            for (double y=startY; y+cellHeight<=height-4; y+=cellHeight)
            {
                var b = new Box(x,y,cellWidth,cellHeight);
                if (!all.Any(b.Intersects)) return b;
            }
        return null;
    }
}
public sealed class LayoutStore(string folder)
{
    public string Folder { get; } = folder;
    public string PathName => Path.Combine(Folder,"layout.json");
    public string Backup => Path.Combine(Folder,"layout.backup.json");
    public string? Warning { get; private set; }
    public static Layout? Parse(string json)=>JsonSerializer.Deserialize(json,LayoutJsonContext.Default.Layout);
    public static byte[] Serialize(Layout l)=>JsonSerializer.SerializeToUtf8Bytes(l,LayoutJsonContext.Default.Layout);
    public Layout Load(bool overlayOnly=false)
    {
        foreach (var p in new[]{PathName,Backup})
        {
            if (!File.Exists(p)) continue;
            try
            {
                var l = Parse(File.ReadAllText(p)) ?? throw new InvalidDataException("Empty layout.");
                if (l.Version != 1) throw new InvalidDataException("Unsupported layout version.");
                if(overlayOnly)l.NormalizeOverlay();else l.Normalize();
                if (p==Backup) Warning = "Recovered the last backup. The unreadable primary layout has been preserved.";
                return l;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException or InvalidDataException or ArgumentException)
            {
                Warning = "Could not read layout: " + ex.Message;
                try { File.Copy(p,p+".unreadable-"+DateTime.UtcNow.ToString("yyyyMMddHHmmssfff")); } catch { }
            }
        }
        return new();
    }
    public void Save(Layout l)
    {
        Directory.CreateDirectory(Folder);
        var bytes = Serialize(l);
        // One read of the existing file serves both the "unchanged" check and the backup validity check.
        byte[]? existing = File.Exists(PathName) ? File.ReadAllBytes(PathName) : null;
        // Avoid flushing the same layout repeatedly on benign file notifications.
        if(existing!=null&&existing.AsSpan().SequenceEqual(bytes))return;
        var temporary = Path.Combine(Folder, "layout."+Guid.NewGuid().ToString("N")+".tmp");
        try
        {
            using (var fs = new FileStream(temporary,FileMode.CreateNew,FileAccess.Write,FileShare.None)) { fs.Write(bytes); fs.Flush(true); }
            if (existing!=null)
            {
                // Only preserve a valid primary as the next backup.
                bool good=false;
                try { good=JsonSerializer.Deserialize(existing,LayoutJsonContext.Default.Layout)?.Version==1; } catch {}
                File.Replace(temporary,PathName,good?Backup:null);
            }
            else File.Move(temporary,PathName);
        }
        finally { if (File.Exists(temporary)) File.Delete(temporary); }
    }
}
