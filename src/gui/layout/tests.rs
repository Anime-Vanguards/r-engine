//! Layout tests through the script API. Text laid out with a host's fonts is the host's to test (r-interface's layout
//! tests run this layout with its text engine).

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;

use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler, test_script,
};

fn start(pixel_scale: f64) -> (Lua, Rc<Engine>) {
    start_in(pixel_scale, None)
}

/// [`start`] with the viewport `viewport` (logical px) instead of the default one.
fn start_in(pixel_scale: f64, viewport: Option<(f64, f64)>) -> (Lua, Rc<Engine>) {
    let mut options = Options { pixel_scale, ..Options::default() };
    if viewport.is_some() {
        options.profile.device.viewport = viewport;
    }
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

#[test]
fn plugin_widget_is_a_displayed_layer_until_removed() {
    let (_lua, engine) = start(1.0);
    let plugins = crate::services::get_service(&engine, engine.world().game, "PluginGuiService").expect("plugins");
    let class = engine.reflection.class_id("DockWidgetPluginGui").unwrap();
    let widget = crate::instance::create(&mut engine.state.borrow_mut(), &engine.reflection, class);
    crate::instance::raw_set_silent(&mut engine.state.borrow_mut(), &engine.reflection, widget, crate::K::Enabled as crate::NameId, crate::Value::Bool(true));
    engine_lua::instance::set_parent(&engine, widget, Some(plugins)).expect("parented");
    assert!(super::displayed_roots(&engine).contains(&widget));
    assert!(crate::gui::layers::screen_layers(&engine, &[]).contains(&widget));
    assert!(engine.gui.layer_order.borrow().hit_of(widget) > 0);
    engine_lua::instance::set_parent(&engine, widget, None).expect("removed");
    assert!(!super::displayed_roots(&engine).contains(&widget));
    assert!(!crate::gui::layers::screen_layers(&engine, &[]).contains(&widget));
}

/// Runs `source` (a chunk returning `function(Target)`) against a full-viewport Target frame in a
/// CoreGui ScreenGui, runs virtual time to `until`, and returns the output lines.
fn run(source: &str, pixel_scale: f64, until: f64) -> Vec<String> {
    run_in(source, pixel_scale, until, None)
}

/// [`run`] in the viewport `viewport` (logical px).
fn run_in(source: &str, pixel_scale: f64, until: f64, viewport: Option<(f64, f64)>) -> Vec<String> {
    let (lua, engine) = start_in(pixel_scale, viewport);
    let wrapper = format!(
        "local Story = (function() {source} end)()\n\
         local Gui = Instance.new('ScreenGui') Gui.Name = 'Story' Gui.Parent = game:GetService('CoreGui')\n\
         local Target = Instance.new('Frame') Target.Name = 'StoryTarget' Target.Size = UDim2.fromScale(1, 1)\n\
         Target.BackgroundTransparency = 1 Target.Parent = Gui\n\
         Story(Target)"
    );
    test_script::begin(&lua, &engine, &wrapper, test_script::environment(&lua, &engine));
    scheduler::run_until(&lua, &engine, until).expect("frames");
    let lines = test_script::lines(&engine);
    drop(lua);
    lines
}

/// Studio 0.751, gui_starter_signals. The template's first layout publishes the bounds once.
#[test]
fn font_face_cache_does_not_reflow_starter_gui_templates() {
    let (lua, engine) = test_script::start(Options { mode: "play".into(), pixel_scale: 1.5, ..Options::default() });
    let source = r#"
        local gui = Instance.new("ScreenGui")
        local label = Instance.new("TextLabel")
        label.Size = UDim2.fromOffset(200, 80)
        label.Text = "sample"
        label.Parent = gui
        local count = 0
        label:GetPropertyChangedSignal("TextBounds"):Connect(function() count += 1 end)
        gui.Parent = game:GetService("StarterGui")
        task.wait()
        task.wait()
        assert(count == 1, tostring(count))
    "#;
    test_script::run_script(&lua, &engine, source, 0.1);
}

/// Studio 0.751, automation/client/font_first_layout/20261229T155946 and font_layout_reads/20261229T160249.
/// Completion time varies. Check the first layout and the settled one, including an automatic label.
#[test]
fn font_face_cache_remeasures_cold_labels_and_shares_with_text_service() {
    let (lua, engine) = test_script::start(Options { mode: "play".into(), pixel_scale: 1.5, ..Options::default() });
    let source = r#"
        local gui = Instance.new("ScreenGui")
        gui.Parent = game:GetService("Players").LocalPlayer.PlayerGui
        local service = game:GetService("TextService")
        local p = Instance.new("GetTextBoundsParams")
        p.Text = "Hello"
        local function label(font, text, size, width)
            local l = Instance.new("TextLabel")
            l.Font = font
            l.Text, l.TextSize = text, size
            l.Size = UDim2.fromOffset(width or 0, width and 300 or 0)
            l.TextWrapped = width ~= nil
            if not width then l.AutomaticSize = Enum.AutomaticSize.XY end
            l.Parent = gui
            return l
        end
        task.wait()
        local legacy = Enum.Font.Legacy
        local a = label(legacy, "Green Yellow blue!", 21, 113)
        local fixed = label(legacy, "Quails 391", 16, 250)
        fixed.TextWrapped = false
        local b = label(legacy, "Some text here", 18)
        local c = label(Enum.Font.Bangers, "Quails 391", 16, 250)
        task.wait()
        assert(a.TextBounds == Vector2.new(69, 94), tostring(a.TextBounds))
        assert(fixed.TextBounds == Vector2.new(85, 24), tostring(fixed.TextBounds))
        assert(b.AbsoluteSize == Vector2.new(136, 27), tostring(b.AbsoluteSize))
        assert(c.TextBounds == Vector2.new(58, 16), tostring(c.TextBounds))
        for _ = 1, 6 do task.wait() end
        assert(a.TextBounds == Vector2.new(80, 94), tostring(a.TextBounds))
        assert(fixed.TextBounds == Vector2.new(103, 24), tostring(fixed.TextBounds))
        assert(b.AbsoluteSize == Vector2.new(162, 27), tostring(b.AbsoluteSize))
        assert(c.TextBounds == Vector2.new(60, 16), tostring(c.TextBounds))
        assert(label(legacy, "Quails 391", 16, 250).TextBounds == Vector2.new(103, 24))
        local mt = setmetatable({}, {__index = function() return service:GetTextBoundsAsync(p) end})
        p.Font = Font.fromEnum(legacy)
        p.Text = "Quails 391"
        assert(mt.bounds == Vector2.new(128, 30))
        p.Text = "Hello"
        p.Font = Font.fromEnum(Enum.Font.FredokaOne)
        assert(service:GetTextBoundsAsync(p) == Vector2.new(43, 20))
        assert(label(Enum.Font.FredokaOne, "Hello", 20, 250).TextBounds == Vector2.new(43, 20))
    "#;
    test_script::run_script(&lua, &engine, source, 0.3);
}

/// The first session of parity-server/text_bounds/2026-12-17-101909-6029a2 and
/// parity/text_bounds/2026-12-18-181522-d3b939. Later sessions also had Creepster loaded.
#[test]
fn font_face_cache_distinguishes_server_and_client_first_requests() {
    for context in [crate::RunContext::Server, crate::RunContext::Client] {
        let (lua, engine) = test_script::start_as(context);
        let source = r#"
            local service = game:GetService("TextService")
            local p = Instance.new("GetTextBoundsParams")
            p.Text = "Hello"
            local mt = setmetatable({}, {__index = function() return service:GetTextBoundsAsync(p) end})
            local function read() return mt.bounds end
            p.Font = Font.new("rbxasset://fonts/families/SourceSansPro.json", Enum.FontWeight.Heavy)
            local ok, answer = pcall(read)
            if game:GetService("RunService"):IsServer() then
                assert(ok and answer == Vector2.new(40, 20), tostring(answer))
            else
                assert(not ok and answer == "thread is not yieldable", tostring(answer))
            end
            p.Font = Font.fromEnum(Enum.Font.Creepster)
            local cold, message = pcall(read)
            assert(not cold and message == "thread is not yieldable", tostring(message))
            task.wait()
            assert(read() == Vector2.new(35, 20))
        "#;
        test_script::run_script(&lua, &engine, source, 0.1);
    }
}

/// AbsolutePosition is measured from below the top-bar inset, as in a playing Roblox client (Studio 0.744, a 58 px
/// inset: an IgnoreGuiInset ScreenGui reads (0, -58) and its frame at offset (10, 20) reads (10, -38); a ScreenGui
/// below the inset reads (0, 0) and the frame (10, 20)); sizes are as drawn.
#[test]
fn absolute_positions_are_measured_from_below_the_top_inset() {
    let mut options = Options::default();
    options.profile.device.topbar_inset = Some(58.0);
    let (lua, engine) = test_script::start(options);
    let source = r#"
        local function V(Value) return `{Value.X},{Value.Y}` end
        for _, Ignore in { true, false } do
            local Gui = Instance.new("ScreenGui")
            Gui.IgnoreGuiInset = Ignore
            local Box = Instance.new("Frame")
            Box.Position = UDim2.fromOffset(10, 20)
            Box.Size = UDim2.fromScale(0.5, 0.5)
            Box.Parent = Gui
            Gui.Parent = game:GetService("CoreGui")
            print(`{tostring(Ignore)} {V(Gui.AbsolutePosition)} {V(Gui.AbsoluteSize)} {V(Box.AbsolutePosition)} {V(Box.AbsoluteSize)}`)
        end
    "#;
    test_script::begin(&lua, &engine, source, test_script::environment(&lua, &engine));
    let lines: Vec<String> = engine.state.borrow().output.entries.iter().map(|e| e.message.clone()).collect();
    let (width, height) = engine.options.profile.device.viewport();
    let half = |value: f64| (value / 2.0).floor();
    assert_eq!(lines[0], format!("true 0,-58 {width},{height} 10,-38 {},{}", half(width), half(height)), "{lines:?}");
    assert_eq!(lines[1], format!("false 0,0 {width},{} 10,20 {},{}", height - 58.0, half(width), half(height - 58.0)), "{lines:?}");
}

/// A playing client with Roblox's top bar lays a TopbarSafeInsets ScreenGui out in the band right of its buttons (from 164,
/// 120 once chat is off), the inset's height, and reads it from below the inset (a 0.747 client: (164, -58) and 1116 x 58
/// at 1280 x 720, r-object P9b and notes/interaction.md "Roblox's own GUI"); without the bar (edit mode) over the whole screen.
#[test]
fn topbar_safe_insets_take_the_top_bars_band() {
    let run = |mode: &str| -> Vec<String> {
        let mut options = Options { mode: mode.into(), ..Default::default() };
        options.profile.device.topbar_inset = Some(58.0);
        options.profile.device.viewport = Some((1280.0, 720.0));
        let (lua, engine) = test_script::start(options);
        let source = r#"
            local function V(Value) return `{Value.X},{Value.Y}` end
            local Gui = Instance.new("ScreenGui")
            Gui.ScreenInsets = Enum.ScreenInsets.TopbarSafeInsets
            -- (a game script gets no CoreGui: a playing client's PlayerGui, or the StarterGui an edit session shows)
            local Player = game:GetService("Players").LocalPlayer
            Gui.Parent = Player and Player:FindFirstChildOfClass("PlayerGui") or game:GetService("StarterGui")
            print(`{V(Gui.AbsolutePosition)} {V(Gui.AbsoluteSize)}`)
            game:GetService("StarterGui"):SetCoreGuiEnabled(Enum.CoreGuiType.Chat, false)
            print(`{V(Gui.AbsolutePosition)} {V(Gui.AbsoluteSize)}`)
        "#;
        test_script::begin(&lua, &engine, source, test_script::environment(&lua, &engine));
        let lines = engine.state.borrow().output.entries.iter().map(|e| e.message.clone()).collect();
        drop(lua);
        lines
    };
    assert_eq!(run("play"), ["164,-58 1116,58", "120,-58 1160,58"]);
    assert_eq!(run("edit"), ["0,-58 1280,720", "0,-58 1280,720"]);
}

const API_SCRIPT: &str = r#"
return function(Target)
	local function V(Value) return `{Value.X},{Value.Y}` end
	local Holder = Instance.new("Frame")
	Holder.Size = UDim2.fromOffset(400, 300)
	Holder.Position = UDim2.fromOffset(10, 20)
	Holder.Parent = Target
	local F = Instance.new("Frame")
	F.Size = UDim2.new(0.5, 10, 0, 40)
	F.Position = UDim2.fromScale(0.25, 0.5)
	F.AnchorPoint = Vector2.new(0.5, 0.5)
	F.Parent = Holder
	print("frame", V(F.AbsoluteSize), V(F.AbsolutePosition), F.AbsoluteRotation)
	F.Size = UDim2.fromOffset(100, 50)
	print("resized", V(F.AbsoluteSize), V(F.AbsolutePosition))
	local Changes = 0
	F:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() Changes += 1 end)
	F.Size = UDim2.fromOffset(120, 50)
	print("lazy", V(F.AbsoluteSize))
	task.wait()
	print("changes", Changes)
	local List = Instance.new("UIListLayout")
	List.Padding = UDim.new(0, 5)
	List.Parent = F
	for Index = 1, 3 do
		local Child = Instance.new("Frame")
		Child.Name = `C{4 - Index}`
		Child.Size = UDim2.fromOffset(20 * Index, 10)
		Child.LayoutOrder = -Index
		Child.Parent = F
	end
	print("list", V(List.AbsoluteContentSize))
	List.SortOrder = Enum.SortOrder.Name
	print("byname", V(F.C1.AbsolutePosition), V(F.C3.AbsolutePosition))
	List.FillDirection = Enum.FillDirection.Horizontal
	List.HorizontalAlignment = Enum.HorizontalAlignment.Center
	print("horizontal", V(List.AbsoluteContentSize), V(F.C2.AbsolutePosition))
	local Auto = Instance.new("Frame")
	Auto.AutomaticSize = Enum.AutomaticSize.XY
	Auto.Size = UDim2.fromOffset(10, 10)
	Auto.Parent = Holder
	local Pad = Instance.new("UIPadding")
	Pad.PaddingLeft = UDim.new(0, 4)
	Pad.PaddingTop = UDim.new(0, 6)
	Pad.Parent = Auto
	local Inner = Instance.new("Frame")
	Inner.Size = UDim2.fromOffset(70, 33)
	Inner.Position = UDim2.fromOffset(5, 7)
	Inner.Parent = Auto
	print("auto", V(Auto.AbsoluteSize), V(Inner.AbsolutePosition))
	local Scale = Instance.new("UIScale")
	Scale.Scale = 1.3
	Scale.Parent = Auto
	print("uiscale", V(Auto.AbsoluteSize), V(Inner.AbsoluteSize))
	local Scroll = Instance.new("ScrollingFrame")
	Scroll.Size = UDim2.fromOffset(200, 200)
	Scroll.CanvasSize = UDim2.fromOffset(0, 600)
	Scroll.Parent = Holder
	Scroll.CanvasPosition = Vector2.new(0, 5000)
	print("scroll", V(Scroll.CanvasPosition), V(Scroll.AbsoluteCanvasSize), V(Scroll.AbsoluteWindowSize))
	Scroll.CanvasPosition = Vector2.new(-5, 100.7)
	local Item = Instance.new("Frame")
	Item.Size = UDim2.fromOffset(50, 50)
	Item.Parent = Scroll
	print("scrolled", V(Scroll.CanvasPosition), V(Item.AbsolutePosition))
	local Rotated = Instance.new("Frame")
	Rotated.Size = UDim2.fromOffset(100, 40)
	Rotated.Position = UDim2.fromOffset(50, 50)
	Rotated.Rotation = 30
	Rotated.Parent = Holder
	local Child = Instance.new("Frame")
	Child.Size = UDim2.fromOffset(10, 10)
	Child.Parent = Rotated
	print("rotated", V(Child.AbsolutePosition), Child.AbsoluteRotation)
	local Pages = Instance.new("Frame")
	Pages.Size = UDim2.fromOffset(100, 100)
	Pages.Parent = Holder
	local PageLayout = Instance.new("UIPageLayout")
	PageLayout.Animated = false
	PageLayout.Parent = Pages
	for Index = 1, 3 do
		local Page = Instance.new("Frame")
		Page.Name = `P{Index}`
		Page.Size = UDim2.fromScale(1, 1)
		Page.LayoutOrder = Index
		Page.Parent = Pages
	end
	print("page", V(Pages.P1.AbsolutePosition), V(PageLayout.AbsoluteContentSize))
	PageLayout:Next()
	print("next", PageLayout.CurrentPage and PageLayout.CurrentPage.Name, V(Pages.P2.AbsolutePosition))
	PageLayout:JumpToIndex(2)
	print("jump", PageLayout.CurrentPage and PageLayout.CurrentPage.Name, V(Pages.P3.AbsolutePosition))
	local Grid = Instance.new("UIGridLayout")
	local GridHolder = Instance.new("Frame")
	GridHolder.Size = UDim2.fromOffset(210, 100)
	GridHolder.Parent = Holder
	Grid.CellSize = UDim2.fromOffset(50, 20)
	Grid.Parent = GridHolder
	for _ = 1, 5 do Instance.new("Frame").Parent = GridHolder end
	print("grid", V(Grid.AbsoluteContentSize), V(Grid.AbsoluteCellSize), V(Grid.AbsoluteCellCount))
end
"#;

/// Lazy getters, change events of computed properties, lists (sort orders, alignment),
/// AutomaticSize with padding and UIScale, CanvasPosition clamping and physical-pixel canvas
/// offsets, rotation, UIPageLayout navigation and grids: the Luau runtime's values at DPI 1.5.
/// A BillboardGui sized in pixels alone reads its Size's offsets as its AbsoluteSize (at device scale 1.5,
/// round(1.5 x offset) / 1.5: r-object's gui-billboard-basics probes of a 0.747 client), and its content is laid out in it: the
/// game's 544 x 85 name tag read 800 x 600, its content centred 128 pixels right of where a client centres it. One sized in
/// studs keeps the 800 x 600 it read before (its size follows its depth before the camera, which the layout does not).
#[test]
fn a_billboard_sized_in_pixels_reads_its_size() {
    let script = r#"
        return function(Target)
        local Tag = Instance.new("BillboardGui")
        Tag.Size = UDim2.fromOffset(544, 85)
        Tag.Parent = game:GetService("CoreGui")
        local Content = Instance.new("Frame")
        Content.AnchorPoint = Vector2.new(0.5, 1)
        Content.Position = UDim2.fromScale(0.5, 1)
        Content.Size = UDim2.fromScale(0.5, 1)
        Content.Parent = Tag
        local Studs = Instance.new("BillboardGui")
        Studs.Size = UDim2.new(4, 0, 1, 0)
        Studs.Parent = game:GetService("CoreGui")
        task.spawn(function()
            task.wait()
            print(`tag {Tag.AbsoluteSize.X} {Tag.AbsoluteSize.Y} content {Content.AbsolutePosition.X} {Content.AbsoluteSize.X} {Content.AbsoluteSize.Y}`)
            print(`studs {Studs.AbsoluteSize.X} {Studs.AbsoluteSize.Y}`)
        end)
        end
    "#;
    let lines = run(script, 1.0, 0.1);
    assert!(lines.iter().any(|line| line == "print: tag 544 85 content 136 272 85"), "{lines:#?}");
    assert!(lines.iter().any(|line| line == "print: studs 800 600"), "{lines:#?}");
    let lines = run(script, 1.5, 0.1);
    assert!(lines.iter().any(|line| line.starts_with("print: tag 544 85.333")), "{lines:#?}");
}

/// TextScaled text in a BillboardGui reads its layout at TextSize 100 scaled to 0.99 of the box, a fraction at device scale 1, and
/// the same label in a ScreenGui whole pixels. Recorded in Roblox 0.751's client: r-interface's ui-world/billboard-text-aligned-1x
/// (71.3691 x 26.73) and ui-world/billboard-text-aligned (48 x 18, the box a third smaller at device scale 1.5).
#[test]
fn a_billboards_scaled_text_block_reads_its_scaled_layout() {
    let script = |width: f64, height: f64| {
        format!(
            r#"
        return function(Target)
        local Tag = Instance.new("BillboardGui")
        Tag.Size = UDim2.fromOffset(400, 100)
        Tag.Parent = game:GetService("CoreGui")
        local Label = Instance.new("TextLabel")
        Label.Font = Enum.Font.SourceSans
        Label.Text = "iiiiii nnn"
        Label.TextScaled = true
        Label.Size = UDim2.fromOffset({width}, {height})
        Label.Parent = Tag
        task.spawn(function()
            task.wait()
            print(string.format("bounds %.4f %.4f", Label.TextBounds.X, Label.TextBounds.Y))
        end)
        end
    "#
        )
    };
    let lines = run(&script(120.0, 27.0), 1.0, 0.1);
    assert!(lines.iter().any(|line| line == "print: bounds 71.3691 26.7300"), "{lines:#?}");
    let lines = run(&script(80.0, 18.0), 1.5, 0.1);
    assert!(lines.iter().any(|line| line == "print: bounds 48.0000 18.0000"), "{lines:#?}");
}

#[test]
fn layout_api_matches_luau() {
    let lines = run(API_SCRIPT, 1.5, 0.1);
    let expected = [
        "print: frame 210,40 5,150 0",
        "print: resized 100,50 60,145",
        "print: lazy 120,50",
        "print: changes 1",
        "print: list 60,40",
        "print: byname 50,145 50,175",
        "print: horizontal 130,10 110,145",
        "print: auto 79,46 19,33",
        "print: uiscale 102.70000457763672,59.79999542236328 91,42.89999771118164",
        "print: scroll 0,400 200,600 187,200",
        "print: scrolled 0,100.69999694824219 10,-80.66666412353516",
        "print: rotated 73.52885437011719,49.509620666503906 30",
        "print: page 10,20 300,100",
        "print: next P2 10,20",
        "print: jump P3 10,20",
        "print: grid 160,45 50,20 3,2",
    ];
    assert_eq!(lines, expected);
}

/// A ScrollingFrame's own UISizeConstraint and UIAspectRatioConstraint constrain its
/// AutomaticCanvasSize extent before UIPadding offsets and inset scrollbar thickness are added
/// (measured in Roblox Studio 0.747.0.7471481 across MaxSize, MinSize, UIScale, FitWithinMaxSize,
/// ScaleWithParentSize, inset scrollbars and combined constraints).
#[test]
fn automatic_canvas_size_applies_size_and_aspect_constraints() {
    let script = r#"
        return function(Target)
            local function Make(Opts)
                local H = Instance.new("Frame")
                H.Size = UDim2.fromOffset(Opts.hw or 200, Opts.hh or 140)
                H.Parent = Target
                if Opts.uiscale then
                    local U = Instance.new("UIScale")
                    U.Scale = Opts.uiscale
                    U.Parent = H
                end
                local S = Instance.new("ScrollingFrame")
                S.Size = Opts.size or UDim2.fromOffset(180, 100)
                S.AutomaticCanvasSize = Enum.AutomaticSize[Opts.axis or "Y"]
                S.CanvasSize = Opts.canvas or UDim2.new()
                S.ScrollBarThickness = Opts.thickness or 0
                S.BorderSizePixel = 0
                if Opts.hinset then S.HorizontalScrollBarInset = Opts.hinset end
                S.Parent = H
                if Opts.minsize or Opts.maxsize then
                    local C = Instance.new("UISizeConstraint")
                    if Opts.minsize then C.MinSize = Opts.minsize end
                    if Opts.maxsize then C.MaxSize = Opts.maxsize end
                    C.Parent = S
                end
                if Opts.aspect then
                    local A = Instance.new("UIAspectRatioConstraint")
                    A.AspectRatio = Opts.aspect
                    if Opts.atype then A.AspectType = Opts.atype end
                    if Opts.dom then A.DominantAxis = Opts.dom end
                    A.Parent = S
                end
                if Opts.pad then
                    local P = Instance.new("UIPadding")
                    P.PaddingTop = UDim.new(0, Opts.pad[1])
                    P.PaddingBottom = UDim.new(0, Opts.pad[2])
                    P.PaddingLeft = UDim.new(0, Opts.pad[3])
                    P.PaddingRight = UDim.new(0, Opts.pad[4])
                    P.Parent = S
                end
                local F = Instance.new("Frame")
                F.Size = Opts.child or UDim2.fromOffset(50, 300)
                F.Parent = S
                return S
            end
            local Cases = {
                { "maxY", Make({ hw = 110, size = UDim2.new(0.9, 0, 0.7, 4), maxsize = Vector2.new(1000, 70), child = UDim2.fromOffset(200, 220) }), 99, 70 },
                { "maxY_pad", Make({ hw = 110, size = UDim2.new(0.9, 0, 0.7, 4), maxsize = Vector2.new(1000, 70), pad = { 2, 1, 2, 1 }, child = UDim2.fromOffset(200, 220) }), 99, 73 },
                { "maxY_uiscale_pad", Make({ hw = 110, size = UDim2.new(0.9, 0, 0.7, 4), maxsize = Vector2.new(1000, 70), uiscale = 1.25, pad = { 2, 1, 2, 1 }, child = UDim2.fromOffset(200, 220) }), 123.75, 91.25 },
                { "maxY_inset_pad", Make({ size = UDim2.fromOffset(100, 100), maxsize = Vector2.new(1000, 80), thickness = 10, canvas = UDim2.fromOffset(300, 0), hinset = Enum.ScrollBarInset.ScrollBar, pad = { 2, 1, 0, 0 }, child = UDim2.fromOffset(50, 200) }), 300, 93 },
                { "minY_pad", Make({ size = UDim2.fromOffset(100, 80), minsize = Vector2.new(0, 150), pad = { 2, 1, 0, 0 }, child = UDim2.fromOffset(20, 60) }), 100, 153 },
                { "aspectY_w100", Make({ aspect = 0.5, child = UDim2.fromOffset(100, 400) }), 50, 200 },
                { "aspectY_padY", Make({ aspect = 0.5, pad = { 10, 5, 0, 0 }, child = UDim2.fromOffset(50, 300) }), 50, 115 },
                { "aspectXY_pad", Make({ axis = "XY", aspect = 0.5, pad = { 10, 5, 8, 4 }, child = UDim2.fromOffset(120, 400) }), 132, 255 },
                { "aspectXY_scaleH", Make({ hh = 200, axis = "XY", aspect = 0.5, atype = Enum.AspectType.ScaleWithParentSize, dom = Enum.DominantAxis.Height, child = UDim2.fromOffset(60, 180) }), 50, 100 },
                { "both_XY", Make({ axis = "XY", aspect = 2.0, maxsize = Vector2.new(160, 150), child = UDim2.fromOffset(300, 300) }), 160, 80 },
            }
            local Bad = 0
            for _, Case in Cases do
                local Name, S, WantX, WantY = table.unpack(Case)
                local Got = S.AbsoluteCanvasSize
                if math.abs(Got.X - WantX) > 0.01 or math.abs(Got.Y - WantY) > 0.01 then
                    Bad += 1
                    print(`bad {Name}: got ({Got.X}, {Got.Y}), want ({WantX}, {WantY})`)
                end
            end
            print(`checked {#Cases}, bad {Bad}`)
        end
    "#;
    let lines = run(script, 1.0, 0.1);
    assert_eq!(lines.last().map(String::as_str), Some("print: checked 10, bad 0"), "{lines:#?}");
}

/// Per-instance storage (Slots): entries are guarded by the id's generation, and a slot far beyond
/// the ones in use costs one chunk, not everything below it.
#[test]
fn slots_are_guarded_by_generation_and_grow_by_chunks() {
    use crate::InstanceId;
    let id = |index, generation| InstanceId { index, generation };
    let mut slots = super::Slots::<String>::default();
    assert_eq!(slots.get(id(0, 0)), None);
    assert_eq!(slots.take(id(70_000, 0)), None);
    slots.set(id(3, 1), "three".into());
    slots.set(id(70_000, 2), "far".into());
    slots.set(id(255, 0), "edge".into());
    slots.set(id(256, 0), "next chunk".into());
    assert_eq!(slots.get(id(3, 1)).map(String::as_str), Some("three"));
    assert_eq!(slots.get(id(3, 2)), None, "a reused slot does not answer for the old instance");
    assert_eq!(slots.get(id(4, 1)), None);
    assert_eq!(slots.get(id(1_000, 0)), None, "a chunk nothing was written to");
    assert_eq!(slots.get(id(255, 0)).map(String::as_str), Some("edge"));
    assert_eq!(slots.get(id(256, 0)).map(String::as_str), Some("next chunk"));
    slots.get_mut(id(70_000, 2)).unwrap().push_str(" away");
    assert_eq!(slots.take(id(70_000, 3)), None);
    assert_eq!(slots.take(id(70_000, 2)).as_deref(), Some("far away"));
    assert_eq!(slots.get(id(70_000, 2)), None);
    slots.set(id(3, 2), "again".into());
    assert_eq!(slots.get(id(3, 1)), None);
    assert_eq!(slots.get(id(3, 2)).map(String::as_str), Some("again"));
}

/// A script environment and the table `Exports` in it, where a script leaves the functions its test calls
fn exports_environment(lua: &Lua, engine: &Rc<Engine>) -> (LuaTable, LuaTable) {
    let env = test_script::environment(lua, engine);
    let exports = lua.create_table().expect("exports");
    env.put("Exports", exports.clone()).expect("set Exports");
    (env, exports)
}

/// Calls `function`; its error fails the test as `what`'s
fn checked_call(lua: &Lua, engine: &Rc<Engine>, function: LuaFunction, arguments: LuaMultiValue, what: &str) {
    let call = engine_lua::globals::call(lua, engine, function, arguments).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("{what} failed: {message}");
    }
}

