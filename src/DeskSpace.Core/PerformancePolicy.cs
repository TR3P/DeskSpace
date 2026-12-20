namespace DeskSpace.Core;

public static class PerformancePolicy
{
    // Keep source aspect ratio and never retain a bitmap larger than the destination.
    public static (int Width,int Height) IconBounds(int width,int height,int target)
    {
        target=Math.Max(1,target);
        if(width<=0||height<=0)throw new ArgumentOutOfRangeException(nameof(width));
        double scale=Math.Min(1.0,(double)target/Math.Max(width,height));
        return (Math.Max(1,(int)Math.Round(width*scale)),Math.Max(1,(int)Math.Round(height*scale)));
    }
    // Content changes affect artwork for shortcuts and icon-bearing executables/resources.
    public static readonly IReadOnlyList<string> ArtworkPatterns=Array.AsReadOnly(new[]{"*.lnk","*.url","*.exe","*.ico","*.dll","*.cpl","*.scr","*.appref-ms","*.website"});
    public static bool ArtworkContentChanges(string path)
        =>ArtworkPatterns.Any(pattern=>path.EndsWith(pattern[1..],StringComparison.OrdinalIgnoreCase));
    // Archive and Normal are bookkeeping flags, not Shell artwork/visibility state.
    public static FileAttributes ArtworkAttributes(FileAttributes attributes)
        =>attributes & ~(FileAttributes.Archive|FileAttributes.Normal);
}
