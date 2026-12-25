-- Which cells of the spatial grid a query takes when a side of it lies on a cell edge. Far out, float32 holds a small part's
-- box as one number, so it is filed on one side of the edge it stands on: a cast down that edge finds it or not by the cell it
-- takes. Near the origin the order a box query lists two parts in says whether it starts a cell lower.
P.sync()
local V = Vector3.new
local Root = Instance.new("Folder")
Root.Name = "GridEdges"
Root.Parent = workspace
local function Part(Name, At, Size)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Size
	Made.CFrame = if typeof(At) == "CFrame" then At else CFrame.new(At)
	Made.Parent = Root
	return Made
end
local function Index()
	workspace:GetPartBoundsInBox(CFrame.new(0, -10000, 0), Vector3.one)
end
local function Mark(Found)
	return if Found then "F" else "-"
end

-- 1. casts down x = 2^k + 0, 8, 16 .. 4096, each past a 1-stud part standing there alone, with a part far off that puts the
-- grid's top level at 5 (none), 6 or 7: F found, - missed
local Offsets = { 0, 8, 16, 32, 64, 128, 256, 512, 768, 1024, 2048, 4096 }
local Down = V(0, -40, 0)
local Kinds = {
	{ "box query", function(X, Made)
		return table.find(workspace:GetPartBoundsInBox(CFrame.new(X, 0, 300), Vector3.one), Made)
	end },
	{ "ray", function(X)
		return workspace:Raycast(V(X, 20, 300), Down)
	end },
	{ "ray along z", function(X)
		return workspace:Raycast(V(X, 0, 280), V(0, 0, 40))
	end },
	{ "long ray", function(X)
		return workspace:Raycast(V(X, 20, 300), V(0, -3000, 0))
	end },
	{ "ball of 0.5", function(X)
		return workspace:Spherecast(V(X, 20, 300), 0.5, Down)
	end },
	{ "ball of 1", function(X)
		return workspace:Spherecast(V(X, 20, 300), 1, Down)
	end },
	{ "ball of 2", function(X)
		return workspace:Spherecast(V(X, 20, 300), 2, Down)
	end },
	{ "1-stud block", function(X)
		return workspace:Blockcast(CFrame.new(X, 20, 300), Vector3.one, Down)
	end },
}
for _, Top in { 5, 6, 7 } do
	for _, Far in { 24, 25, -24 } do
		local Marks = {}
		for K in Kinds do
			Marks[K] = {}
		end
		for _, Off in Offsets do
			if Top > 5 then
				Part("Big", if Top == 6 then CFrame.new(0, 50000, 0) else CFrame.new(0, 50000, 0) * CFrame.Angles(math.rad(45), math.rad(45), 0), V(2048, 2048, 2048))
			end
			local X = math.sign(Far) * 2 ^ math.abs(Far) + Off
			local Made = Part("Small", V(X, 0, 300), Vector3.one)
			Index()
			task.wait()
			for K, Kind in Kinds do
				table.insert(Marks[K], Mark(Kind[2](X, Made)))
			end
			Root:ClearAllChildren()
		end
		task.wait()
		task.wait()
		for K, Kind in Kinds do
			print(`top level {Top}, cast down {if Far < 0 then "-" else ""}2^{math.abs(Far)} + 0 8 16 32 64 128 256 512 768 1024 2048 4096, {Kind[1]}: {table.concat(Marks[K])}`)
		end
	end
end

-- 2. a box query from a cell edge up: P past the edge made first, then M across it (its cells: the one below and P's)
for _, Edge in { 2048, 1024, 8, 0, -8, -1024, -2048 } do
	local Line = {}
	for _, Side in { 8, 16, 32, 64, 256 } do
		for _, Shift in { 0, 0.01 } do
			Part("P", V(Edge + 5, 1004, 1004), V(2, 2, 2))
			Part("M", V(Edge, 1004, 1004), V(2, 2, 2))
			Index()
			local Names = {}
			for _, Hit in workspace:GetPartBoundsInBox(CFrame.new(Edge + Shift + Side / 2, 1004, 1004), V(Side, 2, 2)) do
				table.insert(Names, Hit.Name)
			end
			table.insert(Line, table.concat(Names))
			Root:ClearAllChildren()
		end
	end
	print(`low edge {Edge}, sides 8 16 32 64 256, from it and from 0.01 above: {table.concat(Line, " ")}`)
end

-- 3. a query of no size at a point inside a 4-stud part: on a cell edge at, above and below 0, and off any edge
for _, X in { -1024, -8, -3, 0, 3, 8, 1024 } do
	local Made = Part("Inside", V(X, 1004, 1004), V(4, 4, 4))
	Index()
	local function InBox(Size)
		return Mark(table.find(workspace:GetPartBoundsInBox(CFrame.new(X, 1004, 1004), Size), Made))
	end
	local Radius = Mark(table.find(workspace:GetPartBoundsInRadius(V(X, 1004, 1004), 0), Made))
	print(`no size at {X}: box {InBox(Vector3.zero)} flat box {InBox(V(0, 1, 1))} thin box {InBox(V(0.001, 1, 1))} radius {Radius}`)
	Root:ClearAllChildren()
end
Root:Destroy()
P.sync()
