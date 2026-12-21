namespace DeskSpace;

// Line glyph outlines (16x16 box) shared by the popup menus.
internal static class MenuGlyphs
{
    internal static string? Shape(string action)=>action switch
    {
        "Rename Space" => "M2,11.5 L2,14 L4.5,14 L13.8,4.7 L11.3,2.2 Z M9.8,3.7 L12.3,6.2",
        "Space color" => "M8,1.5 C1,1.5 0,11 5,13 C7,14 8,11 10,11 H12 C16,11 16,1.5 8,1.5 Z M5,5 H5.5 M9,4 H9.5 M12,7 H12.5 M4,9 H4.5",
        "Border-only mode" or "Show filled background" => "M2,2 H14 V14 H2 Z M5,5 H11 V11 H5 Z",
        "Reset appearance" => "M13.5,6 A5.5,5.5 0 1 0 13,11 M13.5,2 V6 H9.5",
        "Delete Space" => "M2,4 H14 M4,4 L5,14 H11 L12,4 M6,4 V2 H10 V4 M7,7 V11 M9,7 V11",
        _=>null
    };
}
