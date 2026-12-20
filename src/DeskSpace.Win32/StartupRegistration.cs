using Microsoft.Win32;
using System;
using System.IO;
namespace DeskSpace;

internal static class StartupRegistration
{
    private const string KeyPath=@"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Name="DeskSpace";
    private static string Command
    {
        get
        {
            string exe=Environment.ProcessPath??throw new InvalidOperationException("Executable path unavailable.");
            string command="\""+exe+"\"";
            if(Path.GetFileNameWithoutExtension(exe).Equals("dotnet",StringComparison.OrdinalIgnoreCase))
                command+=" \""+Path.Combine(AppContext.BaseDirectory,"DeskSpace.dll")+"\"";
            command+=" --startup";
            if(command.Length>260)throw new InvalidOperationException("Move Desk Space to a shorter folder path before enabling Windows startup.");
            return command;
        }
    }
    public static bool Enabled
    {
        get{using var key=Registry.CurrentUser.OpenSubKey(KeyPath);return key?.GetValue(Name) is string existing&&string.Equals(existing,Command,StringComparison.OrdinalIgnoreCase);}
    }
    public static void Set(bool enabled)
    {
        if(enabled)
        {
            string command=Command;
            using var key=Registry.CurrentUser.CreateSubKey(KeyPath);
            key.SetValue(Name,command,RegistryValueKind.String);
        }
        else
        {
            using var key=Registry.CurrentUser.OpenSubKey(KeyPath,true);
            if(key?.GetValue(Name) is string existing&&string.Equals(existing,Command,StringComparison.OrdinalIgnoreCase))key.DeleteValue(Name,false);
        }
    }
    // Keep a prior explicit opt-in working when the portable release is upgraded or moved.
    // Never touch Windows' own Startup Apps approval/disable state.
    public static void UpdateExistingLocation()
    {
        if(!Enabled)return;
        using var key=Registry.CurrentUser.OpenSubKey(KeyPath,true);
        if(key!=null&&key.GetValue(Name) is string old&&old!=Command)key.SetValue(Name,Command,RegistryValueKind.String);
    }
}