/// Direct `engine::layout` stats check for ScrollingFrame coalescing (`clamp_canvas_position`
/// does not force `ensure` on write) and separation of `scroll_moved`/`scroll_passes` from `moved`.
#[test]
fn scroll_stats_coalesce_within_frame_and_separate_from_moved() {
    let (lua, engine) = start(1.0);
    let (env, exports) = exports_environment(&lua, &engine);
    let source = r#"
        local Gui = Instance.new("ScreenGui")
        Gui.Name = "Story"
        Gui.Parent = game:GetService("CoreGui")
        local Target = Instance.new("Frame")
        Target.Size = UDim2.fromScale(1, 1)
        Target.Parent = Gui
        local Scroller = Instance.new("ScrollingFrame")
        Scroller.Size = UDim2.fromOffset(200, 200)
        Scroller.CanvasSize = UDim2.fromOffset(0, 2000)
        Scroller.Parent = Target
        local First
        for I = 1, 15 do
            local Card = Instance.new("Frame")
            Card.Size = UDim2.fromOffset(100, 40)
            Card.Position = UDim2.fromOffset(0, (I - 1) * 50)
            Card.Parent = Scroller
            if I == 1 then First = Card end
        end
        Exports.act = function(Mode)
            if Mode == "coalesce" then
                Scroller.CanvasPosition = Vector2.new(0, 100)
                Scroller.CanvasPosition = Vector2.new(0, 200)
            elseif Mode == "read_between" then
                Scroller.CanvasPosition = Vector2.new(0, 300)
                local _ = First.AbsolutePosition
                Scroller.CanvasPosition = Vector2.new(0, 400)
                local _ = First.AbsolutePosition
            end
        end
    "#;
    checked_call(&lua, &engine, test_script::compile(&lua, source, env), LuaMultiValue::new(), "setup");
    let act: LuaFunction = exports.read("act").expect("act fn");
    scheduler::run_until(&lua, &engine, 0.1).expect("initial layout");

    // Two writes with no read between them coalesce into 1 scroll pass moving 15 records.
    let before = super::stats_snapshot(&engine);
    let call = engine_lua::globals::call(&lua, &engine, act.clone(), LuaMultiValue::from(vec![LuaValue::String(lua.create_string("coalesce").unwrap())])).expect("coalesce");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("coalesce failed: {message}");
    }
    super::update_all(&engine);
    let delta = super::stats_snapshot(&engine).delta_since(&before);
    assert_eq!(delta.scroll_passes, 1, "two writes without a read must coalesce to 1 scroll pass: {delta:?}");
    assert_eq!(delta.scroll_moved, 15, "expected 15 scrolled cards: {delta:?}");
    assert_eq!(delta.moved, 0, "scroll must not count under non-scroll moved: {delta:?}");

    // Write -> read -> write -> read forces 2 scroll passes moving 30 records total.
    let before2 = super::stats_snapshot(&engine);
    let call2 = engine_lua::globals::call(&lua, &engine, act, LuaMultiValue::from(vec![LuaValue::String(lua.create_string("read_between").unwrap())])).expect("read_between");
    if let CallOutcome::Failed(message, _) = call2.outcome().unwrap() {
        panic!("read_between failed: {message}");
    }
    let delta2 = super::stats_snapshot(&engine).delta_since(&before2);
    assert_eq!(delta2.scroll_passes, 2, "read between writes must force 2 scroll passes: {delta2:?}");
    assert_eq!(delta2.scroll_moved, 30, "expected 30 scrolled card moves across 2 passes: {delta2:?}");
    assert_eq!(delta2.moved, 0, "scroll must not count under non-scroll moved: {delta2:?}");
    drop(lua);
}

/// A scroll written after the layout that moves the canvas basis (layout-canvas-rescroll's g10 frame at device scale 2,
/// UIScale 0.77: (13.37, 21.71) moves the basis an ulp) lays the canvas children out again to the rects a frame scrolled
/// from the start has, and counts as a scroll: one scroll pass moving its 5 children, nothing stored or laid out.
#[test]
fn a_scroll_that_moves_the_canvas_basis_lays_the_children_out_again_as_a_scroll() {
    let (lua, engine) = start(2.0);
    let (env, exports) = exports_environment(&lua, &engine);
    let source = r#"
        local Gui = Instance.new("ScreenGui")
        Gui.Name = "Story"
        Gui.Parent = game:GetService("CoreGui")
        local Scroll = Vector2.new(13.37, 21.71)
        local function Frame(X, Scrolled)
            local H = Instance.new("Frame")
            H.Position = UDim2.fromOffset(X, 286)
            H.Size = UDim2.fromOffset(200, 100)
            H.Parent = Gui
            local UIScale = Instance.new("UIScale")
            UIScale.Scale = 0.77
            UIScale.Parent = H
            local S = Instance.new("ScrollingFrame")
            S.Position = UDim2.new(0.041, 1, 0.122, 0)
            S.Size = UDim2.new(0.412, 3, 0.334, 1)
            S.CanvasSize = UDim2.new(1.762, 13, 2.346, 8)
            S.ScrollBarThickness = 12
            S.Parent = H
            if Scrolled then
                S.CanvasPosition = Scroll
            end
            for _, Spec in { { UDim2.new(0.21, 1, 0.17, 3), UDim2.new(0.19, 1, 0.13, 0), Vector2.new(0.3, 0.2) }, { UDim2.new(), UDim2.fromScale(1, 1), Vector2.zero }, { UDim2.new(), UDim2.new(0.19, 1, 0.13, 0), Vector2.zero }, { UDim2.fromScale(0.5, 0.5), UDim2.fromScale(0.25, 0.25), Vector2.zero }, { UDim2.fromOffset(5, 3), UDim2.fromOffset(10, 6), Vector2.zero } } do
                local Child = Instance.new("Frame")
                Child.Position, Child.Size, Child.AnchorPoint = Spec[1], Spec[2], Spec[3]
                Child.Parent = S
            end
            return S
        end
        local From = Frame(268, true)
        local Later = Frame(268, false)
        local function rects(S)
            local Lines = {}
            for _, Child in S:GetChildren() do
                local P, Size = Child.AbsolutePosition - S.AbsolutePosition, Child.AbsoluteSize
                table.insert(Lines, string.format("%.9g %.9g %.9g %.9g", P.X, P.Y, Size.X, Size.Y))
            end
            return table.concat(Lines, " | ")
        end
        Exports.scroll = function()
            Later.CanvasPosition = Scroll
        end
        Exports.rects = function()
            return rects(From), rects(Later)
        end
        Exports.sizes = function()
            local function sizes(S)
                local Lines = {}
                for _, Child in S:GetChildren() do
                    table.insert(Lines, string.format("%.9g %.9g", Child.AbsoluteSize.X, Child.AbsoluteSize.Y))
                end
                return table.concat(Lines, " | ")
            end
            return sizes(From), sizes(Later)
        end
    "#;
    checked_call(&lua, &engine, test_script::compile(&lua, source, env), LuaMultiValue::new(), "setup");
    scheduler::run_until(&lua, &engine, 0.1).expect("initial layout");
    // (the scroll moves the basis: unscrolled, some children are sized otherwise)
    let sizes: LuaFunction = exports.read("sizes").expect("sizes fn");
    let (from, unscrolled): (String, String) = sizes.call(&[]).and_then(|v| Ok((v[0].read()?, v[1].read()?))).expect("sizes");
    assert_ne!(unscrolled, from, "the scroll should move this frame's canvas basis");
    let before = super::stats_snapshot(&engine);
    let scroll: LuaFunction = exports.read("scroll").expect("scroll fn");
    let call = engine_lua::globals::call(&lua, &engine, scroll, LuaMultiValue::new()).expect("scroll");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("scroll failed: {message}");
    }
    super::update_all(&engine);
    let delta = super::stats_snapshot(&engine).delta_since(&before);
    assert_eq!((delta.scroll_passes, delta.scroll_moved), (1, 5), "one scroll pass moving the 5 children: {delta:?}");
    assert_eq!((delta.passes, delta.stored, delta.moved), (0, 0, 0), "a scroll lays nothing out as a pass: {delta:?}");
    let rects: LuaFunction = exports.read("rects").expect("rects fn");
    let (from, later): (String, String) = rects.call(&[]).and_then(|v| Ok((v[0].read()?, v[1].read()?))).expect("rects");
    assert_eq!(later, from, "scrolled after the layout vs from the start");
    drop(lua);
}

/// A carry list answers as the entry-by-entry list it replaced did (a child set again keeps its place and takes the
/// new entry; the entries stay in the order they were first set), and setting and looking up n children costs in
/// proportion to n: 10,000 children scanned entry by entry were 100 million comparisons.
#[test]
fn a_carry_list_is_the_scanned_list_and_scales_with_its_children() {
    use super::{CarryEntry, CarryList};
    use crate::InstanceId;
    let id = |index: u32| InstanceId { index, generation: index % 3 };
    // The reference: the vector with a linear search that held the carries before
    let mut reference: Vec<(InstanceId, CarryEntry)> = Vec::new();
    let mut list = CarryList::default();
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for step in 0..6000u32 {
        // (a third of the sets name a child set before)
        let child = id((next() % 4000) as u32);
        let entry = CarryEntry { height: Some(step as f64), width: (step % 2 == 0).then_some(step as f64 * 0.5) };
        match reference.iter_mut().find(|(other, _)| *other == child) {
            Some(existing) => existing.1 = entry,
            None => reference.push((child, entry)),
        }
        list.set(child, entry);
        if step % 97 == 0 || step < 24 {
            let probe = id((next() % 4100) as u32);
            let expected = reference.iter().find(|(other, _)| *other == probe).map(|(_, entry)| (entry.height, entry.width));
            assert_eq!(list.get(probe).map(|entry| (entry.height, entry.width)), expected, "step {step}");
        }
    }
    let flat = |entries: &[(InstanceId, CarryEntry)]| entries.iter().map(|(id, entry)| (*id, entry.height, entry.width)).collect::<Vec<_>>();
    assert_eq!(flat(list.entries()), flat(&reference));
    assert!(!list.is_empty() && CarryList::default().is_empty());

    // Scaling, counted in entries compared (no clock: the count is the same on any machine under any load). n sets and
    // n lookups of n distinct children, by the list, and by the same list searched entry by entry
    let entry = CarryEntry { height: Some(1.0), width: None };
    let comparisons = |n: u32, scan: bool| {
        super::SCAN_CARRIES.with(|flag| flag.set(scan));
        super::CARRY_COMPARISONS.with(|count| count.set(0));
        let mut list = CarryList::default();
        for index in 0..n {
            list.set(id(index), entry);
        }
        let mut found = 0;
        for index in 0..n {
            found += usize::from(list.get(id(index)).is_some());
        }
        super::SCAN_CARRIES.with(|flag| flag.set(false));
        assert_eq!(found, n as usize);
        super::CARRY_COMPARISONS.with(|count| count.get())
    };
    let mut rows = Vec::new();
    for n in [1250u32, 2500, 5000, 10000, 20000, 40000] {
        let indexed = comparisons(n, false);
        let scanned = if n <= 10000 { Some(comparisons(n, true)) } else { None };
        // A set or a lookup is one probe, or a search of at most SCAN entries while the list is that short
        assert!(indexed <= 2 * u64::from(n) + 64, "{n} children took {indexed} comparisons for {} operations", 2 * n);
        if let Some(scanned) = scanned {
            // (n sets and n lookups of a scanned list: about n squared comparisons)
            assert!(scanned >= u64::from(n) * u64::from(n) / 2, "{n} children scanned took {scanned} comparisons");
            assert!(scanned > 100 * indexed, "{n} children: scanned {scanned}, indexed {indexed}");
        }
        rows.push((n, indexed));
    }
    // 32 times the children cost about 32 times the work (a quadratic list would cost 1,024 times): well under 2 times that
    let (few, many) = (rows[0].1.max(1), rows[5].1);
    assert!(many < few * 32 * 2, "40,000 children took {:.1} times 1,250's comparisons", many as f64 / few as f64);
}

/// A wide AutomaticSize frame lays out as it did when every carried label was looked up by a scan of the carry list
/// (the pass run both ways gives the same sizes and positions).
#[test]
fn a_wide_automatic_frame_lays_out_the_same_with_the_carry_index() {
    let script = |count: usize| {
        r#"
        return function(Target)
            local Holder = Instance.new("Frame")
            Holder.AutomaticSize = Enum.AutomaticSize.X
            Holder.Size = UDim2.fromOffset(0, 40)
            Holder.Parent = Target
            local Labels = table.create(COUNT)
            for Index = 1, COUNT do
                local Label = Instance.new("TextLabel")
                Label.Text = if Index % 7 == 0 then "Seven wide words here" else "Label"
                Label.TextSize = 14
                Label.TextWrapped = true
                Label.AutomaticSize = Enum.AutomaticSize.Y
                Label.Size = UDim2.new(0.25 + (Index % 4) * 0.125, 0, 0, 10 + Index % 3)
                Label.Position = UDim2.fromOffset(Index % 50, Index % 9)
                Label.Parent = Holder
                Labels[Index] = Label
            end
            print(`holder {Holder.AbsoluteSize.X} {Holder.AbsoluteSize.Y}`)
            local Sum = 0
            for Index, Label in Labels do
                local S, P = Label.AbsoluteSize, Label.AbsolutePosition
                Sum = (Sum * 31 + S.X * 7 + S.Y * 13 + P.X * 3 + P.Y) % 1000003
                if Index % 500 == 1 then
                    print(`{Index} {S.X} {S.Y} {P.X} {P.Y}`)
                end
            end
            print(`digest {Sum}`)
        end
        "#
        .replace("COUNT", &count.to_string())
    };
    let lay_out = |count: usize, scan: bool| {
        super::SCAN_CARRIES.with(|flag| flag.set(scan));
        super::CARRY_CALLS.with(|calls| calls.set((0, 0)));
        let lines = run(&script(count), 1.0, 0.05);
        super::SCAN_CARRIES.with(|flag| flag.set(false));
        let calls = super::CARRY_CALLS.with(|calls| calls.get());
        let printed: Vec<String> = lines.iter().filter(|line| line.starts_with("print: ")).cloned().collect();
        (printed, calls)
    };
    for count in [600usize, 5000] {
        let (indexed, calls) = lay_out(count, false);
        let (scanned, _) = lay_out(count, true);
        assert_eq!(indexed, scanned, "{count} children");
        assert_eq!(indexed.len(), 2 + count.div_ceil(500), "{indexed:#?}");
        // (the measure carried every label and the layout looked every one up: the test is of the carry list)
        assert!(calls.0 >= count as u64 && calls.1 >= count as u64, "{count} children: {calls:?} carry sets and lookups");
    }
}

/// What kinds of children an object has is worked out once per change of its child list: a child added or taken out
/// shows at the next read, also through a Folder (GuiChildren looks through Folders).
#[test]
fn child_kinds_follow_the_child_list() {
    let script = r#"
        return function(Target)
            local function V(Value) return `{Value.X},{Value.Y}` end
            local Box = Instance.new("Frame")
            Box.Size = UDim2.fromOffset(100, 60)
            Box.AutomaticSize = Enum.AutomaticSize.XY
            Box.Parent = Target
            local Inner = Instance.new("Frame")
            Inner.Size = UDim2.fromOffset(120, 20)
            print("empty", V(Box.AbsoluteSize))
            local Folder = Instance.new("Folder")
            Folder.Parent = Box
            print("folder", V(Box.AbsoluteSize))
            Inner.Parent = Folder
            print("in folder", V(Box.AbsoluteSize))
            local Pad = Instance.new("UIPadding")
            Pad.PaddingLeft = UDim.new(0, 7)
            Pad.Parent = Box
            print("padded", V(Box.AbsoluteSize), V(Inner.AbsolutePosition))
            local Scale = Instance.new("UIScale")
            Scale.Scale = 2
            Scale.Parent = Box
            print("scaled", V(Box.AbsoluteSize), V(Inner.AbsoluteSize))
            local Limit = Instance.new("UISizeConstraint")
            Limit.MaxSize = Vector2.new(90, 1000)
            Limit.Parent = Box
            print("limited", V(Box.AbsoluteSize))
            Limit.Parent = nil
            Scale:Destroy()
            Pad.Parent = nil
            print("bare", V(Box.AbsoluteSize), V(Inner.AbsolutePosition))
            Inner.Parent = nil
            print("emptied", V(Box.AbsoluteSize))
            local Ratio = Instance.new("UIAspectRatioConstraint")
            Ratio.AspectRatio = 2
            Box.AutomaticSize = Enum.AutomaticSize.None
            Ratio.Parent = Box
            print("ratio", V(Box.AbsoluteSize))
            Ratio.Parent = nil
            print("plain", V(Box.AbsoluteSize))
        end
    "#;
    let lines = run(script, 1.0, 0.05);
    // (the same with the kinds worked out again at every read: what a walk of the children gives)
    super::FRESH_CHILD_FLAGS.with(|flag| flag.set(true));
    let fresh = run(script, 1.0, 0.05);
    super::FRESH_CHILD_FLAGS.with(|flag| flag.set(false));
    assert_eq!(lines, fresh);
    let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
    assert_eq!(
        printed,
        [
            "empty 100,60",
            "folder 100,60",
            "in folder 120,60",
            "padded 127,60 7,0",
            "scaled 254,120 240,40",
            "limited 240,120",
            "bare 120,60 0,0",
            "emptied 100,60",
            "ratio 100,50",
            "plain 100,60",
        ],
        "{lines:#?}"
    );
}

/// A child given another class in place (`Dom::set_class`: a bundle's placeholder becoming the bundle's root) keeps
/// its parent's child list as it was, so the list's version does not move: the kinds of children kept for the parent
/// are worked out again all the same, and a child that became a UIScale scales it.
#[test]
fn child_kinds_follow_a_child_given_another_class_in_place() {
    fn lines(fresh: bool) -> Vec<String> {
        super::FRESH_CHILD_FLAGS.with(|flag| flag.set(fresh));
        let (lua, engine) = start(1.0);
        let (env, exports) = exports_environment(&lua, &engine);
        let source = r#"
            local Gui = Instance.new("ScreenGui")
            Gui.Name = "Story"
            Gui.Parent = game:GetService("CoreGui")
            local Box = Instance.new("Frame")
            Box.Size = UDim2.fromOffset(100, 60)
            Box.Parent = Gui
            local Swap = Instance.new("UIScale")
            Swap.Name = "SwappedInPlace"
            Swap.Scale = 2
            Swap.Parent = Box
            local Width = 100
            Exports.read = function(Label, Add)
                if Add then
                    -- (the child list changes: the kinds of children are worked out for the classes of this moment)
                    Instance.new("Folder").Parent = Box
                end
                Width += 1
                Box.Size = UDim2.fromOffset(Width, 60)
                print(Label, `{Box.AbsoluteSize.X},{Box.AbsoluteSize.Y}`)
            end
        "#;
        test_script::begin(&lua, &engine, source, env);
        let read = |label: &str, add: bool| {
            let function: LuaFunction = exports.read("read").expect("read");
            checked_call(&lua, &engine, function, LuaMultiValue::from_iter([LuaValue::String(lua.create_string(label).unwrap()), LuaValue::Boolean(add)]), "test script");
        };
        let turn_into = |class: &str| {
            let mut state = engine.state.borrow_mut();
            let game = state.collection.game.expect("the DataModel");
            let swap = state.dom.descendants(game).into_iter().find(|id| state.dom.at(*id).name.to_string() == "SwappedInPlace").expect("the child");
            let class = engine.reflection.class_id(class).unwrap();
            let children = state.dom.at(state.dom.at(swap).parent.unwrap()).child_version;
            state.dom.set_class(&engine.reflection, swap, class);
            assert_eq!(state.dom.at(state.dom.at(swap).parent.unwrap()).child_version, children, "a class given in place leaves the child list's version");
        };
        read("scale", false);
        turn_into("Folder");
        read("folder", true);
        turn_into("UIScale");
        read("scale again", false);
        turn_into("Folder");
        read("folder again", false);
        let lines = engine.state.borrow().output.entries.iter().map(|e| format!("{}: {}", e.kind, e.message)).collect();
        super::FRESH_CHILD_FLAGS.with(|flag| flag.set(false));
        drop(lua);
        lines
    }
    let kept = lines(false);
    // (the same with the kinds worked out again at every read: what a walk of the children gives)
    assert_eq!(kept, lines(true));
    let printed: Vec<&str> = kept.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
    assert_eq!(printed, ["scale 202,120", "folder 102,60", "scale again 206,120", "folder again 104,60"]);
}

