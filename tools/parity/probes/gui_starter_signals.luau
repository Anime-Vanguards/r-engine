-- Distinguish frame layout from a script forcing layout by reading a computed property.
local Run = game:GetService("RunService")
P.sync()
for _, Enabled in { true, false } do
	local Gui = Instance.new("ScreenGui")
	Gui.Enabled = Enabled
	local Scroll = Instance.new("ScrollingFrame", Gui)
	Scroll.Size = UDim2.fromOffset(150, 100)
	Scroll.CanvasSize = UDim2.fromOffset(300, 400)
	Scroll.Position = UDim2.fromOffset(9, 7)
	Scroll.Rotation = 5
	local Text = Instance.new("TextLabel")
	Text.Size = UDim2.fromOffset(200, 80)
	Text.Text = "sample"
	local Box = Instance.new("Frame", Gui)
	local Grid = Instance.new("UIGridLayout", Box)
	Grid.CellSize = UDim2.fromOffset(40, 20)
	for _ = 1, 4 do
		Instance.new("Frame", Box)
	end
	local Rows = Instance.new("Frame", Gui)
	local List = Instance.new("UIListLayout", Rows)
	local Row = Instance.new("Frame", Rows)
	Text.Parent = Gui
	local Log, Phase, Marks = {}, "mount", {}
	for _, Name in { "PreRender", "PreSimulation", "PostSimulation", "Heartbeat" } do
		table.insert(Marks, Run[Name]:Connect(function() Phase = Name end))
	end
	local function Watch(Object, Prefix, Keys)
		local function Add(Key, Kind)
			table.insert(Log, Phase .. "/" .. Prefix .. Key .. Kind)
		end
		Object.Changed:Connect(function(Key)
			if table.find(Keys, Key) then Add(Key, "*") end
		end)
		for _, Key in Keys do
			Object:GetPropertyChangedSignal(Key):Connect(function() Add(Key, "+") end)
		end
	end
	Watch(Scroll, "", { "AbsolutePosition", "AbsoluteRotation", "AbsoluteSize", "AbsoluteCanvasSize", "AbsoluteWindowSize" })
	Watch(Text, "", { "TextBounds", "TextFits" })
	Watch(Grid, "grid", { "AbsoluteCellCount", "AbsoluteCellSize", "AbsoluteContentSize" })
	Watch(List, "list", { "AbsoluteContentSize" })
	local function Report(Tag)
		task.wait()
		task.wait()
		print(Enabled, Tag, #Log == 0 and "-" or table.concat(Log, " "))
		table.clear(Log)
	end
	Gui.Parent = game:GetService("StarterGui")
	Report("mount")
	Phase = "read"
	local _ = Scroll.AbsoluteSize
	Phase = "after"
	Report("first read")
	Phase = "resize"
	Scroll.Size = UDim2.fromOffset(220, 180)
	Scroll.CanvasSize = UDim2.fromOffset(500, 600)
	Scroll.Position = UDim2.fromOffset(12, 14)
	Scroll.Rotation = 10
	Text.Size = UDim2.fromOffset(5, 5)
	Text.Text = "longer sample"
	Grid.CellSize = UDim2.fromOffset(70, 30)
	Row.Size = UDim2.fromOffset(60, 30)
	Phase = "after"
	Report("resize")
	Phase = "read"
	_ = Scroll.AbsoluteCanvasSize
	Phase = "after"
	Report("second read")
	Phase = "text"
	_ = Text.TextBounds
	_ = Text.TextFits
	Phase = "after"
	Report("text read")
	local New = Instance.new("ScrollingFrame")
	New.Size = UDim2.fromOffset(180, 90)
	New.CanvasSize = UDim2.fromOffset(400, 400)
	Watch(New, "new", { "AbsoluteSize", "AbsoluteCanvasSize", "AbsoluteWindowSize" })
	New.Parent = Gui
	Report("added")
	for _, Mark in Marks do Mark:Disconnect() end
	Gui:Destroy()
end

-- No layout read, text or layout component to trigger the initial pass.
local Gui = Instance.new("ScreenGui", game:GetService("StarterGui"))
local Scroll = Instance.new("ScrollingFrame", Gui)
local Count = 0
Scroll:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() Count += 1 end)
Scroll.Size = UDim2.fromOffset(123, 123)
task.wait()
task.wait()
print("unread", Count)
Gui:Destroy()
