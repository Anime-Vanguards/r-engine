-- How many reads of a layout property lay a changed GUI out in one frame. Each case writes a property and reads what the layout
-- makes of it, up to LOOPS times in a row without yielding, and says how many reads were fresh before the first stale one ("all":
-- none was stale), then what the stale read gave and what the next frame's read gives. Cases: the loop in a thread, a deferred
-- thread, frame event handlers, a BindableEvent's handler, a plain property's handler and a layout signal's; after reads that
-- had nothing to lay out, of the same object and others; two loops in one frame; and each layout property.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local LOOPS = 260
local Client = RunService:IsClient()
local Holder: Instance = if Client then Players.LocalPlayer:WaitForChild("PlayerGui") else workspace
P.sync()

local function Screen()
	local Gui = Instance.new("ScreenGui")
	Gui.ResetOnSpawn = false
	Gui.Parent = Holder
	return Gui
end
local function Frame(Parent)
	local Box = Instance.new("Frame")
	Box.Size = UDim2.fromOffset(50, 50)
	Box.Parent = Parent
	return Box
end

-- What a loop works on: Write(N) changes the layout, Read() gives a number that is N when it is fresh
local function SizeOf(Box)
	return {
		Write = function(N)
			Box.Size = UDim2.fromOffset(1000 + N, 50)
		end,
		Read = function()
			return Box.AbsoluteSize.X - 1000
		end,
	}
end
local function Loop(Subject, Times)
	for N = 1, Times do
		Subject.Write(N)
		local Got = Subject.Read()
		if Got ~= N then
			return `{N - 1} then {P.num(Got)}`
		end
	end
	return `all {Times}`
end

-- Runs Body once in the context named; the case ends three frames later
local Contexts = {}
function Contexts.thread(Body)
	P.sync()
	Body()
end
function Contexts.defer(Body)
	P.sync()
	task.defer(Body)