/// Cached `Layout::pseudo_flags` matches fresh recomputation (`FRESH_CHILD_FLAGS = true`) across layout and
/// appearance-only pseudo-instances, tag toggles, real-child shadowing add/remove, and StyleLink detach/reattach.
#[test]
fn pseudo_flags_cache_matches_fresh_across_pseudo_add_remove_and_tag_toggle() {
    fn run_sequence(fresh: bool) -> (Vec<String>, Vec<String>) {
        super::FRESH_CHILD_FLAGS.with(|flag| flag.set(fresh));
        let mut options = Options { mode: "play".into(), pixel_scale: 1.0, ..Options::default() };
        options.profile.device.viewport = Some((800.0, 600.0));
        let (lua, engine) = test_script::start(options);
        let (env, exports) = exports_environment(&lua, &engine);
        let source = r#"
            local Players = game:GetService("Players")
            local PlayerGui = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
            local Gui = Instance.new("ScreenGui")
            Gui.Name = "PseudoTest"
            Gui.Parent = PlayerGui
            local Sheet = Instance.new("StyleSheet")
            Sheet.Parent = Gui
            local Link = Instance.new("StyleLink")
            Link.StyleSheet = Sheet
            Link.Parent = Gui
            local function Rule(Selector, Props)
                local R = Instance.new("StyleRule")
                R.Selector = Selector
                R:SetProperties(Props)
                R.Parent = Sheet
                return R
            end
            Rule(".Card", { BackgroundColor3 = Color3.fromRGB(30, 40, 50) })
            Rule(".Card::UIPadding", { PaddingLeft = UDim.new(0, 12), PaddingTop = UDim.new(0, 8) })
            Rule(".Card::UIListLayout", { Padding = UDim.new(0, 6), SortOrder = Enum.SortOrder.LayoutOrder })
            Rule(".Card::UIScale", { Scale = 1.5 })
            Rule(".Card::UISizeConstraint", { MaxSize = Vector2.new(260, 260) })
            Rule(".Card::UICorner", { CornerRadius = UDim.new(0, 10) })
            Rule(".Card::UIStroke", { Thickness = 2, Color = Color3.fromRGB(200, 100, 50) })
            Rule(".Card::UIShadow", { BlurRadius = UDim.new(0, 6) })
            Rule(".Card::UIGradient", { Rotation = 45 })
            Rule(".Hot::UIPadding", { PaddingLeft = UDim.new(0, 24), PaddingTop = UDim.new(0, 4) })
            Rule(".Hot::UICorner", { CornerRadius = UDim.new(0, 4) })
            Rule(".Hot::UIStroke", { Thickness = 5, Color = Color3.fromRGB(10, 220, 80) })

            local Box = Instance.new("Frame")
            Box.Name = "Box"
            Box.Size = UDim2.fromOffset(200, 120)
            Box:AddTag("Card")
            Box.Parent = Gui
            local A = Instance.new("TextLabel")
            A.Name = "A"
            A.LayoutOrder = 1
            A.Size = UDim2.fromOffset(60, 20)
            A.Text = "A"
            A.Parent = Box
            local B = Instance.new("TextLabel")
            B.Name = "B"
            B.LayoutOrder = 2
            B.Size = UDim2.fromOffset(60, 20)
            B.Text = "B"
            B.Parent = Box

            local RealPad, RealCorner
            local function V(P) return `{P.X},{P.Y}` end
            Exports.report = function(Tag)
                print(Tag, V(Box.AbsoluteSize), V(A.AbsolutePosition), V(B.AbsolutePosition))
            end
            Exports.step = function(Which)
                if Which == "shadow" then
                    RealPad = Instance.new("UIPadding")
                    RealPad.PaddingLeft = UDim.new(0, 3)
                    RealPad.PaddingTop = UDim.new(0, 2)
                    RealPad.Parent = Box
                    RealCorner = Instance.new("UICorner")
                    RealCorner.CornerRadius = UDim.new(0, 18)
                    RealCorner.Parent = Box
                elseif Which == "unshadow" then
                    RealPad:Destroy()
                    RealCorner:Destroy()
                elseif Which == "retag" then
                    Box:RemoveTag("Card")
                    Box:AddTag("Hot")
                elseif Which == "unlink" then
                    Link.Parent = nil
                elseif Which == "relink" then
                    Link.Parent = Gui
                end
            end
        "#;
        let call = |f: LuaFunction, args: LuaMultiValue| checked_call(&lua, &engine, f, args, "script");
        call(test_script::compile(&lua, source, env), LuaMultiValue::new());
        let report_fn: LuaFunction = exports.read("report").expect("report");
        let step_fn: LuaFunction = exports.read("step").expect("step");

        let mut t = 0.0;
        let mut scenes = Vec::new();
        let mut snapshot = |label: &str| {
            t += 0.05;
            scheduler::run_until(&lua, &engine, t).expect("frames");
            call(report_fn.clone(), LuaMultiValue::from(vec![LuaValue::String(lua.create_string(label).unwrap())]));
            // (what a host's drawing reads of the box: the kinds of its real and pseudo children, and the records)
            let roots = super::displayed_roots(&engine);
            let state = engine.state.borrow();
            let layout = engine.layout().borrow();
            let layout = layout.as_ref().unwrap();
            let mut scene = String::new();
            for id in roots.into_iter().flat_map(|root| state.dom.descendants(root)) {
                let Some(record) = layout.record(id) else { continue };
                let rect = (record.x, record.y, record.w, record.h, record.scale);
                scene += &format!("{:?} {:?} {rect:?}\n", layout.child_and_pseudo_flags(&state, id), layout.part_flags(&state, id));
            }
            scenes.push(scene);
        };
        snapshot("card");
        for step in ["shadow", "unshadow", "retag", "unlink", "relink"] {
            call(step_fn.clone(), LuaMultiValue::from(vec![LuaValue::String(lua.create_string(step).unwrap())]));
            snapshot(step);
        }
        assert!(engine.layout().borrow().as_ref().unwrap().styled.get(), "styles should be seen");
        let lines = engine.state.borrow().output.entries.iter().map(|e| format!("{}: {}", e.kind, e.message)).collect();
        super::FRESH_CHILD_FLAGS.with(|flag| flag.set(false));
        drop(lua);
        (lines, scenes)
    }

    let (cached_lines, cached_scenes) = run_sequence(false);
    let (fresh_lines, fresh_scenes) = run_sequence(true);
    assert!(cached_scenes.iter().all(|scene| !scene.is_empty()), "the box is displayed: {cached_scenes:#?}");
    assert_eq!(cached_lines, fresh_lines, "cached pseudo_flags must match fresh layout");
    assert_eq!(cached_scenes, fresh_scenes, "cached pseudo_flags must match fresh scene export");
    // Non-vacuous: shadowing, retagging, and unlinking each visibly changed the scene.
    assert_ne!(cached_scenes[0], cached_scenes[1], "real UICorner/UIPadding should shadow pseudos");
    assert_eq!(cached_scenes[0], cached_scenes[2], "destroying shadowing children should restore pseudos");
    assert_ne!(cached_scenes[2], cached_scenes[3], "retagging .Card -> .Hot should update pseudos");
    assert_ne!(cached_scenes[3], cached_scenes[4], "detaching StyleLink should remove pseudos");
    assert_eq!(cached_scenes[3], cached_scenes[5], "reattaching StyleLink should restore pseudos");
}

/// `install::query_layout` caches the set of roots holding a `StyleQuery` across calm frames, skips
/// re-laying out queried trees when an unrelated tree changes, updates when a queried frame resizes or a
/// `StyleQuery` is reparented across `ScreenGui`s, and returns cleanly when all queries are destroyed.
#[test]
fn query_layout_cache_updates_across_calm_dirty_reparent_and_destroy_frames() {
    let mut options = Options { mode: "play".into(), pixel_scale: 1.0, ..Options::default() };
    options.profile.device.viewport = Some((800.0, 600.0));
    let (lua, engine) = test_script::start(options);
    let (env, exports) = exports_environment(&lua, &engine);
    let source = r#"
        local Players = game:GetService("Players")
        local PlayerGui = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
        local Sheet = Instance.new("StyleSheet")
        Sheet.Parent = PlayerGui
        local R1 = Instance.new("StyleRule")
        R1.Selector = ".Card"
        R1:SetProperty("BackgroundTransparency", 0.25)
        R1.Parent = Sheet
        local R2 = Instance.new("StyleRule")
        R2.Selector = ".Card@Compact"
        R2:SetProperty("BackgroundTransparency", 0.75)
        R2.Parent = Sheet

        local Gui1 = Instance.new("ScreenGui")
        Gui1.Name = "Gui1"
        Gui1.Parent = PlayerGui
        local Link1 = Instance.new("StyleLink")
        Link1.StyleSheet = Sheet
        Link1.Parent = Gui1
        local Card1 = Instance.new("Frame")
        Card1.Name = "Card1"
        Card1.Size = UDim2.fromOffset(300, 40)
        Card1:AddTag("Card")
        Card1.Parent = Gui1
        local Query = Instance.new("StyleQuery")
        Query.Name = "Compact"
        Query:SetCondition("MaxSize", Vector2.new(250, 1000))
        Query.Parent = Card1

        local Gui2 = Instance.new("ScreenGui")
        Gui2.Name = "Gui2"
        Gui2.Parent = PlayerGui
        local Link2 = Instance.new("StyleLink")
        Link2.StyleSheet = Sheet
        Link2.Parent = Gui2
        local Card2 = Instance.new("Frame")
        Card2.Name = "Card2"
        Card2.Size = UDim2.fromOffset(180, 40)
        Card2:AddTag("Card")
        Card2.Parent = Gui2

        Exports.state = function()
            return Query.IsActive, Card1:GetStyled("BackgroundTransparency"), Card2:GetStyled("BackgroundTransparency")
        end
        Exports.resize1 = function(W) Card1.Size = UDim2.fromOffset(W, 40) end
        Exports.resize2 = function(W) Card2.Size = UDim2.fromOffset(W, 40) end
        Exports.reparent = function() Query.Parent = Card2 end
        Exports.destroy = function() Query:Destroy() end
    "#;
    let setup = test_script::compile(&lua, source, env);
    let call = |f: LuaFunction, args: LuaMultiValue| -> LuaMultiValue {
        let c = engine_lua::globals::call(&lua, &engine, f, args).expect("call");
        match c.outcome().unwrap() {
            CallOutcome::Finished(values) => values,
            CallOutcome::Failed(message, _) => panic!("script failed: {message}"),
            CallOutcome::Pending => panic!("script yielded unexpectedly"),
        }
    };
    call(setup, LuaMultiValue::new());
    let state_fn: LuaFunction = exports.read("state").expect("state");
    let resize1: LuaFunction = exports.read("resize1").expect("resize1");
    let resize2: LuaFunction = exports.read("resize2").expect("resize2");
    let reparent: LuaFunction = exports.read("reparent").expect("reparent");
    let destroy: LuaFunction = exports.read("destroy").expect("destroy");

    let read_state = || -> (bool, f64, f64) {
        let mut vals = call(state_fn.clone(), LuaMultiValue::new()).into_iter();
        let active = matches!(vals.next(), Some(LuaValue::Boolean(true)));
        let t1 = match vals.next() {
            Some(LuaValue::Number(v)) => v,
            other => panic!("unexpected t1: {other:?}"),
        };
        let t2 = match vals.next() {
            Some(LuaValue::Number(v)) => v,
            other => panic!("unexpected t2: {other:?}"),
        };
        (active, t1, t2)
    };

    // Initial settle: Card1 is 300px (> 250), so Compact is inactive; query cache populated for Gui1.
    let mut t = 0.05;
    scheduler::run_until(&lua, &engine, t).expect("initial");
    assert_eq!(read_state(), (false, 0.25, 0.25));
    let (v_init, roots_init) = {
        let l = engine.layout().borrow();
        let l = l.as_ref().unwrap();
        assert!(l.query_checked.is_some(), "query_checked should be cached after calm pass");
        assert_eq!(l.query_roots.len(), 1, "expected 1 queried root (Gui1)");
        (l.query_roots_version, l.query_roots.clone())
    };

    // Calm frames: 0 layout passes, cached version stays identical.
    let before_calm = super::stats_snapshot(&engine);
    t += 0.1;
    scheduler::run_until(&lua, &engine, t).expect("calm");
    assert_eq!(super::stats_snapshot(&engine).delta_since(&before_calm).passes, 0);
    assert_eq!(engine.layout().borrow().as_ref().unwrap().query_roots_version, v_init);

    // Dirty unrelated Gui2: clock moves, query_roots_version stays identical, Card1 query unaffected.
    call(resize2.clone(), LuaMultiValue::from(vec![LuaValue::Number(190.0)]));
    t += 0.05;
    scheduler::run_until(&lua, &engine, t).expect("unrelated dirty");
    assert_eq!(read_state(), (false, 0.25, 0.25));
    assert_eq!(engine.layout().borrow().as_ref().unwrap().query_roots_version, v_init);

    // Resize Card1 below 250px: query_layout lays out Gui1 before style pass -> Compact activates!
    call(resize1, LuaMultiValue::from(vec![LuaValue::Number(200.0)]));
    t += 0.05;
    scheduler::run_until(&lua, &engine, t).expect("resize1");
    assert_eq!(read_state(), (true, 0.75, 0.25));

    // Reparent StyleQuery to Card2 (Gui2, width 190px): query_roots invalidates and moves to Gui2.
    call(reparent, LuaMultiValue::new());
    t += 0.05;
    scheduler::run_until(&lua, &engine, t).expect("reparent");
    assert_eq!(read_state(), (true, 0.25, 0.75));
    {
        let l = engine.layout().borrow();
        let l = l.as_ref().unwrap();
        assert_ne!(l.query_roots_version, v_init, "reparent must invalidate query_roots_version");
        assert_eq!(l.query_roots.len(), 1);
        assert_ne!(l.query_roots, roots_init, "query_roots must now point to Gui2");
    }

    // Resize Card2 above 250px: Compact deactivates on Gui2.
    call(resize2, LuaMultiValue::from(vec![LuaValue::Number(360.0)]));
    t += 0.05;
    scheduler::run_until(&lua, &engine, t).expect("resize2");
    assert_eq!(read_state(), (false, 0.25, 0.25));

    // Destroy StyleQuery: tracked_count drops to 0 and calm frames run cleanly.
    call(destroy, LuaMultiValue::new());
    t += 0.05;
    scheduler::run_until(&lua, &engine, t).expect("destroy");
    drop(lua);
}

/// A ScreenGui's UIScale scales its content about the ScreenGui's corner, laid out in a screen of its size over the scale,
/// also a ScreenGui nested in another's frame (laid out over the whole screen): a 0.747 client through the sim at 1600 x 1000,
/// device scale 1, UIScale 1.5 (both cases the same): a 200 x 100 frame at (20, 30) reads 300 x 150 at (30, 45), a centred
/// (0.25, 10, 0.25, 10) frame 415.00003 x 265 at (592.5, 367.5), the ScreenGui itself the screen's 1600 x 1000. Sizes match
/// to the float32 bit; the centred frame's x is a float32 step off (592.500061: the client places a scale position against the
/// screen's own 1600 px, this layout against its local 1066.6667 scaled back).
#[test]
fn a_screen_guis_ui_scale_lays_its_content_out_as_a_client_does() {
    let script = r#"
        return function(Target)
            local Container = Target:FindFirstAncestorOfClass("ScreenGui").Parent
            local function Fill(Gui)
                Gui.IgnoreGuiInset = true
                local Scale = Instance.new("UIScale")
                Scale.Scale = 1.5
                Scale.Parent = Gui
                local Box = Instance.new("Frame")
                Box.Name = "Box"
                Box.Size = UDim2.fromOffset(200, 100)
                Box.Position = UDim2.fromOffset(20, 30)
                Box.Parent = Gui
                local Half = Instance.new("Frame")
                Half.Name = "Half"
                Half.AnchorPoint = Vector2.new(0.5, 0.5)
                Half.Position = UDim2.fromScale(0.5, 0.5)
                Half.Size = UDim2.new(0.25, 10, 0.25, 10)
                Half.Parent = Gui
                return Gui
            end
            local Direct = Fill(Instance.new("ScreenGui"))
            Direct.Parent = Container
            local Outer = Instance.new("ScreenGui")
            Outer.IgnoreGuiInset = true
            local Holder = Instance.new("Frame")
            Holder.Position = UDim2.fromOffset(100, 50)
            Holder.Size = UDim2.fromOffset(600, 400)
            Holder.Parent = Outer
            local Nested = Fill(Instance.new("ScreenGui"))
            Nested.Parent = Holder
            Outer.Parent = Container
            task.spawn(function()
                task.wait(0.05)
                for Name, Gui in { direct = Direct, nested = Nested } do
                    local function Rect(O)
                        return string.format("%.9g %.9g %.9g %.9g", O.AbsolutePosition.X, O.AbsolutePosition.Y, O.AbsoluteSize.X, O.AbsoluteSize.Y)
                    end
                    print(string.format("%s gui %s box %s half %s", Name, Rect(Gui), Rect(Gui.Box), Rect(Gui.Half)))
                end
            end)
        end
    "#;
    let lines = run_in(script, 1.0, 0.2, Some((1600.0, 1000.0)));
    let mut printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
    printed.sort();
    let client = [0.0, 0.0, 1600.0, 1000.0, 30.0, 45.0, 300.0, 150.0, 592.5, 367.5, 415.000031, 265.0];
    assert_eq!(printed.len(), 2, "{lines:#?}");
    for (line, name) in printed.iter().zip(["direct", "nested"]) {
        let values: Vec<f64> = line.split(' ').filter_map(|word| word.parse().ok()).collect();
        assert!(line.starts_with(name) && values.len() == client.len(), "{lines:#?}");
        for (now, want) in values.iter().zip(client) {
            assert!((now - want).abs() < 1e-3, "{name}: {now} against the client's {want}: {lines:#?}");
        }
    }
}

/// A client lays a tree held by nothing (never parented) out its own way (a 0.747 client: tools/parity/probes/gui_layout.luau and
/// readonly_properties.luau): sizes as anywhere, the root at (0, 0) whatever its Position, a ScreenGui 800 x 600, and no
/// TextBounds; parented, the same frame takes its Position.
#[test]
fn a_tree_held_by_nothing_is_sized_but_not_placed_and_reports_no_text_bounds() {
    let lines = run(
        r#"
        return function(Target)
            local function V(Value) return `{Value.X},{Value.Y}` end
            local Loose = Instance.new("Frame")
            Loose.Size = UDim2.fromOffset(120, 40)
            Loose.Position = UDim2.fromOffset(10, 10)
            local Child = Instance.new("Frame")
            Child.Size = UDim2.fromScale(0.5, 0.5)
            Child.Parent = Loose
            local Label = Instance.new("TextLabel")
            Label.Text = "Hello"
            Label.TextSize = 18
            local Gui = Instance.new("ScreenGui")
            local Content = Instance.new("Frame")
            Content.Size = UDim2.fromOffset(50, 30)
            Content.Parent = Gui
            print("loose", V(Loose.AbsoluteSize), V(Loose.AbsolutePosition), V(Child.AbsoluteSize), V(Label.TextBounds), V(Gui.AbsoluteSize), V(Content.AbsoluteSize))
            Loose.Parent = Target
            print("parented", V(Loose.AbsoluteSize), V(Child.AbsoluteSize), V(Loose.AbsolutePosition))
        end
        "#,
        1.0,
        0.1,
    );
    assert!(lines.contains(&"print: loose 120,40 0,0 60,20 0,0 800,600 50,30".to_string()), "{lines:#?}");
    assert!(lines.contains(&"print: parented 120,40 60,20 10,10".to_string()), "{lines:#?}");
}

/// Runs `source` as a script's chunk in an engine started with `options`, runs virtual time to `until`, and returns the
/// output lines and the engine, whose state goes with the VM.
fn run_plain(options: Options, source: &str, until: f64) -> (Vec<String>, Rc<Engine>, Lua) {
    let (lua, engine) = test_script::start(options);
    test_script::begin(&lua, &engine, source, test_script::environment(&lua, &engine));
    scheduler::run_until(&lua, &engine, until).expect("frames");
    (test_script::lines(&engine), engine, lua)
}

fn server_options() -> Options {
    Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Options::default() }
}

/// A server lays out what its scripts read, as a client does, on an 800 x 600 screen with no inset, its text measured as a
/// client's; a BillboardGui is 0 x 0 there. Measured in Roblox 0.747, a server of a play session (tools/parity/probes/gui_server.luau),
/// and 0.750, the server of a Studio play test.
#[test]
fn a_server_lays_out_what_its_scripts_read() {
    let (lines, ..) = run_plain(
        server_options(),
        r#"
        local function V(Value) return `{Value.X},{Value.Y}` end
        local Gui = Instance.new("ScreenGui")
        local F = Instance.new("Frame")
        F.Size = UDim2.fromOffset(100, 50)
        F.Position = UDim2.fromOffset(10, 20)
        local L = Instance.new("TextLabel")
        L.Size = UDim2.fromScale(0.5, 0.5)
        L.Text = "Hello"
        L.TextSize = 14
        L.Parent = F
        local S = Instance.new("Frame")
        S.Size = UDim2.fromScale(0.5, 0.25)
        S.Position = UDim2.fromScale(0.5, 0.5)
        S.Parent = Gui
        F.Parent = Gui
        Gui.Parent = game:GetService("StarterGui")
        print("read", V(F.AbsoluteSize), V(F.AbsolutePosition), V(L.AbsoluteSize), V(L.AbsolutePosition), V(S.AbsoluteSize), V(S.AbsolutePosition), V(Gui.AbsoluteSize))
        print("text", V(L.TextBounds), L.TextFits)
        local Part = Instance.new("Part")
        Part.Parent = workspace
        local Billboard = Instance.new("BillboardGui")
        Billboard.Size = UDim2.fromOffset(200, 50)
        local BF = Instance.new("Frame")
        BF.Size = UDim2.fromOffset(30, 30)
        BF.Position = UDim2.new(0.5, 3, 0, 4)
        BF.Parent = Billboard
        Billboard.Parent = Part
        print("billboard", V(Billboard.AbsoluteSize), V(BF.AbsoluteSize), V(BF.AbsolutePosition))
        "#,
        0.1,
    );
    assert!(lines.contains(&"print: read 100,50 10,20 50,25 10,20 400,150 400,300 800,600".to_string()), "{lines:#?}");
    assert!(lines.contains(&"print: text 44,21 true".to_string()), "{lines:#?}");
    assert!(lines.contains(&"print: billboard 0,0 30,30 3,4".to_string()), "{lines:#?}");
}

/// A server run that reads no layout does no layout work: the layout's state and hooks start at the first read. After it, a
/// ScreenGui a read laid out is laid out at every frame while it stays in the DataModel, and one never read is not (its
/// Changed does not fire).
#[test]
fn a_server_lays_out_nothing_until_a_script_reads_it() {
    let (lines, engine, _lua) = run_plain(
        server_options(),
        r#"
        local Gui = Instance.new("ScreenGui")
        local F = Instance.new("Frame")
        F.Size = UDim2.fromOffset(100, 50)
        F.Parent = Gui
        Gui.Parent = game:GetService("StarterGui")
        F.Position = UDim2.fromOffset(5, 5)
        "#,
        0.2,
    );
    assert!(lines.iter().all(|line| !line.starts_with("error")), "{lines:#?}");
    assert!(engine.layout().borrow().is_none(), "a server run that reads no layout starts none");

    let (lines, engine, _lua) = run_plain(
        server_options(),
        r#"
        local function Watch(Gui)
            local F = Instance.new("Frame")
            F.Position = UDim2.fromOffset(30, 40)
            local Count = 0
            F:GetPropertyChangedSignal("AbsolutePosition"):Connect(function() Count += 1 end)
            F.Parent = Gui
            for _ = 1, 3 do task.wait() end
            return Count
        end
        local Read = Instance.new("ScreenGui")
        Read.Parent = game:GetService("StarterGui")
        print("read", Read.AbsoluteSize)
        local Never = Instance.new("ScreenGui")
        Never.Parent = game:GetService("StarterGui")
        print("never read", Watch(Never), "read once", Watch(Read))
        Read.Parent = nil
        task.wait()
        Read.Parent = game:GetService("StarterGui")
        print("out and back", Watch(Read))
        "#,
        0.5,
    );
    assert!(engine.layout().borrow().is_some());
    assert!(lines.contains(&"print: read 800, 600".to_string()), "{lines:#?}");
    assert!(lines.contains(&"print: never read 0 read once 1".to_string()), "{lines:#?}");
    assert!(lines.contains(&"print: out and back 0".to_string()), "{lines:#?}");
}

