using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
namespace DeskSpace;

// In-place title editor: a small borderless popup holding a native EDIT control, placed over the Space title.
// Enter saves, Esc cancels, and losing focus saves (same behaviour as before).
internal sealed class RenameBox : NativeWindow
{
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern int GetWindowTextW(IntPtr h,StringBuilder text,int max);
    [DllImport("user32.dll")] private static extern int GetWindowTextLengthW(IntPtr h);
    [DllImport("user32.dll")] private static extern bool UpdateWindow(IntPtr h);
    private static IntPtr baseBrush;
    private readonly IntPtr edit;
    private IntPtr font;
    private readonly Action<string> changed;
    private readonly Action<bool,string> finished;
    private readonly UiTimer watch=new(){Interval=TimeSpan.FromMilliseconds(300)};
    private readonly Func<Win.MSG,bool> filter;
    private bool done;
    private int grace=3;
    public RenameBox(Rectangle screen,string text,double scale,Action<string> changed,Action<bool,string> finished)
    {
        this.changed=changed;this.finished=finished;
        baseBrush=baseBrush==IntPtr.Zero?Win.CreateSolidBrush(Win.Rgb(Colors.Base)):baseBrush;
        Create("DeskSpaceRename",0,baseBrush,Win.WS_POPUP,Win.WS_EX_TOOLWINDOW|0x8,null,screen.X,screen.Y,screen.Width,screen.Height);
        int pad=Math.Max(1,(int)Math.Round(scale)),lineH=(int)Math.Round(18*scale),top=Math.Max(pad,(screen.Height-lineH)/2);
        edit=Win.CreateWindowExW(0,"EDIT",text,Win.WS_CHILD|Win.WS_VISIBLE|0x80,pad,top,Math.Max(1,screen.Width-2*pad),lineH,Handle,IntPtr.Zero,Win.GetModuleHandleW(null),IntPtr.Zero); // ES_AUTOHSCROLL
        font=Win.CreateFontW(-(int)Math.Round(13*scale),0,0,0,400,0,0,0,1,0,0,5,0,"Segoe UI");
        Win.SendMessageW(edit,Win.WM_SETFONT,font,(IntPtr)1);
        int margin=(int)Math.Round(2*scale);
        Win.SendMessageW(edit,0xD3,(IntPtr)3,(IntPtr)(margin|(margin<<16))); // EM_SETMARGINS
        filter=msg=>
        {
            if(msg.hwnd!=edit)return false;
            if((int)msg.wParam==13){Finish(true);return true;}
            if((int)msg.wParam==27){Finish(false);return true;}
            return false;
        };
        Ui.KeyFilter=filter;
        Win.ShowWindow(Handle,5);
        Win.SetForegroundWindow(Handle);Win.SetFocus(edit);
        Win.SendMessageW(edit,0xB1,IntPtr.Zero,(IntPtr)(-1)); // EM_SETSEL all
        watch.Tick+=(_,_)=>{if(grace>0){grace--;return;}if(Win.GetForegroundWindow()!=Handle)Finish(true);};
        watch.Start();
    }
    private string Text()
    {
        int n=Win.IsWindow(edit)?GetWindowTextLengthW(edit):0;
        if(n==0)return "";
        var sb=new StringBuilder(n+1);GetWindowTextW(edit,sb,sb.Capacity);return sb.ToString();
    }
    public void Cancel()=>Finish(false);
    private void Finish(bool save)
    {
        if(done)return;done=true;
        if(ReferenceEquals(Ui.KeyFilter,filter))Ui.KeyFilter=null;
        watch.Stop();
        var text=Text();
        Dispose();
        if(font!=IntPtr.Zero){Win.DeleteObject(font);font=IntPtr.Zero;}
        finished(save,text);
    }
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        switch(m)
        {
            case Win.WM_COMMAND:
            {
                int code=(int)(((long)w>>16)&0xFFFF);
                if(code==0x0300&&!done)changed(Text());      // EN_CHANGE
                else if(code==0x0200)Finish(true);           // EN_KILLFOCUS
                return IntPtr.Zero;
            }
            case Win.WM_CTLCOLOREDIT:
                Win.SetTextColor(w,Win.Rgb(Colors.Text));Win.SetBkColor(w,Win.Rgb(Colors.Base));
                return baseBrush;
            case Win.WM_PAINT:
            {
                var ps=new Win.PAINTSTRUCT();Win.BeginPaint(Handle,out ps);
                Win.GetClientRect(Handle,out var rc);
                var accent=Win.CreateSolidBrush(Win.Rgb(Colors.Accent));Win.FrameRect(ps.hdc,ref rc,accent);Win.DeleteObject(accent);
                Win.EndPaint(Handle,ref ps);return IntPtr.Zero;
            }
            case Win.WM_ACTIVATE:
                if((int)((long)w&0xFFFF)==0&&grace<=0)Finish(true);
                return IntPtr.Zero;
        }
        return Default(m,w,l);
    }
}
