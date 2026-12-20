-- A handler of a layout property's change signal that changes the layout again: how often it runs in a frame, where in the
-- frame, and what runs in the frames after. One line a case: for each of the first frames with a run, the runs in a row after
-- each frame mark ("PreRen+3": three runs after PreRender's handler and before the next mark; "/" ends a frame at Heartbeat),
-- then how many ran in all. Cases: a label whose UIScale the handler writes, heard on TextBounds, AbsoluteSize or both, in
-- steps that always change TextBounds and in steps that only sometimes do (it is whole pixels, AbsoluteSize is not); a Frame's
-- size, position and rotation, a list's content, a canvas and TextFits; each with a handler that only writes, one that reads
-- and then writes and one that writes and then reads; changes that settle after N runs; and the same begun from other points
-- of the frame. Every case stops by itself at CAP runs, so it ends in any engine.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local CAP = 3000
local FRAMES = 6
local Client = RunService:IsClient()
local Holder: Instance = if Client then Players.LocalPlayer:WaitForChild("PlayerGui") else workspace
P.sync()

local Log = {}
local Running = false
for _, Name in if Client then { "PreRender", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } else { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	(RunService :: any)[Name]:Connect(function()
		if Running then
			table.insert(Log, "|" .. string.sub(Name, 1, 6))
		end
	end)
end

local function Show(Label, State)
	local Frames, Frame, Mark, Run, Total, Started = {}, {}, "start", 0, 0, false
	for Index = 1, #Log + 1 do
		local Entry = Log[Index]
		if Entry == "x" then
			Started = true
			Run += 1
			Total += 1
			continue
		end
		if Run > 0 then
			table.insert(Frame, Mark .. "+" .. Run)
			Run = 0
		end
		if Entry then
			Mark = string.sub(Entry, 2)
		end
		if Started and (Mark == "Heartb" or not Entry) and #Frames < FRAMES then
			table.insert(Frames, if #Frame == 0 then "0" else table.concat(Frame, " "))
			Frame = {}
		end
	end
	print(Label .. (if State.N >= CAP then " capped: " else ": ") .. table.concat(Frames, " / "))
	table.clear(Log)
end

-- Build returns the instance the case starts from, the signals to hear and Step(N), which changes the layout for the Nth time
local function Case(Label, Build, Options)
	local Gui = Instance.new("ScreenGui")
	Gui.ResetOnSpawn = false
	Gui.Parent = Holder
	local Signals, Step, Read = Build(Gui)
	local State = { N = 0 }
	for _ = 1, 4 do
		Read()
		task.wait()
	end
	local Stop = Options.stop or CAP
	for _, Signal in Signals do
		Signal:Connect(function()
			table.insert(Log, "x")
			if State.N >= Stop then
				return
			end
			State.N += 1
			if Options.before then
				Read()
			end
			Step(State.N)
			if Options.after then
				Read()
			end
		end)
	end
	local function Begin()
		Running = true
		State.N += 1
		Step(State.N)
	end
	if Options.from then
		(RunService :: any)[Options.from]:Once(Begin)
	else
		P.sync()
		Begin()
	end
	for _ = 1, FRAMES + 3 do
		task.wait()
	end
	Running = false
	Gui:Destroy()
	Show(Label, State)
	return State
end

local function Label(Heard, Fine: number?)
	return function(Gui)
		local Text = Instance.new("TextLabel")
		Text.Size = UDim2.fromOffset(200, 50)
		Text.TextSize = 20
		Text.Font = Enum.Font.SourceSans
		Text.Text = "A label that scales"
		local Scale = Instance.new("UIScale")
		Scale.Parent = Text
		Text.Parent = Gui
		local Signals = {}
		for _, Name in Heard do
			table.insert(Signals, Text:GetPropertyChangedSignal(Name))
		end
		return Signals, function(N)
			Scale.Scale = if Fine then 1 + N % 1000 * Fine else 1 + N % 16 * 0.1
		end, function()
			return Text.TextBounds, Text.AbsoluteSize
		end
	end
end
local function Frame(Gui)
	local Box = Instance.new("Frame")
	Box.Size = UDim2.fromOffset(100, 100)
	Box.Parent = Gui
	return Box
end
local function FrameSize(Gui)
	local Box = Frame(Gui)
	return { Box:GetPropertyChangedSignal("AbsoluteSize") }, function(N)
		Box.Size = UDim2.fromOffset(100 + N % 50, 100)
	end, function()
		return Box.AbsoluteSize
	end
end
local Kinds = {
	{ "label-both", Label({ "TextBounds", "AbsoluteSize" }) },
	{ "label-both-fine", Label({ "TextBounds", "AbsoluteSize" }, 0.003) },
	{ "label-both-mid", Label({ "TextBounds", "AbsoluteSize" }, 0.006) },
	{ "label-bounds", Label({ "TextBounds" }) },
	{ "label-size", Label({ "AbsoluteSize" }) },
	{ "frame-size", FrameSize },
	{ "frame-size-twice", function(Gui)
		local Signals, Step, Read = FrameSize(Gui)
		table.insert(Signals, Signals[1])
		return Signals, Step, Read
	end },
	{ "frame-position", function(Gui)
		local Box = Frame(Gui)
		return { Box:GetPropertyChangedSignal("AbsolutePosition") }, function(N)
			Box.Position = UDim2.fromOffset(N % 50, 0)
		end, function()
			return Box.AbsolutePosition
		end
	end },
	{ "frame-rotation", function(Gui)
		local Box = Frame(Gui)
		return { Box:GetPropertyChangedSignal("AbsoluteRotation") }, function(N)
			Box.Rotation = N % 50
		end, function()
			return Box.AbsoluteRotation
		end
	end },
	{ "list-content", function(Gui)
		local Box = Frame(Gui)
		local List = Instance.new("UIListLayout")
		List.Parent = Box
		local Row = Frame(Box)
		return { List:GetPropertyChangedSignal("AbsoluteContentSize") }, function(N)
			Row.Size = UDim2.fromOffset(50, 50 + N % 50)
		end, function()
			return List.AbsoluteContentSize
		end
	end },
	{ "canvas-size", function(Gui)
		local Box = Instance.new("ScrollingFrame")
		Box.Size = UDim2.fromOffset(100, 100)
		Box.Parent = Gui
		return { Box:GetPropertyChangedSignal("AbsoluteCanvasSize") }, function(N)
			Box.CanvasSize = UDim2.fromOffset(0, 200 + N % 50)
		end, function()
			return Box.AbsoluteCanvasSize
		end
	end },
	{ "text-fits", function(Gui)
		local Text = Instance.new("TextLabel")
		Text.Size = UDim2.fromOffset(300, 50)
		Text.TextSize = 20
		Text.Text = "Fits or not"
		Text.Parent = Gui
		return { Text:GetPropertyChangedSignal("TextFits") }, function(N)
			Text.Size = UDim2.fromOffset(if N % 2 == 1 then 10 else 300, 50)
		end, function()
			return Text.TextFits
		end
	end },
}
local Orders = { { "write", {} }, { "read+write", { before = true } }, { "write+read", { after = true } } }
local function Each(Name, Build, Extra)
	for _, Order in Orders do
		local Options = table.clone(Order[2])
		for Key, Value in Extra do
			Options[Key] = Value
		end
		Case(Name .. " " .. Order[1], Build, Options)
	end
end
for _, Kind in Kinds do
	Each(Kind[1], Kind[2], {})
end
-- settles: the handler stops changing the layout after its Nth change
for _, Stop in { 2, 3, 5, 10, 20, 40, 100 } do
	Each("settles-" .. Stop, FrameSize, { stop = Stop })
end
-- begun elsewhere in the frame
for _, From in if Client then { "PreRender", "PreAnimation", "PreSimulation", "Heartbeat" } else { "PreAnimation", "PreSimulation", "Heartbeat" } do
	Each("from-" .. From .. " size", FrameSize, { from = From })
	Each("from-" .. From .. " label", Label({ "TextBounds", "AbsoluteSize" }, 0.006), { from = From })
end