/// A UIGridLayout's item takes the size its UIAspectRatioConstraint or UISizeConstraint leaves it in the cell and sits centred
/// there. Measured in Roblox 0.747, a playing client and a
/// server (tools/parity/probes/gui_grid_constraints.luau).
#[test]
fn a_grid_item_takes_its_constraints_in_its_cell() {
    let lines = run(
        r#"
        return function(Target)
            local function V(Value) return `{Value.X},{Value.Y}` end
            local Grid = Instance.new("Frame")
            Grid.Size = UDim2.fromOffset(200, 400)
            local Layout = Instance.new("UIGridLayout")
            Layout.CellSize = UDim2.fromOffset(100, 80)
            Layout.CellPadding = UDim2.fromOffset(0, 0)
            Layout.Parent = Grid
            local function Item(Constraint)
                local Object = Instance.new("ImageButton")
                Object.Size = UDim2.fromScale(1, 1)
                Constraint.Parent = Object
                Object.Parent = Grid
                return Object
            end
            local Square = Instance.new("UIAspectRatioConstraint")
            local Wide = Instance.new("UIAspectRatioConstraint")
            Wide.AspectRatio = 2
            local Small = Instance.new("UISizeConstraint")
            Small.MaxSize = Vector2.new(50, 50)
            local Items = { Item(Square), Item(Wide), Item(Small) }
            Grid.Parent = Target
            for _, Object in Items do
                print("item", V(Object.AbsoluteSize), V(Object.AbsolutePosition - Grid.AbsolutePosition))
            end
        end
        "#,
        1.0,
        0.1,
    );
    for line in ["item 80,80 10,0", "item 100,50 100,15", "item 50,50 25,95"] {
        assert!(lines.contains(&format!("print: {line}")), "{line}: {lines:#?}");
    }
}

fn client_options() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

