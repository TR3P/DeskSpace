using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace DeskSpace;

// Original small line glyphs shared by the themed WPF menu and the native Shell menu.
internal static class MenuGlyphs
{
    private static string? Shape(string action)=>action switch
    {
        "Create Space" => "M2,2 H14 V14 H2 Z M8,5 V11 M5,8 H11",
        "Group selected items" or "Group into new Space" => "M1.5,6 V1.5 H6 M10,1.5 H14.5 V6 M14.5,10 V14.5 H10 M6,14.5 H1.5 V10 M4.5,4.5 H7 V7 H4.5 Z M9,9 H11.5 V11.5 H9 Z",
        "Select all ungrouped icons" or "Select all icons" => "M1.5,5 V1.5 H5 M7,1.5 H9 M11,1.5 H14.5 V5 M14.5,7 V9 M14.5,11 V14.5 H11 M9,14.5 H7 M5,14.5 H1.5 V11 M1.5,9 V7",
        "Refresh Desk Space" => "M13.5,6 A5.5,5.5 0 0 0 3,4 M13.5,2 V6 H9.5 M2.5,10 A5.5,5.5 0 0 0 13,12 M2.5,14 V10 H6.5",
        "Desk Space controls" => "M6.3,2 L6.8,0.8 H9.2 L9.7,2 L11,2.7 L12.4,2.5 L13.7,4.8 L12.8,5.9 L13,7.3 L14.1,8.1 L13,10.5 L11.5,10.4 L10.3,11.4 L10.1,13 H7.4 L6.9,11.6 L5.5,11 L4.1,11.4 L2.7,9.1 L3.6,7.9 L3.5,6.4 L2.4,5.5 L3.7,3.2 L5.1,3.3 Z M10,7 A2,2 0 1 1 6,7 A2,2 0 1 1 10,7",
        "Restore native desktop" or "Display settings" => "M1.5,2.5 H14.5 V11 H1.5 Z M8,11 V14 M5,14 H11",
        "Exit Desk Space" => "M8,2 H3 V14 H8 M8,8 H15 M12,5 L15,8 L12,11",
        "Rename Space" => "M2,11.5 L2,14 L4.5,14 L13.8,4.7 L11.3,2.2 Z M9.8,3.7 L12.3,6.2",
        "Space color" => "M8,1.5 C1,1.5 0,11 5,13 C7,14 8,11 10,11 H12 C16,11 16,1.5 8,1.5 Z M5,5 H5.5 M9,4 H9.5 M12,7 H12.5 M4,9 H4.5",
        "Border-only mode" or "Show filled background" => "M2,2 H14 V14 H2 Z M5,5 H11 V11 H5 Z",
        "Reset appearance" => "M13.5,6 A5.5,5.5 0 1 0 13,11 M13.5,2 V6 H9.5",
        "Arrange icons" => "M2,2 H6 V6 H2 Z M10,2 H14 V6 H10 Z M2,10 H6 V14 H2 Z M10,10 H14 V14 H10 Z",
        "Sort by name" => "M2,3 H8 M2,6 H7 M2,9 H6 M2,12 H5 M11.5,2 V14 M9,11.5 L11.5,14 L14,11.5",
        "Fit to contents" => "M2,6 V2 H6 M10,2 H14 V6 M14,10 V14 H10 M6,14 H2 V10 M5,5 H11 V11 H5 Z",
        "Delete Space" => "M2,4 H14 M4,4 L5,14 H11 L12,4 M6,4 V2 H10 V4 M7,7 V11 M9,7 V11",
        "Remove from Space" => "M2,2 H10 V5 M10,11 V14 H2 Z M5,8 H15 M12,5 L15,8 L12,11",
        "Open" => "M8,2 H14 V8 M14,2 L6,10 M10,8 V14 H2 V6 H8",
        "Show in File Explorer" or "Open Desktop folder" => "M1.5,3 H6 L8,5 H14.5 V13 H1.5 Z M1.5,6 H14.5",
        "Personalize" => "M2,11 L9,4 L12,7 L5,14 Z M9,4 L11,2 L14,5 L12,7",
        _ when action.StartsWith("Move to Space:",StringComparison.Ordinal) => "M6,2 H14 V14 H6 V11 M6,5 V2 M1,8 H11 M8,5 L11,8 L8,11",
        _=>null
    };
    private static Geometry? GeometryFor(string action)=>Shape(action) is string data?Geometry.Parse(data):null;
    private static DrawingGroup Drawing(string action,Brush color)
    {
        var group=new DrawingGroup();
        // Transparent bounds keep varying glyph shapes centered in an identical 16-DIP square.
        group.Children.Add(new GeometryDrawing(Brushes.Transparent,null,new RectangleGeometry(new Rect(0,0,16,16))));
        if(GeometryFor(action) is Geometry geometry)
        {
            var pen=new Pen(color,1.25){StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round,LineJoin=PenLineJoin.Round};
            group.Children.Add(new GeometryDrawing(null,pen,geometry));
        }
        group.Freeze();return group;
    }
    public static Image? Element(string action,Brush color)
    {
        if(Shape(action)==null)return null;
        return new Image{Source=new DrawingImage(Drawing(action,color)),Width=16,Height=16,Margin=new Thickness(0,0,9,0),VerticalAlignment=VerticalAlignment.Center};
    }
    public static byte[]? Pixels(string action,Color color,int size)
    {
        if(Shape(action)==null)return null;
        var visual=new DrawingVisual();
        using(var dc=visual.RenderOpen())
        {
            dc.PushTransform(new ScaleTransform(size/16.0,size/16.0));
            dc.DrawDrawing(Drawing(action,new SolidColorBrush(color)));
            dc.Pop();
        }
        var bitmap=new RenderTargetBitmap(size,size,96,96,PixelFormats.Pbgra32);
        bitmap.Render(visual);
        var bytes=new byte[size*size*4];bitmap.CopyPixels(bytes,size*4,0);return bytes;
    }
}