end
for _, Name in if Client then { "PreRender", "RenderStepped", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } else { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	Contexts[Name] = function(Body)
		P.sync();
		(RunService :: any)[Name]:Once(Body)
	end
end
function Contexts.bindable(Body)
	P.sync()
	local Event = Instance.new("BindableEvent")
	Event.Event:Once(Body)
	Event:Fire()
end
function Contexts.property(Body)
	P.sync()
	local Box = Instance.new("Frame")
	Box:GetPropertyChangedSignal("Name"):Once(Body)
	Box.Name = "Changed"
end
-- (a layout signal's handler; the GUI it belongs to holds nothing else. Read once: a server lays out only what scripts read)
function Contexts.layout(Body)
	local Gui = Screen()
	local Box = Frame(Gui)
	local _ = Box.AbsoluteSize
	P.sync()
	P.sync()
	Box:GetPropertyChangedSignal("AbsoluteSize"):Once(Body)
	Box.Size = UDim2.fromOffset(60, 60)
end
-- (a BindableEvent fired by a layout signal's handler)
Contexts["layout-bindable"] = function(Body)
	Contexts.layout(function()
		local Event = Instance.new("BindableEvent")
		Event.Event:Once(Body)
		Event:Fire()
	end)
end
-- (a thread a layout signal's handler spawned)
Contexts["layout-spawn"] = function(Body)
	Contexts.layout(function()
		task.spawn(Body)
	end)
end

local function Case(Label, Context, Make, Before)
	local Gui = Screen()
	local Subject = Make(Gui)
	Subject.Write(0)
	for _ = 1, 3 do
		Subject.Read()
		task.wait()
	end
	local Result = "never ran"
	local First
	Contexts[Context](function()
		if Before then
			First = Before(Gui, Subject)
		end
		Result = Loop(Subject, LOOPS)
	end)
	for _ = 1, 4 do
		task.wait()
	end
	local Later = Subject.Read()
	print(`{Label} in {Context}:{if First then ` {First} |` else ""} {Result}, later {P.num(Later)}`)
	Gui:Destroy()
end
local function Size(Gui)
	return SizeOf(Frame(Gui))
end

-- 1. where the loop runs
for _, Context in if Client
	then { "thread", "defer", "PreRender", "RenderStepped", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat", "bindable", "property", "layout", "layout-bindable", "layout-spawn" }
	else { "thread", "defer", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat", "bindable", "property", "layout", "layout-bindable", "layout-spawn" }
do
	Case("size", Context, Size)
end

-- 2. reads before the loop, which find nothing to lay out: of the same property, another one, another object of the GUI, an
-- object of another GUI; and changed ones of another GUI
for _, Context in { "thread", "layout" } do
	Case("after 40 clean reads", Context, Size, function(_, Subject)
		for _ = 1, 40 do
			Subject.Read()
		end
		return nil
	end)
	Case("after 40 clean position reads", Context, Size, function(Gui)
		local Box = Gui:FindFirstChildOfClass("Frame")
		for _ = 1, 40 do
			local _ = Box.AbsolutePosition
		end
		return nil
	end)
	Case("after 40 clean reads of its ScreenGui", Context, Size, function(Gui)
		for _ = 1, 40 do
			local _ = Gui.AbsoluteSize
		end
		return nil
	end)
	Case("after 40 writes unread", Context, Size, function(_, Subject)
		for N = 1, 40 do
			Subject.Write(N + 500)
		end
		return nil
	end)
	Case("after 40 changed reads of another GUI", Context, Size, function()
		local Other = Screen()
		local Got = Loop(SizeOf(Frame(Other)), 40)
		Other:Destroy()
		return Got
	end)
	Case("after 40 changed reads of another object", Context, Size, function(Gui)
		return Loop(SizeOf(Frame(Gui)), 40)
	end)
	Case("after a full loop on another GUI", Context, Size, function()
		local Other = Screen()
		local Got = Loop(SizeOf(Frame(Other)), LOOPS)
		Other:Destroy()
		return Got
	end)
end

-- 3. two loops of 60 in one frame: two handlers of one layout signal, and a frame event's handler before a layout signal's
do
	local Gui, Trigger = Screen(), nil
	Trigger = Frame(Gui)
	local _ = Trigger.AbsoluteSize
	local One, Two = SizeOf(Frame(Screen())), SizeOf(Frame(Screen()))
	P.sync()
	P.sync()
	local Got = {}
	for Index, Subject in { One, Two } do
		Trigger:GetPropertyChangedSignal("AbsoluteSize"):Once(function()
			Got[Index] = Loop(Subject, 60)
		end)
	end
	Trigger.Size = UDim2.fromOffset(60, 60)
	for _ = 1, 4 do
		task.wait()
	end
	print("two handlers of 60:", Got[2], "|", Got[1])
	local First, Second
	for _, Name in { "PostSimulation", "Heartbeat" } do
		First, Second = nil, nil
		P.sync();
		(RunService :: any)[Name]:Once(function()
			First = Loop(One, 60)
			Trigger:GetPropertyChangedSignal("AbsoluteSize"):Once(function()
				Second = Loop(Two, 60)
			end)
			Trigger.Size = UDim2.fromOffset(if Name == "Heartbeat" then 80 else 70, 60)
		end)
		for _ = 1, 4 do
			task.wait()
		end
		print(Name, "60, then a layout handler's 60:", First, "|", Second)
	end
	-- two layout signals' flushes in a frame: the first raised by a read in Heartbeat, the second by the frame's own layout
	local Other = Frame(Gui)
	P.sync()
	First, Second = nil, nil
	RunService.Heartbeat:Once(function()
		Other:GetPropertyChangedSignal("AbsoluteSize"):Once(function()
			First = Loop(One, 60)
			Trigger:GetPropertyChangedSignal("AbsoluteSize"):Once(function()
				Second = Loop(Two, 60)
			end)
			Trigger.Size = UDim2.fromOffset(90, 60)
		end)
		Other.Size = UDim2.fromOffset(70, 70)
		local _ = Other.AbsoluteSize
	end)
	for _ = 1, 4 do
		task.wait()
	end
	print("two flushes of 60:", First, "|", Second)
end

-- 4. each layout property
local function Label(Gui)
	local Text = Instance.new("TextLabel")
	Text.Size = UDim2.fromOffset(400, 2000)
	Text.TextSize = 10
	Text.Font = Enum.Font.SourceSans
	Text.Parent = Gui
	return Text
end
local Properties = {
	{ "AbsolutePosition", function(Gui)
		local Box = Frame(Gui)
		return { Write = function(N) Box.Position = UDim2.fromOffset(N, 0) end, Read = function() return Box.AbsolutePosition.X end }
	end },
	{ "AbsoluteRotation", function(Gui)
		local Box = Frame(Gui)
		return { Write = function(N) Box.Rotation = N end, Read = function() return Box.AbsoluteRotation end }
	end },
	{ "TextFits", function(Gui)
		local Text, Now = Label(Gui), 0
		Text.Text = "Fits or not"
		return {
			Write = function(N)
				Now = N
				Text.Size = UDim2.fromOffset(if N % 2 == 1 then 4 else 400, 50)
			end,
			Read = function()
				return if Text.TextFits == (Now % 2 == 0) then Now else -1
			end,
		}
	end },
	{ "TextBounds", function(Gui)
		local Text, Now = Label(Gui), 0
		return {
			Write = function(N)
				Now = N
				Text.Text = if N % 2 == 1 then "a\nb" else "a"
			end,
			Read = function()
				return if (Text.TextBounds.Y > 15) == (Now % 2 == 1) then Now else -1
			end,
		}
	end },
	{ "AbsoluteContentSize", function(Gui)
		local Box = Frame(Gui)
		local List = Instance.new("UIListLayout")
		List.Parent = Box
		local Row = Frame(Box)
		return { Write = function(N) Row.Size = UDim2.fromOffset(10, N) end, Read = function() return List.AbsoluteContentSize.Y end }
	end },
	{ "AbsoluteCellSize", function(Gui)
		local Box = Frame(Gui)
		local Grid = Instance.new("UIGridLayout")
		Grid.Parent = Box
		Frame(Box)
		return { Write = function(N) Grid.CellSize = UDim2.fromOffset(N, 10) end, Read = function() return Grid.AbsoluteCellSize.X end }
	end },
	{ "AbsoluteCanvasSize", function(Gui)
		local Box = Instance.new("ScrollingFrame")
		Box.Size = UDim2.fromOffset(100, 100)
		Box.Parent = Gui
		return { Write = function(N) Box.CanvasSize = UDim2.fromOffset(0, 200 + N) end, Read = function() return Box.AbsoluteCanvasSize.Y - 200 end }
	end },
	{ "AbsoluteWindowSize", function(Gui)
		local Box = Instance.new("ScrollingFrame")
		Box.CanvasSize = UDim2.new()
		Box.Parent = Gui
		return { Write = function(N) Box.Size = UDim2.fromOffset(100 + N, 100) end, Read = function() return Box.AbsoluteWindowSize.X - 100 end }
	end },
	{ "CanvasPosition", function(Gui)
		local Box = Instance.new("ScrollingFrame")
		Box.Size = UDim2.fromOffset(100, 100)
		Box.Parent = Gui
		return {
			Write = function(N)
				Box.CanvasSize = UDim2.fromOffset(0, 100 + N)
				Box.CanvasPosition = Vector2.new(0, 5000)
			end,
			Read = function()
				return Box.CanvasPosition.Y
			end,
		}
	end },
}
for _, Property in Properties do
	if Client or (Property[1] ~= "TextBounds" and Property[1] ~= "TextFits") then
		for _, Context in { "thread", "layout" } do
			Case(Property[1], Context, Property[2])
		end
	end
end
