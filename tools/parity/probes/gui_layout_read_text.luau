-- What counts toward the reads of one object's layout that lay a changed GUI out in a frame (gui_layout_read_limit), and what is
-- fresh past them: TextBounds and TextFits after a change of the text, of the box and of a UIScale; a layout's own properties
-- beside its container's; CanvasPosition read and written; ApplyLayout. Then where in the frame the count starts again, how many
-- signals a loop past it raises, and handlers of TextBounds that change the text again.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local LOOPS = 260
local CAP = 3000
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
local function Label(Parent)
	local Text = Instance.new("TextLabel")
	Text.Size = UDim2.fromOffset(400, 400)
	Text.TextSize = 20
	Text.Font = Enum.Font.SourceSans
	Text.Text = "a"
	Text.Parent = Parent
	return Text
end
local function SizeOf(Box)
	return function(N)
		Box.Size = UDim2.fromOffset(1000 + N, 50)
	end, function(N)
		return Box.AbsoluteSize.X == 1000 + N
	end
end
-- How many changes in a row read fresh
local function Loop(Write, Fresh, Times)
	for N = 1, Times do
		Write(N)
		if not Fresh(N) then
			return tostring(N - 1)
		end
	end
	return "all " .. Times
end
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end

-- 1. the text's properties after each kind of change. An odd step and an even one differ in what the property reads.
local function Odd(N)
	return N % 2 == 1
end
local TextCases = {
	{ "TextBounds after Text", function(Text)
		return function(N) Text.Text = if Odd(N) then "a\nb" else "a" end, function(N) return (Text.TextBounds.Y > 30) == Odd(N) end
	end },
	{ "TextBounds after TextSize", function(Text)
		return function(N) Text.TextSize = if Odd(N) then 40 else 20 end, function(N) return (Text.TextBounds.Y > 30) == Odd(N) end
	end },
	{ "TextBounds after UIScale", function(Text)
		local Scale = Instance.new("UIScale")
		Scale.Parent = Text
		return function(N) Scale.Scale = if Odd(N) then 2 else 1 end, function(N) return (Text.TextBounds.Y > 30) == Odd(N) end
	end },
	{ "TextBounds after Size", function(Text)
		Text.TextWrapped = true
		Text.Text = "some words here that wrap"
		return function(N) Text.Size = UDim2.fromOffset(if Odd(N) then 60 else 400, 400) end, function(N) return (Text.TextBounds.Y > 30) == Odd(N) end
	end },
	{ "TextFits after Text", function(Text)
		Text.Size = UDim2.fromOffset(60, 50)
		return function(N) Text.Text = if Odd(N) then "a long line that cannot fit" else "a" end, function(N) return Text.TextFits ~= Odd(N) end
	end },
	{ "AbsoluteSize after Text", function(Text)
		Text.Size = UDim2.new()
		Text.AutomaticSize = Enum.AutomaticSize.XY
		return function(N) Text.Text = if Odd(N) then "a\nb" else "a" end, function(N) return (Text.AbsoluteSize.Y > 30) == Odd(N) end
	end },
	{ "TextBounds after Text, AutomaticSize", function(Text)
		Text.Size = UDim2.new()
		Text.AutomaticSize = Enum.AutomaticSize.XY
		return function(N) Text.Text = if Odd(N) then "a\nb" else "a" end, function(N) return (Text.TextBounds.Y > 30) == Odd(N) end
	end },
}
for _, Entry in TextCases do
	local Gui = Screen()
	local Text = Label(Gui)
	local Write, Fresh = Entry[2](Text)
	Write(2)
	for _ = 1, 3 do
		local _ = Text.TextBounds
		task.wait()
	end
	P.sync()
	local Signals = 0
	Text:GetPropertyChangedSignal(string.match(Entry[1], "^%a+") :: any):Connect(function()
		Signals += 1
	end)
	local Got = Loop(Write, Fresh, LOOPS)
	Frames(4)
	print(`{Entry[1]}: {Got}, {Signals} signals`)
	Gui:Destroy()
end

-- 2. what else counts: Before runs, then a loop of one object's size
local function After(Name, Make)
	local Gui = Screen()
	local Box, Before = Make(Gui)
	for _ = 1, 3 do
		local _ = Box.AbsoluteSize
		task.wait()
	end
	P.sync()
	Before()
	local Write, Fresh = SizeOf(Box)
	print(`size after {Name}: {Loop(Write, Fresh, LOOPS)}`)
	Frames(3)
	Gui:Destroy()
end
After("40 clean TextBounds reads", function(Gui)
	local Text = Label(Gui)
	return Text, function()
		for _ = 1, 40 do
			local _ = Text.TextBounds
		end
	end
end)
After("40 TextBounds reads of changed text", function(Gui)
	local Text = Label(Gui)
	return Text, function()
		for N = 1, 40 do
			Text.Text = if Odd(N) then "a\nb" else "a"
			local _ = Text.TextBounds
		end
	end
end)
After("40 reads of its list's AbsoluteContentSize", function(Gui)
	local Box = Frame(Gui)
	local List = Instance.new("UIListLayout")
	List.Parent = Box
	Frame(Box)
	return Box, function()
		for _ = 1, 40 do
			local _ = List.AbsoluteContentSize
		end
	end
end)
After("40 ApplyLayout calls of its list", function(Gui)
	local Box = Frame(Gui)
	local List = Instance.new("UIListLayout")
	List.Parent = Box
	Frame(Box)
	return Box, function()
		for _ = 1, 40 do
			List:ApplyLayout()
		end
	end
end)
local function Scroller(Gui)
	local Box = Instance.new("ScrollingFrame")
	Box.CanvasSize = UDim2.fromOffset(0, 5000)
	Box.Parent = Gui
	return Box
