using System;
using System.Runtime.InteropServices;

namespace DeskSpace;

// Preview only. The compositor may accept the accent policy without displaying
// blur on an UpdateLayeredWindow surface. Preserve the existing layered HWND.
internal static unsafe class BackdropBlur
{
    private const int AccentPolicy = 19;
    private const int BlurBehind = 3;

    [StructLayout(LayoutKind.Sequential)]
    private struct Accent
    {
        public int State,Flags,Color,Animation;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct AttributeData
    {
        public int Attribute;
        public void* Data;
        public nuint Size;
    }

    [DllImport("user32.dll",ExactSpelling=true)]
    private static extern bool SetWindowCompositionAttribute(IntPtr window,ref AttributeData data);

    public static bool TrySet(IntPtr window,bool enabled)
    {
        var accent=new Accent{State=enabled?BlurBehind:0};
        var data=new AttributeData{Attribute=AccentPolicy,Data=&accent,Size=(nuint)sizeof(Accent)};
        try{return SetWindowCompositionAttribute(window,ref data);}
        catch(EntryPointNotFoundException){return false;}
    }
}
