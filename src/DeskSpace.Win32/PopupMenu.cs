using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
namespace DeskSpace;

// Space context menu: a real Win32 popup menu (keyboard navigation, submenu, dismissal on outside click all come from
// Windows) whose items are owner-drawn so they match the app's dark style, glyphs and swatches.
internal sealed unsafe class PopupMenu
{
    private enum Kind{Item,Check,Separator,Parent,Swatch}
    private sealed class Entry
    {
        public Kind Kind;public string Text="";public Action? Action;public bool Enabled=true,Checked;public uint Color;
        public List<Entry>? Children;public int Id,Index;
    }
    [DllImport("user32.dll")] private static extern bool EndMenu();
    [DllImport("gdi32.dll")] private static extern int ExcludeClipRect(IntPtr dc,int left,int top,int right,int bottom);
    private static bool open;
    // Closes a menu that is showing (used when the app shuts down).
    public static void CloseOpen(){if(open)EndMenu();}
    private readonly List<Entry> root=new();
    private readonly List<Entry> flat=new();
    private double scale=1;

    public void Item(string text,Action action,bool enabled=true)=>root.Add(new(){Kind=Kind.Item,Text=text,Action=action,Enabled=enabled});
    public void Separator()=>root.Add(new(){Kind=Kind.Separator,Enabled=false});
    public void Check(string text,bool? state,Action<bool> apply)
        =>root.Add(new(){Kind=Kind.Check,Text=text,Checked=state==true,Enabled=state.HasValue,Action=()=>apply(state!=true)});
    public void ColorChoices(string selected,Action<string> apply)
    {
        var presets=new (string Name,string Hex)[]{("Charcoal","#202730"),("Slate","#334155"),("Blue","#2563EB"),("Teal","#0D9488"),
            ("Green","#15803D"),("Amber","#A16207"),("Rose","#BE123C"),("Violet","#7C3AED")};
        var parent=new Entry{Kind=Kind.Parent,Text="Space color",Children=new()};
        bool preset=false;
        void Add(string name,string hex)
        {
            bool active=string.Equals(hex,selected,StringComparison.OrdinalIgnoreCase);
            parent.Children!.Add(new(){Kind=Kind.Swatch,Text=name,Color=DeskSpace.Colors.Parse(hex)&0xFFFFFF,Checked=active,Action=()=>apply(hex)});
        }
        foreach(var p in presets){Add(p.Name,p.Hex);preset|=string.Equals(p.Hex,selected,StringComparison.OrdinalIgnoreCase);}
        if(!preset)Add("Current custom",selected); // keep a previously saved custom color visible
        root.Add(parent);
    }

    // Shows the menu at a screen position and returns the chosen action (null if dismissed).
    public Action? Show(int x,int y)
    {
        scale=Win.DpiAt(new Win.POINT{X=x,Y=y})/96.0;
        int nextId=1;
        IntPtr Build(List<Entry> list)
        {
            var menu=Win.CreatePopupMenu();
            foreach(var e in list)
            {
                e.Index=flat.Count;flat.Add(e);
                uint flags=0x100; // MF_OWNERDRAW
                if(e.Kind==Kind.Separator)flags|=0x2;else if(!e.Enabled)flags|=0x1;
                if(e.Kind==Kind.Parent)
                {
                    var sub=Build(e.Children!);
                    Win.AppendMenuW(menu,flags|0x10,(UIntPtr)(nuint)(nint)sub,(UIntPtr)(uint)e.Index);
                }
                else{e.Id=nextId++;Win.AppendMenuW(menu,flags,(UIntPtr)(uint)e.Id,(UIntPtr)(uint)e.Index);}
            }
            return menu;
        }
        var handle=Build(root);
        var brush=Win.CreateSolidBrush(Win.Rgb(Colors.Base));
        var info=new Win.MENUINFO{Size=(uint)sizeof(Win.MENUINFO),Mask=0x80000002,Back=brush}; // MIM_BACKGROUND | MIM_APPLYTOSUBMENUS
        Win.SetMenuInfo(handle,ref info);
        Func<uint,IntPtr,IntPtr,IntPtr?> hook=Handle;
        Ui.AddHook(hook);
        uint command;
        open=true;
        try
        {
            // Log a focus failure without synthesizing key presses or mouse input.
            if(!Win.SetForegroundWindow(Ui.Hwnd))Native.Log("Space menu owner could not take foreground focus");
            // Prefer the normal top-left anchor at the cursor (menu below/right).
            // User32 may flip/reposition when that would cover the cursor or leave
            // the monitor work area, using its real measured native menu dimensions.
            int gap=Math.Max(1,(int)Math.Round(2*scale));
            var parameters=new Win.TPMPARAMS{Size=(uint)sizeof(Win.TPMPARAMS),
                Exclude=new Win.RECT{Left=x-gap,Top=y-gap,Right=x+gap+1,Bottom=y+gap+1}};
            const uint flags=0x0100|0x0002|0x0040|0x10000; // RETURNCMD | RIGHTBUTTON | VERTICAL | WORKAREA
            command=Win.TrackPopupMenuEx(handle,flags,x,y,Ui.Hwnd,(IntPtr)(&parameters));
            Win.PostMessageW(Ui.Hwnd,Win.WM_NULL,IntPtr.Zero,IntPtr.Zero);
        }
        finally
        {
            open=false;Ui.RemoveHook(hook);Win.DestroyMenu(handle);Win.DeleteObject(brush);
        }
        foreach(var e in flat)if(e.Id==command&&command!=0)return e.Action;
        return null;
    }

