using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Controls.Primitives;
using System.Windows.Data;
namespace DeskSpace;
internal static class Theme
{
    public static SolidColorBrush Brush(string hex)=>(SolidColorBrush)new BrushConverter().ConvertFromString(hex)!;
    public static readonly Brush Text=Brush("#F1F5F9"), Muted=Brush("#B0BDCC"), Base=Brush("#202730"),
        Panel=Brush("#801D2939"), Edge=Brush("#667E98AA"), Accent=Brush("#93C5FD"), Hover=Brush("#284D7599"),
        Selected=Brush("#5560A5FA"), TransparentHit=Brush("#01000000");
    public static TextBlock Label(string text,double size=13,Brush? color=null)=>new(){Text=text,FontSize=size,Foreground=color??Text,FontFamily=new FontFamily("Segoe UI")};
    public static Button Button(string text,Action action,bool primary=false)
    {
        var b=new Button{Content=text,FontSize=13,Padding=new Thickness(13,8,13,8),Margin=new Thickness(0,0,8,0),
            Background=primary?Brush("#2865A0"):Brush("#303B48"),Foreground=Text,BorderBrush=Brush("#526070"),Cursor=System.Windows.Input.Cursors.Hand};
        b.Click+=(_,_)=>action();return b;
    }
    public static ContextMenu Menu(params (string text,Action? action)[] items)
    {
        var m=new ContextMenu{Background=Brush("#202730"),Foreground=Text,BorderBrush=Brush("#4A5B6B"),Padding=new Thickness(4),FontFamily=new FontFamily("Segoe UI"),FontSize=13,StaysOpen=false};
        var surface=new FrameworkElementFactory(typeof(Border));
        surface.SetValue(Border.BackgroundProperty,m.Background);surface.SetValue(Border.BorderBrushProperty,m.BorderBrush);
        surface.SetValue(Border.BorderThicknessProperty,new Thickness(1));surface.SetValue(Border.CornerRadiusProperty,new CornerRadius(7));surface.SetValue(Border.PaddingProperty,new Thickness(5));
        var scrolling=new FrameworkElementFactory(typeof(ScrollViewer));scrolling.SetValue(ScrollViewer.VerticalScrollBarVisibilityProperty,ScrollBarVisibility.Auto);
        scrolling.SetValue(ScrollViewer.MaxHeightProperty,500.0);scrolling.AppendChild(new FrameworkElementFactory(typeof(ItemsPresenter)));surface.AppendChild(scrolling);
        m.Template=new ControlTemplate(typeof(ContextMenu)){VisualTree=surface};
        foreach(var (text,action) in items)
        {
            if(text=="-")
            {
                var separator=new Separator();
                var line=new FrameworkElementFactory(typeof(Border));line.SetValue(Border.BackgroundProperty,Brush("#3A4857"));line.SetValue(Border.HeightProperty,1.0);line.SetValue(Border.MarginProperty,new Thickness(6,4,6,4));
                separator.Template=new ControlTemplate(typeof(Separator)){VisualTree=line};m.Items.Add(separator);continue;
            }
            var i=new MenuItem{Header=text,Foreground=Text,IsEnabled=action!=null,MinWidth=178};
            if(MenuGlyphs.Element(text,Muted) is Image glyph)
            {
                var content=new StackPanel{Orientation=Orientation.Horizontal};
                content.Children.Add(glyph);content.Children.Add(Label(text,13));i.Header=content;
                System.Windows.Automation.AutomationProperties.SetName(i,text);
            }
            i.Template=MenuItemTemplate(false);if(action!=null)i.Click+=(_,_)=>action();m.Items.Add(i);
        }
        return m;
    }
    private static ControlTemplate MenuItemTemplate(bool submenu)
    {
        var bg=new FrameworkElementFactory(typeof(Border),"ItemSurface");
        bg.SetValue(Border.CornerRadiusProperty,new CornerRadius(4));
        bg.SetValue(Border.PaddingProperty,new Thickness(10,7,10,7));
        bg.SetValue(Border.BackgroundProperty,Brushes.Transparent);
        var dock=new FrameworkElementFactory(typeof(DockPanel));
        if(submenu)
        {
            var arrow=new FrameworkElementFactory(typeof(TextBlock));
            arrow.SetValue(TextBlock.TextProperty,"›");arrow.SetValue(TextBlock.ForegroundProperty,Muted);
            arrow.SetValue(TextBlock.FontSizeProperty,16.0);arrow.SetValue(FrameworkElement.MarginProperty,new Thickness(12,0,0,0));
            arrow.SetValue(FrameworkElement.VerticalAlignmentProperty,VerticalAlignment.Center);
            arrow.SetValue(DockPanel.DockProperty,Dock.Right);dock.AppendChild(arrow);
        }
        var presenter=new FrameworkElementFactory(typeof(ContentPresenter));
        presenter.SetValue(ContentPresenter.ContentSourceProperty,"Header");
        presenter.SetValue(FrameworkElement.VerticalAlignmentProperty,VerticalAlignment.Center);
        dock.AppendChild(presenter);bg.AppendChild(dock);
        FrameworkElementFactory root=bg;
        if(submenu)
        {
            root=new FrameworkElementFactory(typeof(Grid));root.AppendChild(bg);
            var popup=new FrameworkElementFactory(typeof(Popup),"PART_Popup");
            popup.SetValue(Popup.PlacementProperty,PlacementMode.Right);
            popup.SetValue(Popup.AllowsTransparencyProperty,true);
            popup.SetValue(Popup.FocusableProperty,false);
            popup.SetBinding(Popup.PlacementTargetProperty,new Binding{RelativeSource=RelativeSource.TemplatedParent});
            popup.SetBinding(Popup.IsOpenProperty,new Binding(nameof(MenuItem.IsSubmenuOpen)){RelativeSource=RelativeSource.TemplatedParent,Mode=BindingMode.TwoWay});
            var surface=new FrameworkElementFactory(typeof(Border));
            surface.SetValue(Border.BackgroundProperty,Base);surface.SetValue(Border.BorderBrushProperty,Brush("#4A5B6B"));
            surface.SetValue(Border.BorderThicknessProperty,new Thickness(1));surface.SetValue(Border.CornerRadiusProperty,new CornerRadius(7));
            surface.SetValue(Border.PaddingProperty,new Thickness(5));
            var scroll=new FrameworkElementFactory(typeof(ScrollViewer));scroll.SetValue(ScrollViewer.VerticalScrollBarVisibilityProperty,ScrollBarVisibility.Auto);
            scroll.SetValue(ScrollViewer.MaxHeightProperty,460.0);scroll.AppendChild(new FrameworkElementFactory(typeof(ItemsPresenter)));surface.AppendChild(scroll);
            popup.AppendChild(surface);root.AppendChild(popup);
        }
        var template=new ControlTemplate(typeof(MenuItem)){VisualTree=root};
        var hover=new Trigger{Property=MenuItem.IsHighlightedProperty,Value=true};
        hover.Setters.Add(new Setter(Border.BackgroundProperty,Brush("#3A4A5C"),"ItemSurface"));template.Triggers.Add(hover);
        var disabled=new Trigger{Property=UIElement.IsEnabledProperty,Value=false};
        disabled.Setters.Add(new Setter(UIElement.OpacityProperty,0.45,"ItemSurface"));template.Triggers.Add(disabled);
        if(submenu)
        {
            var open=new Trigger{Property=MenuItem.IsSubmenuOpenProperty,Value=true};
            open.Setters.Add(new Setter(Border.BackgroundProperty,Brush("#3A4A5C"),"ItemSurface"));template.Triggers.Add(open);
        }
        return template;
    }
    public static MenuItem CheckMenu(string text,bool? enabled,Action<bool> apply)
    {
        var mark=Label(enabled==true?"✓":"",13,Accent);
        mark.Width=25;
        var header=new StackPanel{Orientation=Orientation.Horizontal};header.Children.Add(mark);header.Children.Add(Label(text,13));
        var item=new MenuItem{Header=header,Foreground=Text,MinWidth=178,IsCheckable=true,IsChecked=enabled==true,IsEnabled=enabled.HasValue,Template=MenuItemTemplate(false)};
        System.Windows.Automation.AutomationProperties.SetName(item,text);
        item.Click+=(_,_)=>apply(item.IsChecked);
        return item;
    }
    public static bool OutsideMenu(ContextMenu menu,System.Drawing.Point point)
    {
        var bounds=new System.Collections.Generic.List<DeskSpace.Core.Box>();
        void Add(FrameworkElement visual)
        {
            if(!visual.IsVisible||PresentationSource.FromVisual(visual)==null||visual.ActualWidth<=0||visual.ActualHeight<=0)return;
            var a=visual.PointToScreen(new Point(0,0));
            var b=visual.PointToScreen(new Point(visual.ActualWidth,visual.ActualHeight));
            bounds.Add(new(a.X,a.Y,b.X-a.X,b.Y-a.Y));
        }
        void Walk(ItemsControl parent)
        {
            foreach(var child in parent.Items)
                if(child is MenuItem item&&item.IsSubmenuOpen)
                {
                    if(item.Template.FindName("PART_Popup",item) is Popup popup&&popup.IsOpen&&popup.Child is FrameworkElement contents)
                        Add(contents);
                    Walk(item);
                }
        }
        Add(menu);Walk(menu);
        return bounds.Count>0&&DeskSpace.Core.MenuDismissal.IsOutside(point.X,point.Y,bounds);
    }
    public static MenuItem ColorMenu(string selected,Action<string> apply)
    {
        var header=new StackPanel{Orientation=Orientation.Horizontal};
        if(MenuGlyphs.Element("Space color",Muted) is Image glyph)header.Children.Add(glyph);
        header.Children.Add(Label("Space color",13));
        var parent=new MenuItem{Header=header,Foreground=Text,MinWidth=178,Template=MenuItemTemplate(true)};
        System.Windows.Automation.AutomationProperties.SetName(parent,"Space color");
        var colors=new (string Name,string Hex)[]{
            ("Charcoal","#202730"),("Slate","#334155"),("Blue","#2563EB"),("Teal","#0D9488"),
            ("Green","#15803D"),("Amber","#A16207"),("Rose","#BE123C"),("Violet","#7C3AED")};
        void Add(string name,string hex)
        {
            var row=new DockPanel{LastChildFill=true};
            var swatch=new Border{Background=Brush(hex),BorderBrush=Muted,BorderThickness=new Thickness(1),
                CornerRadius=new CornerRadius(3),Width=16,Height=16,Margin=new Thickness(0,0,9,0)};
            DockPanel.SetDock(swatch,Dock.Left);row.Children.Add(swatch);
            bool active=string.Equals(hex,selected,StringComparison.OrdinalIgnoreCase);
            var check=Label(active?"✓":"",13,Accent);check.Width=18;check.TextAlignment=TextAlignment.Right;
            DockPanel.SetDock(check,Dock.Right);row.Children.Add(check);
            row.Children.Add(Label(name,13));
            var item=new MenuItem{Header=row,Foreground=Text,MinWidth=164,Template=MenuItemTemplate(false)};
            System.Windows.Automation.AutomationProperties.SetName(item,active?name+", selected":name);
            item.Click+=(_,_)=>apply(hex);parent.Items.Add(item);
        }
        bool preset=false;
        foreach(var c in colors){Add(c.Name,c.Hex);preset|=string.Equals(c.Hex,selected,StringComparison.OrdinalIgnoreCase);}
        // Preserve a previously saved custom color even though new choices are presets.
        if(!preset)Add("Current custom",selected);
        return parent;
    }
    public static string? Ask(Window owner,string title,string initial)
    {
        var w=new Window{Title=title,Width=360,Height=160,ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterOwner,Owner=owner,
            Background=Base,Foreground=Text,ShowInTaskbar=false,Topmost=false,FontFamily=new FontFamily("Segoe UI")};
        var stack=new StackPanel{Margin=new Thickness(16)};
        stack.Children.Add(Label("Space name",13,Muted));
        var input=new TextBox{Text=initial,Margin=new Thickness(0,6,0,12),Padding=new Thickness(6),FontSize=14};
        stack.Children.Add(input);
        var row=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right};
        var ok=Button("Save",()=>{if(!string.IsNullOrWhiteSpace(input.Text))w.DialogResult=true;},true);ok.IsDefault=true;
        var cancel=Button("Cancel",()=>w.DialogResult=false);cancel.IsCancel=true;
        row.Children.Add(ok);row.Children.Add(cancel);stack.Children.Add(row);w.Content=stack;
        w.Loaded+=(_,_)=>{input.Focus();input.SelectAll();};
        return w.ShowDialog()==true?input.Text.Trim():null;
    }
}