/// gui_starter_signals: the first server read starts frame layout. Disabled roots still answer reads.
#[test]
fn starter_gui_layout_signals_follow_the_frame_and_enabled_state() {
    for (options, player_gui) in [(client_options(), false), (server_options(), false), (client_options(), true)] {
        let server = options.server();
        let source = r#"
            local Gui = Instance.new("ScreenGui")
            local Scroll = Instance.new("ScrollingFrame", Gui)
            Scroll.Size = UDim2.fromOffset(150, 100)
            Scroll.CanvasSize = UDim2.fromOffset(300, 400)
            local Log = {}
            local Keys = {"AbsoluteSize", "AbsoluteCanvasSize", "AbsoluteWindowSize"}
            Scroll.Changed:Connect(function(Key)
                if table.find(Keys, Key) then table.insert(Log, Key) end
            end)
            for _, Key in Keys do
                Scroll:GetPropertyChangedSignal(Key):Connect(function() table.insert(Log, Key .. "+") end)
            end
            Gui.Parent = game:GetService("StarterGui")
            local function Report(Name)
                task.wait()
                task.wait()
                print(Name, #Log == 0 and "-" or table.concat(Log, " "))
                table.clear(Log)
            end
            if game:GetService("RunService"):IsServer() then
                Report("unread")
                local _ = Scroll.AbsoluteSize
            end
            Report("initial")
            Scroll.Size = UDim2.fromOffset(220, 180)
            Scroll.CanvasSize = UDim2.fromOffset(500, 600)
            Report("resize")
            if Gui.Parent:IsA("PlayerGui") then return end
            Gui.Enabled = false
            Scroll.Size = UDim2.fromOffset(250, 200)
            Scroll.CanvasSize = UDim2.fromOffset(550, 650)
            Report("disabled")
            local _ = Scroll.AbsoluteWindowSize
            Report("read")
        "#;
        let source = if player_gui {
            source.replace(r#"game:GetService("StarterGui")"#, r#"game:GetService("Players").LocalPlayer.PlayerGui"#)
        } else {
            source.to_string()
        };
        let (lines, ..) = run_plain(options, &source, 0.5);
        if server {
            assert!(lines.contains(&"print: unread -".to_string()), "{lines:#?}");
        }
        let fired = "AbsoluteSize AbsoluteSize+ AbsoluteCanvasSize AbsoluteCanvasSize+ AbsoluteWindowSize AbsoluteWindowSize+";
        for tag in ["initial", "resize"] {
            assert!(lines.contains(&format!("print: {tag} {fired}")), "{lines:#?}");
        }
        if !player_gui {
            assert!(lines.contains(&"print: disabled -".to_string()), "{lines:#?}");
            assert!(lines.contains(&format!("print: read {fired}")), "{lines:#?}");
        }
    }
}

/// gui_starter_signals: the server's geometry pass leaves readable bounds without a second notification.
#[test]
fn starter_gui_server_reads_pending_bounds_quietly() {
    let (lines, ..) = run_plain(server_options(), r#"
        for _, Enabled in {true, false} do
            local Gui = Instance.new("ScreenGui")
            Gui.Enabled = Enabled
            local Label = Instance.new("TextLabel", Gui)
            Label.Size = UDim2.fromOffset(200, 80)
            Label.Text = "sample"
            local Count = 0
            Label.Changed:Connect(function(Key)
                if Key == "TextBounds" then Count += 1 end
            end)
            Label:GetPropertyChangedSignal("TextBounds"):Connect(function() Count += 1 end)
            Gui.Parent = game:GetService("StarterGui")
            local _ = Label.AbsoluteSize
            task.wait()
            Label.Size = UDim2.fromOffset(5, 5)
            Label.Text = "longer sample"
            task.wait()
            _ = Label.AbsoluteSize
            task.wait()
            local Bounds = Label.TextBounds
            task.wait()
            task.wait()
            print(Enabled, Bounds.X > 0 and Bounds.Y > 0, Count)
            Gui:Destroy()
        end
    "#, 0.5);
    for enabled in [true, false] {
        assert!(lines.contains(&format!("print: {enabled} true 0")), "{lines:#?}");
    }
}

/// gui_starter_watch: a listener on an already mounted object starts server updates without a read.
#[test]
fn starter_gui_server_observes_a_mounted_scroller_without_a_read() {
    let (lines, ..) = run_plain(server_options(), r#"
        local Gui = Instance.new("ScreenGui", game:GetService("StarterGui"))
        local Scroll = Instance.new("ScrollingFrame", Gui)
        local Log = {}
        Scroll.Changed:Connect(function(Key)
            if string.sub(Key, 1, 8) == "Absolute" then table.insert(Log, Key) end
        end)
        for _, Size in {123, 190} do
            Scroll.Size = UDim2.fromOffset(Size, Size)
            Scroll.CanvasSize = UDim2.fromOffset(Size * 3, Size * 3)
            task.wait()
            task.wait()
            print(Size, table.concat(Log, " "))
            table.clear(Log)
        end
    "#, 0.3);
    for size in [123, 190] {
        assert!(lines.contains(&format!("print: {size} AbsoluteSize AbsoluteCanvasSize AbsoluteWindowSize")), "{lines:#?}");
    }
}

#[test]
fn starter_gui_without_listeners_does_no_extra_layout_work() {
    let (_, empty, _lua) = run_plain(client_options(), "task.wait()", 0.2);
    let (lines, engine, _lua2) = run_plain(client_options(), r#"
        local Gui = Instance.new("ScreenGui", game:GetService("StarterGui"))
        for i = 1, 200 do
            local Frame = Instance.new("Frame", Gui)
            Frame.Size = UDim2.fromOffset(i, i)
        end
        task.wait()
        print("mounted")
    "#, 0.2);
    assert!(lines.contains(&"print: mounted".to_string()), "{lines:#?}");
    assert!(engine.state.borrow().layout_signals.as_ref().unwrap().objects.is_empty());
    assert_eq!(super::stats_snapshot(&engine).passes, super::stats_snapshot(&empty).passes);
    assert_eq!(engine.layout().borrow().as_ref().unwrap().counts(), empty.layout().borrow().as_ref().unwrap().counts());
}

/// A GuiObject in the DataModel with no LayerCollector above it sits at (0, 0) whatever its Position and AnchorPoint, as one
/// held by nothing does, on a client and a server; its descendants are laid out from it. Measured in Roblox 0.747
/// (tools/parity/probes/gui_roots.luau).
#[test]
fn a_gui_object_with_no_layer_collector_above_it_sits_at_the_origin() {
    let source = r#"
        local function V(Value) return `{Value.X},{Value.Y}` end
        local Folder = Instance.new("Folder")
        Folder.Parent = workspace
        local F = Instance.new("Frame")
        F.Size = UDim2.fromOffset(5, 1)
        F.Position = UDim2.fromOffset(1, 2)
        F.Parent = Folder
        local A = Instance.new("Frame")
        A.Size = UDim2.fromOffset(10, 10)
        A.Position = UDim2.fromOffset(1, 2)
        A.AnchorPoint = Vector2.new(0.5, 0.5)
        A.Parent = game:GetService("ReplicatedStorage")
        local Child = Instance.new("Frame")
        Child.Position = UDim2.fromOffset(3, 4)
        Child.Parent = A
        task.wait()
        print("roots", V(F.AbsoluteSize), V(F.AbsolutePosition), V(A.AbsolutePosition), V(Child.AbsolutePosition))
    "#;
    for options in [client_options(), server_options()] {
        let (lines, ..) = run_plain(options, source, 0.1);
        assert!(lines.contains(&"print: roots 5,1 0,0 0,0 3,4".to_string()), "{lines:#?}");
    }
}

/// A GuiObject taken out of a GUI keeps where its last placement there put it, in its parent's terms, and grows from that
/// point by the anchor it was placed by; a later Position or AnchorPoint moves nothing; one never laid out in a GUI sits at
/// (0, 0). Measured in Roblox 0.747, a playing client and a server (tools/parity/probes/gui_detached.luau).
#[test]
fn a_gui_object_taken_out_of_a_gui_keeps_its_last_placement() {
    let source = r#"
        local function V(Value) return `{Value.X},{Value.Y}` end
        local Gui = Instance.new("ScreenGui")
        Gui.Parent = game:GetService("StarterGui")
        local Holder = Instance.new("Frame")
        Holder.Size = UDim2.fromOffset(300, 200)
        Holder.Position = UDim2.fromOffset(100, 50)
        local Padding = Instance.new("UIPadding")
        Padding.PaddingLeft = UDim.new(0, 10)
        Padding.Parent = Holder
        Holder.Parent = Gui
        local Folder = Instance.new("Folder")
        Folder.Parent = Holder
        local Label = Instance.new("TextLabel")
        Label.Size = UDim2.fromOffset(10, 10)
        Label.Position = UDim2.fromOffset(20, 20)
        Label.AnchorPoint = Vector2.new(0.5, 0.5)
        Label.Parent = Folder
        local Child = Instance.new("Frame")
        Child.Position = UDim2.fromOffset(3, 4)
        Child.Parent = Label
        print("laid out", V(Label.AbsolutePosition), V(Child.AbsolutePosition))
        Label.Parent = nil
        print("detached", V(Label.AbsolutePosition), V(Child.AbsolutePosition))
        Label.Position = UDim2.fromOffset(70, 80)
        Label.AnchorPoint = Vector2.new(1, 1)
        task.wait()
        print("moved", V(Label.AbsolutePosition))
        Label.Size = UDim2.fromOffset(30, 30)
        print("resized", V(Label.AbsolutePosition))
        local Other = Instance.new("Frame")
        Other.Position = UDim2.fromOffset(1, 2)
        Other.Parent = Holder
        print("in the gui", V(Other.AbsolutePosition))
        Other:Destroy()
        print("destroyed", V(Other.AbsolutePosition))
        local Loose = Instance.new("Frame")
        Loose.Position = UDim2.fromOffset(1, 2)
        print("never laid out", V(Loose.AbsolutePosition))
    "#;
    for options in [client_options(), server_options()] {
        let (lines, ..) = run_plain(options, source, 0.1);
        for line in ["laid out 125,65 128,69", "detached 15,15 18,19", "moved 15,15", "resized 5,5", "in the gui 111,52", "destroyed 1,2", "never laid out 0,0"] {
            assert!(lines.contains(&format!("print: {line}")), "{line}: {lines:#?}");
        }
    }
}

#[test]
fn a_change_moves_the_subtree_stamp_of_its_screen_gui_only() {
    let (lua, engine) = start(1.0);
    let env = test_script::environment(&lua, &engine);
    lua.load_in("=Test", r#"
        local CoreGui = game:GetService("CoreGui")
        local A = Instance.new("ScreenGui")
        A.Name = "StampA"
        local Inner = Instance.new("Frame")
        Inner.Name = "StampInner"
        Inner.Parent = A
        A.Parent = CoreGui
        local B = Instance.new("ScreenGui")
        B.Name = "StampB"
        Instance.new("Frame").Parent = B
        B.Parent = CoreGui
        "#, &env).and_then(|f| f.call_void(&[]))
    .expect("guis");
    let game = engine.world().game;
    let find = |name: &[u8]| crate::lua::instance::find_first_child(&engine, game, Some(name), true).expect("named");
    let (a, b) = (find(b"StampA"), find(b"StampB"));
    let stamps = || {
        let layout = engine.layout().borrow();
        let layout = layout.as_ref().expect("layout");
        (layout.subtree_stamp(a), layout.subtree_stamp(b))
    };
    let (a0, b0) = stamps();
    lua.load_in("=Test", r#"game:GetService("CoreGui").StampA.StampInner.Size = UDim2.fromOffset(10, 20)"#, &env).and_then(|f| f.call_void(&[])).expect("write");
    let (a1, b1) = stamps();
    assert!(a1 > a0, "a descendant's write stamps its ScreenGui: {a0} -> {a1}");
    assert_eq!(b1, b0, "another ScreenGui's stamp stays");
}

/// A frame given another Size where it stands stores its new box alone: its AbsolutePosition isn't written again, which would
/// count as a change to whoever compares what an instance stores (`Instance::props_written`).
#[test]
fn a_resized_frame_that_stays_stores_no_place() {
    let (lua, engine) = start(1.0);
    let env = test_script::environment(&lua, &engine);
    let exec = |source: &str| lua.load_in("=Test", source, &env).and_then(|f| f.call_void(&[])).expect("script");
    exec(
        r#"
        local Gui = Instance.new("ScreenGui")
        local Box = Instance.new("Frame")
        Box.Name = "Resized"
        Box.Size = UDim2.fromOffset(200, 100)
        Box.Parent = Gui
        Gui.Parent = game:GetService("CoreGui")
        assert(Box.AbsoluteSize == Vector2.new(200, 100) and Box.AbsolutePosition == Vector2.zero)
        "#,
    );
    let id = crate::lua::instance::find_first_child(&engine, engine.world().game, Some(b"Resized"), true).expect("named");
    let place = engine.reflection.name_id("AbsolutePosition").expect("a name");
    let stored = || {
        let state = engine.state.borrow();
        let instance = state.dom.at(id);
        (instance.stored(place).is_some(), instance.props_written())
    };
    let (held, writes) = stored();
    exec(
        r#"
        local Box = game:GetService("CoreGui"):FindFirstChild("Resized", true)
        Box.Size = UDim2.fromOffset(201, 100)
        assert(Box.AbsoluteSize == Vector2.new(201, 100) and Box.AbsolutePosition == Vector2.zero)
        "#,
    );
    let (still, after) = stored();
    assert_eq!(still, held, "the place it has is not stored again");
    assert_eq!(after.wrapping_sub(writes), 2, "Size and AbsoluteSize");
}

/// Runs `source` (statements, which may wait) to its end
fn documented(source: &str) {
    let lines = run(&format!("return function(Target)\ntask.spawn(function()\n{source}\nprint('done')\nend)\nend"), 1.0, 3.0);
    assert!(lines.iter().any(|line| line == "print: done"), "{lines:#?}");
}

const PAGES: &str = r#"
local Box = Instance.new("Frame")
Box.Size = UDim2.fromOffset(200, 100)
Box.Parent = Target
local Layout = Instance.new("UIPageLayout")
Layout.SortOrder = Enum.SortOrder.LayoutOrder
Layout.EasingStyle = Enum.EasingStyle.Linear
Layout.TweenTime = 0.5
Layout.Parent = Box
local Pages = {}
for I = 1, 4 do
    Pages[I] = Instance.new("Frame")
    Pages[I].LayoutOrder = I
    Pages[I].Size = UDim2.fromScale(1, 1)
    Pages[I].Parent = Box
end
local Log = {}
for _, Name in { "PageEnter", "PageLeave", "Stopped" } do
    Layout[Name]:Connect(function(Page)
        table.insert(Log, Name .. table.find(Pages, Page))
    end)
end
task.wait(0.1)
"#;

/// UIPageLayout, as documented (classes/UIPageLayout): "Sets UIPageLayout.CurrentPage to the target and animates the transition";
/// "PageEnter: Fires when a sibling page's bounding rect begins intersecting the parent's clip region", PageLeave when it stops;
/// "Stopped: Fires when a page-navigation animation reaches its target"
#[test]
fn a_page_layout_moves_to_its_page_and_tells_of_it() {
    documented(&format!(
        r#"{PAGES}
        Layout:Next()
        assert(Layout.CurrentPage == Pages[2])
        task.wait(0.25)
        local X = Pages[2].AbsolutePosition.X
        assert(X > 50 and X < 150, "halfway: " .. X)
        assert(table.concat(Log, " ") == "PageEnter2", table.concat(Log, " "))
        task.wait(0.5)
        assert(Pages[2].AbsolutePosition.X == 0)
        assert(table.concat(Log, " ") == "PageEnter2 PageLeave1 Stopped2", table.concat(Log, " "))"#
    ));
}

/// "Animated transitions take the shortest rotational path around the wrap boundary" (UIPageLayout.Circular); "When set to false,
/// page transitions are instantaneous", and Stopped "does not fire" for those (UIPageLayout.Animated, Stopped)
#[test]
fn a_circular_page_layout_goes_round_its_ends() {
    documented(&format!(
        r#"{PAGES}
        Layout.Circular = true
        Layout:Previous()
        assert(Layout.CurrentPage == Pages[4])
        task.wait(0.25)
        local X = Pages[4].AbsolutePosition.X
        assert(X < -50 and X > -150, "from the left: " .. X)
        task.wait(0.5)
        Layout.Animated = false
        table.clear(Log)
        Layout:Next()
        assert(Layout.CurrentPage == Pages[1] and Pages[1].AbsolutePosition.X == 0)
        task.wait(0.1)
        assert(table.concat(Log, " ") == "PageEnter1 PageLeave4", table.concat(Log, " "))"#
    ));
}

/// "passing nil or an instance that is not part of the layout throws an error" (JumpTo); "Out-of-bounds indices are wrapped modulo
/// the page count" (JumpToIndex); "The value is clamped to a minimum of 0.01" (TweenTime)
#[test]
fn a_page_layout_jumps_to_its_own_pages() {
    documented(&format!(
        r#"{PAGES}
        Layout.Animated = false
        assert(not pcall(Layout.JumpTo, Layout, nil) and not pcall(Layout.JumpTo, Layout, Target))
        Layout:JumpTo(Pages[3])
        assert(Layout.CurrentPage == Pages[3])
        Layout:JumpToIndex(5)
        assert(Layout.CurrentPage == Pages[2])
        Layout:JumpToIndex(-1)
        assert(Layout.CurrentPage == Pages[4])
        Layout.TweenTime = 0
        assert(math.abs(Layout.TweenTime - 0.01) < 1e-6)"#
    ));
}

/// ScrollBarInset.Always: "The canvas will always be inset for the respective scroll bar, regardless of whether that scroll bar is
/// showing". ScrollingEnabled false leaves the layout as it is: "no scroll bars will be rendered" is about drawing, and the bars keep
/// their room (Studio 0.751, recording ui-layout/scrolling-disabled/2026-12-18-010304-c7fc35)
#[test]
fn a_scrolling_frame_insets_its_canvas_as_documented() {
    documented(
        r#"
        local Scroll = Instance.new("ScrollingFrame")
        Scroll.Size = UDim2.fromOffset(200, 100)
        Scroll.CanvasSize = UDim2.new()
        Scroll.ScrollBarThickness = 10
        Scroll.BorderSizePixel = 0
        Scroll.VerticalScrollBarInset = Enum.ScrollBarInset.Always
        Scroll.Parent = Target
        local Child = Instance.new("Frame")
        Child.Size = UDim2.new(1, 0, 0, 10)
        Child.Parent = Scroll
        assert(Child.AbsoluteSize.X == 190 and Scroll.AbsoluteWindowSize.X == 200, tostring(Child.AbsoluteSize))
        Scroll.VerticalScrollBarInset = Enum.ScrollBarInset.ScrollBar
        assert(Child.AbsoluteSize.X == 200)
        Scroll.CanvasSize = UDim2.fromOffset(0, 300)
        assert(Child.AbsoluteSize.X == 190 and Scroll.AbsoluteWindowSize.X == 190)
        Scroll.ScrollingEnabled = false
        assert(Child.AbsoluteSize.X == 190 and Scroll.AbsoluteWindowSize.X == 190, tostring(Child.AbsoluteSize))"#,
    );
}

/// ui/grid-table-layouts: "if the UISizeConstraint.MaxSize property restricts a cell's size from filling the allotted space of a row
/// or column that is wider than the cell, the object aligns to the top-left of the cell"
#[test]
fn a_table_cell_keeps_its_largest_size() {
    documented(
        r#"
        local Box = Instance.new("Frame")
        Box.Size = UDim2.fromOffset(400, 200)
        Box.Parent = Target
        local Layout = Instance.new("UITableLayout")
        Layout.FillEmptySpaceColumns, Layout.FillEmptySpaceRows = true, true
        Layout.Parent = Box
        local Cells = {}
        for _ = 1, 2 do
            local Row = Instance.new("Frame")
            Row.Parent = Box
            for _ = 1, 2 do
                local Cell = Instance.new("Frame")
                Cell.Size = UDim2.fromOffset(50, 20)
                Cell.Parent = Row
                table.insert(Cells, Cell)
            end
        end
        local Limit = Instance.new("UISizeConstraint")
        Limit.MaxSize = Vector2.new(30, 10)
        Limit.Parent = Cells[4]
        assert(Cells[4].AbsoluteSize == Vector2.new(30, 10), tostring(Cells[4].AbsoluteSize))
        assert(Cells[4].AbsolutePosition == Vector2.new(Cells[2].AbsolutePosition.X, Cells[3].AbsolutePosition.Y))"#,
    );
}

/// GuiService:GetInspectMenuEnabled: "The feature is enabled by default and can be disabled using the
/// GuiService:SetInspectMenuEnabled() method"; the gameplay-paused notification and the emotes menu keep what their Set was given
#[test]
fn the_switches_of_robloxs_menus_are_kept() {
    documented(
        r#"
        local GuiService = game:GetService("GuiService")
        for Get, Case in {
            GetInspectMenuEnabled = { "SetInspectMenuEnabled", true },
            GetGameplayPausedNotificationEnabled = { "SetGameplayPausedNotificationEnabled", true },
            GetEmotesMenuOpen = { "SetEmotesMenuOpen", false },
        } do
            assert(GuiService[Get](GuiService) == Case[2], Get)
            GuiService[Case[1]](GuiService, not Case[2])
            assert(GuiService[Get](GuiService) == not Case[2], Case[1])
        end"#,
    );
}

/// ItemLineAlignment.Automatic: "If HorizontalFlex or VerticalFlex is enabled for the UIListLayout cross-direction, Stretch will
/// be used for that direction". Fill alone does that, and the items of a list that uses another keep their size (Studio
/// 0.751.0.7511587, recording automation/client/rui_layout_flexed/2026-12-28-100120-634e5a, *Between*)
#[test]
fn automatic_line_alignment_stretches_with_fill_across() {
    recorded(
        r#"
        for _, Flex in { Enum.UIFlexAlignment.SpaceBetween, Enum.UIFlexAlignment.SpaceAround, Enum.UIFlexAlignment.SpaceEvenly, Enum.UIFlexAlignment.Fill } do
            local Box = Instance.new("Frame")
            Box.Size = UDim2.fromOffset(300, 200)
            Box.Parent = Target
            local Layout = Instance.new("UIListLayout")
            Layout.FillDirection = Enum.FillDirection.Horizontal
            Layout.SortOrder = Enum.SortOrder.LayoutOrder
            Layout.VerticalFlex = Flex
            Layout.Parent = Box
            local Short = Instance.new("Frame")
            Short.Size = UDim2.fromOffset(50, 20)
            Short.LayoutOrder = 1
            Short.Parent = Box
            local Tall = Instance.new("Frame")
            Tall.Size = UDim2.fromOffset(50, 40)
            Tall.LayoutOrder = 2
            Tall.Parent = Box
            assert(Short.AbsoluteSize.Y == (if Flex == Enum.UIFlexAlignment.Fill then 200 else 20), `{Flex}: {Short.AbsoluteSize}`)
            Layout.VerticalFlex = Enum.UIFlexAlignment.None
            assert(Short.AbsoluteSize.Y == 20, `None after {Flex}: {Short.AbsoluteSize}`)
            Box:Destroy()
        end"#,
    );
}

/// GuiService's two calls that open the avatar inspect menu, which r-engine has none of: they return nothing, and refuse what a client
/// refuses (services/mod.rs)
#[test]
fn the_inspect_calls_check_what_they_are_given() {
    documented(
        r##"
        local GuiService = game:GetService("GuiService") :: any
        local function Error(Name, ...)
            local Ok, Why = pcall(GuiService[Name], GuiService, ...)
            return if Ok then "none" else Why
        end
        local function Is(Wanted, ...)
            local Got = Error(...)
            assert(Got == Wanted, `{Got}, not {Wanted}`)
        end
        local User, Description = "InspectPlayerFromUserId", "InspectPlayerFromHumanoidDescription"
        assert(select("#", GuiService:InspectPlayerFromUserId(1)) == 0)
        assert(select("#", GuiService:InspectPlayerFromHumanoidDescription(Instance.new("HumanoidDescription"), "Probe")) == 0)
        for _, Id in { 1, 1.5, 10000000000 } do
            Is("none", User, Id)
        end
        for _, Id in { -1, 0, 2 ^ 53 } do
            Is("GuiService:InspectPlayerFromUserId - Got invalid userId.", User, Id)
        end
        Is("Unable to cast string to User", User, "x")
        Is("Argument 1 missing or nil", User, nil)
        Is("GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.", Description, Instance.new("Part"), "Probe")
        Is("GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.", Description, nil, "Probe")
        Is("Argument 2 missing or nil", Description, Instance.new("HumanoidDescription"), nil)"##,
    );
}

/// GuiService:SendNotification "returns a unique identifier string for the notification"; DismissNotification: "If the
/// notification was created with an OnDismiss callback, that callback is invoked. Returns true when a matching notification is
/// found and dismissed, or false when no active notification has the given notificationId"
#[test]
fn notifications_are_dismissed_by_their_identifier() {
    documented(
        r#"
        local GuiService = game:GetService("GuiService")
        assert(GuiService:DismissNotification("none") == false)
        local Dismissed = 0
        local Id = GuiService:SendNotification({ Title = "a", Text = "b", OnDismiss = function() Dismissed += 1 end })
        assert(type(Id) == "string" and Id ~= "", tostring(Id))
        local Other = GuiService:SendNotification({ Title = "c", Text = "d" })
        assert(type(Other) == "string" and Other ~= "" and Other ~= Id, tostring(Other))
        assert(GuiService:DismissNotification(Id) == true)
        assert(Dismissed == 1, Dismissed)
        assert(GuiService:DismissNotification(Id) == false)
        assert(Dismissed == 1, Dismissed)
        assert(GuiService:DismissNotification(Other) == true)"#,
    );
}

/// TextFits on text that neither wraps nor scales counts the width alone: a 40 px line in a box 30 high fits, a line wider
/// than its box does not, and wrapped text still needs the height (Studio 0.751, recordings
/// ui-text/size-sweep/2026-12-16-115244-62e0e2 and ui-text/fonts-sizes/2026-12-16-115242-084721: SourceSansMg.S40 is 40 x 40 in
/// a 180 x 30 label and fits)
#[test]
fn text_fits_counts_the_height_only_for_wrapped_text() {
    documented(
        r#"
        local function Label(Text, Wrapped)
            local L = Instance.new("TextLabel")
            L.Font = Enum.Font.SourceSans
            L.TextSize = 40
            L.Text = Text
            L.TextWrapped = Wrapped
            L.Size = UDim2.fromOffset(180, 30)
            L.Parent = Target
            return L
        end
        local Short = Label("Mg", false)
        assert(Short.TextBounds.Y > 30 and Short.TextFits == true, `short {Short.TextBounds} {Short.TextFits}`)
        local Long = Label(string.rep("Mg", 12), false)
        assert(Long.TextBounds.X > 180 and Long.TextFits == false, `long {Long.TextBounds} {Long.TextFits}`)
        local Wrapped = Label("Mg", true)
        assert(Wrapped.TextFits == false, `wrapped {Wrapped.TextBounds} {Wrapped.TextFits}`)"#,
    );
}

/// A new Size alone lays a label's text out in nothing: TextBounds stay, and TextFits compares both their sides with the new box;
/// the text's own inputs lay it out again. Rich text counts the height wherever it isn't empty (Studio 0.751, recording
/// ui-text/text-resize-unwrapped: 32 px SourceSans in a 200 x 100 label resized to 100 x 30). A TextBox does the same (Studio 0.751,
/// parity/rui_box_fits: "one two three" at 20 px, 96 x 20, in a box resized to 136 x 12, which fits when it is made at that size)
#[test]
fn text_fits_after_a_resize_compares_both_sides_of_the_bounds() {
    documented(
        r#"
        local function Label(Text, Rich, W, H)
            local L = Instance.new("TextLabel")
            L.Font = Enum.Font.SourceSans
            L.TextSize = 32
            L.RichText = Rich
            L.Text = Text
            L.Size = UDim2.fromOffset(W, H)
            L.Parent = Target
            return L
        end
        local L = Label("one\ntwo", false, 200, 100)
        local Bounds = L.TextBounds
        assert(Bounds.Y > 30 and L.TextFits == true, `before {Bounds} {L.TextFits}`)
        L.Size = UDim2.fromOffset(100, 30)
        task.wait()
        assert(L.TextBounds == Bounds and L.TextFits == false, `resized {L.TextBounds} {L.TextFits}`)
        L.TextColor3 = Color3.new(1, 0, 0)
        L.Position = UDim2.fromOffset(10, 10)
        L.Text = L.Text
        task.wait()
        assert(L.TextFits == false, `moved {L.TextFits}`)
        L.TextXAlignment = Enum.TextXAlignment.Right
        task.wait()
        assert(L.TextFits == true, `aligned {L.TextFits}`)
        L.Size = UDim2.fromOffset(100, 20)
        task.wait()
        assert(L.TextFits == false, `resized again {L.TextFits}`)
        L.TextYAlignment = Enum.TextYAlignment.Top
        task.wait()
        assert(L.TextFits == true, `aligned again {L.TextFits}`)
        assert(Label("x", false, 100, 30).TextFits == true, "plain")
        assert(Label("x", true, 100, 30).TextFits == false, "rich")
        assert(Label("", true, 100, 30).TextFits == true, "empty")
        local function Box(W, H)
            local B = Instance.new("TextBox")
            B.Font = Enum.Font.SourceSans
            B.TextSize = 20
            B.Text = "one two three"
            B.Size = UDim2.fromOffset(W, H)
            B.Parent = Target
            return B
        end
        local B = Box(400, 100)
        Bounds = B.TextBounds
        for _, Off in { { 40, -8 }, { -4, 0 } } do
            B.Size = UDim2.fromOffset(Bounds.X + Off[1], Bounds.Y + Off[2])
            task.wait()
            assert(B.TextBounds == Bounds and B.TextFits == false, `box resized {B.TextBounds} {B.TextFits}`)
        end
        assert(Box(Bounds.X + 40, Bounds.Y - 8).TextFits == true, "box anew")"#,
    );
}

/// The focus shows a RichText TextBox's tags and hides them again, each a new layout: plain text while focused, whose height TextFits
/// leaves out. The text of a box without RichText stays as laid out, but its height counts from the first focus on (Studio 0.751,
/// automation/client/rui_focus_fits: 20 px SourceSans in boxes 100 and 12 high).
#[test]
fn the_focus_lays_out_a_rich_text_box_again() {
    documented(
        r#"
        local function Box(Rich, Text, W, H)
            local B = Instance.new("TextBox")
            B.Font = Enum.Font.SourceSans
            B.TextSize = 20
            B.RichText = Rich
            B.ClearTextOnFocus = false
            B.Text = Text
            B.Size = UDim2.fromOffset(W, H)
            B.Parent = Target
            return B
        end
        local Tags = Box(false, "<b>Hi</b> you", 400, 100).TextBounds
        for _, H in { 100, 12 } do
            local B = Box(true, "<b>Hi</b> you", 400, H)
            local Parsed = B.TextBounds
            assert(Parsed.X < Tags.X and B.TextFits == (H == 100), `made {H}: {Parsed} {B.TextFits}`)
            B:CaptureFocus()
            assert(B.TextBounds == Tags and B.TextFits == true, `focused {H}: {B.TextBounds} {B.TextFits}`)
            task.wait()
            assert(B.TextBounds == Tags and B.TextFits == true, `focused, a frame later {H}: {B.TextBounds} {B.TextFits}`)
            B:ReleaseFocus()
            assert(B.TextBounds == Parsed and B.TextFits == (H == 100), `released {H}: {B.TextBounds} {B.TextFits}`)
            local P = Box(false, "one two three", 400, H)
            local Bounds = P.TextBounds
            assert(P.TextFits == true, `plain {H}`)
            P:CaptureFocus()
            assert(P.TextBounds == Bounds and P.TextFits == (H == 100), `plain focused {H}: {P.TextBounds} {P.TextFits}`)
            P:ReleaseFocus()
            assert(P.TextBounds == Bounds and P.TextFits == (H == 100), `plain released {H}: {P.TextBounds} {P.TextFits}`)
        end"#,
    );
}

/// TextFits on unwrapped text of more lines than one needs the box's height where the label sizes itself: "Two\nlines" in 18 px
/// SourceSans is 36 high and does not fit a 120 x 20 label automatic on X, where one line does (Studio 0.751, recording
/// ui-layout/automatic-size/2026-12-16-115239-60530f: Text3X, TextBounds 30, 36, TextFits false; Text1X "Short" fits)
#[test]
fn text_fits_counts_the_height_of_an_automatic_labels_unwrapped_text() {
    documented(
        r#"
        local function Label(Text)
            local L = Instance.new("TextLabel")
            L.Font = Enum.Font.SourceSans
            L.TextSize = 18
            L.Text = Text
            L.Size = UDim2.fromOffset(120, 20)
            L.AutomaticSize = Enum.AutomaticSize.X
            L.Parent = Target
            return L
        end
        local Two = Label("Two\nlines")
        assert(Two.TextBounds.Y > 20 and Two.TextFits == false, `two {Two.TextBounds} {Two.TextFits}`)
        local One = Label("Short")
        assert(One.TextFits == true, `one {One.TextBounds} {One.TextFits}`)
        local Tall = Instance.new("TextLabel")
        Tall.Font = Enum.Font.SourceSans
        Tall.TextSize = 18
        Tall.Text = "Two\nlines"
        Tall.Size = UDim2.fromOffset(120, 40)
        Tall.Parent = Target
        assert(Tall.TextFits == true, `tall {Tall.TextBounds} {Tall.TextFits}`)"#,
    );
}

/// The TextBounds of wrapped text count only the lines its box holds, at least one, while TextFits and an automatic size
/// still take every line: 16 px SourceSans wrapped one word to a line in a 40 x 120 label reads 112 high (seven lines of
/// 16), and 18 px Legacy in a 120 x 24 label one 27 px line (Studio 0.751: recording
/// ui-text/wrap-align/2026-12-16-172530-45acc1, WrapSourceSansW40.TextBounds 40 x 112 with TextFits false; and
/// tools/parity/probes/gui_server.luau's "label wrapped 120 24 @ 0 0 117 27 false")
#[test]
fn wrapped_text_bounds_count_the_lines_the_box_holds() {
    documented(
        r#"
        local function Label(Font, Size, Text, W, H)
            local L = Instance.new("TextLabel")
            L.Font = Font
            L.TextSize = Size
            L.TextWrapped = true
            L.Text = Text
            L.Size = UDim2.fromOffset(W, H)
            L.Parent = Target
            return L
        end
        local Fox = "The quick brown fox jumps over the lazy dog, then naps for 12 minutes."
        local Cut = Label(Enum.Font.SourceSans, 16, Fox, 40, 120)
        assert(Cut.TextBounds.Y == 112 and Cut.TextFits == false, `cut {Cut.TextBounds} {Cut.TextFits}`)
        local Whole = Label(Enum.Font.SourceSans, 16, Fox, 40, 400)
        assert(Whole.TextBounds.Y > 120 and Whole.TextFits == true, `whole {Whole.TextBounds} {Whole.TextFits}`)
        local One = Label(Enum.Font.Legacy, 18, "A sentence too long for its label at this size", 120, 24)
        assert(One.TextBounds.Y == 27 and One.TextFits == false, `one {One.TextBounds} {One.TextFits}`)
        local Grown = Label(Enum.Font.SourceSans, 16, Fox, 40, 0)
        Grown.AutomaticSize = Enum.AutomaticSize.Y
        assert(Grown.AbsoluteSize.Y == Whole.TextBounds.Y and Grown.TextBounds.Y == Whole.TextBounds.Y,
            `grown {Grown.AbsoluteSize} {Grown.TextBounds}`)"#,
    );
}

/// A flex list's space between items is a float32 value: SpaceBetween over a 330 px line holding 40, 55 and 70 px items 5 px
/// apart places them f32(125 / 3) apart (Studio 0.751, recording ui-layout/flex/2026-12-16-115239-42c11f: Wrap330's C7 at
/// 441.666687 and C8 at 538.333374)
#[test]
fn flex_space_between_steps_in_float32() {
    documented(
        r#"
        local Holder = Instance.new("Frame")
        Holder.Position = UDim2.fromOffset(360 - Target.AbsolutePosition.X, 300 - Target.AbsolutePosition.Y)
        Holder.Size = UDim2.fromOffset(330, 300)
        Holder.Parent = Target
        local List = Instance.new("UIListLayout")
        List.FillDirection = Enum.FillDirection.Horizontal
        List.SortOrder = Enum.SortOrder.LayoutOrder
        List.Wraps = true
        List.Padding = UDim.new(0, 5)
        List.HorizontalFlex = Enum.UIFlexAlignment.SpaceBetween
        List.Parent = Holder
        local Items = {}
        for K = 1, 9 do
            local F = Instance.new("Frame")
            F.LayoutOrder = K
            F.Size = UDim2.fromOffset(40 + (K % 3) * 15, 30)
            F.Parent = Holder
            Items[K] = F
        end
        local function At(K) return string.format("%.9g", Items[K].AbsolutePosition.X) end
        assert(At(6) == "360" and At(7) == "441.666687" and At(8) == "538.333374" and At(9) == "650", `{At(6)} {At(7)} {At(8)} {At(9)}`)"#,
    );
}

/// UIAspectRatioConstraint FitWithinMaxSize shrinks the dominant axis by a float32 factor: an 88 x 60.0000038 box (Size 0.8,
/// 0.6 of 110 x 100) at ratio 0.5 and 1 is 30.0000038 and 60.0000076 wide; dominant Height at ratio 0.5 keeps 60.0000038 x 0.5
/// (Studio 0.751, recording ui-layout/padding-constraints/2026-12-16-115241-8e2f28: ArHolder1, 2 and 4)
#[test]
fn aspect_ratio_fits_through_a_float32_factor() {
    documented(
        r#"
        local function Box(Ratio, Axis)
            local Holder = Instance.new("Frame")
            Holder.Size = UDim2.fromOffset(110, 100)
            Holder.Parent = Target
            local Child = Instance.new("Frame")
            Child.Position = UDim2.fromOffset(5, 5)
            Child.Size = UDim2.new(0.8, 0, 0.6, 0)
            Child.Parent = Holder
            local Constraint = Instance.new("UIAspectRatioConstraint")
            Constraint.AspectRatio = Ratio
            Constraint.AspectType = Enum.AspectType.FitWithinMaxSize
            Constraint.DominantAxis = Axis
            Constraint.Parent = Child
            local Size = Child.AbsoluteSize
            return string.format("%.9g,%.9g", Size.X, Size.Y)
        end
        local Half, One, Tall = Box(0.5, Enum.DominantAxis.Width), Box(1, Enum.DominantAxis.Width), Box(0.5, Enum.DominantAxis.Height)
        assert(Half == "30.0000038,60.0000038" and One == "60.0000076,60.0000038" and Tall == "30.0000019,60.0000038", `{Half} {One} {Tall}`)"#,
    );
}

/// An automatic canvas whose horizontal bar is inset Always grows by the bar's thickness on Y even with Y scrolling only
/// (Studio 0.751, recording ui-layout/scrolling/2026-12-16-115241-739040: Scroll4, 12 rows of 40 px 6 apart and a 20 px bar,
/// canvas 566 for content 546, scrolled to its end at 246)
#[test]
fn an_always_inset_bar_adds_its_thickness_to_an_automatic_canvas() {
    documented(
        r#"
        local Scroll = Instance.new("ScrollingFrame")
        Scroll.Size = UDim2.fromOffset(300, 320)
        Scroll.CanvasSize = UDim2.fromOffset(0, 100)
        Scroll.AutomaticCanvasSize = Enum.AutomaticSize.Y
        Scroll.ScrollBarThickness = 20
        Scroll.VerticalScrollBarInset = Enum.ScrollBarInset.Always
        Scroll.HorizontalScrollBarInset = Enum.ScrollBarInset.Always
        Scroll.ScrollingDirection = Enum.ScrollingDirection.Y
        Scroll.Parent = Target
        local List = Instance.new("UIListLayout")
        List.Padding = UDim.new(0, 6)
        List.Parent = Scroll
        for K = 1, 12 do
            local F = Instance.new("Frame")
            F.Size = UDim2.new(1, 0, 0, 40)
            F.Parent = Scroll
        end
        Scroll.CanvasPosition = Vector2.new(0, 10000)
        task.wait()
        assert(List.AbsoluteContentSize.Y == 546, `content {List.AbsoluteContentSize}`)
        assert(Scroll.AbsoluteCanvasSize.Y == 566 and Scroll.CanvasPosition.Y == 246, `canvas {Scroll.AbsoluteCanvasSize} at {Scroll.CanvasPosition}`)"#,
    );
}

/// The padding each FrameStyle gives what a Frame holds, as measured (not the docs' 15, 5 and 8), the same on all four sides:
/// ChatBlue, ChatGreen and ChatRed 17 px from a 60 px smaller side on and 17/60 of a smaller one, RobloxSquare, RobloxRound and
/// DropShadow 8 px from 21 px on and 8/21 of less, added to an Inset border; a Frame's own size is as written. Studio 0.751.630,
/// ui-layout/frame-style-padding 2026-12-17-171310-e5d7db; our own automation tool running its client,
/// ui-layout/frame-style-heights 2026-12-18-143520-c8662f and frame-style-sizes 2026-12-18-155039-3cc14e.
#[test]
fn a_frame_style_pads_what_is_in_the_frame() {
    let lines = run(
        r#"
        return function(Target)
            local Frame = Instance.new("Frame")
            Frame.Position = UDim2.fromOffset(50, 40)
            Frame.BorderSizePixel = 0
            Frame.Parent = Target
            local Child = Instance.new("Frame")
            Child.Size = UDim2.fromScale(1, 1)
            Child.Parent = Frame
            local function Show(Name)
                local At, Size = Child.AbsolutePosition - Frame.AbsolutePosition, Child.AbsoluteSize
                print(string.format("%s %.3f %.3f %.3f %.3f %d", Name, At.X, At.Y, Size.X, Size.Y, Frame.AbsoluteSize.X))
            end
            Frame.Size = UDim2.fromOffset(200, 100)
            for _, Style in { "Custom", "ChatBlue", "ChatGreen", "ChatRed", "RobloxSquare", "RobloxRound", "DropShadow" } do
                Frame.Style = (Enum.FrameStyle :: any)[Style]
                Show(Style)
            end
            Frame.Style = Enum.FrameStyle.ChatBlue
            Frame.Size = UDim2.fromOffset(100, 20)
            Show("ChatBlue100x20")
            Frame.Size = UDim2.fromOffset(100, 50)
            Show("ChatBlue100x50")
            Frame.Style = Enum.FrameStyle.RobloxSquare
            Frame.Size = UDim2.fromOffset(100, 12)
            Show("RobloxSquare100x12")
            Frame.Size = UDim2.fromOffset(100, 40)
            Frame.BorderMode = Enum.BorderMode.Inset
            Frame.BorderSizePixel = 6
            Show("RobloxSquareInset6")
        end
        "#,
        1.0,
        0.1,
    );
    let wanted = [
        "Custom 0.000 0.000 200.000 100.000 200",
        "ChatBlue 17.000 17.000 166.000 66.000 200",
        "ChatGreen 17.000 17.000 166.000 66.000 200",
        "ChatRed 17.000 17.000 166.000 66.000 200",
        "RobloxSquare 8.000 8.000 184.000 84.000 200",
        "RobloxRound 8.000 8.000 184.000 84.000 200",
        "DropShadow 8.000 8.000 184.000 84.000 200",
        // (a smaller side of 20: 17 * 20 / 60 on all four sides)
        "ChatBlue100x20 5.667 5.667 88.667 8.667 100",
        // (a smaller side of 50: 17 * 50 / 60)
        "ChatBlue100x50 14.167 14.167 71.667 21.667 100",
        // (a smaller side of 12: 8 * 12 / 21 on all four sides)
        "RobloxSquare100x12 4.571 4.571 90.857 2.857 100",
        // (an Inset border of 6 and the style's 8)
        "RobloxSquareInset6 14.000 14.000 72.000 12.000 100",
    ];
    assert_eq!(lines, wanted.map(|line| format!("print: {line}")));
}

/// Studio 0.751.0.7511587, our own automation tool, ui-layout/frame-style-long 2026-12-21-073907-d5c81f-auto.
/// Check the float32 values directly. Rounding to three decimals hides the difference between the two edges.
#[test]
fn a_frame_style_keeps_the_far_edge_of_the_inner_rectangle() {
    let lines = run(
        r#"
        return function(Target)
            local Frame = Instance.new("Frame")
            Frame.BorderSizePixel = 0
            Frame.Parent = Target
            local Fill = Instance.new("Frame")
            Fill.Size = UDim2.fromScale(1, 1)
            Fill.Parent = Frame
            local function Check(W, H, X, Y, Width, Height)
                Frame.Size = UDim2.fromOffset(W, H)
                assert(Fill.AbsolutePosition == Vector2.new(X, Y), "position")
                assert(Fill.AbsoluteSize == Vector2.new(Width, Height), "size")
            end
            Frame.Style = Enum.FrameStyle.ChatBlue
            Check(6, 6, 1.70000005, 1.70000005, 2.60000038, 2.60000038)
            Check(37, 12, 3.39999962, 3.4000001, 30.2000008, 5.20000076)
            Check(69, 12, 3.40000153, 3.4000001, 62.1999969, 5.20000076)
            Frame.Style = Enum.FrameStyle.RobloxSquare
            Check(69, 12, 4.57143021, 4.57142878, 59.8571472, 2.85714245)
            Check(75, 12, 4.57143021, 4.57142878, 65.8571396, 2.85714245)
            print("checked")
        end
        "#,
        1.5,
        0.1,
    );
    assert_eq!(lines, ["print: checked"]);
}

/// SurfaceGuiSizingMode.PixelsPerStud, from the docs: the face's size in studs by PixelsPerStud, again as the part, the face or
/// the density changes; FixedSize (and a SurfaceGui on no part) is CanvasSize
#[test]
fn a_surface_gui_takes_its_size_from_its_face() {
    let lines = run(
        r#"
        return function()
            local Part = Instance.new("Part")
            Part.Size = Vector3.new(4, 2, 6)
            Part.Anchored = true
            Part.Parent = workspace
            local Gui = Instance.new("SurfaceGui")
            Gui.CanvasSize = Vector2.new(300, 200)
            Gui.SizingMode = Enum.SurfaceGuiSizingMode.PixelsPerStud
            Gui.PixelsPerStud = 10
            Gui.Adornee = Part
            Gui.Parent = game:GetService("CoreGui")
            local function Size(Step)
                print(Step, Gui.AbsoluteSize.X, Gui.AbsoluteSize.Y)
            end
            for _, Face in { "Front", "Back", "Left", "Right", "Top", "Bottom" } do
                Gui.Face = (Enum.NormalId :: any)[Face]
                Size(Face)
            end
            Part.Size = Vector3.new(5, 2, 7)
            Size("part resized")
            Gui.PixelsPerStud = 20
            Size("20 px a stud")
            Gui.SizingMode = Enum.SurfaceGuiSizingMode.FixedSize
            Size("FixedSize")
            Gui.SizingMode = Enum.SurfaceGuiSizingMode.PixelsPerStud
            Gui.Adornee = nil
            Size("on no part")
        end
        "#,
        1.0,
        0.1,
    );
    assert_eq!(
        lines,
        [
            // (Top and Bottom: Z across, X down, as Studio 0.751.630 sizes a 4 x 2 x 6 part's, ui-world/surface-billboard-values
            // 2026-12-18-030431-eee538)
            "print: Front 40 20", "print: Back 40 20", "print: Left 60 20", "print: Right 60 20", "print: Top 60 40", "print: Bottom 60 40",
            "print: part resized 70 50", "print: 20 px a stud 140 100", "print: FixedSize 300 200", "print: on no part 300 200",
        ]
    );
}

/// UIGradient.Scale reads back as written, though its page says "Scale is clamped to a minimum of 0.001 to avoid degenerate
/// gradients": Studio 0.751.630 reads 0, -2 and 0.0005 back (ui-world/defaults 2026-12-18-030430-9cf5cc)
#[test]
fn a_gradients_scale_reads_back_as_written() {
    let lines = run(
        r#"
        return function()
            local Gradient = Instance.new("UIGradient")
            for _, Value in { 0, -2, 0.0005, 0.5, 3 } do
                Gradient.Scale = Value
                print(math.round(Gradient.Scale * 1e6) / 1e6)
            end
        end
        "#,
        1.0,
        0.1,
    );
    assert_eq!(lines, ["print: 0", "print: -2", "print: 0.0005", "print: 0.5", "print: 3"]);
}

/// What the tests below build with: a frame of `Size` under `Parent`, and the numbers of a Vector2 as Studio's recordings print them
const RECORDED: &str = r#"
        local function F(Parent, Name, Size, Order)
            local Made = Instance.new("Frame")
            Made.Name, Made.Size, Made.LayoutOrder = Name, Size, Order or 0
            Made.Parent = Parent
            return Made
        end
        local function Is(Got, X, Y, What)
            local Want = Vector2.new(X, Y)
            assert(Got == Want, `{What}: {string.format("%.9g, %.9g", Got.X, Got.Y)}, not {string.format("%.9g, %.9g", X, Y)}`)
        end
        local function Limit(Parent, Min, Max)
            local Made = Instance.new("UISizeConstraint")
            Made.MaxSize = Max or Vector2.new(math.huge, math.huge)
            Made.MinSize = Min or Vector2.zero
            Made.Parent = Parent
        end
"#;

fn recorded(body: &str) {
    documented(&format!("{RECORDED}{body}"));
}

/// Studio 0.751.0.7511587, automation/client/fill_widths/20261230T225550, stretch_basis/20261230T224836
/// and flex_changes/20261230T225511.
#[test]
fn flex_bases_of_automatic_lists_with_cross_fill() {
    recorded(
        r#"
        local function Check(Outer, Inner, Kind)
            local Row = F(Target, "Row", UDim2.fromOffset(320, 32))
            local Flow = Instance.new("UIListLayout", Row)
            Flow.FillDirection = Enum.FillDirection.Horizontal
            if Outer == "Wrap" then Flow.Wraps = true else Flow.HorizontalFlex = Enum.UIFlexAlignment[Outer] end
            local function Auto(Parent, Width)
                local Box = F(Parent, "Box", UDim2.fromOffset(Width, 32))
                Box.AutomaticSize = Enum.AutomaticSize.X
                return Box
            end
            local Holder = Row
            if Kind == "plain" or Kind == "listed" then
                Holder = Auto(Row, 0)
                if Kind == "listed" then Instance.new("UIListLayout", Holder).FillDirection = Enum.FillDirection.Horizontal end
            end
            local Panel = Auto(Holder, 0)
            local List = Instance.new("UIListLayout", Panel)
            List.HorizontalFlex = Enum.UIFlexAlignment[Inner]
            local Child, Want
            if Kind == "fixed" then
                Child = F(Panel, "Fixed", UDim2.fromOffset(47, 32))
                Want = 47
            elseif Kind == "frame" then
                Child = Auto(Panel, 13)
                F(Child, "Content", UDim2.fromOffset(65, 20))
                Want = 13
            else
                Child = Instance.new("TextLabel")
                Child.Size, Child.AutomaticSize = UDim2.fromOffset(0, 32), Enum.AutomaticSize.X
                Child.Font, Child.Text, Child.TextSize = Enum.Font.Arial, "Blue", 18
                Child.Parent = Panel
                if Kind == "row" then List.FillDirection = Enum.FillDirection.Horizontal end
                if Kind == "center" then List.ItemLineAlignment = Enum.ItemLineAlignment.Center end
                local Natural = Child.TextBounds.X
                assert(Natural > 0)
                Want = if Outer == "None" or Inner ~= "Fill" or Kind == "row" or Kind == "center" then Natural else 0
            end
            local function Width(Got)
                assert(Got == Want, `{Outer}/{Inner}/{Kind}: wanted {Want}, got {Got}`)
            end
            Width(Panel.AbsoluteSize.X)
            Width(Child.AbsoluteSize.X)
            Width(List.AbsoluteContentSize.X)
            Width(Flow.AbsoluteContentSize.X)
            if Holder ~= Row then Width(Holder.AbsoluteSize.X) end
            if Outer == "None" then
                Flow.Wraps = true
                assert(Panel.AbsoluteSize.X == 0 and Child.AbsoluteSize.X == 0 and Child.TextBounds.X == Want)
                Flow.Wraps = false
                Width(Panel.AbsoluteSize.X)
                Width(Child.AbsoluteSize.X)
            end
            Row:Destroy()
        end
        for _, Outer in {"Wrap", "SpaceBetween", "SpaceAround", "SpaceEvenly"} do
            for _, Kind in {"label", "plain", "listed", "row", "fixed", "frame", "center"} do Check(Outer, "Fill", Kind) end
            for _, Inner in {"None", "SpaceBetween", "SpaceAround", "SpaceEvenly"} do Check(Outer, Inner, "label") end
        end
        Check("None", "Fill", "label")

        local Column = F(Target, "Column", UDim2.fromOffset(30, 300))
        Instance.new("UIListLayout", Column).Wraps = true
        local Row = F(Column, "Row", UDim2.fromOffset(30, 0))
        Row.AutomaticSize = Enum.AutomaticSize.Y
        local List = Instance.new("UIListLayout", Row)
        List.FillDirection, List.VerticalFlex = Enum.FillDirection.Horizontal, Enum.UIFlexAlignment.Fill
        local Item = F(Row, "Item", UDim2.fromOffset(30, 13))
        Item.AutomaticSize = Enum.AutomaticSize.Y
        F(Item, "Content", UDim2.fromOffset(30, 65))
        assert(Row.AbsoluteSize.Y == 13 and Item.AbsoluteSize.Y == 13)
        Limit(Item, Vector2.new(26, 26))
        assert(Row.AbsoluteSize.Y == 26 and Item.AbsoluteSize.Y == 26)
        Instance.new("UIFlexItem", Item).ItemLineAlignment = Enum.ItemLineAlignment.End
        assert(Row.AbsoluteSize.Y == 65 and Item.AbsoluteSize.Y == 65)
        "#,
    );
}

/// Studio 0.751.0.7511587, automation/client/share_bases/20261230T230140 and stretch_limits/20261230T225123.
#[test]
fn a_stretched_child_uses_the_first_share_of_a_growing_item() {
    recorded(
        r#"
        local function Check(Room, Base, Expected, Other)
            local Row = F(Target, "Row", UDim2.fromOffset(Room, 30))
            local Flow = Instance.new("UIListLayout", Row)
            Flow.FillDirection, Flow.HorizontalFlex = Enum.FillDirection.Horizontal, Enum.UIFlexAlignment.Fill
            local Column = F(Row, "Column", UDim2.fromOffset(Base, 30))
            Column.AutomaticSize = Enum.AutomaticSize.X
            Instance.new("UIListLayout", Column).HorizontalFlex = Enum.UIFlexAlignment.Fill
            local Item = F(Column, "Item", UDim2.fromOffset(13, 30))
            Item.AutomaticSize = Enum.AutomaticSize.X
            F(Item, "Content", UDim2.fromOffset(65, 30))
            local Sibling = Other and F(Row, "Sibling", UDim2.fromOffset(100, 30))
            Is(Column.AbsoluteSize, Expected, 30, "Column")
            Is(Item.AbsoluteSize, math.max(Base, Expected), 30, "Item")
            if Sibling then Is(Sibling.AbsoluteSize, Other, 30, "Sibling") end
        end
        Check(140, 0, 33.25, 106.75)
        Check(300, 0, 132.5, 167.5)
        Check(7, 85, 7)
        "#,
    );
}

/// Flexed items take their share in float32 and stop at their own UISizeConstraint, the others sharing the rest (Studio 0.751,
/// recording ui-layout/flex-advanced/2026-12-17, Ratios470, Mixed470 and Limited470 / 140)
#[test]
fn flexed_items_share_in_float32_and_stop_at_their_limits() {
    recorded(
        r#"
        local function List(Width, Items)
            local Holder = F(Target, "Holder", UDim2.fromOffset(Width, 40))
            local Layout = Instance.new("UIListLayout")
            Layout.FillDirection, Layout.SortOrder, Layout.Padding = Enum.FillDirection.Horizontal, Enum.SortOrder.LayoutOrder, UDim.new(0, 4)
            Layout.Parent = Holder
            local Made = {}
            for Index, Item in Items do
                local Frame = F(Holder, "I" .. Index, UDim2.fromOffset(Item[1], 30), Index)
                if Item[2] then
                    local Flex = Instance.new("UIFlexItem")
                    Flex.FlexMode, Flex.GrowRatio, Flex.ShrinkRatio = Enum.UIFlexMode.Custom, Item[2], Item[3]
                    Flex.Parent = Frame
                end
                if Item[4] then Limit(Frame, Item[4], Item[5]) end
                Made[Index] = Frame
            end
            return Made, Layout
        end
        local Ratios = List(470, { { 50, 1, 1 }, { 60, 2, 0 }, { 70, 3, 4 }, { 40 } })
        Is(Ratios[1].AbsoluteSize, 89.6666718, 30, "a sixth of 238")
        Is(Ratios[2].AbsoluteSize, 139.333344, 30, "two sixths")
        local Mixed = List(470, { { 60, 1, 0 }, { 60, 0, 1 }, { 60, 1, 1 }, { 60, 0.5, 2 } })
        Is(Mixed[1].AbsoluteSize, 147.200012, 30, "1 of 2.5")
        Is(Mixed[4].AbsoluteSize, 103.600006, 30, "0.5 of 2.5")
        local Short = List(150, { { 50, 1, 1 }, { 60, 2, 0 }, { 70, 3, 4 }, { 40 } })
        Is(Short[3].AbsoluteSize, 0.424240112, 30, "shrunk")
        local Most, Least = Vector2.new(90, 1000), Vector2.new(70, 0)
        local Grown = List(470, { { 50, 1, 0, Vector2.zero, Most }, { 50, 1, 0 }, { 80, 0, 1, Least }, { 80, 1, 1 } })
        Is(Grown[1].AbsoluteSize, 90, 30, "its MaxSize")
        Is(Grown[2].AbsoluteSize, 129, 30, "half of what is left")
        Is(Grown[4].AbsoluteSize, 159, 30, "the other half")
        local Held, Layout = List(140, { { 50, 1, 0, Vector2.zero, Most }, { 50, 1, 0 }, { 80, 0, 1, Least }, { 80, 1, 1 } })
        Is(Held[3].AbsoluteSize, 70, 30, "its MinSize")
        Is(Held[4].AbsoluteSize, 0, 30, "all of the rest")
        Is(Layout.AbsoluteContentSize, 182, 30, "past the frame")"#,
    );
}

/// Of two UISizeConstraints the first child counts alone (Studio 0.751, recording ui-layout/size-constraint/2026-12-17, TwoLimits)
#[test]
fn the_first_size_constraint_counts_alone() {
    recorded(
        r#"
        local Box = F(Target, "Box", UDim2.fromOffset(140, 120))
        Limit(Box, nil, Vector2.new(100, 100))
        Limit(Box, nil, Vector2.new(60, 110))
        Is(Box.AbsoluteSize, 100, 100, "the first one's")"#,
    );
}

/// A grid item a constraint makes larger than its cell takes the cells it covers, and the others go around it; a cell is a pixel at
/// the least (Studio 0.751, recordings ui-layout/size-constraint/2026-12-17, GridSpan, and
/// ui-layout/grid-startcorner-maxcells/2026-12-17, CellZero)
#[test]
fn a_grid_item_larger_than_its_cell_takes_several() {
    recorded(
        r#"
        local Holder = F(Target, "Holder", UDim2.fromOffset(300, 200))
        local Grid = Instance.new("UIGridLayout")
        Grid.CellSize, Grid.CellPadding, Grid.SortOrder = UDim2.fromOffset(50, 40), UDim2.fromOffset(5, 5), Enum.SortOrder.LayoutOrder
        Grid.Parent = Holder
        local Cells = {}
        for Index = 1, 8 do Cells[Index] = F(Holder, "C" .. Index, UDim2.fromOffset(10, 10), Index) end
        Limit(Cells[2], Vector2.new(105, 40))
        Limit(Cells[5], Vector2.new(50, 85))
        Limit(Cells[7], nil, Vector2.new(30, 20))
        local At = { { 0, 0, 50, 40 }, { 55, 0, 105, 40 }, { 165, 0, 50, 40 }, { 220, 0, 50, 40 }, { 0, 45, 50, 85 }, { 55, 45, 50, 40 }, { 120, 55, 30, 20 }, { 165, 45, 50, 40 } }
        for Index, Want in At do
            Is(Cells[Index].AbsolutePosition - Holder.AbsolutePosition, Want[1], Want[2], `C{Index} at`)
            Is(Cells[Index].AbsoluteSize, Want[3], Want[4], `C{Index}`)
        end
        Is(Grid.AbsoluteContentSize, 270, 130, "content")
        Is(Grid.AbsoluteCellCount, 5, 3, "cells")

        local Small = F(Target, "Small", UDim2.fromOffset(220, 160))
        local Zero = Instance.new("UIGridLayout")
        Zero.CellSize, Zero.CellPadding = UDim2.new(), UDim2.new()
        Zero.Parent = Small
        for Index = 1, 5 do F(Small, "C" .. Index, UDim2.fromOffset(10, 10)) end
        Is(Zero.AbsoluteCellSize, 1, 1, "a cell of 0, 0")
        Is(Zero.AbsoluteContentSize, 5, 1, "five of them")"#,
    );
}

/// UITableLayout: FillDirection.Horizontal lays the groups out as columns, shares of the empty space come in float32, a filled
/// table's AbsoluteContentSize is the space it fills, and an invisible row is as large as the table (Studio 0.751, recordings ui-layout/table-layout/2026-12-17, DirFlipped, and
/// ui-layout/visible-in-layouts/2026-12-17, Table)
#[test]
fn a_table_turns_with_its_fill_direction() {
    recorded(
        r#"
        local Holder = F(Target, "Holder", UDim2.fromOffset(200, 150))
        local Table = Instance.new("UITableLayout")
        Table.FillEmptySpaceColumns, Table.FillEmptySpaceRows, Table.SortOrder = true, true, Enum.SortOrder.LayoutOrder
        Table.FillDirection = Enum.FillDirection.Horizontal
        Table.Parent = Holder
        local Groups = {}
        for Index, Count in { 3, 2, 4 } do
            Groups[Index] = F(Holder, "R" .. Index, UDim2.fromOffset(30, 20), Index)
            for Cell = 1, Count do F(Groups[Index], "C" .. Cell, UDim2.fromOffset(30, 20), Cell) end
        end
        Is(Groups[1].AbsoluteSize, 66.6666718, 150, "a column")
        Is(Groups[1].C2.AbsolutePosition - Groups[1].AbsolutePosition, 0, 37.5, "its second cell")
        Is(Groups[3].C4.AbsoluteSize, 66.6666718, 37.5, "a cell")
        Is(Table.AbsoluteContentSize, 200, 150, "the table, as long as the space it fills, not three shares of 66.6666718")
        Table.FillDirection = Enum.FillDirection.Vertical
        Is(Groups[1].AbsoluteSize, 200, 50, "a row")
        Groups[2].Visible = false
        Is(Groups[2].AbsoluteSize, 200, 150, "a hidden row")
        Is(Groups[1].AbsoluteSize, 200, 75, "the rows left")"#,
    );
}

/// UIPageLayout: CurrentPage is the first page before any turn, and a Circular layout's pages lie in a ring at rest too (Studio
/// 0.751, recording ui-layout/page-layout/2026-12-17, Default, HiddenPage, CircularPrev, CircularNext and VerticalCircular)
#[test]
fn a_circular_page_layout_is_a_ring_at_rest() {
    recorded(
        r#"
        local function Pages(Direction, Gap, Hidden)
            local Holder = F(Target, "Holder", UDim2.fromOffset(200, 120))
            local Layout = Instance.new("UIPageLayout")
            Layout.Animated, Layout.Circular, Layout.FillDirection, Layout.Padding, Layout.SortOrder = false, true, Direction, UDim.new(0, Gap), Enum.SortOrder.LayoutOrder
            Layout.Parent = Holder
            local Made = {}
            for Index = 1, 4 do
                Made[Index] = F(Holder, "Page" .. Index, UDim2.fromScale(1, 1), Index)
                Made[Index].Visible = Index ~= Hidden
            end
            return Layout, function(Index) return Made[Index].AbsolutePosition - Holder.AbsolutePosition end
        end
        local H, V = Enum.FillDirection.Horizontal, Enum.FillDirection.Vertical
        assert((Pages(H, 0, 1)).CurrentPage.Name == "Page2", "the first visible page")
        local Layout, At = Pages(H, 0)
        assert(Layout.CurrentPage.Name == "Page1", tostring(Layout.CurrentPage))
        Layout:Previous()
        assert(Layout.CurrentPage.Name == "Page4")
        Is(At(1), 200, 0, "after the last page, the first")
        Is(At(2), -400, 0, "half the ring away")
        Layout:Next()
        Is(At(4), -200, 0, "before the first page, the last")
        Is(At(3), 400, 0, "half the ring away")
        local Tall, Down = Pages(V, 6)
        Tall:Previous()
        Tall:Previous()
        assert(Tall.CurrentPage.Name == "Page3")
        Is(Down(1), 0, 252, "two pages on")
        Is(Down(2), 0, -126, "the page before")"#,
    );
}

/// Studio 0.751.0.7511587, automation/client/auto_dialog, auto_nested, auto_room and auto_flow on 2026-12-24.
#[test]
fn automatic_list_items_in_a_shrinkable_dialog() {
    recorded(
        r#"
        local function Dialog(Options, InnerSize, BodySize, ContentSize, SecondSize)
            local Horizontal = Options.Horizontal
            local Axis = Horizontal and Enum.AutomaticSize.X or Enum.AutomaticSize.Y
            local function Size(Scale, Offset)
                return Horizontal and UDim2.new(Scale, Offset, 1, 0) or UDim2.new(1, 0, Scale, Offset)
            end
            local function List(Parent)
                local Layout = Instance.new("UIListLayout")
                Layout.FillDirection = Horizontal and Enum.FillDirection.Horizontal or Enum.FillDirection.Vertical
                Layout.SortOrder = Enum.SortOrder.LayoutOrder
                Layout.Parent = Parent
                return Layout
            end
            local function Flex(Parent, Mode, Grow)
                local Item = Instance.new("UIFlexItem")
                Item.FlexMode = Enum.UIFlexMode[Mode]
                if Mode == "Custom" then Item.GrowRatio, Item.ShrinkRatio = Grow, 1 end
                Item.Parent = Parent
            end
            local Root = F(Target, "Root", Horizontal and UDim2.fromOffset(600, 480) or UDim2.fromOffset(480, 600))
            local Layout = List(Root)
            Layout.HorizontalAlignment, Layout.VerticalAlignment = Enum.HorizontalAlignment.Center, Enum.VerticalAlignment.Center
            local Inner = F(Root, "Inner", Size(0, Options.Min or 0))
            if not Options.FixedInner then Inner.AutomaticSize = Axis end
            Inner.ClipsDescendants = not Options.Open
            if Options.Sibling then Flex(F(Root, "Spacer", Size(0, 0), 1), "Custom", 0) end
            if Options.Free then Layout:Destroy() end
            if not Options.NoOuter then Flex(Inner, "Custom", 0) end
            if Options.Direct then
                Inner:Destroy()
                Layout:Destroy()
                Inner = Root
            end
            local Body = F(Inner, "Body", Size(Options.Body or 1, 0))
            if Options.Direct then Inner = Body end
            if not Options.FixedBody then Body.AutomaticSize = Axis end
            local Flow = List(Body)
            local function Add(Length, Order)
                local Item = Instance.new(Options.Plain and "Frame" or "ScrollingFrame")
                Item.Size, Item.LayoutOrder = Size(Options.Scale or 1, Options.Offset or 0), Order
                if not Options.Fixed then Item.AutomaticSize = Axis end
                if not Options.Plain then
                    Item.CanvasSize, Item.AutomaticCanvasSize, Item.ScrollBarThickness = UDim2.new(), Axis, 0
                end
                Item.Parent = Body
                if Options.Mode ~= "None" then Flex(Item, Options.Mode or "Fill", 1) end
                if not Options.Leaf then List(Item) end
                return Item, F(Item, "Wrapper", Size(0, Length))
            end
            local Content, Wrapper = Add(Options.Wrap or 150, 0)
            local Second = Options.Second and Add(Options.Second, 1)
            local Actions = F(Body, "Actions", Size(0, 40), 2)
            local Start = (Options.Free or Options.Direct) and 0 or (600 - InnerSize) / 2
            local function Check(Item, Length, At)
                Is(Item.AbsoluteSize, Horizontal and Length or 480, Horizontal and 480 or Length, Item.Name)
                Is(Item.AbsolutePosition - Root.AbsolutePosition, Horizontal and At or 0, Horizontal and 0 or At, Item.Name)
            end
            Check(Inner, InnerSize, Start)
            Check(Body, BodySize, Start)
            Check(Content, ContentSize, Start)
            Check(Wrapper, Options.Wrap or 150, Start)
            if Second then Check(Second, SecondSize, Start + ContentSize) end
            local Total = ContentSize + (SecondSize or 0) + 40
            assert((Horizontal and Flow.AbsoluteContentSize.X or Flow.AbsoluteContentSize.Y) == Total)
            if not Options.Plain then
                local Canvas = Horizontal and Content.AbsoluteCanvasSize.X or Content.AbsoluteCanvasSize.Y
                assert(Canvas == math.max(ContentSize, Options.Wrap or 150))
            end
            Check(Actions, 40, Start + Total - 40)
            Root:Destroy()
        end
        Dialog({}, 190, 190, 150)
        Dialog({ Plain = true }, 190, 190, 150)
        Dialog({ Mode = "None" }, 230, 270, 230)
        Dialog({ Mode = "Custom" }, 190, 190, 150)
        Dialog({ Horizontal = true }, 190, 190, 150)
        Dialog({ Horizontal = true, Wrap = 700 }, 600, 600, 560)
        Dialog({ Second = 90 }, 280, 280, 150, 90)
        Dialog({ Second = 300, Wrap = 540 }, 600, 600, 360, 200)
        Dialog({ Fixed = true }, 600, 600, 560)
        Dialog({ Offset = 25 }, 190, 190, 150)
        Dialog({ Plain = true, Wrap = 700 }, 600, 600, 560)
        Dialog({ Body = 0, Wrap = 700 }, 600, 600, 560)
        for _, Mode in { "Fill", "Grow", "Shrink", "None" } do
            local Plain, Grows = Mode == "None", Mode == "Grow"
            local Inner, Body, Item = Plain and 230 or 190, Plain and 270 or 190, Plain and 230 or 150
            local Big = (Plain or Grows) and 740 or 600
            local Min = Mode == "Shrink" and 150 or 260
            Dialog({ Mode = Mode }, Inner, Body, Item)
            Dialog({ Mode = Mode, Open = true }, Inner, Body, Item)
            Dialog({ Mode = Mode, Body = 0 }, Inner, Body, Item)
            Dialog({ Mode = Mode, Sibling = true, NoOuter = true }, Inner, Body, Item)
            Dialog({ Mode = Mode, Scale = 0 }, 190, 190, 150)
            Dialog({ Mode = Mode, Scale = 0.5 }, 190, 190, 150)
            Dialog({ Mode = Mode, Wrap = 700 }, 600, Big, Big - 40)
            Dialog({ Mode = Mode, Wrap = 700, Open = true }, 600, Big, Big - 40)
            Dialog({ Mode = Mode, Wrap = 700, NoOuter = true }, Big, Big, Big - 40)
            Dialog({ Mode = Mode, Min = 300 }, Plain and 340 or 300, Plain and 380 or 300, Plain and 340 or Min)
            Dialog({ Mode = Mode, FixedInner = true, Min = 300 }, 300, Plain and 380 or 300, Plain and 340 or Min)
            Dialog({ Mode = Mode, FixedBody = true, Min = 300 }, Plain and 340 or 300, Plain and 340 or 300, Plain and 340 or Min)
            for _, Free in { false, true } do
                Dialog({ Mode = Mode, NoOuter = true, Free = Free }, Plain and 680 or 190, Plain and 680 or 190, Plain and 640 or 150)
            end
        end
        for _, Row in { {100,180,220}, {540,600,660}, {580,600,680}, {600,600,680}, {620,600,680},
                         {640,600,680}, {660,600,700}, {700,600,740} } do
            local Wrap, Inner, Body = table.unpack(Row)
            Dialog({ Mode = "None", Wrap = Wrap }, Inner, Body, Body - 40)
            local Free = math.max(680, Body)
            Dialog({ Mode = "None", Wrap = Wrap, NoOuter = true }, Free, Free, Free - 40)
        end
        for _, Kind in { "Scroll", "Frame", "Leaf" } do
            for _, Wrap in { 150, 700 } do
                local Tall = Wrap == 700
                local Free = Tall and (Kind == "Scroll" and 740 or 780) or 680
                local Options = { Mode = "None", Wrap = Wrap, Plain = Kind ~= "Scroll", Leaf = Kind == "Leaf" }
                Dialog(Options, Tall and 600 or 230, Tall and Free or 270, Tall and Free - 40 or 230)
                Options.NoOuter = true
                Dialog(Options, Free, Free, Free - 40)
                Options.Direct, Options.Body = true, 0
                Dialog(Options, Free, Free, Free - 40)
            end
        end
        "#,
    );
}

/// Studio 0.751.0.7511587, automation/client/auto_basis/20261224T005022. The last column puts Fill on the sibling.
#[test]
fn automatic_list_flex_bases() {
    recorded(
        r#"
        local function Cases(Mode, Expected)
            for Index, Options in {
                {}, { Wrap = 700 }, { Full = true }, { Scale = 0.5 }, { Fixed = true },
                { Offset = 260 }, { Scale = 0, Wrap = 700 }, { Full = true, FixedBody = true }, { Other = true },
            } do
                local Root = F(Target, "Root", UDim2.fromOffset(480, 600))
                local Body = F(Root, "Body", UDim2.fromScale(1, Options.Full and 1 or 0))
                if not Options.FixedBody then Body.AutomaticSize = Enum.AutomaticSize.Y end
                local List = Instance.new("UIListLayout")
                List.SortOrder, List.Parent = Enum.SortOrder.LayoutOrder, Body
                local Item = F(Body, "Item", UDim2.new(1, 0, Options.Scale or 1, Options.Offset or 0))
                if not Options.Fixed then Item.AutomaticSize = Enum.AutomaticSize.Y end
                if Mode ~= "None" then
                    local Flex = Instance.new("UIFlexItem")
                    Flex.FlexMode = Enum.UIFlexMode[Mode]
                    if Mode == "Custom" then Flex.GrowRatio, Flex.ShrinkRatio = 0, 0 end
                    Flex.Parent = Item
                end
                F(Item, "Child", UDim2.new(1, 0, 0, Options.Wrap or 150))
                local Last = F(Body, "Last", UDim2.new(1, 0, 0, 40), 1)
                if Options.Other then Instance.new("UIFlexItem", Last).FlexMode = Enum.UIFlexMode.Fill end
                local Height, Length = table.unpack(Expected[Index])
                Is(Body.AbsoluteSize, 480, Height, `{Mode} {Index} body`)
                Is(Item.AbsoluteSize, 480, Length, `{Mode} {Index} item`)
                Is(List.AbsoluteContentSize, 480, Length + 40, `{Mode} {Index} list`)
                Root:Destroy()
            end
        end
        local None = { {680,640}, {780,740}, {680,640}, {340,170}, {680,640}, {1200,1160}, {740,700}, {600,600}, {190,150} }
        local Fill = { {190,150}, {600,560}, {600,560}, {190,150}, {600,560}, {300,260}, {600,560}, {600,560}, {190,150} }
        local Custom = { {190,150}, {740,700}, {600,150}, {190,150}, {680,640}, {300,260}, {740,700}, {600,150}, {190,150} }
        Cases("None", None)
        Cases("Fill", Fill)
        Cases("Custom", Custom)
        local Grow, Shrink = table.clone(Custom), table.clone(Fill)
        for _, Index in { 3, 8 } do
            Grow[Index], Shrink[Index] = Fill[Index], Custom[Index]
        end
        Cases("Grow", Grow)
        Cases("Shrink", Shrink)
        "#,
    );
}

/// The boxes a recorded script prints, against Roblox's (`expected`: a line per case, printed once along each axis).
fn same_boxes(script: &str, expected: &str, times: usize) {
    same_boxes_but(script, expected, "", times);
}

/// The same with the cases `left` names (a line each) still different: one that matches now has to leave that list.
fn same_boxes_but(script: &str, expected: &str, left: &str, times: usize) {
    let expected: Vec<(&str, &str)> = expected.lines().map(|line| line.split_once(if line.contains(": ") { ": " } else { " " }).unwrap()).collect();
    let left: std::collections::HashSet<&str> = left.lines().collect();
    let printed = run(&format!("return function(Target)\nlocal Gui = Target\n{script}\nend"), 1.0, 0.1);
    let mut wrong = Vec::new();
    let mut matched = Vec::new();
    let mut seen = 0;
    for line in &printed {
        let line = line.split_once(": ").unwrap().1;
        let (name, boxes) = line.split_once(if line.contains(": ") { ": " } else { " " }).unwrap_or((line, ""));
        // (a difference of two places can be a zero with a sign, there and here)
        let boxes = boxes.replace(" -0.00", " 0.00");
        let Some((_, want)) = expected.iter().find(|(case, _)| *case == name) else { continue };
        seen += 1;
        match (boxes == want.replace(" -0.00", " 0.00"), left.contains(name)) {
            (false, false) => wrong.push(format!("{name}\n  Roblox {want}\n  here   {boxes}")),
            (true, true) => matched.push(name.to_string()),
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), expected.len() * times, wrong.join("\n"));
    assert!(matched.is_empty(), "{} of the {} that differed match now, take them off that list:\n{}", matched.len(), left.len(), matched.join("\n"));
    assert_eq!(seen, expected.len() * times, "{printed:?}");
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/pin_auto_layout/2026-12-27-091446-7e5a25. Two real
/// screens: a shop's timer, whose full-width row holds a box at each end, and a row of two growing cards.
#[test]
fn a_timer_row_and_a_growing_row_of_real_screens() {
    same_boxes(include_str!("recorded/auto_screens.luau"), include_str!("recorded/auto_screens.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/pin_edges/2026-12-27-092424-5b70dd. A full-width row
/// of an automatic list counts its free children with their scaled sizes against the room and their scaled positions at 0.
#[test]
fn a_full_width_row_counts_its_free_children() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_rows.luau"));
    same_boxes(script, include_str!("recorded/auto_rows.txt"), 2);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/pin_flex/2026-12-27-092424-f6b33d. What an automatic
/// flex item measures before the list shares its space.
#[test]
fn an_automatic_flex_item_measures_what_its_boxes_hold() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_flex.luau"));
    same_boxes(script, include_str!("recorded/auto_flex.txt"), 2);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/pin_more/2026-12-27-101737-581737 (rows with an offset, lists below a
/// flex item) and pin_place/2026-12-27-101511-71f449 (positions below a flex item) and
/// pin_tie/2026-12-27-102002-118d2b (half-width rows, rows listed in a flex item).
#[test]
fn rows_with_offsets_and_lists_and_positions_below_a_flex_item() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_more.luau"));
    same_boxes(script, include_str!("recorded/auto_more.txt"), 2);
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_place.luau"));
    same_boxes(script, include_str!("recorded/auto_place.txt"), 2);
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_tie.luau"));
    same_boxes(script, include_str!("recorded/auto_tie.txt"), 2);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_gap/2026-12-28-044946-1a182c. A list's
/// scaled Padding in an automatic frame counts against the room the frame was measured in, at every depth.
#[test]
fn a_scaled_gap_counts_against_the_same_room_at_every_depth() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_gaps.luau"));
    same_boxes(script, include_str!("recorded/auto_gaps.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_grid/2026-12-28-044946-db6c71 and
/// rui_layout_grid2/2026-12-28-050026-b5dc95. How many cells to a line a grid has in an automatic item, and what the item
/// takes from it.
#[test]
fn a_grid_in_an_automatic_flex_item_counts_from_a_cell_to_a_line() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_grids.luau"));
    same_boxes(script, include_str!("recorded/auto_grids.txt"), 2);
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_grids_more.luau"));
    same_boxes(script, include_str!("recorded/auto_grids_more.txt"), 2);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_shrink/2026-12-28-045040-041716 and
/// rui_layout_after/2026-12-28-050417-2580a1. What an automatic item measures and holds once its list gave it its size.
#[test]
fn an_automatic_flex_item_is_measured_again_in_the_size_its_list_gave() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_shrunk.luau"));
    same_boxes(script, include_str!("recorded/auto_shrunk.txt"), 2);
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_after.luau"));
    same_boxes(script, include_str!("recorded/auto_after.txt"), 2);
    same_boxes(script, include_str!("recorded/auto_after_words.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_items/2026-12-28-050936-255653. The size an
/// item asks for across its list once the list gave it its size, and the lines of a grid across a list.
#[test]
fn an_item_takes_its_size_across_the_list_from_the_size_along_it() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_items.luau"));
    same_boxes(script, include_str!("recorded/auto_items.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_own/2026-12-28-051307-e07f00. Automatic
/// items that lay out a grid of their own, and the room of a list's items that have a Position.
#[test]
fn a_grid_that_is_a_flex_item_starts_from_its_own_size() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_own.luau"));
    same_boxes(script, include_str!("recorded/auto_own.txt"), 2);
    same_boxes(script, include_str!("recorded/auto_own_words.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_words/2026-12-28-050124-daf7e5. The room
/// text wraps in, in automatic frames placed at a part of theirs.
#[test]
fn text_placed_in_an_automatic_frame_wraps_in_the_rest_of_its_room() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_words.luau"));
    same_boxes(script, include_str!("recorded/auto_words.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_rooms/2026-12-28-055137-dbadc3,
/// rui_layout_rooms2/2026-12-28-055459-fa9160 and rui_layout_rooms3/2026-12-28-055901-5fbb2d. What is below a scaled box in an
/// automatic frame has the box's share of the frame's room, not of the frame.
#[test]
fn what_is_below_a_scaled_box_has_its_share_of_the_room() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_rooms.luau"));
    same_boxes(script, include_str!("recorded/auto_rooms.txt"), 1);
}

#[test]
fn labels_grids_and_limits_below_a_scaled_box() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_rooms_more.luau"));
    same_boxes_but(script, include_str!("recorded/auto_rooms_more.txt"), include_str!("recorded/auto_rooms_more.left.txt"), 1);
}

#[test]
fn scales_canvases_and_flex_items_with_scaled_boxes() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_rooms_scaled.luau"));
    same_boxes(script, include_str!("recorded/auto_rooms_scaled.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_rooms4/2026-12-28-060259-498feb. Which boxes an automatic frame
/// counts: wrapping and flex lists, automatic frames with a scaled Size, canvases.
#[test]
fn what_an_automatic_frame_counts_of_the_boxes_in_it() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_counts.luau"));
    same_boxes(script, include_str!("recorded/auto_counts.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_canvas/2026-12-28-060934-9097ba and
/// rui_layout_canvas2/2026-12-28-061952-f77ae9. What a canvas with an automatic size holds has the frame for its room: text no
/// higher and no wider than that, and the gaps of lists.
#[test]
fn an_automatic_canvas_has_its_frame_for_room() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_canvas.luau"));
    same_boxes(script, include_str!("recorded/auto_canvas.txt"), 1);
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_canvas_room.luau"));
    same_boxes(script, include_str!("recorded/auto_canvas_room.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_limits/2026-12-28-091713-e55292. MaxSize, wide paddings and
/// UIScales on automatic frames and their labels.
#[test]
fn limits_and_scales_of_automatic_frames() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_limits.luau"));
    same_boxes_but(script, include_str!("recorded/auto_limits.txt"), include_str!("recorded/auto_limits.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_outer/2026-12-28-092713-e1581e. Holders lower than what is in
/// them, lists and grids that reach past their box, labels of a fixed width.
#[test]
fn what_a_frame_counts_past_its_boxes() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_outer.luau"));
    same_boxes(script, include_str!("recorded/auto_outer.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_folders/2026-12-28-093431-efa4ab. Lists and grids in Folders,
/// paddings with a scale part, labels under a UIScale of their own.
#[test]
fn folders_scaled_paddings_and_scaled_labels() {
    let script = concat!(include_str!("recorded/boxes.luau"), include_str!("recorded/auto_folders.luau"));
    same_boxes(script, include_str!("recorded/auto_folders.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_scroll_inset/2026-12-28-062344-45fd7b, rui_scroll_inset2/2026-12-28-091938-d4ad13,
/// rui_scroll_inset3/2026-12-28-092102-2d46e3 and rui_scroll_inset4/2026-12-28-092721-2f7bbd. When a scroll bar's inset takes room from the
/// window and the canvas.
#[test]
fn scroll_bar_insets_take_room_where_their_bar_scrolls() {
    same_boxes(include_str!("recorded/scroll_insets.luau"), include_str!("recorded/scroll_insets.txt"), 1);
    same_boxes(include_str!("recorded/scroll_insets_held.luau"), include_str!("recorded/scroll_insets_held.txt"), 1);
    same_boxes(include_str!("recorded/scroll_insets_flow.luau"), include_str!("recorded/scroll_insets_flow.txt"), 1);
    same_boxes(include_str!("recorded/scroll_insets_place.luau"), include_str!("recorded/scroll_insets_place.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_scroll_inset5/2026-12-28-093906-b30ea8, rui_scroll_inset6/2026-12-28-094210-e1bd63 and
/// rui_scroll_inset7/2026-12-28-094709-5ebb3e. The same around what an automatic canvas holds.
#[test]
fn scroll_bar_insets_of_automatic_canvases() {
    same_boxes_but(include_str!("recorded/scroll_insets_grown.luau"), include_str!("recorded/scroll_insets_grown.txt"), include_str!("recorded/scroll_insets_grown.left.txt"), 1);
    same_boxes(include_str!("recorded/scroll_insets_folders.luau"), include_str!("recorded/scroll_insets_folders.txt"), 1);
    same_boxes(include_str!("recorded/scroll_insets_words.luau"), include_str!("recorded/scroll_insets_words.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_flexed/2026-12-28-100120-634e5a and
/// rui_layout_flexed2/2026-12-28-101101-14e8db. Ratios, limits and UIScales on the items of lists with flex.
#[test]
fn ratios_and_limits_hold_what_a_flexible_list_makes_of_its_items() {
    same_boxes(include_str!("recorded/flex_limits.luau"), include_str!("recorded/flex_limits.txt"), 1);
    same_boxes_but(include_str!("recorded/flex_limits_more.luau"), include_str!("recorded/flex_limits_more.txt"), include_str!("recorded/flex_limits_more.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_automatic/2026-12-28-100120-2e614a,
/// rui_layout_asked/2026-12-28-101100-96edeb and rui_layout_around/2026-12-28-102425-ee292d. What an automatic object without children counts its
/// Size against, and the room of the ones in a grid's cells.
#[test]
fn childless_automatic_objects_count_against_their_holders_own_size() {
    same_boxes_but(include_str!("recorded/auto_asked.luau"), include_str!("recorded/auto_asked.txt"), include_str!("recorded/auto_asked.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_asked_more.luau"), include_str!("recorded/auto_asked_more.txt"), include_str!("recorded/auto_asked_more.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_around.luau"), include_str!("recorded/auto_around.txt"), include_str!("recorded/auto_around.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_odd/2026-12-28-103713-94bb81,
/// rui_layout_odd2/2026-12-28-104245-9c7683 and rui_layout_odd3/2026-12-28-104629-267f5f. Labels, lists, grids and limits in
/// automatic frames, one or two of each at a time.
#[test]
fn mixed_automatic_frames() {
    same_boxes_but(include_str!("recorded/auto_mixed.luau"), include_str!("recorded/auto_mixed.txt"), include_str!("recorded/auto_mixed.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_mixed_more.luau"), include_str!("recorded/auto_mixed_more.txt"), include_str!("recorded/auto_mixed_more.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_mixed_grown.luau"), include_str!("recorded/auto_mixed_grown.txt"), include_str!("recorded/auto_mixed_grown.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_odd4/2026-12-28-110455-873caf,
/// rui_layout_odd6/2026-12-28-114529-db71cd and rui_layout_odd7/2026-12-28-114907-caf73b. What boxes count that hold something
/// larger or that a limit or a ratio cut.
#[test]
fn boxes_that_hold_something_larger() {
    same_boxes_but(include_str!("recorded/auto_held.luau"), include_str!("recorded/auto_held.txt"), include_str!("recorded/auto_held.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_past.luau"), include_str!("recorded/auto_past.txt"), include_str!("recorded/auto_past.left.txt"), 1);
    same_boxes_but(include_str!("recorded/auto_cut.luau"), include_str!("recorded/auto_cut.txt"), include_str!("recorded/auto_cut.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_odd5/2026-12-28-111110-815004. Ratios on automatic objects.
#[test]
fn ratios_of_automatic_objects() {
    same_boxes_but(include_str!("recorded/auto_ratios.luau"), include_str!("recorded/auto_ratios.txt"), include_str!("recorded/auto_ratios.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_grows/2026-12-28-125113-1f9623. ScaleWithParentSize in automatic frames.
#[test]
fn boxes_shaped_by_an_automatic_parent() {
    same_boxes_but(include_str!("recorded/auto_shaped.luau"), include_str!("recorded/auto_shaped.txt"), include_str!("recorded/auto_shaped.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_cells/2026-12-28-113125-0dbbc4. Limits and ratios in a grid's cells.
#[test]
fn limits_and_ratios_in_the_cells_of_a_grid() {
    same_boxes_but(include_str!("recorded/grid_limits.luau"), include_str!("recorded/grid_limits.txt"), include_str!("recorded/grid_limits.left.txt"), 1);
}

/// Studio 0.751.0.7511587, two clients: automation/client/rui_layout_parented2/2026-12-28-140447-3539e0 (its "wait" cases into
/// "screenoff"). What is put in a disabled ScreenGui hears nothing of its place before a script reads it.
#[test]
fn a_disabled_screen_is_laid_out_when_it_is_read() {
    let lines = run(
        r#"return function()
            local Gui = Instance.new("ScreenGui")
            Gui.Enabled = false
            local Box = Instance.new("Frame")
            Box.Position = UDim2.fromOffset(10, 5)
            local Fired = 0
            Box:GetPropertyChangedSignal("AbsolutePosition"):Connect(function() Fired += 1 end)
            Box.Parent = Gui
            Gui.Parent = game:GetService("CoreGui")
            task.delay(0.1, function() print(`{Fired} fired, at {Box.AbsolutePosition}`) end)
        end"#,
        1.0,
        0.3,
    );
    assert!(lines[0].ends_with("0 fired, at 10, 5"), "{lines:?}");
}

/// Studio 0.751.0.7511587, two clients each: automation/client/rui_layout_parented2/2026-12-28-140447-3539e0 and
/// rui_layout_parentedtext/2026-12-28-140447-01917b (drawn at 1.5x). A frame that has been laid out goes from each of nine kinds of places
/// to each other: its contents read their AbsolutePosition and TextBounds as the new place has them, and the signal tells of the
/// place drawn (the last number: how often it fired). `left`, the cases that still differ: in a tree held by nothing a label's TextBounds are
/// (0, 0) and then the last ones again, and a SurfaceGui whose part no camera shows is laid out by a read alone.
#[test]
fn what_a_moved_frame_holds_reads_its_new_place() {
    let mut matched: Vec<&str> = Vec::new();
    let mut wrong: Vec<String> = Vec::new();
    for (script, recorded, left, pixel_scale) in [
        (include_str!("recorded/moved_frames.luau"), include_str!("recorded/moved_frames.txt"), include_str!("recorded/moved_frames.left.txt"), 1.0),
        (include_str!("recorded/moved_text.luau"), include_str!("recorded/moved_text.txt"), include_str!("recorded/moved_text.left.txt"), 1.5),
    ] {
        let mut options = Options { mode: "play".into(), pixel_scale, ..Options::default() };
        options.profile.device.topbar_inset = Some(58.0);
        let (lua, engine) = test_script::start(options);
        test_script::begin(&lua, &engine, script, test_script::environment(&lua, &engine));
        scheduler::run_until(&lua, &engine, 1.0).expect("frames");
        let printed = test_script::lines(&engine);
        let here: std::collections::HashMap<&str, &str> = printed.iter().filter_map(|line| line.split_once(": ")?.1.split_once(": ")).collect();
        matched.extend(
            recorded
                .lines()
                .map(|line| line.split_once(": ").unwrap())
                .filter(|(name, want)| here.get(name) == Some(want) && left.lines().any(|case| case == *name))
                .map(|(name, _)| name),
        );
        wrong.extend(
            recorded
                .lines()
                .map(|line| line.split_once(": ").unwrap())
                .filter(|(name, want)| here.get(name) != Some(want) && !left.lines().any(|case| case == *name))
                .map(|(name, want)| format!("{name}\n  Roblox {want}\n  here   {}", here.get(name).unwrap_or(&"nothing"))),
        );
    }
    assert!(wrong.is_empty() && matched.is_empty(), "match now, take them off that list: {matched:?}\n{} differ:\n{}", wrong.len(), wrong.join("\n"));
}

/// Studio 0.751.0.7511587, two clients each: automation/client/rui_layout_spaced/2026-12-28-130558-82d0cd (drawn at 1.5x) and
/// rui_layout_spacedauto/2026-12-28-135240-5bddec (at 1x, sizes only). LineHeight spaces lines apart by a fraction of a pixel, and at
/// 1x a label automatic on Y is as high. (The widths of the Rich ones aren't compared: `StudioText` measures bold runs as regular ones.)
#[test]
fn lines_apart_by_a_line_height() {
    let heights = |values: &str| values.split(' ').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
    let mut wrong: Vec<String> = Vec::new();
    for (recorded, pixel_scale) in [(include_str!("recorded/spaced_lines.txt"), 1.5), (include_str!("recorded/spaced_lines_1x.txt"), 1.0)] {
        let script = include_str!("recorded/spaced_lines.luau");
        let printed = run(&format!("return function(Target)\nlocal Gui = Target\n{script}\nend"), pixel_scale, 0.2);
        let here: std::collections::HashMap<&str, &str> = printed.iter().filter_map(|line| line.split_once(": ")?.1.split_once(": ")).collect();
        let found = recorded
            .lines()
            .map(|line| line.split_once(": ").unwrap())
            .filter(|(name, want)| !here.get(name).is_some_and(|got| got.starts_with(want) || name.ends_with("Rich") && heights(got).starts_with(&heights(want))))
            .map(|(name, want)| format!("{name} at {pixel_scale}x\n  Roblox {want}\n  here   {}", here.get(name).unwrap_or(&"nothing")));
        wrong.extend(found);
    }
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
}

/// Studio 0.751.0.7511587, two rendered clients: automation/client/rui_layout_twice/2026-12-28-095549-bd28d9 (scaleThree, scaleBack). Of
/// several UIScales in an object the first counts alone.
#[test]
fn the_first_uiscale_of_an_object_counts() {
    recorded(
        r#"
        local function Scaled(Name, Scales)
            local Holder = F(Target, Name, UDim2.fromOffset(200, 100))
            for _, Value in Scales do
                local Scale = Instance.new("UIScale")
                Scale.Scale, Scale.Parent = Value, Holder
            end
            return Holder.AbsoluteSize
        end
        Is(Scaled("Three", { 1.25, 0.5, 2 }), 250, 125, "the first of three")
        Is(Scaled("Back", { 1.5, 0.5 }), 300, 150, "the first of two")"#,
    );
}

/// An invisible item with a UIFlexItem is 0 x 0, as any in a list with flex (Studio 0.751, recordings
/// ui-layout/visible-in-layouts/2026-12-17, FlexGrowHidden.C1, and automation/client/rui_layout_flexed/2026-12-28-100120-634e5a)
#[test]
fn an_invisible_flex_item_has_no_size() {
    recorded(
        r#"
        local Holder = F(Target, "Holder", UDim2.fromOffset(400, 40))
        local List = Instance.new("UIListLayout")
        List.FillDirection = Enum.FillDirection.Horizontal
        List.Parent = Holder
        local Hidden, Plain = F(Holder, "A", UDim2.fromOffset(60, 30)), F(Holder, "B", UDim2.fromOffset(60, 30))
        Instance.new("UIFlexItem").Parent = Hidden
        Hidden.Visible, Plain.Visible = false, false
        Is(Hidden.AbsoluteSize, 0, 0, "with a UIFlexItem")
        Is(Plain.AbsoluteSize, 0, 0, "beside it")
        Hidden:Destroy()
        Is(Plain.AbsoluteSize, 60, 30, "in a list without any")"#,
    );
}

/// TextFits counts the height of wrapped, scaled and automatically sized text alone, and wrapped text a MaxSize cuts makes its label
/// as high as the lines it holds (Studio 0.751, recordings ui-text/text-alignment-pixels/2026-12-17, TallOver*, and
/// ui-text/text-autosize/2026-12-17, ShortPadLineX, ThreeMaxWrapY, ThreePadMaxWrapY and ThreeMaxLineY)
#[test]
fn the_height_counts_where_text_wraps_or_sizes_its_label() {
    recorded(
        r#"
        local function Label(Text, Auto, Wrapped, Pad, Max)
            local Made = Instance.new("TextLabel")
            Made.Size, Made.Font, Made.TextSize = UDim2.fromOffset(100, 20), Enum.Font.SourceSans, 18
            Made.Text, Made.TextWrapped, Made.AutomaticSize = Text, Wrapped, Auto
            if Pad then
                local Padding = Instance.new("UIPadding")
                Padding.PaddingTop, Padding.PaddingBottom = UDim.new(0, 4), UDim.new(0, 2)
                Padding.Parent = Made
            end
            if Max then Limit(Made, nil, Max) end
            Made.Parent = Target
            return Made
        end
        local A = Enum.AutomaticSize
        local Three, Max = "One\nTwo lines\nThree", Vector2.new(150, 50)
        assert(Label(Three, A.None, false).TextFits, "three lines in a fixed box 20 high")
        assert(not Label("Auto", A.X, false, true).TextFits, "a line in the 14 px its padding leaves")
        assert(Label("Auto", A.Y, false, true).TextFits)
        Is(Label(Three, A.Y, true, false, Max).AbsoluteSize, 100, 36, "two whole lines")
        Is(Label(Three, A.Y, true, true, Max).AbsoluteSize, 100, 42, "and the padding")
        Is(Label(Three, A.Y, false, false, Max).AbsoluteSize, 100, 50, "unwrapped")"#,
    );
}

/// InsertStyleRule without a priority keeps the rule's own (Studio 0.751, recording ui-style/insert-rule-conditions/2026-12-17)
#[test]
fn a_rule_inserted_without_a_priority_keeps_its_own() {
    recorded(
        r#"
        local Sheet, Rule, New = Instance.new("StyleSheet"), Instance.new("StyleRule"), Instance.new("StyleRule")
        Rule.Priority = 4
        Sheet:InsertStyleRule(Rule)
        Sheet:InsertStyleRule(New)
        assert(Rule.Priority == 4 and New.Priority == 0, `{Rule.Priority} {New.Priority}`)
        Sheet:InsertStyleRule(Rule, 2)
        assert(Rule.Priority == 2, tostring(Rule.Priority))"#,
    );
}

/// A turned object in a turned one in a turned one: each level turns by the whole rotation about its parent's centre as float32
/// keeps it (Studio 0.751, recording ui-layout/rotation-values/2026-12-17, Nest1.Nest2.Nest3.Leaf)
#[test]
fn nested_rotations_turn_about_float32_centres() {
    recorded(
        r#"
        local function Turned(Parent, Position, Size, Anchor, Degrees)
            local Made = F(Parent, "Turned", Size)
            Made.Position, Made.AnchorPoint, Made.Rotation = Position, Anchor, Degrees
            return Made
        end
        local First = Turned(Target, UDim2.fromOffset(840, 340), UDim2.fromOffset(200, 120), Vector2.new(1, 0), 20)
        local Second = Turned(First, UDim2.fromScale(0.75, 0.25), UDim2.fromScale(0.5, 0.5), Vector2.new(0.5, 0.5), -50)
        local Third = Turned(Second, UDim2.fromScale(1, 1), UDim2.fromOffset(30, 30), Vector2.new(1, 1), 100)
        local Leaf = Turned(Third, UDim2.new(), UDim2.fromOffset(10, 10), Vector2.zero, -70)
        assert(Target.AbsolutePosition == Vector2.zero, tostring(Target.AbsolutePosition))
        Is(Second.AbsolutePosition, 747.245239, 358.910217, "second")
        Is(Third.AbsolutePosition, 820.056152, 369.400604, "third")
        Is(Leaf.AbsolutePosition, 836.032898, 366.583466, "fourth")"#,
    );
}

/// In a bare Edit place both the parent assignment and the size reads inside its handler can call back into
/// the script. The scale alternates between adjacent floats once per render (Studio 0.751, fit-phase).
#[test]
fn an_immediate_layout_read_returns_after_its_handlers() {
    let engine = Engine::new(Options::default()).unwrap();
    let em = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).unwrap();
    let source = r#"
        local Gui = Instance.new("ScreenGui", game:GetService("CoreGui"))
        local Outer = Instance.new("Frame", Gui)
        Outer.Size = UDim2.fromOffset(768, 280)
        local Inner = Instance.new("Frame")
        Inner.Size = Outer.Size
        local Scale = Instance.new("UIScale", Inner)
        local Count, Order = 0, {}
        local function Resize()
            Count += 1
            local Id = Count
            local Ratio = Inner.AbsoluteSize.X / (768 * Scale.Scale)
            if Ratio > 0 then
                Scale.Scale = math.min(1, (Outer.AbsoluteSize.X / Ratio) / 1920)
            end
            table.insert(Order, Id)
        end
        local Connection
        local function Listen()
            if Connection then Connection:Disconnect() end
            Connection = Outer:GetPropertyChangedSignal("AbsoluteSize"):Connect(Resize)
            Resize()
        end
        Inner:GetPropertyChangedSignal("AbsoluteSize"):Connect(Resize)
        Inner:GetPropertyChangedSignal("Parent"):Connect(Listen)
        task.defer(Listen)
        Inner.Parent = Outer
        print(table.concat(Order, ","))
        task.defer(function() print(table.concat(Order, ",")) end)
        game:GetService("RunService").PreRender:Connect(function() print(Count, Scale.Scale) end)
    "#;
    let call = em.run("Resize", source).unwrap();
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    for _ in 0..5 {
        em.step(1.0 / 60.0).unwrap();
    }
    let lines: Vec<_> = em.output().into_iter().map(|entry| format!("{}: {}", entry.kind, entry.message)).collect();
    assert_eq!(lines, [
        "print: 2,4,5,3,6,1",
        "print: 2,4,5,3,6,1,8,9,7",
        "print: 9 0.40000003576278687",
        "print: 10 0.4000000059604645",
        "print: 11 0.3999999761581421",
        "print: 12 0.4000000059604645",
        "print: 13 0.3999999761581421",
    ]);
}

/// Runs `source` with a label whose UIScale its own change signals can write (Text, Scale) and `Wait(Frames)`, for 40 frames;
/// its lines.
fn feedback(source: &str) -> Vec<String> {
    let source = format!(
        r#"
        return function(Target)
            local Text = Instance.new("TextLabel")
            Text.Size = UDim2.fromOffset(200, 50)
            Text.TextSize = 20
            Text.Font = Enum.Font.SourceSans
            Text.Text = "A label that scales"
            local Scale = Instance.new("UIScale")
            Scale.Parent = Text
            Text.Parent = Target
            local function Wait(Frames) for _ = 1, Frames do task.wait() end end
            task.spawn(function()
                Wait(3)
                {source}
            end)
        end"#
    );
    run(&source, 1.0, 40.0 / 60.0)
}

/// A handler of TextBounds and AbsoluteSize that scales its label again never settles: each read lays the label out and raises
/// both signals, TextBounds (whole pixels) only at some of the steps, so the runs grow by less than twice a round. The frame
/// ends all the same, and the run goes on. (The script stops itself at 20,000 runs: without a bound on the layout's rounds one
/// frame runs them all.)
#[test]
fn a_layout_that_its_own_signals_change_again_ends_its_frame() {
    let lines = feedback(
        r#"
        local Calls, Most, Before = 0, 0, 0
        local function Again()
            if Calls >= 20000 then return end
            Calls += 1
            Scale.Scale = 1 + Calls % 1000 * 0.006
            local _ = Text.TextBounds, Text.AbsoluteSize
        end
        Text:GetPropertyChangedSignal("TextBounds"):Connect(Again)
        Text:GetPropertyChangedSignal("AbsoluteSize"):Connect(Again)
        Again()
        for _ = 1, 20 do
            task.wait()
            Most = math.max(Most, Calls - Before)
            Before = Calls
        end
        print(if Most < 1000 then "bounded" else `{Most} runs in a frame`)"#,
    );
    assert!(lines.contains(&"print: bounded".to_string()), "{:#?}", &lines[..lines.len().min(5)]);
}

/// A frame's first 100 reads of one object's layout lay its change out, those that find nothing changed included; a later one reads
/// the last layout, and the next frame's has the change. Another object has reads of its own, and a changed text is always measured
/// (Studio 0.751, client and server: tools/parity/probes/gui_layout_read_limit.luau).
#[test]
fn an_objects_first_hundred_reads_in_a_frame_lay_it_out() {
    let lines = feedback(
        r#"
        local function Fresh(Object, Clean)
            for _ = 1, Clean do local _ = Object.AbsolutePosition end
            for N = 1, 260 do
                Object.Size = UDim2.fromOffset(1000 + N, 400)
                if Object.AbsoluteSize.X ~= 1000 + N then return N - 1 end
            end
            return "all"
        end
        Scale.Parent = nil
        local Other = Instance.new("Frame")
        Other.Parent = Target
        Wait(1)
        print("own", Fresh(Text, 0), Fresh(Other, 40))
        local Measured = true
        for N = 1, 20 do
            Text.Text = if N % 2 == 1 then "a\nb" else "a"
            Measured = Measured and (Text.TextBounds.Y > 30) == (N % 2 == 1)
        end
        print("text", Measured)
        Wait(1)
        print("next", Text.AbsoluteSize.X, Other.AbsoluteSize.X)"#,
    );
    for expected in ["print: own 100 60", "print: text true", "print: next 1101 1061"] {
        assert!(lines.contains(&expected.to_string()), "{expected}: {lines:#?}");
    }
}

/// A layout that settles after some steps of its own signals ends where it did: the last step's values, read and signalled
#[test]
fn a_layout_that_settles_by_its_own_signals_keeps_its_last_values() {
    for steps in [1, 3, 10] {
        let lines = feedback(&format!(
            r#"
            local Calls = 0
            Text:GetPropertyChangedSignal("AbsoluteSize"):Connect(function()
                if Calls >= {steps} then return end
                Calls += 1
                Scale.Scale = 1 + Calls * 0.1
                local _ = Text.AbsoluteSize
            end)
            Scale.Scale = 0.5
            Wait(20)
            print(Calls, math.round(Text.AbsoluteSize.X), math.round(Text.AbsoluteSize.Y))"#
        ));
        let expected = format!("print: {steps} {} {}", 200 + steps * 20, 50 + steps * 5);
        assert!(lines.contains(&expected), "{expected}: {lines:#?}");
    }
}

/// A turned object's children: their AbsolutePosition is reached from its centre in float32 steps, the degrees turned to radians
/// in float32 first (Studio 0.751, recordings ui-draw/rotation-nested and clips-descendants, ui-layout/rotation-values)
#[test]
fn a_turned_objects_children_are_placed_in_float32() {
    recorded(
        r#"
        local function Turned(Parent, X, Y, W, H, Degrees)
            local Made = F(Parent, "Turned", UDim2.fromOffset(W, H))
            Made.Position, Made.Rotation = UDim2.fromOffset(X, Y), Degrees
            return Made
        end
        Is(Turned(Turned(Target, 210, 50, 100, 60, 15), 0, 0, 16, 16, 0).AbsolutePosition, 217.125137, 39.8792343, "15")
        Is(Turned(Turned(Target, 280, 270, 160, 100, 370), 125, 75, 30, 20, 0).AbsolutePosition, 398.010773, 354.887177, "370")
        Is(Turned(Turned(Target, 520, 270, 160, 100, 720.5), 125, 75, 30, 20, 0).AbsolutePosition, 644.692261, 345.522247, "720.5")
        local Overhang = Turned(Turned(Target, 470, 200, 140, 90, 20), 80, 50, 100, 70, 0)
        Is(Overhang.AbsolutePosition, 532.700745, 268.108917, "20")"#,
    );
}

/// Studio 0.751.0.7511587, two rendered clients per recording, automation/client/nested-list-sizes/20261224T004808
/// and nested-list-{axes/20261224T005015, flex/20261224T005301, basis/20261224T005355}. Each expectation
/// gives the parent, row and last item. Both copies of a duplicated row must have the same size.
#[test]
fn automatic_lists_measure_nested_items_in_the_available_cross_axis() {
    let lines = run(
        r#"
        return function(Target)
            local function Frame(parent, size, auto, class)
                local f = Instance.new(class or "Frame")
                f.Size = size
                f.AutomaticSize = Enum.AutomaticSize[auto or "None"]
                f.Parent = parent
                return f
            end
            local function List(parent, horizontal, gap)
                local list = Instance.new("UIListLayout", parent)
                list.FillDirection = horizontal and Enum.FillDirection.Horizontal or Enum.FillDirection.Vertical
                list.Padding = UDim.new(0, gap or 0)
                return list
            end
            local function Pad(parent)
                local pad = Instance.new("UIPadding", parent)
                pad.PaddingLeft, pad.PaddingRight = UDim.new(0, 7), UDim.new(0, 13)
            end
            local function Cap(parent)
                Instance.new("UISizeConstraint", parent).MaxSize = Vector2.new(180, 400)
            end
            local function Size(f)
                local v = f.AbsoluteSize
                return string.format("%gx%g", v.X, v.Y)
            end
            local function Check(name, o, expected)
                local container = Frame(Target, UDim2.fromOffset(250, 200), nil, o.scroll and "ScrollingFrame")
                if o.scroll then container.CanvasSize = UDim2.fromOffset(250, 200) end
                local parent = Frame(container, UDim2.fromOffset(o.w or 0, o.h or 0), o.auto or "XY")
                if not o.bare then List(parent, o.flip, o.gap) end
                if o.pad then Pad(parent) end
                if o.cap then Cap(parent) end

                local span = o.scale or 1
                local box = o.flip and UDim2.new(0, 0, span, 0) or UDim2.new(span, o.offset or 0, 0, o.plain and 20 or o.rowH or 0)
                local row = Frame(parent, box, (o.plain or o.static) and "None" or o.flip and "X" or "Y")
                if o.rpad then Pad(row) end
                if o.rcap then Cap(row) end
                local item
                if not o.plain then
                    local holder = row
                    if o.deep then
                        List(row, false)
                        holder = Frame(row, UDim2.fromScale(1, 0), "Y")
                    end
                    if not o.unlisted then
                        local list = List(holder, not o.flip and not o.vertical, o.space)
                        if o.fillList then list.HorizontalFlex = Enum.UIFlexAlignment.Fill end
                    end
                    if not o.solo then Frame(holder, UDim2.fromOffset(16, 16)) end
                    local share, extra = o.share or 1, o.extra or 0
                    if o.flip then
                        item = Frame(holder, UDim2.new(0, 14, share, extra))
                    elseif o.fixed then
                        item = Frame(holder, UDim2.new(share, extra, 0, 14))
                    else
                        item = Frame(holder, UDim2.new(share, extra, 0, 0), "Y", "TextLabel")
                        item.Font, item.TextSize, item.Text = Enum.Font.BuilderSans, 14, "Row"
                    end
                    if not o.noFlex then
                        local flex = Instance.new("UIFlexItem", item)
                        flex.FlexMode = Enum.UIFlexMode[o.flex or "Shrink"]
                        if o.flex == "Custom" then flex.GrowRatio, flex.ShrinkRatio = 1, 1 end
                    end
                end
                local other
                if o.two then
                    other = row:Clone()
                    other.Parent = parent
                end
                local actual = Size(parent) .. " " .. Size(row) .. (item and " " .. Size(item) or "")
                if actual ~= expected then print(name, actual, "expected", expected) end
                if other and other.AbsoluteSize ~= row.AbsoluteSize then print(name, Size(other)) end
                container:Destroy()
            end
            Check("shrink", {}, "250x16 250x16 234x14")
            Check("solo", {solo = true}, "250x14 250x14 250x14")
            Check("overflow", {noFlex = true}, "266x16 266x16 266x14")
            Check("plain", {plain = true}, "250x20 250x20")
            Check("bare", {plain = true, bare = true}, "0x20 0x20")
            Check("horizontal", {flip = true}, "16x200 16x200 14x184")
            Check("horizontalOverflow", {flip = true, noFlex = true}, "16x216 16x216 14x216")
            Check("x", {auto = "X", h = 60}, "250x60 250x16 234x14")
            Check("y", {auto = "Y", w = 120}, "120x16 120x16 104x14")
            Check("two", {two = true, gap = 9}, "250x41 250x16 234x14")
            Check("space", {space = 6}, "250x16 250x16 228x14")
            Check("spaceOverflow", {space = 6, noFlex = true}, "272x16 272x16 272x14")
            Check("pad", {pad = true}, "250x16 230x16 214x14")
            Check("rowPad", {rpad = true}, "250x16 250x16 214x14")
            Check("cap", {cap = true}, "180x16 180x16 164x14")
            Check("rowCap", {rcap = true}, "180x16 180x16 164x14")
            Check("deep", {deep = true}, "250x16 250x16 234x14")
            Check("grow", {flex = "Grow"}, "266x16 266x16 266x14")
            Check("fill", {flex = "Fill"}, "250x16 250x16 234x14")
            Check("custom", {flex = "Custom"}, "250x16 250x16 234x14")
            Check("scroll", {scroll = true}, "250x16 250x16 234x14")
            Check("half", {scale = 0.5}, "125x16 62.5x16 46.5x14")
            Check("offset", {offset = -30}, "220x16 190x16 174x14")
            Check("halfLabel", {share = 0.5}, "141x16 141x16 70.5x14")
            Check("small", {share = 0, extra = 24}, "40x16 40x16 24x14")
            Check("fixed", {fixed = true}, "250x16 250x16 234x14")
            Check("fixedOverflow", {fixed = true, noFlex = true}, "266x16 266x16 266x14")
            Check("unlisted", {unlisted = true}, "250x16 250x16 250x14")
            Check("vertical", {vertical = true}, "250x30 250x30 250x14")
            Check("horizontalSmall", {flip = true, share = 0, extra = 24}, "16x40 16x40 14x24")
            Check("horizontalHalf", {flip = true, scale = 0.5}, "16x100 16x50 14x34")
            Check("horizontalHalfChild", {flip = true, share = 0.5}, "16x116 16x116 14x58")
            Check("horizontalUnlisted", {flip = true, unlisted = true}, "16x200 16x200 14x200")
            Check("unlistedHalf", {unlisted = true, share = 0.5}, "125x16 125x16 62.5x14")
            Check("unlistedFixed", {unlisted = true, fixed = true}, "250x16 250x16 250x14")
            Check("static", {static = true, fixed = true}, "0x0 0x0 0x14")
            Check("staticSmall", {static = true, share = 0, extra = 24, fixed = true}, "0x0 0x0 0x14")
            Check("staticOverflow", {static = true, noFlex = true, fixed = true}, "266x0 266x0 266x14")
            Check("smallGrow", {share = 0, extra = 24, flex = "Grow"}, "40x16 40x16 24x14")
            Check("smallFill", {share = 0, extra = 24, flex = "Fill"}, "40x16 40x16 24x14")
            Check("capOverflow", {rcap = true, noFlex = true}, "180x16 180x16 180x14")
            Check("deepOverflow", {deep = true, noFlex = true}, "266x16 266x16 266x14")
            Check("deepSmall", {deep = true, share = 0, extra = 24}, "40x16 40x16 24x14")
            Check("tooWide", {share = 0, extra = 320, noFlex = true}, "336x16 336x16 320x14")
            Check("staticHeight", {static = true, rowH = 20, fixed = true}, "0x20 0x20 0x14")
            Check("staticHeightSmall", {static = true, rowH = 20, fixed = true, share = 0, extra = 24}, "0x20 0x20 0x14")
            Check("staticText", {static = true, rowH = 20}, "0x20 0x20 0x14")
            Check("staticGrow", {static = true, rowH = 20, fixed = true, flex = "Grow"}, "0x20 0x20 0x14")
            Check("staticUnlisted", {static = true, rowH = 20, fixed = true, unlisted = true}, "250x20 250x20 250x14")
            Check("staticNoFlex", {static = true, rowH = 20, fixed = true, noFlex = true}, "266x20 266x20 266x14")
            Check("staticHalf", {static = true, rowH = 20, fixed = true, share = 0.5}, "0x20 0x20 0x14")
            Check("fixedGrow", {fixed = true, share = 0, extra = 24, flex = "Grow"}, "40x16 40x16 24x14")
            Check("halfGrow", {share = 0.5, flex = "Grow"}, "141x16 141x16 125x14")
            Check("halfFill", {share = 0.5, flex = "Fill"}, "141x16 141x16 125x14")
            Check("wideShrink", {share = 0, extra = 320}, "250x16 250x16 234x14")
            Check("staticWide", {static = true, rowH = 20, fixed = true, share = 0, extra = 320}, "0x20 0x20 0x14")
            Check("staticSolo", {static = true, rowH = 20, fixed = true, solo = true}, "0x20 0x20 0x14")
            Check("fixedSmall", {fixed = true, share = 0, extra = 24}, "40x16 40x16 24x14")
            Check("staticBase", {static = true, rowH = 20, w = 60}, "60x20 60x20 44x14")
            Check("staticOffset", {static = true, rowH = 20, offset = 22}, "44x20 44x20 28x14")
            Check("staticAutoX", {static = true, rowH = 20, auto = "X", h = 60}, "0x60 0x20 0x14")
            Check("staticVertical", {static = true, rowH = 20, vertical = true}, "0x20 0x20 0x4")
            Check("staticListFlex", {static = true, rowH = 20, noFlex = true, fillList = true}, "0x20 0x20 0x14")
            Check("staticNone", {static = true, rowH = 20, flex = "None"}, "0x20 0x20 0x14")
            Check("autoHeight", {rowH = 20}, "250x20 250x20 234x14")
            Check("autoListFlex", {noFlex = true, fillList = true}, "250x16 250x16 234.962x14")
            Check("staticListOnly", {static = true, rowH = 20, noFlex = true, share = 0, extra = 24}, "40x20 40x20 24x14")
            Check("staticPad", {static = true, rowH = 20, rpad = true}, "20x20 20x20 0x14")
            Check("staticDeep", {static = true, rowH = 20, deep = true}, "250x20 250x20 234x14")
            Check("halfGrowDeep", {deep = true, share = 0.5, flex = "Grow"}, "141x16 141x16 125x14")
        end
        "#,
        1.0,
        0.1,
    );
    assert!(lines.is_empty(), "{lines:#?}");
}

/// Without a host's fonts, rich text is measured as what its markup shows (ContentText's reading, gui/rich_text): a `<br/>` starts a
/// line, a numeric character reference is its character, and markup a client rejects shows, and measures, as it is written.
#[test]
fn rich_text_measures_what_its_markup_shows() {
    documented(
        r#"
        local function Bounds(Text, Rich)
            local L = Instance.new("TextLabel")
            L.TextSize = 20
            L.RichText = Rich
            L.Text = Text
            L.Size = UDim2.fromOffset(400, 200)
            L.Parent = Target
            return L.TextBounds
        end
        for _, Case in { { "A<br/>W", "A\nW" }, { "<b>AW", "<b>AW" }, { "&#66;&lt;", "B<" }, { "<u>AW</u>", "AW" }, { "1 < 2", "1 < 2" } } do
            local Rich, Plain = Bounds(Case[1], true), Bounds(Case[2], false)
            assert(Rich == Plain, `{Case[1]}: {Rich}, not {Plain}`)
        end"#,
    );
}

/// OpenTypeFeaturesError on the frame of a write reads what it read before, a clone's too, whose string no script wrote; a string a
/// style gives has its error read as the label's own has.
#[test]
fn a_copied_or_styled_opentype_string_has_its_error() {
    let lines = run(
        r#"return function(Target)
            local Label = Instance.new("TextLabel")
            Label.OpenTypeFeatures = "abcd"
            local Copy = Label:Clone()
            Copy.Parent = Target
            print(Copy.OpenTypeFeaturesError)
            Copy.OpenTypeFeatures = "zero"
            print(Copy.OpenTypeFeaturesError)
            task.wait(0.1)
            print(Copy.OpenTypeFeaturesError)
            Copy.OpenTypeFeatures = "zero[1]"
            task.wait(0.1)
            Copy:ResetPropertyToDefault("OpenTypeFeatures")
            print(Copy.OpenTypeFeaturesError)
            task.wait(0.1)
            print(Copy.OpenTypeFeaturesError)
            local Sheet, Rule, Link = Instance.new("StyleSheet"), Instance.new("StyleRule"), Instance.new("StyleLink")
            Rule.Selector = "TextLabel"
            Rule:SetProperty("OpenTypeFeatures", "abcd")
            Rule.Parent = Sheet
            Sheet.Parent = game:GetService("ReplicatedStorage")
            Link.StyleSheet = Sheet
            Link.Parent = Target.Parent
            task.wait(0.1)
            print(Copy.OpenTypeFeaturesError)
        end"#,
        1.0,
        1.0,
    );
    let (wrong, partial) = ("Unsupported feature: abcd", "Partial feature enabling not supported.");
    assert_eq!(lines, [wrong, wrong, "", partial, "", wrong].map(|text| format!("print: {text}")));
}

/// What stands in the fixed canvas of a ScrollingFrame that grew to what it holds (AutomaticSize) sizes against the frame as it is in the
/// end, on Y as on X (tools/parity/probes/gui_grown_scroll.luau has the recorded cases, a list's gaps among them).
#[test]
fn a_grown_scrolling_frames_children_size_against_it() {
    documented(
        r#"
        local Holder = Instance.new("Frame")
        Holder.Size = UDim2.fromOffset(200, 100)
        Holder.Parent = Target
        local Scroll = Instance.new("ScrollingFrame")
        Scroll.Size = UDim2.fromOffset(200, 0)
        Scroll.AutomaticSize = Enum.AutomaticSize.Y
        Scroll.CanvasSize = UDim2.fromOffset(0, 400)
        Scroll.Parent = Holder
        local Tall = Instance.new("Frame")
        Tall.Size = UDim2.fromOffset(20, 200)
        Tall.Parent = Scroll
        local Half = Instance.new("Frame")
        Half.Size = UDim2.new(0, 50, 0.5, 0)
        Half.Parent = Scroll
        assert(Scroll.AbsoluteCanvasSize.Y == 400 and Half.AbsoluteSize.Y == 100, `{Scroll.AbsoluteCanvasSize} {Half.AbsoluteSize}`)"#,
    );
}
