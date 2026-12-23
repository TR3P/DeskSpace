using System;
using System.ComponentModel;
using System.IO;

namespace DeskSpace;

// Local diagnostic against the live Explorer window hierarchy. It exercises the
// app's actual window class without showing a window, taking focus or loading a layout.
internal static class DesktopDecorationProbe
{
    public static int Run(string output)
    {
        try
        {
            var desktop=Native.DesktopView();
            var layer=Native.FindDecorationLayer(desktop);
            if(layer.Parent==IntPtr.Zero)
            {
                File.WriteAllText(output,$"No compatible desktop child layer (desktop={desktop}, anchor={layer.After}).");
                return 1;
            }
            var surface=new SpaceSurface(null!,Displays.Read()[0]);
            using var decoration=new DecorationWindow(surface,new SpaceSurface.View(),layer);
            decoration.Lower(desktop);
            bool inOrder=Win.PreviousWindow(decoration.Handle)==layer.After;
            File.WriteAllText(output,$"Created decoration {decoration.Handle} beneath Explorer's icon view: {inOrder}.");
            return inOrder?0:2;
        }
        catch(Win32Exception ex)
        {
            File.WriteAllText(output,$"{ex.Message}: Win32 error {ex.NativeErrorCode}.");
            return 3;
        }
        catch(Exception ex)
        {
            File.WriteAllText(output,ex.ToString());
            return 4;
        }
    }
}
