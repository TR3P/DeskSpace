namespace DeskSpace.Core;

// Screen-coordinate rectangles, including every open submenu, form one menu.
public static class MenuDismissal
{
    public static bool IsButtonDown(long message)=>message is 0x0201 or 0x0204 or 0x0207 or 0x020B;
    public static bool IsOutside(double x,double y,IEnumerable<Box> menuBounds)
        =>!menuBounds.Any(b=>x>=b.X&&x<b.Right&&y>=b.Y&&y<b.Bottom);
}
