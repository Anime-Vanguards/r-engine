-- parity: device=desktop rendered
-- A BillboardGui adorned to a Model: along which axes its ExtentsOffsetWorldSpace goes and where its box's centre is, with a
-- PrimaryPart (PivotOffset plain and turned), a WorldPivot the model stores, and neither. Each line says where the billboard's button
-- is found (GetGuiObjectsAtPosition), in whole studs right and up of the same billboard without an offset, or its CurrentDistance.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local PlayerGui = Players.LocalPlayer:WaitForChild("PlayerGui")
P.sync()

local At = Vector3.new(0, 700, 0)
local Turned = CFrame.Angles(0, 0, math.pi / 2)
local Camera = workspace.CurrentCamera

local function Wait()
	-- (the camera scripts may take the camera as the character comes)
	Camera.CameraType = Enum.CameraType.Scriptable
	Camera.FieldOfView = 70
	Camera.CFrame = CFrame.lookAt(At + Vector3.new(0, 0, 40), At)
	for _ = 1, 4 do
		RunService.RenderStepped:Wait()
	end
	P.sync()
end
local function Part(Parent, Size, Place)
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.Size = Size
	Made.CFrame = CFrame.new(At) * Place
	Made.Parent = Parent
	return Made
end
local function Model(Name)
	local Made = Instance.new("Model")
	Made.Name = Name
	Made.Parent = workspace
	return Made
end

local Board = Instance.new("BillboardGui")
Board.Name = "PivotBoard"
Board.Size = UDim2.fromOffset(80, 80)
Board.AlwaysOnTop = true
Board.ResetOnSpawn = false
local Button = Instance.new("TextButton")
Button.Name = "PivotButton"
Button.Size = UDim2.fromScale(1, 1)
Button.Parent = Board
Board.Parent = PlayerGui

-- The middle of the points the button is found at, but for the view's top left corner: there Roblox finds it too, wherever the
-- billboard is on the screen (the first line)
local CORNER = 100
Wait()
local View = Camera.ViewportSize
local function Middle()
	local X, Y, Count = 0, 0, 0
	for Column = 0, math.floor(View.X / 20) do
		for Row = 0, math.floor(View.Y / 20) do
			for _, Object in PlayerGui:GetGuiObjectsAtPosition(Column * 20, Row * 20) do
				if Object == Button and (Column * 20 > CORNER or Row * 20 > CORNER) then
					X, Y, Count = X + Column * 20, Y + Row * 20, Count + 1
				end
			end
		end
	end
	return if Count > 0 then Vector2.new(X / Count, Y / Count) else nil
end
local PerStud = View.Y / (2 * math.tan(math.rad(35)) * 40)
local function Show(Name, Target)
	Board.Adornee = Target
	Board.ExtentsOffsetWorldSpace = Vector3.zero
	Wait()
	local Plain = Middle()
	-- (an offset of four half sizes: 8 studs)
	Board.ExtentsOffsetWorldSpace = Vector3.new(4, 0, 0)
	Wait()
	local Moved = Middle()
	if Plain and Moved then
		local By = (Moved - Plain) / PerStud
		print(Name, "right", string.format("%d", math.round(By.X)), "up", string.format("%d", math.round(-By.Y)))
	else
		print(Name, "not found", tostring(Plain ~= nil), tostring(Moved ~= nil))
	end
end

local Block = Vector3.new(4, 4, 4)
local Primary = Model("Primary")
local Main = Part(Primary, Block, CFrame.identity)
Board.Adornee = Main
Wait()
print("found in the view's corner too", table.find(PlayerGui:GetGuiObjectsAtPosition(10, 10), Button) ~= nil)
Show("a part", Main)
Primary.PrimaryPart = Main
Show("PrimaryPart", Primary)
Main.PivotOffset = Turned
Show("PrimaryPart, PivotOffset turned", Primary)
Main.PivotOffset = CFrame.new(5, 3, 0) * Turned
Show("PrimaryPart, PivotOffset turned and moved", Primary)
Primary.WorldPivot = CFrame.new(At)
Show("PrimaryPart, PivotOffset turned, WorldPivot written", Primary)
Main.PivotOffset = Turned
Show("the part, PivotOffset turned", Main)
Primary:Destroy()

local Stored = Model("Stored")
local Held = Part(Stored, Block, CFrame.identity)
Stored.WorldPivot = CFrame.new(At) * Turned
Show("WorldPivot turned", Stored)
Stored.WorldPivot = CFrame.new(At)
Held.CFrame = CFrame.new(At) * Turned
Show("WorldPivot plain, its part turned", Stored)
Stored:Destroy()

local Loose = Model("Loose")
Part(Loose, Block, Turned)
Show("no pivot, its part turned", Loose)
Part(Loose, Vector3.new(2, 2, 2), CFrame.identity)
Show("no pivot, a smaller plain part too", Loose)
Loose:Destroy()

-- Where the box's centre is: two parts apart on X and Z, the box along the pivot's axes
Board.ExtentsOffsetWorldSpace = Vector3.zero
local function Distance(Name, Target)
	Board.Adornee = Target
	Wait()
	print(Name, "distance", string.format("%.3f", Board.CurrentDistance), "box", string.format("%.3f", (Camera.CFrame.Position - Target:GetBoundingBox().Position).Magnitude))
end
local Apart = Model("Apart")
local Near = Part(Apart, Vector3.new(2, 2, 2), CFrame.identity)
Part(Apart, Vector3.new(8, 2, 2), CFrame.new(4, 0, -6))
Apart.PrimaryPart = Near
Distance("two parts, PrimaryPart", Apart)
Near.PivotOffset = CFrame.Angles(0, math.rad(30), 0)
Distance("two parts, PivotOffset turned", Apart)
Near.PivotOffset = CFrame.identity
Apart.PrimaryPart = nil
Apart.WorldPivot = CFrame.new(At) * CFrame.Angles(0, math.rad(30), 0)
Distance("two parts, WorldPivot turned", Apart)
Apart:Destroy()
local Alone = Model("Alone")
Part(Alone, Vector3.new(2, 2, 2), CFrame.identity)
Part(Alone, Vector3.new(8, 2, 2), CFrame.new(4, 0, -6) * CFrame.Angles(0, math.rad(30), 0))
Distance("two parts, no pivot", Alone)
Alone:Destroy()
Board:Destroy()
