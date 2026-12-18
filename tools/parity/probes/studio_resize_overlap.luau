-- How far BasePart:Resize lets the resized box overlap another part before it refuses (no expected file: Studio records it;
-- the reference says only that Resize returns whether the part is resized). Anchored pairs, apart from each other, each
-- Resize once on a fresh pair a Heartbeat after the parts are made. floor-<d>-<op>: a 2x2x2 box sunk d into a 10x2x10 floor,
-- then Top +2 (away from the floor), Right +1 (the new slab sunk d too), Right -1 (a shrink) or Bottom +1 (into the floor).
-- lid-<e>: a box grown Top +2 into a lid it then overlaps by e (e = 0 touches). ghost-0.5-right+1: floor-0.5 with the
-- floor's CanCollide off. Each line: the result, then the box's size and position after the call.
-- members: BasePart:Resize
local V = Vector3.new
local Folder = Instance.new("Folder")
Folder.Name = "ResizeOverlap"
Folder.Parent = workspace
local function Part(Name, Size, Position, CanCollide)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Size
	Made.Position = Position
	Made.Anchored = true
	Made.CanCollide = CanCollide
	Made.Parent = Folder
	return Made
end
local function Show(Box)
	local S, Q = Box.Size, Box.Position
	return string.format("%g %g %g @ %g %g %g", S.X, S.Y, S.Z, Q.X, Q.Y, Q.Z)
end
local Cases = {}
local X = 0
local function Pair(Label, Depth, Ghost)
	X += 20
	Part(Label .. "-floor", V(10, 2, 10), V(X, -1, 0), not Ghost)
	return Part(Label .. "-box", V(2, 2, 2), V(X, 1 - Depth, 0), true)
end
local Ops = {
	{ "top+2", Enum.NormalId.Top, 2 },
	{ "right+1", Enum.NormalId.Right, 1 },
	{ "right-1", Enum.NormalId.Right, -1 },
	{ "bottom+1", Enum.NormalId.Bottom, 1 },
}
for _, Depth in { 0, 0.001, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5 } do
	for _, Op in Ops do
		local Label = string.format("floor-%g-%s", Depth, Op[1])
		table.insert(Cases, { Label, Pair(Label, Depth, false), Op[2], Op[3] })
	end
end
table.insert(Cases, { "ghost-0.5-right+1", Pair("ghost", 0.5, true), Enum.NormalId.Right, 1 })
for _, Gap in { 0, 0.001, 0.005, 0.01, 0.02, 0.05, 0.1 } do
	X += 20
	local Label = string.format("lid-%g", Gap)
	local Box = Part(Label .. "-box", V(2, 2, 2), V(X, 11, 0), true)
	Part(Label .. "-lid", V(4, 1, 4), V(X, 14.5 - Gap, 0), true)
	table.insert(Cases, { Label, Box, Enum.NormalId.Top, 2 })
end
game:GetService("RunService").Heartbeat:Wait()
for _, Case in Cases do
	local Ok, Result = pcall(Case[2].Resize, Case[2], Case[3], Case[4])
	print(Case[1] .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)) .. " " .. Show(Case[2]))
end
Folder:Destroy()
