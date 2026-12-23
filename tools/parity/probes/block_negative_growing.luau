-- Blockcast with a negative side while the shape grows or shrinks on the way (RaycastParams.SizeGradient), beside the same box
-- cast at one size: down onto a wide slab, sideways onto a wall and past an edge (world/query.rs cast_growing).
local Root = Instance.new("Folder")
Root.Parent = workspace
local function Part(Name, Position, Size)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Size
	Made.Position = Position
	Made.Parent = Root
end
Part("Slab", Vector3.new(300, 90, 300), Vector3.new(32, 2, 32))
Part("Wall", Vector3.new(400, 90, 300), Vector3.new(2, 32, 32))
game:GetService("RunService").Heartbeat:Wait()
local function F(Value)
	return string.format("%.4f", Value)
end
local function Cast(Label, From, Size, Direction)
	for _, Gradient in { 0, 0.001, 0.5, 1, -0.5 } do
		local Params = RaycastParams.new()
		Params.SizeGradient = Gradient
		local Ok, Result = pcall(workspace.Blockcast, workspace, From, Size, Direction, Params)
		local Said = if not Ok
			then "error " .. P.err(Result)
			elseif not Result then "nil"
			else `{Result.Instance.Name} {F(Result.Distance)} pos {F(Result.Position.X)} {F(Result.Position.Y)} {F(Result.Position.Z)}`
		print(Label, `size {Size} gradient {Gradient}`, Said)
	end
end
local Down, Side = Vector3.new(0, -20, 0), Vector3.new(20, 0, 0)
for _, Size in { Vector3.new(1, 2, 1), Vector3.new(1, -2, 1), Vector3.new(1, -4, 1), Vector3.new(-2, 2, 1), Vector3.new(-2, -2, -2) } do
	Cast("down", CFrame.new(300, 101, 300), Size, Down)
end
for _, Size in { Vector3.new(2, 1, 1), Vector3.new(-2, 1, 1), Vector3.new(1, -2, 1) } do
	Cast("side", CFrame.new(390, 90, 300), Size, Side)
end
-- (its lower edge half a stud above the slab's top at its own size: it meets the slab only where it lies lower or grows)
for _, Size in { Vector3.new(1, 2, 1), Vector3.new(1, -2, 1), Vector3.new(1, -5, 1) } do
	Cast("past the top", CFrame.new(270, 92.5, 300), Size, Vector3.new(60, 0, 0))
end
Root:Destroy()
