-- parity: device=desktop rendered
-- What stands in the canvas of a ScrollingFrame that grew to what it holds (AutomaticSize) while its CanvasSize is fixed: the
-- room automatic children, their scaled sizes and gaps count against, on Y and on X, with the frame grown past its holder's room or not.
local Players = game:GetService("Players")
P.sync()
local Gui = Instance.new("ScreenGui")
Gui.ResetOnSpawn = false
Gui.Parent = Players.LocalPlayer:WaitForChild("PlayerGui")

local function Case(Name, OnX, Automatic, Tall, Canvas, Holder)
	local function Size(Along, Across)
		return if OnX then UDim2.fromOffset(Along, Across) else UDim2.fromOffset(Across, Along)
	end
	local Axis = if OnX then Enum.AutomaticSize.X else Enum.AutomaticSize.Y
	local Box = Instance.new("Frame")
	Box.Size = Size(Holder, 200)
	Box.Parent = Gui
	local Scroll = Instance.new("ScrollingFrame")
	Scroll.ScrollBarThickness = 0
	Scroll.Size = Size(if Automatic then 0 else Holder, 200)
	Scroll.AutomaticSize = if Automatic then Axis else Enum.AutomaticSize.None
	Scroll.CanvasSize = Size(Canvas, 0)
	Scroll.Parent = Box
	local Block = Instance.new("Frame")
	Block.Size = Size(Tall, 20)
	Block.Parent = Scroll
	-- (four of them, over each other: a list, a list in a half high one, a half high one alone, and one that holds a half high list)
	local Autos = {}
	local function Grows(Scale, Parent, Listed)
		local Auto = Instance.new("Frame")
		Auto.Size = if OnX then UDim2.new(Scale, 0, 0, 50) else UDim2.new(0, 50, Scale, 0)
		Auto.AutomaticSize = Axis
		Auto.Parent = Parent
		if Listed then
			local List = Instance.new("UIListLayout")
			List.FillDirection = if OnX then Enum.FillDirection.Horizontal else Enum.FillDirection.Vertical
			List.Padding = UDim.new(0.1, 0)
			List.Parent = Auto
			for _ = 1, 2 do
				local Item = Instance.new("Frame")
				Item.Size = Size(10, 10)
				Item.Parent = Auto
			end
		end
		table.insert(Autos, Auto)
		return Auto
	end
	Grows(0, Scroll, true)
	Grows(0.5, Scroll, true)
	Grows(0.5, Scroll, false)
	Grows(0.5, Grows(0, Scroll, false), true)
	-- (and one that keeps its half size, placed a quarter down)
	local Plain = Instance.new("Frame")
	Plain.Size = if OnX then UDim2.new(0.5, 0, 0, 5) else UDim2.new(0, 5, 0.5, 0)
	Plain.Position = if OnX then UDim2.fromScale(0.25, 0) else UDim2.fromScale(0, 0.25)
	Plain.Parent = Scroll
	task.wait()
	task.wait()
	local function Along(Vector)
		return P.f32(if OnX then Vector.X else Vector.Y)
	end
	print(Name, "scroll", Along(Scroll.AbsoluteSize), "canvas", Along(Scroll.AbsoluteCanvasSize), "autos", Along(Autos[1].AbsoluteSize), Along(Autos[2].AbsoluteSize), Along(Autos[3].AbsoluteSize), Along(Autos[4].AbsoluteSize), Along(Autos[5].AbsoluteSize), "plain", Along(Plain.AbsoluteSize), "at", Along(Plain.AbsolutePosition - Scroll.AbsolutePosition))
	Box:Destroy()
end

for _, OnX in { false, true } do
	local Axis = if OnX then "x" else "y"
	Case(Axis .. " past the room", OnX, true, 200, 400, 100)
	Case(Axis .. " within the room", OnX, true, 60, 400, 100)
	Case(Axis .. " canvas under the room", OnX, true, 200, 50, 100)
	Case(Axis .. " canvas under the room, within it", OnX, true, 60, 50, 100)
	Case(Axis .. " canvas over the room", OnX, true, 60, 160, 100)
	Case(Axis .. " fixed", OnX, false, 200, 400, 100)
end