end
After("40 CanvasPosition reads", function(Gui)
	local Box = Scroller(Gui)
	return Box, function()
		for _ = 1, 40 do
			local _ = Box.CanvasPosition
		end
	end
end)
After("40 CanvasPosition writes", function(Gui)
	local Box = Scroller(Gui)
	return Box, function()
		for N = 1, 40 do
			Box.CanvasPosition = Vector2.new(0, N)
		end
	end
end)
do
	local Gui = Screen()
	local Box = Frame(Gui)
	local List = Instance.new("UIListLayout")
	List.Parent = Box
	local Row = Frame(Box)
	for _ = 1, 3 do
		local _ = List.AbsoluteContentSize
		task.wait()
	end
	P.sync()
	for _ = 1, 40 do
		local _ = Box.AbsoluteSize
	end
	print("content after 40 reads of its container: " .. Loop(function(N)
		Row.Size = UDim2.fromOffset(10, N)
	end, function(N)
		return List.AbsoluteContentSize.Y == N
	end, LOOPS))
	P.sync()
	print("content after ApplyLayout each time: " .. Loop(function(N)
		Row.Size = UDim2.fromOffset(10, N + 300)
		List:ApplyLayout()
	end, function(N)
		return List.AbsoluteContentSize.Y == N + 300
	end, LOOPS))
	Frames(3)
	Gui:Destroy()
end

-- 3. where the count starts again: a loop of 60 at one point of the frame, then one of 60 at the next ("40" when they share it)
do
	local Gui = Screen()
	local Box = Frame(Gui)
	local Points = if Client then { "RenderStepped", "PreRender", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } else { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
	for Index, Name in Points do
		local Next = Points[Index % #Points + 1]
		P.sync()
		local First, Second
		local Write, Fresh = SizeOf(Box);
		(RunService :: any)[Name]:Once(function()
			First = Loop(Write, Fresh, 60);
			(RunService :: any)[Next]:Once(function()
				Second = Loop(function(N) Write(N + 100) end, function(N) return Fresh(N + 100) end, 60)
			end)
		end)
		Frames(4)
		print(`{Name} then {Next}: {First} | {Second}`)
	end
	-- a thread task.wait resumed, then Heartbeat, and Heartbeat's deferred work
	P.sync()
	local First, Second, Third
	local Write, Fresh = SizeOf(Box)
	RunService.Heartbeat:Once(function()
		Second = Loop(function(N) Write(N + 100) end, function(N) return Fresh(N + 100) end, 60)
		task.defer(function()
			Third = Loop(function(N) Write(N + 200) end, function(N) return Fresh(N + 200) end, 60)
		end)
	end)
	First = Loop(Write, Fresh, 60)
	Frames(4)
	print(`wait, Heartbeat, its deferred: {First} | {Second} | {Third}`)
	-- the last point before the frame's layout, then a handler of the signal that layout raises
	local Trigger = Frame(Gui)
	local _ = Trigger.AbsoluteSize
	Frames(2)
	First, Second = nil, nil;
	(RunService :: any)[if Client then "PreRender" else "Heartbeat"]:Once(function()
		First = Loop(Write, Fresh, 60)
		Trigger:GetPropertyChangedSignal("AbsoluteSize"):Once(function()
			Second = Loop(function(N) Write(N + 100) end, function(N) return Fresh(N + 100) end, 60)
		end)
		Trigger.Size = UDim2.fromOffset(60, 60)
	end)
	Frames(4)
	print(`last point, then the layout's signal: {First} | {Second}`)
	Gui:Destroy()
end

-- 4. a size loop's signals past the limit, and handlers of TextBounds that change the text again: the runs in each frame
do
	local Gui = Screen()
	local Box = Frame(Gui)
	local _ = Box.AbsoluteSize
	Frames(3)
	local Signals = 0
	Box:GetPropertyChangedSignal("AbsoluteSize"):Connect(function()
		Signals += 1
	end)
	local Write, Fresh = SizeOf(Box)
	for N = 1, LOOPS do
		Write(N)
		Fresh(N)
	end
	Frames(4)
	print("signals of 260 changes read:", Signals)
	Gui:Destroy()
end
-- (Steps: how many changes of the text it takes to change its bounds)
local function Feed(Name, Handlers, Steps)
	local Gui = Screen()
	local Text = Label(Gui)
	for _ = 1, 3 do
		local _ = Text.TextBounds
		task.wait()
	end
	local Calls, Counts = 0, {}
	local function Again()
		if Calls >= CAP then
			return
		end
		Calls += 1
		Text.Text = string.rep("a\n", Calls // Steps % 7) .. (if Calls % 2 == 1 then "a" else "b")
		local _ = Text.TextBounds
	end
	for _ = 1, Handlers do
		Text:GetPropertyChangedSignal("TextBounds"):Connect(Again)
	end
	P.sync()
	Text.Text = "a\na\na\na\na\na\na\na\na"
	local Before = 0
	for _ = 1, 6 do
		task.wait()
		table.insert(Counts, Calls - Before)
		Before = Calls
	end
	print(`{Name}{if Calls >= CAP then " capped" else ""}: {table.concat(Counts, " ")}`)
	Gui:Destroy()
end
Feed("text, one handler", 1, 1)
Feed("text, two handlers", 2, 1)
Feed("text, three handlers, every other change", 3, 2)
Feed("text, five handlers, every third change", 5, 3)
