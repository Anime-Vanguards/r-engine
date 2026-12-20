-- The render step against the count of an object's layout reads (gui_layout_read_text, "then"): which of RenderStepped and
-- PreRender runs first, when a PreRender handler connected in a RenderStepped handler first runs, and loops of 60 changed reads
-- of one object in a binding, RenderStepped and PreRender of one frame ("40" where a loop shares its reads with the one before).
-- Then at which steps of a UIScale a label's TextBounds change, its height and whether its width is another.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
P.sync()
local Gui = Instance.new("ScreenGui")
Gui.ResetOnSpawn = false
Gui.Parent = Players.LocalPlayer:WaitForChild("PlayerGui")

local Log, Running = {}, false
for _, Name in { "PreRender", "RenderStepped", "PreAnimation", "Heartbeat" } do
	(RunService :: any)[Name]:Connect(function()
		if Running then
			table.insert(Log, Name)
		end
	end)
end
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end

-- 1. the order, and a handler connected while the other event runs
for _, Pair in { { "RenderStepped", "PreRender" }, { "PreRender", "RenderStepped" } } do
	P.sync()
	table.clear(Log);
	(RunService :: any)[Pair[1]]:Once(function()
		Running = true
		table.insert(Log, "in " .. Pair[1]);
		(RunService :: any)[Pair[2]]:Once(function()
			table.insert(Log, "new " .. Pair[2])
		end)
	end)
	Frames(4)
	Running = false
	local Shown = {}
	for Index = 1, math.min(#Log, 10) do
		Shown[Index] = Log[Index]
	end
	print(table.concat(Shown, " "))
end

-- 2. loops of 60 in the points of one render step, every handler connected before it
local Box = Instance.new("Frame")
Box.Size = UDim2.fromOffset(50, 50)
Box.Parent = Gui
local _ = Box.AbsoluteSize
local Step = 0
local function Loop()
	for N = 1, 60 do
		Step += 1
		Box.Size = UDim2.fromOffset(100 + Step % 1000, 50)
		if Box.AbsoluteSize.X ~= 100 + Step % 1000 then
			return tostring(N - 1)
		end
	end
	return "all"
end
for _, Points in { { "bind", "RenderStepped" }, { "bind", "PreRender" }, { "RenderStepped", "PreRender" }, { "Heartbeat", "bind" }, { "Heartbeat", "PreRender" } } do
	P.sync()
	local Got, Begun = {}, false
	local Connections = {}
	for Index, Point in Points do
		local function Run()
			if Index == 1 then
				Begun = true
			end
			-- (the second only after the first, so both lie in one frame, or the second's is the other event's order)
			if Got[Index] or not Begun then
				return
			end
			Got[Index] = Loop()
		end
		if Point == "bind" then
			RunService:BindToRenderStep("parity-reads", 100, Run)
		else
			table.insert(Connections, (RunService :: any)[Point]:Connect(Run))
		end
	end
	Frames(4)
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	pcall(RunService.UnbindFromRenderStep, RunService, "parity-reads")
	print(`{Points[1]} and {Points[2]}: {Got[1]} | {Got[2]}`)
end

-- 3. a label's TextBounds at the steps of a UIScale
local Text = Instance.new("TextLabel")
Text.Size = UDim2.fromOffset(200, 50)
Text.TextSize = 20
Text.Font = Enum.Font.SourceSans
Text.Text = "A label that scales"
local Scale = Instance.new("UIScale")
Scale.Parent = Text
Text.Parent = Gui
Frames(3)
local Steps, Last = {}, nil
for N = 0, 19 do
	Scale.Scale = 1 + N * 0.1
	task.wait()
	local Bounds = Text.TextBounds
	table.insert(Steps, `{N}:{Bounds.Y}{if Last == Bounds.X then "=" else ""}`)
	Last = Bounds.X
end
print("bounds " .. table.concat(Steps, " "))
Gui:Destroy()
