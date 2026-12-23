using DeskSpace.Core;
int checks=0;
void Check(bool ok,string name){if(!ok)throw new Exception("FAIL: "+name);Console.WriteLine("PASS: "+name);checks++;}
var appearance=new SpaceAppearance{Color="#1a2B3c",BorderOnly=true}.Normalize();
Check(appearance.Color=="#1A2B3C"&&appearance.BorderOnly,"Appearance normalization preserves individual options");
var malformed=new SpaceAppearance{Color="red"}.Normalize();
Check(malformed.Color==SpaceAppearance.DefaultColor,"Appearance invalid values sanitized");
Check(new SpaceAppearance().BodyOpacity==15,"Spaces default to 15 percent body opacity");
var previousStyle=System.Text.Json.JsonSerializer.Deserialize<SpaceAppearance>("""{"Color":"#2563EB","Opacity":0.85,"BorderOnly":true}""")!;
Check(previousStyle.Color=="#2563EB"&&previousStyle.BorderOnly&&previousStyle.BodyOpacity==15&&previousStyle.HeaderOpacity==null&&!System.Text.Json.JsonSerializer.Serialize(previousStyle).Contains("\"Opacity\""),"Old opacity ignored; color and border-only retained");
var legacy=System.Text.Json.JsonSerializer.Deserialize<Layout>("""{"Version":1,"Spaces":[{"Name":"Old"}]}""")!;
legacy.NormalizeOverlay();
Check(legacy.Spaces[0].Appearance==new SpaceAppearance(),"Existing layout defaults to original appearance");
legacy.Spaces[0].Appearance=appearance;
var roundtrip=System.Text.Json.JsonSerializer.Deserialize<Layout>(System.Text.Json.JsonSerializer.Serialize(legacy))!;
roundtrip.NormalizeOverlay();
Check(roundtrip.Spaces[0].Appearance==appearance,"Appearance persists across restart");
var clamped=new Box(-30,999,1200,400).Clamp(800,600);
Check(clamped==new Box(0,200,800,400),"Clamp bounds to monitor");
Check(!new Box(0,0,100,100).Intersects(new Box(100,0,10,10)),"Adjacent boxes do not collide");
var avoid=new Box(100,100,200,200);
var available=GridPlacement.NearestFree(new Box(120,120,226,156),1000,700,[avoid]);
Check(available is Box free&&!free.Intersects(avoid)&&free.Right<=1000&&free.Bottom<=700,"New Space finds nearest free rectangle");
Check(GridPlacement.NearestFree(new Box(0,0,226,156),226,156,[new Box(0,0,226,156)])==null,"No available rectangle leaves existing items undisturbed");
var l=new Layout{Spaces=[new Space{Name="Games"}]};
var duplicates=new Layout{Spaces=[new Space{Id="dup",Name="A"},new Space{Id="dup",Name=""}]};
duplicates.NormalizeOverlay();
Check(duplicates.Spaces[0].Id!=duplicates.Spaces[1].Id&&duplicates.Spaces[1].Name=="Space","Overlay normalization repairs duplicate IDs and empty names");
var temporarySpace=new Space{Bounds=new Box(10,10,100,100),ReturnTo=new MonitorReturn("home",new Box(20,20,300,200))};
temporarySpace.SetBounds(new Box(10,10,100,120),true);
Check(temporarySpace.ReturnTo?.Bounds==new Box(20,20,300,120),"Resize on temporary monitor preserves unmodified home dimension");
string temp=Path.Combine(Path.GetTempPath(),"deskspace-tests-"+Guid.NewGuid());
try
{
    var store=new LayoutStore(temp);store.Save(l);
    l.Spaces[0].Name="Renamed";store.Save(l);
    Check(store.Load().Spaces[0].Name=="Renamed"&&File.Exists(store.Backup),"Atomic save and backup");
    var oldBackup=File.ReadAllBytes(store.Backup);
    var oldStamp=File.GetLastWriteTimeUtc(store.PathName);
    store.Save(l);
    Check(File.ReadAllBytes(store.Backup).SequenceEqual(oldBackup)&&File.GetLastWriteTimeUtc(store.PathName)==oldStamp,"Identical layout save keeps existing backup and avoids disk rewrite");
    File.WriteAllText(store.PathName,"broken!");
    var loaded=store.Load();
    Check(loaded.Spaces[0].Name=="Games"&&store.Warning!=null,"Corrupt primary recovers last valid backup");
    store.Save(loaded);Check(store.Load().Spaces[0].Name=="Games","Restored layout can be saved");
    loaded.Spaces[0].Items=["old.lnk"];
    loaded.NativePositionsImported=true;
    loaded.LoosePositions["old.lnk"]=new Box(1,2,3,4);
    loaded.LooseMonitors["old.lnk"]="monitor";
    loaded.LooseReturns["old.lnk"]=new MonitorReturn("home",new Box(5,6,7,8));
    loaded.Spaces[0].Appearance=new SpaceAppearance{Color="#2563EB",BorderOnly=true};
    store.Save(loaded);
    var saved=store.Load();
    Check(saved.Spaces[0].Items.SequenceEqual(["old.lnk"])&&saved.NativePositionsImported&&saved.LoosePositions["old.lnk"]==new Box(1,2,3,4)
        &&saved.LooseMonitors["old.lnk"]=="monitor"&&saved.LooseReturns["old.lnk"].MonitorId=="home"&&saved.Spaces[0].Appearance.BorderOnly,
        "Active layout loading preserves legacy rollback data");
}
finally{Directory.Delete(temp,true);}
{
    // Source-generated serializer must stay file-compatible with the reflection serializer used by earlier builds.
    var sample=new Layout();
    sample.Spaces.Add(new Space{Name="A",MonitorId="M1",Bounds=new Box(10,20,300,200),Items=["a.lnk","b.txt"],Appearance=new SpaceAppearance{Color="#2563EB",BorderOnly=true},ReturnTo=new MonitorReturn("M2",new Box(1,2,3,4))});
    sample.LoosePositions["x"]=new Box(1,2,3,4);
    sample.NativePositionsImported=true;
    sample.LooseMonitors["x"]="M1";
    sample.LooseReturns["x"]=new MonitorReturn("M2",new Box(1,2,3,4));
    var reflected=System.Text.Json.JsonSerializer.SerializeToUtf8Bytes(sample,new System.Text.Json.JsonSerializerOptions{WriteIndented=true});
    Check(reflected.AsSpan().SequenceEqual(LayoutStore.Serialize(sample)),"Source-generated layout JSON is byte-identical to reflection output");
    var back=LayoutStore.Parse(System.Text.Encoding.UTF8.GetString(reflected))!;back.NormalizeOverlay();
    Check(back.Spaces.Count==1&&back.Spaces[0].Items.Count==2&&back.Spaces[0].Appearance.BorderOnly&&back.Spaces[0].ReturnTo?.MonitorId=="M2"&&back.LoosePositions.ContainsKey("x")&&back.NativePositionsImported&&back.LooseMonitors["x"]=="M1"&&back.LooseReturns["x"].MonitorId=="M2","Source-generated parse reads reflection-written layout");
}
{
    var controls=OverlayControls.Targets(280,140);
    Check(OverlayControls.Hit(controls,20,20).Kind==OverlayControlKind.Drag&&
          OverlayControls.Hit(controls,140,20).Kind==OverlayControlKind.Drag&&
          OverlayControls.Hit(controls,260,20).Kind==OverlayControlKind.Drag,"Whole header is draggable without buttons or modifiers");
    Check(OverlayControls.Hit(controls,140,100).Kind==OverlayControlKind.None,"Space interior stays click-through");
    Check(OverlayControls.IsHeader(280,140,140,3)&&OverlayControls.IsHeader(280,140,3,20)&&
          !OverlayControls.IsHeader(280,140,140,34)&&!OverlayControls.IsHeader(280,140,140,100),"Right-click menu applies only to the header including resize edges");
    Check(OverlayControls.Hit(controls,140,3) is {Kind:OverlayControlKind.Resize,ResizeX:0,ResizeY:-1},"Top edge stays available for resizing");
    Check(OverlayControls.Hit(controls,3,3) is {Kind:OverlayControlKind.Resize,ResizeX:-1,ResizeY:-1},"Header corner still prioritizes resizing");
    Check(OverlayControls.Hit(controls,3,137) is {Kind:OverlayControlKind.Resize,ResizeX:-1,ResizeY:1},"Corner resize takes priority over edge targets");
    Check(OverlayControls.Title(100,150).W==76,"Title uses full header width minus padding");
    Check(OverlayControls.Hit(OverlayControls.Targets(40,60),20,20).Kind==OverlayControlKind.Drag,"Narrow Space retains a usable draggable header");
    Check(OverlayControls.Targets(40,60).All(t=>t.Bounds.X>=0&&t.Bounds.Y>=0&&t.Bounds.Right<=40&&t.Bounds.Bottom<=60),"All narrow-window hit targets stay inside their bounds");
    var created=OverlayGeometry.Create(new Box(107,101,215,148),1,1,1200,800,[]);
    Check(created.Bounds==new Box(107,101,215,148)&&created.Guides.Length==0,"Free creation does not round to a grid");
    var reverse=OverlayGeometry.Create(new Box(200,200,20,20),-1,-1,1200,800,[]);
    Check(reverse.Bounds==new Box(172,180,48,40),"Reverse creation preserves the starting corner and minimum dimensions");
    var freePlacement=OverlayGeometry.Move(new Box(112,80,215,148),1200,800,[]);
    Check(freePlacement.Bounds==new Box(112,80,215,148)&&freePlacement.Guides.Length==0,"Free move preserves coordinates and dimensions");
    var moved=OverlayGeometry.Move(new Box(1120,750,215,148),1200,800,[]).Bounds;
    Check(moved.Right==1200&&moved.Bottom==800&&moved.W==215&&moved.H==148,"Move clamps without shrinking when it fits");
    var boundary=OverlayGeometry.Move(new Box(4,702,100,95),1200,800,[]);
    Check(boundary.Bounds==new Box(0,705,100,95)&&boundary.Guides.Length==2,"Near monitor edges snap and display guides");
    var peer=new Box(400,100,100,90);
    var alignedSpace=OverlayGeometry.Move(new Box(295,104,100,90),1200,800,[peer]);
    Check(alignedSpace.Bounds==new Box(300,100,100,90)&&alignedSpace.Guides.Any(g=>g.X1==400&&g.X2==400),"Nearby Space edges align with a visible guide");
    var unsnapped=OverlayGeometry.Move(new Box(280,120,100,90),1200,800,[peer]);
    Check(unsnapped.Bounds==new Box(280,120,100,90)&&unsnapped.Guides.Length==0,"Away from targets movement remains free");
    var centered=OverlayGeometry.Move(new Box(200,111,100,60),1200,800,[new Box(400,100,120,80)]);
    Check(centered.Bounds.Y==110&&centered.Guides.Any(g=>g.Y1==140&&g.Y2==140),"Center alignment produces a shared center guide");
    var equal=OverlayGeometry.Move(new Box(248,100,100,100),1200,800,[new Box(100,100,100,100),new Box(400,100,100,100)]);
    Check(equal.Bounds.X==250&&equal.Guides.Any(g=>g.X1==200&&g.X2==250)&&equal.Guides.Any(g=>g.X1==350&&g.X2==400),"Equal neighboring gaps produce paired guides");
    var alignmentObstacles=new Box[]{new(184,100,100,100),new(182,160,2,10)};
    var safe=OverlayGeometry.Move(new Box(100,100,80,80),1200,800,alignmentObstacles);
    Check(!alignmentObstacles.Any(safe.Bounds.Intersects),"Snap cannot introduce an overlap");
    var existing=new Box(90,80,215,149);
    var resized=OverlayGeometry.Resize(existing,-1,0,-31,0,1200,800,[]).Bounds;
    Check(resized.Right==existing.Right&&resized.W==246&&resized.H==149,"Free resize keeps other edges anchored");
    Check(OverlayGeometry.Resize(existing,1,0,0,0,1200,800,[peer]).Bounds==existing,"No-change resize leaves saved bounds untouched");
    Check(OverlayGeometry.Resize(existing,1,1,-500,-500,1200,800,[]).Bounds.W==48,"Resize has a positive minimum width");
    var matchedSize=OverlayGeometry.Resize(new Box(100,200,120,80),1,0,12,0,1200,800,[new Box(320,200,135,85)]);
    Check(matchedSize.Bounds==new Box(100,200,135,80)&&matchedSize.Guides.Length==2,"Resize matches nearby dimensions and guides both widths");
    var matchedEdge=OverlayGeometry.Resize(new Box(100,200,120,80),1,0,75,0,1200,800,[new Box(300,100,150,90)]);
    Check(matchedEdge.Bounds.Right==300&&matchedEdge.Bounds.X==100,"Resize snaps the active edge but retains the opposite edge");
    var blockedResize=OverlayGeometry.Resize(new Box(100,200,120,80),1,0,75,0,1200,800,[new Box(300,230,150,90)]);
    Check(blockedResize.Bounds.Right==300,"Resizing may touch but never overlap a neighboring Space");
    var nearbyCreation=OverlayGeometry.Create(new Box(100,100,120,97),1,1,1200,800,[new Box(300,220,130,100)]);
    Check(nearbyCreation.Bounds.H==100&&nearbyCreation.Guides.Length>0,"Dimension matching still applies to nearby Space creation");
    var distantCreation=OverlayGeometry.Create(new Box(100,100,120,97),1,1,1200,800,[new Box(600,100,130,100)]);
    Check(distantCreation.Bounds==new Box(100,100,120,97)&&distantCreation.Guides.Length==0,"Remote matching dimensions do not snap or display creation guides");
    var distantMove=OverlayGeometry.Move(new Box(100,104,100,90),1200,800,[new Box(600,100,100,90)]);
    Check(distantMove.Bounds==new Box(100,104,100,90)&&distantMove.Guides.Length==0,"Distant shared edges or centers do not align a move");
    var distantResize=OverlayGeometry.Resize(new Box(100,200,120,80),1,0,12,0,1200,800,[new Box(600,200,135,85)]);
    Check(distantResize.Bounds==new Box(100,200,132,80)&&distantResize.Guides.Length==0,"Distant matching dimensions do not align a resize");
    var distantGaps=OverlayGeometry.Move(new Box(448,100,100,100),1200,800,[new Box(100,100,100,100),new Box(800,100,100,100)]);
    Check(distantGaps.Bounds.X==448&&distantGaps.Guides.Length==0,"Distant equally spaced neighbors do not trigger guides");
    Check(OverlayGeometry.Selection(new Box(-1920,40,1920,1040),1.5,-500,400,-900,200)==new Box(-900,200,400,200),"Overlay selection supports mixed-DPI negative coordinates");
    Check(OverlayGeometry.Drag(new Box(1500,100,300,220),new Box(0,0,1920,1040),1,1.5,1520,112,2200,250)==new Box(2170,232,450,330),"Overlay drag retains logical grab offset");
    var old=LayoutStore.Parse("""{"Version":1,"OverlayGrid":{"CellWidth":16,"CellHeight":32},"Spaces":[{"Id":"saved","Name":"Old","MonitorId":"second","Bounds":{"X":13,"Y":27,"W":215,"H":149},"Items":["a.lnk"],"Appearance":{"Color":"#2563EB","BorderOnly":true}}]}""")!;
    old.NormalizeOverlay();
    var saved=old.Spaces[0];
    Check(saved.Id=="saved"&&saved.Name=="Old"&&saved.Bounds==new Box(13,27,215,149)&&saved.Appearance.BorderOnly&&saved.MonitorId=="second","Overlay migration retains old Space geometry and appearance");
    Check(saved.Items.SequenceEqual(["a.lnk"]),"Legacy icon data retained without membership reconciliation");
    var primary=new OverlayMonitor("first",1000,800,true);
    var second=new OverlayMonitor("second",1100,800,false);
    Check(!OverlayGeometry.Reconcile(old,[primary,second])&&saved.Bounds==new Box(13,27,215,149),"Same-display startup never re-snaps original bounds");
    Check(OverlayGeometry.Reconcile(old,[primary])&&saved.MonitorId=="first"&&saved.ReturnTo?.MonitorId=="second","Only Space moves when home monitor disconnects");
    Check(OverlayGeometry.Reconcile(old,[primary,second])&&saved.MonitorId=="second"&&saved.ReturnTo==null&&saved.Bounds==new Box(13,27,215,149),"Overlay returns to original home geometry");
    var serialized=LayoutStore.Parse(System.Text.Encoding.UTF8.GetString(LayoutStore.Serialize(old)))!;
    serialized.NormalizeOverlay();
    Check(serialized.Spaces[0].Bounds==saved.Bounds&&serialized.Spaces[0].Items.SequenceEqual(["a.lnk"]),"Previous grid setting is ignored; saved geometry and compatibility data roundtrip");
    var crowded=new Layout{Spaces=[new Space{MonitorId="first",Bounds=new Box(0,0,1000,800)},new Space{MonitorId="second",Bounds=new Box(5,5,200,200)}]};
    Check(!OverlayGeometry.Reconcile(crowded,[primary])&&crowded.Spaces[1].MonitorId=="second","Full fallback monitor never overlaps or overwrites disconnected Space");
    Check(OverlayGeometry.Visible(crowded,primary).Count==1,"Only available-monitor Spaces are drawn");
}
{
    var legacyAppearanceLayout=LayoutStore.Parse("""{"Spaces":[{"Appearance":{"Color":"#2563EB","BorderOnly":true}}]}""")!;
    legacyAppearanceLayout.NormalizeOverlay();
    Check(legacyAppearanceLayout.Spaces[0].Appearance is {BodyOpacity:15,HeaderOpacity:null,ShowBorder:true,BorderOnly:true},
        "Legacy appearance uses the original rendering defaults and retains rollback data");
    legacyAppearanceLayout.Spaces[0].Appearance=legacyAppearanceLayout.Spaces[0].Appearance with {BodyOpacity=0,HeaderOpacity=42,ShowBorder=false};
    var restoredAppearanceLayout=LayoutStore.Parse(System.Text.Encoding.UTF8.GetString(LayoutStore.Serialize(legacyAppearanceLayout)))!;
    restoredAppearanceLayout.NormalizeOverlay();
    Check(restoredAppearanceLayout.Spaces[0].Appearance==legacyAppearanceLayout.Spaces[0].Appearance,
        "Custom opacity, border visibility and color round-trip through layout JSON");
    var invalidOpacity=new SpaceAppearance{BodyOpacity=-1,HeaderOpacity=101}.Normalize();
    Check(invalidOpacity is {BodyOpacity:0,HeaderOpacity:100},"Loaded opacity stays within the slider range");
}
Console.WriteLine($"{checks} checks passed.");