    private IntPtr? Handle(uint m,IntPtr w,IntPtr l)
    {
        if(m==Win.WM_MEASUREITEM)
        {
            var mi=(Win.MEASUREITEM*)l;
            if(mi->CtlType!=1||(int)mi->ItemData>=flat.Count)return null;
            var (width,height)=Measure(flat[(int)mi->ItemData]);
            mi->Width=(uint)Math.Ceiling(width*scale);mi->Height=(uint)Math.Round(height*scale);
            return (IntPtr)1;
        }
        if(m==Win.WM_DRAWITEM)
        {
            var di=(Win.DRAWITEM*)l;
            if(di->CtlType!=1||(int)di->ItemData>=flat.Count)return null;
            Draw(flat[(int)di->ItemData],di);
            return (IntPtr)1;
        }
        return null;
    }
    private (double W,double H) Measure(Entry e)
    {
        if(e.Kind==Kind.Separator)return (10,9);
        double text=Canvas.MeasureText(e.Text,13,scale:NativeText.Enabled?scale:1).W;
        return e.Kind switch
        {
            Kind.Swatch=>(Math.Max(164,10+25+text+12+18+10),30),
            Kind.Parent=>(Math.Max(178,10+25+text+12+16+10),30),
            _=>(Math.Max(178,10+25+text+10),30)
        };
    }
    private void Draw(Entry e,Win.DRAWITEM* di)
    {
        DrawItem(e,di);
        // Windows paints its own submenu arrow after an owner-drawn item (black, white when highlighted). Our arrow is
        // already drawn, so remove the right edge from the DC's clip region and the system arrow has nowhere to land.
        if(e.Kind==Kind.Parent)
        {
            var r=di->Rect;
            ExcludeClipRect(di->Dc,r.Left+(int)Math.Round(r.Width-22*scale),r.Top,r.Right,r.Bottom);
        }
    }
    private void DrawItem(Entry e,Win.DRAWITEM* di)
    {
        var r=di->Rect;double w=r.Width/scale,h=r.Height/scale;
        bool hot=(di->ItemState&1)!=0&&e.Kind!=Kind.Separator&&e.Enabled;
        bool dim=!e.Enabled;
        uint D(uint c)=>dim?Colors.WithAlpha(c,(byte)((c>>24)*0.45)):c;
        using var c=Canvas.ForDc(di->Dc,scale);
        c.Translate(r.Left/scale,r.Top/scale);
        c.FillRound(Colors.Base,0,0,w,h,0);
        if(e.Kind==Kind.Separator){c.Line(Colors.Separator,1,6,h/2,w-6,h/2);return;}
        if(hot)c.FillRound(Colors.MenuHover,2,1,w-4,h-2,4);
        double mid=(h-16)/2;
        switch(e.Kind)
        {
            case Kind.Check:
                if(e.Checked)c.Glyph("M3,8.5 L6.5,12 L13,4.5",D(Colors.Accent),10,mid);
                break;
            case Kind.Swatch:
                c.FillRound(0xFF000000|e.Color,10,mid,16,16,3);
                c.BorderRound(Colors.Muted,10,mid,16,16,3,1);
                if(e.Checked)c.Glyph("M3,8.5 L6.5,12 L13,4.5",Colors.Accent,w-10-17,mid);
                break;
            default:
                if(MenuGlyphs.Shape(e.Text) is string shape)c.Glyph(shape,D(Colors.Muted),10,mid);
                break;
        }
        c.Text(e.Text,35,0,Math.Max(0,w-35-10),h,D(Colors.Text),13,vcenter:true);
        if(e.Kind==Kind.Parent)c.Glyph("M6,3 L11,8 L6,13",Colors.Muted,w-10-16,mid);
    }
}
