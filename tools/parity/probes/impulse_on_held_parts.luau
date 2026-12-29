-- parity: physics=on
-- What becomes of an impulse given to a part that can't move at that moment: an anchored one, one welded to an anchored one, and one
-- outside the Workspace; and one that only its collisions hold, against a wall. AssemblyLinearVelocity.X is read right after each call and at the next five Heartbeats. No gravity, mass 8,
-- each impulse 80: a part that takes one moves at 10 studs a second. An anchored or welded part, or one outside the Workspace, takes none.
P.sync()
local RunService = game:GetService("RunService")
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Spot = 0
local function Block(Anchored, Parent)
	Spot += 1
	local Made = Instance.new("Part")
	Made.Size = Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = CFrame.new(300, 600 + 20 * Spot, 300)
	Made.Anchored = Anchored
	Made.CanCollide = false
	Made.Parent = Parent
	return Made
end
local function Speed(Part)
	return string.format("%.2f", Part.AssemblyLinearVelocity.X + 0)
end
local function Push(Part)
	Part:ApplyImpulse(Vector3.new(80, 0, 0))
	return Speed(Part)
end
local function Next5(Part)
	local Read = {}
	for Index = 1, 5 do
		RunService.Heartbeat:Wait()
		Read[Index] = Speed(Part)
	end
	return table.concat(Read, " ")
end
-- one impulse in each of 30 frames, returning in the frame after the last one
local function Push30(Label, Part)
	local Read = {}
	for Index = 1, 30 do
		Read[Index] = Push(Part)
		RunService.Heartbeat:Wait()
	end
	print(Label, "after each call:", table.concat(Read, " "))
	print(Label, "a frame after the last:", Speed(Part))
end

do
	local Part = Block(true, workspace)
	RunService.Heartbeat:Wait()
	Push30("anchored, 30 impulses", Part)
	Part.Anchored = false
	print("anchored, 30 impulses", "let go:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(true, workspace)
	RunService.Heartbeat:Wait()
	local Pushed = Push(Part)
	Part.Anchored = false
	print("anchored, pushed, let go in that frame", "pushed:", Pushed, "let go:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(true, workspace)
	RunService.Heartbeat:Wait()
	Part.Anchored = false
	local Free = Speed(Part)
	print("anchored, let go, pushed in that frame", "let go:", Free, "pushed:", Push(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Holder, Part = Block(true, workspace), Block(false, nil)
	local Weld = Instance.new("Weld")
	Weld.Part0, Weld.Part1 = Holder, Part
	Weld.C0 = Holder.CFrame:ToObjectSpace(Part.CFrame)
	Weld.Parent = Holder
	Part.Parent = workspace
	RunService.Heartbeat:Wait()
	print("welded to an anchored part", "root is the anchored one:", Part.AssemblyRootPart == Holder)
	Push30("welded, 30 impulses", Part)
	Weld:Destroy()
	print("welded, 30 impulses", "weld destroyed:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
	Holder:Destroy()
end
do
	local Part = Block(false, nil)
	local Pushed = Push(Part)
	Part.Parent = workspace
	print("outside, parented in that frame", "pushed:", Pushed, "parented:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(false, nil)
	local Pushed = Push(Part)
	RunService.Heartbeat:Wait()
	local Later = Speed(Part)
	Part.Parent = workspace
	print("outside, parented a frame later", "pushed:", Pushed, "a frame later:", Later, "parented:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(false, workspace)
	RunService.Heartbeat:Wait()
	print("free", "before:", Speed(Part), "pushed:", Push(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(false, workspace)
	RunService.Heartbeat:Wait()
	Push(Part)
	Part.Anchored = true
	RunService.Heartbeat:Wait()
	local Later = Speed(Part)
	Part.Anchored = false
	print("free, pushed, anchored in that frame", "a frame later:", Later, "let go:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
do
	local Part = Block(false, workspace)
	RunService.Heartbeat:Wait()
	Push(Part)
	Part.Parent = nil
	RunService.Heartbeat:Wait()
	local Later = Speed(Part)
	Part.Parent = workspace
	print("free, pushed, taken out in that frame", "a frame later:", Later, "back:", Speed(Part), "then:", Next5(Part))
	Part:Destroy()
end
-- (a wall 1 stud thick touching the part's +X side)
local function Walled()
	local Part = Block(false, nil)
	Part.CanCollide = true
	local Wall = Block(true, workspace)
	Wall.Size = Vector3.new(1, 10, 10)
	Wall.CFrame = Part.CFrame * CFrame.new(1.5, 0, 0)
	Wall.CanCollide = true
	Part.Parent = workspace
	RunService.Heartbeat:Wait()
	return Part, Wall
end
do
	local Part, Wall = Walled()
	for _ = 1, 30 do
		Push(Part)
		RunService.Heartbeat:Wait()
	end
	-- (what is left of a push at the wall is rounded to whole studs a second)
	local function Whole()
		return string.format("%d", math.round(Part.AssemblyLinearVelocity.X))
	end
	local Held = Whole()
	Part.CanCollide = false
	local Read = {}
	for Index = 1, 5 do
		RunService.Heartbeat:Wait()
		Read[Index] = Whole()
	end
	print("against a wall, 30 impulses", "a frame after the last:", Held, "CanCollide off, then:", table.concat(Read, " "))
	Part:Destroy()
	Wall:Destroy()
end
do
	local Part, Wall = Walled()
	local Pushed = Push(Part)
	Part.CanCollide = false
	print("against a wall, pushed, CanCollide off in that frame", "pushed:", Pushed, "then:", Next5(Part))
	Part:Destroy()
	Wall:Destroy()
end
workspace.Gravity = Gravity
