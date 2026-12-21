using System.Text.Json;
using System.Text.Json.Serialization;

namespace DeskSpace.Core;

// Identity of the actual Explorer view: a recycled HWND/PID alone is not sufficient.
public sealed record DesktopIdentity(long Handle,uint ProcessId,long ProcessStartUtcTicks);
public enum RecoveryAction { WaitForExplorer, DiscardReplacedView, RestoreVisibility, Complete }
public sealed record RecoveryRecord([property:JsonRequired] string Token,[property:JsonRequired] DesktopIdentity Desktop,[property:JsonRequired] bool OriginallyVisible)
{
    [JsonRequired] public int Version {get;init;}=1;
    public bool Matches(DesktopIdentity current)=>Desktop==current;
    public RecoveryAction Decide(DesktopIdentity? current,bool currentVisible)
        => current==null?RecoveryAction.WaitForExplorer:!Matches(current)?RecoveryAction.DiscardReplacedView:
            currentVisible==OriginallyVisible?RecoveryAction.Complete:RecoveryAction.RestoreVisibility;
    [JsonIgnore] public bool Valid=>Version==1&&Guid.TryParseExact(Token,"N",out _)&&Desktop!=null&&Desktop.Handle!=0&&Desktop.ProcessId!=0&&Desktop.ProcessStartUtcTicks>0;
}

// Caller serializes operations across processes. Record MUST be flushed before hiding the desktop,
// and cleared only after successful restoration or verified replacement of Explorer's view.
public sealed class RecoveryJournal(string folder,int sessionId)
{
    public string PathName {get;}=Path.Combine(folder,$"desktop-recovery-{sessionId}.json");
    public RecoveryRecord? Read()
    {
        try
        {
            using var fs=File.OpenRead(PathName);
            var record=JsonSerializer.Deserialize(fs,RecoveryJsonContext.Default.RecoveryRecord);
            if(record==null||!record.Valid)throw new InvalidDataException("Invalid desktop recovery record.");
            return record;
        }
        catch(FileNotFoundException){return null;}
        catch(DirectoryNotFoundException){return null;}
    }
    public void Begin(RecoveryRecord record)
    {
        if(!record.Valid)throw new ArgumentException("Invalid recovery identity.",nameof(record));
        Directory.CreateDirectory(Path.GetDirectoryName(PathName)!);
        var temp=PathName+"."+Guid.NewGuid().ToString("N")+".tmp";
        try
        {
            using(var fs=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None))
            {JsonSerializer.Serialize(fs,record,RecoveryJsonContext.Default.RecoveryRecord);fs.Flush(true);}
            // Never silently overwrite an unresolved recovery from a previous session.
            File.Move(temp,PathName,false);
        }
        finally{File.Delete(temp);}
    }
    public bool Complete(string token)
    {
        var record=Read();
        if(record==null||record.Token!=token)return false;
        File.Delete(PathName);return true;
    }
    // Explicit manual recovery has verified Windows icons visible, so even a damaged
    // journal can be removed by the user-authorized repair operation.
    public void ClearAfterManualRestore(){try{File.Delete(PathName);}catch(DirectoryNotFoundException){}}
}

// Keep the legacy journal format while removing runtime reflection from AOT builds.
[JsonSerializable(typeof(RecoveryRecord))]
internal partial class RecoveryJsonContext : JsonSerializerContext { }
