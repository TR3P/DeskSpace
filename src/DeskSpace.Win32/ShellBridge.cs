using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Linq;
using DeskSpace.Core;
namespace DeskSpace;

// All Shell view access stays on the UI STA thread. The native desktop always owns the icons.
internal static class ShellBridge
{
    private static readonly Guid ClassShellWindows=new("9BA05972-F6A8-11CF-A442-00A0C90A8F39");
    private static readonly Guid ShellWindows=new("85CB6900-4D95-11CF-960C-0080C7F4EE85");
    private static readonly Guid ServiceProvider=new("6D5140C1-7436-11CE-8034-00AA006009FA");
    private static readonly Guid TopLevelBrowser=new("4C96BE40-915C-11CF-99D3-00AA004AE837");
    private static readonly Guid ShellBrowser=new("000214E2-0000-0000-C000-000000000046");
    private static readonly Guid FolderView=new("CDE725B0-CCC9-4519-917E-325D72FAB4CE");
    private static readonly Guid FolderView2=new("1AF3A467-214F-4298-908E-06B03E0B39F9");
    [StructLayout(LayoutKind.Explicit,Size=24)] private struct Variant
    { [FieldOffset(0)] public ushort Type; [FieldOffset(8)] public int Int; [FieldOffset(8)] public IntPtr Ptr; }
    [StructLayout(LayoutKind.Sequential)] private struct P {public int X,Y;public P(int x,int y){X=x;Y=y;}}
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int FindDesktop(IntPtr p,ref Variant loc,ref Variant root,int cls,out int hwnd,int options,out IntPtr dispatch);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int QueryService(IntPtr p,ref Guid service,ref Guid iid,out IntPtr result);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int OutPtr(IntPtr p,out IntPtr result);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int ItemCount(IntPtr p,uint flags,out int count);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int GetItem(IntPtr p,int index,out IntPtr pidl);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int ItemPosition(IntPtr p,IntPtr pidl,out P point);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int GetSpacing(IntPtr p,out P point);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int GetIconSize(IntPtr p,out int mode,out int size);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int AutoArrange(IntPtr p);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] private delegate int PositionItems(IntPtr p,uint count,[MarshalAs(UnmanagedType.LPArray,SizeParamIndex=1)] IntPtr[] pidls,[MarshalAs(UnmanagedType.LPArray,SizeParamIndex=1)] P[] points,uint flags);
    [DllImport("ole32.dll")] private static extern int CoCreateInstance(ref Guid cls,IntPtr outer,uint context,ref Guid iid,out IntPtr result);
    [DllImport("shell32.dll")] private static extern int SHGetNameFromIDList(IntPtr pidl,uint name,out IntPtr result);
    [DllImport("user32.dll")] private static extern bool ClientToScreen(IntPtr hwnd,ref P point);
    [DllImport("user32.dll")] private static extern bool ScreenToClient(IntPtr hwnd,ref P point);
    [DllImport("user32.dll")] private static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("oleacc.dll")] private static extern int AccessibleObjectFromWindow(IntPtr hwnd,uint objectId,ref Guid iid,out IntPtr accessible);
    private static readonly Guid IUnknownIid=new("00000000-0000-0000-C000-000000000046");
    private static T Method<T>(IntPtr p,int index) where T:Delegate=>Marshal.GetDelegateForFunctionPointer<T>(Marshal.ReadIntPtr(Marshal.ReadIntPtr(p),index*IntPtr.Size));
    private static void Check(int hr){if(hr<0)Marshal.ThrowExceptionForHR(hr);}
    private static IntPtr QI(IntPtr p,Guid iid)=>p!=IntPtr.Zero&&Marshal.QueryInterface(p,in iid,out var result)>=0?result:IntPtr.Zero;
    private static void Release(IntPtr p){if(p!=IntPtr.Zero)Marshal.Release(p);}
    private static void Free(IntPtr p){if(p!=IntPtr.Zero)Marshal.FreeCoTaskMem(p);}
    private static IntPtr DesktopShellView()
    {
        IntPtr sw=IntPtr.Zero,disp=IntPtr.Zero,provider=IntPtr.Zero,browser=IntPtr.Zero,view=IntPtr.Zero;
        try
        {
            var cls=ClassShellWindows;var iid=ShellWindows;
            Check(CoCreateInstance(ref cls,IntPtr.Zero,23,ref iid,out sw));
            var loc=new Variant{Type=3,Int=0};var root=new Variant();
            Check(Method<FindDesktop>(sw,15)(sw,ref loc,ref root,8,out _,1,out disp));
            if(disp==IntPtr.Zero)return IntPtr.Zero;
            provider=QI(disp,ServiceProvider);if(provider==IntPtr.Zero)return IntPtr.Zero;
            var service=TopLevelBrowser;var biid=ShellBrowser;
            Check(Method<QueryService>(provider,3)(provider,ref service,ref biid,out browser));
            Check(Method<OutPtr>(browser,15)(browser,out view));
            var result=view;view=IntPtr.Zero;return result;
        }
        finally{Release(view);Release(browser);Release(provider);Release(disp);Release(sw);}
    }

    private static string? Name(IntPtr pidl,uint form)
    {
        IntPtr name=IntPtr.Zero;
        try{return SHGetNameFromIDList(pidl,form,out name)>=0?Marshal.PtrToStringUni(name):null;}
        finally{Free(name);}
    }
    private static string? Key(IntPtr pidl)=>Name(pidl,0x80058000)??Name(pidl,0x80028000); // filesystem or desktop-absolute parsing name (virtual icons)
    internal sealed record Entry(string Key,int X,int Y);
    internal sealed record Snapshot(IntPtr View,bool Visible,bool AutoArrange,int IconSize,int CellWidth,int CellHeight,IReadOnlyList<Entry> Entries)
    {
        public Box Footprint(Entry e)=>NativeArrangement.Footprint(e.X,e.Y,IconSize,CellWidth,CellHeight);
    }
    // Read only the items near Space controls using the standard accessibility interface.
    // A missing or invalid hit rectangle falls back to the existing conservative cell.
    public static unsafe Dictionary<string,Box> HitBounds(Snapshot snapshot,IReadOnlyList<Entry> candidates)
    {
        var result=new Dictionary<string,Box>(StringComparer.OrdinalIgnoreCase);
        foreach(var e in candidates)result[e.Key]=snapshot.Footprint(e);
        if(candidates.Count==0)return result;
        IntPtr client=IntPtr.Zero,identity=IntPtr.Zero;
        try
        {
            // IAccessible vtable (IDispatch-based): accLocation = slot 22, accHitTest = slot 24. Called directly so the
            // app needs no Accessibility.dll / COM interop marshalling.
            var iid=new Guid("618736E0-3C3D-11CF-810C-00AA00389B71");
            if(AccessibleObjectFromWindow(snapshot.View,unchecked((uint)-4),ref iid,out client)<0||client==IntPtr.Zero)return result;
            identity=QI(client,IUnknownIid);
            var hitTest=(delegate* unmanaged[Stdcall]<IntPtr,int,int,Variant*,int>)Marshal.ReadIntPtr(Marshal.ReadIntPtr(client),24*IntPtr.Size);
            foreach(var e in candidates)
            {
                IntPtr item=IntPtr.Zero;
                try
                {
                    var hit=new Variant();
                    if(hitTest(client,e.X+snapshot.IconSize/2,e.Y+snapshot.IconSize/2,&hit)<0)continue;
                    int x,y,w,h,hr;
                    if(hit.Type==3&&hit.Int>0)hr=Location(client,hit.Int,out x,out y,out w,out h);
                    else if(hit.Type==9&&hit.Ptr!=IntPtr.Zero)
                    {
                        item=hit.Ptr;
                        var other=QI(item,IUnknownIid);bool same=other==identity;Release(other);
                        if(same)continue;
                        hr=Location(item,0,out x,out y,out w,out h);
                    }
                    else continue;
                    if(hr<0)continue;
                    result[e.Key]=NativeArrangement.HitBounds(result[e.Key],new Box(x,y,w,h),e.X,e.Y,snapshot.IconSize);
                }
                catch{ /* a stale native item continues to use its cell */ }
                finally{Release(item);}
            }
        }
        catch{ /* Explorer may not expose an accessible item; keep native priority */ }
        finally{Release(identity);Release(client);}
        return result;
    }
    private static unsafe int Location(IntPtr obj,int child,out int x,out int y,out int w,out int h)
    {
        var self=new Variant{Type=3,Int=child};int a=0,b=0,c=0,d=0;
        var f=(delegate* unmanaged[Stdcall]<IntPtr,int*,int*,int*,int*,Variant,int>)Marshal.ReadIntPtr(Marshal.ReadIntPtr(obj),22*IntPtr.Size);
        int hr=f(obj,&a,&b,&c,&d,self);
        x=a;y=b;w=c;h=d;return hr;
    }
    public static Snapshot? Read()
    {
        var hwnd=Native.DesktopView();
        if(hwnd==IntPtr.Zero)return null;
        if(!Native.IsWindowVisible(hwnd))return new(hwnd,false,false,48,96,90,[]);
        IntPtr view=IntPtr.Zero,folder=IntPtr.Zero,folder2=IntPtr.Zero;
        try
        {
            view=DesktopShellView();folder=QI(view,FolderView);if(folder==IntPtr.Zero)return null;
            folder2=QI(view,FolderView2);
            uint dpi=GetDpiForWindow(hwnd);double scale=(dpi==0?96:dpi)/96.0;
            int icon=(int)Math.Round(48*scale);
            if(folder2!=IntPtr.Zero&&Method<GetIconSize>(folder2,36)(folder2,out _,out int measured)>=0&&measured is >=16 and <=512)icon=measured;
            int cw=(int)Math.Max(icon+8,96*scale),ch=(int)Math.Max(icon+36,90*scale);
            if(Method<GetSpacing>(folder,12)(folder,out var spacing)>=0&&spacing.X>0&&spacing.Y>0)
            {cw=Math.Max(icon+4,spacing.X);ch=Math.Max(icon+16,spacing.Y);}
            int arrange=Method<AutoArrange>(folder,14)(folder);Check(arrange);
            Check(Method<ItemCount>(folder,7)(folder,2,out int count));
            var entries=new List<Entry>(count);var keys=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            for(int i=0;i<count;i++)
            {
                IntPtr pidl=IntPtr.Zero;
                try
                {
                    if(Method<GetItem>(folder,6)(folder,i,out pidl)<0||pidl==IntPtr.Zero)continue;
                    var key=Key(pidl);if(string.IsNullOrWhiteSpace(key)||!keys.Add(key))continue;
                    if(Method<ItemPosition>(folder,11)(folder,pidl,out var pos)>=0&&ClientToScreen(hwnd,ref pos))entries.Add(new(key,pos.X,pos.Y));
                }
                finally{Free(pidl);}
            }
            return new(hwnd,true,arrange==0,icon,cw,ch,entries);
        }
        catch(Exception ex){Native.Log("Read desktop",ex);return null;}
        finally{Release(folder2);Release(folder);Release(view);}
    }
    public static bool Position(Snapshot expected,IReadOnlyDictionary<string,(int X,int Y)> positions)
    {
        if(positions.Count==0)return true;
        if(expected.AutoArrange||!expected.Visible||Native.DesktopView()!=expected.View||!Native.IsWindowVisible(expected.View))return false;
        IntPtr view=IntPtr.Zero,folder=IntPtr.Zero;
        var pidls=new Dictionary<string,IntPtr>(StringComparer.OrdinalIgnoreCase);
        try
        {
            view=DesktopShellView();folder=QI(view,FolderView);if(folder==IntPtr.Zero||Method<AutoArrange>(folder,14)(folder)!=1)return false;
            Check(Method<ItemCount>(folder,7)(folder,2,out int count));
            for(int i=0;i<count&&pidls.Count<positions.Count;i++)
            {
                IntPtr pidl=IntPtr.Zero;
                try
                {
                    if(Method<GetItem>(folder,6)(folder,i,out pidl)<0||pidl==IntPtr.Zero)continue;
                    var key=Key(pidl);
                    if(key!=null&&positions.ContainsKey(key)&&pidls.TryAdd(key,pidl))pidl=IntPtr.Zero;
                }
                finally{Free(pidl);}
            }
            if(pidls.Count!=positions.Count||Native.DesktopView()!=expected.View||!Native.IsWindowVisible(expected.View))return false;
            var ids=new IntPtr[positions.Count];var points=new P[positions.Count];int index=0;
            foreach(var (key,pos) in positions)
            {
                var p=new P(pos.X,pos.Y);if(!ScreenToClient(expected.View,ref p))return false;
                ids[index]=pidls[key];points[index++]=p;
            }
            // SVSI_POSITIONITEM only: no selection changes, no file operations, no ListView messages.
            return Method<PositionItems>(folder,16)(folder,(uint)ids.Length,ids,points,0x80)>=0;
        }
        catch(Exception ex){Native.Log("Position desktop icons",ex);return false;}
        finally{foreach(var pidl in pidls.Values)Free(pidl);Release(folder);Release(view);}
    }
}
