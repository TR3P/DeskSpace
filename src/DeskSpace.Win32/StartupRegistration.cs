using Microsoft.Win32;
using System;
using System.Diagnostics;
using System.IO;
using System.Security.Principal;
using System.Text;
using System.Xml;
using System.Xml.Linq;
namespace DeskSpace;

// Use Windows' inbox Task Scheduler CLI rather than reflection-based COM automation,
// which would be unsuitable for the standalone Native AOT executable.
internal static class StartupRegistration
{
    private const string KeyPath=@"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string LegacyName="DeskSpace";
    private static readonly XNamespace Ns="http://schemas.microsoft.com/windows/2004/02/mit/task";
    private static string UserSid
    {
        get{using var identity=WindowsIdentity.GetCurrent();return identity.User?.Value??throw new InvalidOperationException("Current user SID unavailable.");}
    }
    private static string TaskName=>"\\DeskSpace-"+UserSid;
    private static string Executable=>Environment.ProcessPath??throw new InvalidOperationException("Executable path unavailable.");
    private static string Arguments=>Path.GetFileNameWithoutExtension(Executable).Equals("dotnet",StringComparison.OrdinalIgnoreCase)
        ?"\""+Path.Combine(AppContext.BaseDirectory,"DeskSpace.dll")+"\" --startup":"--startup";
    private static string LegacyCommand=>"\""+Executable+"\" "+Arguments;
    private static void RemoveLegacy()
    {
        // An explicit startup-toggle operation owns this dedicated DeskSpace value,
        // including registrations pointing to an earlier portable executable.
        using var key=Registry.CurrentUser.OpenSubKey(KeyPath,true);
        key?.DeleteValue(LegacyName,false);
    }
    private sealed record Result(int Code,string Output,string Error);
    private static Result Run(params string[] args)
    {
        var info=new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"schtasks.exe"))
        {
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,RedirectStandardError=true
        };
        foreach(var arg in args)info.ArgumentList.Add(arg);
        using var process=Process.Start(info)??throw new InvalidOperationException("Could not start Task Scheduler.");
        var output=process.StandardOutput.ReadToEndAsync();
        var error=process.StandardError.ReadToEndAsync();
        if(!process.WaitForExit(8000))
        {
            try{process.Kill();}catch(InvalidOperationException){}
            throw new TimeoutException("Task Scheduler did not respond.");
        }
        return new(process.ExitCode,output.GetAwaiter().GetResult(),error.GetAwaiter().GetResult());
    }
    private static void RequireSuccess(Result result,string operation)
    {
        if(result.Code!=0)throw new InvalidOperationException(operation+" failed. "+(string.IsNullOrWhiteSpace(result.Error)?result.Output:result.Error).Trim());
    }
    private static XElement? Query(string task)
    {
        var result=Run("/Query","/TN",task,"/XML");
        if(result.Code==0)return XElement.Parse(result.Output.TrimStart('\uFEFF'));
        // A missing task and a query failure both return a nonzero exit code.
        // Confirm service availability and absence by listing visible task names.
        var list=Run("/Query","/FO","CSV","/NH");
        RequireSuccess(list,"Task Scheduler query");
        if(list.Output.Contains("\""+task+"\"",StringComparison.OrdinalIgnoreCase))
            RequireSuccess(result,"DeskSpace task query");
        return null;
    }
    private static bool IsEnabled(XElement? task)
    {
        if(task==null)return false;
        var exec=task.Element(Ns+"Actions")?.Element(Ns+"Exec");
        return string.Equals(((string?)exec?.Element(Ns+"Command"))?.Trim('"'),Executable,StringComparison.OrdinalIgnoreCase)
            &&string.Equals((string?)exec?.Element(Ns+"Arguments"),Arguments,StringComparison.OrdinalIgnoreCase)
            &&(string?)task.Element(Ns+"Settings")?.Element(Ns+"Enabled")!="false"
            &&task.Element(Ns+"Triggers")?.Element(Ns+"LogonTrigger") is XElement trigger
            &&(string?)trigger.Element(Ns+"Enabled")!="false";
    }
    public static (bool Enabled,bool HasLegacyEntry) Read()
    {
        var task=Query(TaskName);
        using var key=Registry.CurrentUser.OpenSubKey(KeyPath);
        var legacy=key?.GetValue(LegacyName) as string;
        return (IsEnabled(task)||string.Equals(legacy,LegacyCommand,StringComparison.OrdinalIgnoreCase),legacy!=null);
    }
    private static XElement Definition()
    {
        XElement E(string name,object value)=>new(Ns+name,value);
        return new XElement(Ns+"Task",new XAttribute("version","1.2"),
            new XElement(Ns+"RegistrationInfo",E("Description","Starts DeskSpace in the current user's interactive desktop session.")),
            new XElement(Ns+"Triggers",new XElement(Ns+"LogonTrigger",
                E("Enabled",true),E("UserId",UserSid),E("Delay","PT0S"))),
            new XElement(Ns+"Principals",new XElement(Ns+"Principal",new XAttribute("id","DeskSpaceUser"),
                E("UserId",UserSid),E("LogonType","InteractiveToken"),E("RunLevel","LeastPrivilege"))),
            new XElement(Ns+"Settings",
                E("MultipleInstancesPolicy","IgnoreNew"),
                E("DisallowStartIfOnBatteries",false),E("StopIfGoingOnBatteries",false),
                E("AllowHardTerminate",true),E("StartWhenAvailable",false),E("RunOnlyIfNetworkAvailable",false),
                E("AllowStartOnDemand",true),E("Enabled",true),E("Hidden",false),E("RunOnlyIfIdle",false),
                E("WakeToRun",false),E("ExecutionTimeLimit","PT0S"),E("Priority",4)),
            new XElement(Ns+"Actions",new XAttribute("Context","DeskSpaceUser"),
                new XElement(Ns+"Exec",E("Command",Executable),E("Arguments",Arguments),
                    E("WorkingDirectory",AppContext.BaseDirectory))));
    }
    public static void Set(bool enabled)
    {
        string task=TaskName;
        if(!enabled)
        {
            // Do not end the current process even if it was started by the task.
            if(Query(task)!=null)RequireSuccess(Run("/Delete","/TN",task,"/F"),"Removing DeskSpace startup task");
            RemoveLegacy();
            return;
        }
        // Register the new task before retiring the legacy entry so a failed
        // registration cannot silently remove working automatic startup.
        var previous=Query(task);
        string xml=Path.Combine(Path.GetTempPath(),"DeskSpace-startup-"+Guid.NewGuid().ToString("N")+".xml");
        try
        {
            WriteDefinition(xml,Definition());
            try
            {
                RequireSuccess(Run("/Create","/TN",task,"/XML",xml,"/F"),"Creating DeskSpace startup task");
                if(!IsEnabled(Query(task)))throw new InvalidOperationException("The created DeskSpace task could not be verified.");
                RemoveLegacy();
            }
            catch(Exception migrationError)
            {
                try
                {
                    if(previous!=null)
                    {
                        WriteDefinition(xml,previous);
                        RequireSuccess(Run("/Create","/TN",task,"/XML",xml,"/F"),"Restoring the previous DeskSpace startup task");
                    }
                    else
                    {
                        var deletion=Run("/Delete","/TN",task,"/F");
                        if(deletion.Code!=0&&Query(task)!=null)
                            RequireSuccess(deletion,"Removing the replacement DeskSpace startup task");
                    }
                }
                catch(Exception rollbackError)
                {
                    Native.Log("Startup task rollback",rollbackError);
                    throw new InvalidOperationException(
                        migrationError.Message+" Startup rollback failed: "+rollbackError.Message,migrationError);
                }
                throw;
            }
        }
        finally{try{File.Delete(xml);}catch(IOException){}catch(UnauthorizedAccessException){}}
    }
    private static void WriteDefinition(string path,XElement definition)
    {
        using var writer=XmlWriter.Create(path,new XmlWriterSettings{Encoding=Encoding.Unicode,Indent=true});
        definition.Save(writer);
    }
}
