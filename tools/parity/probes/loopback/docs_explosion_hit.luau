-- parity: loopback physics=on
-- An Explosion's effect as Roblox's reference states it (expected/loopback/docs_explosion_hit.txt names the page): Hit firing "for
-- any every BasePart within the radius", with its distance, "shielded behind other parts" or "only partially in range" too, and
-- with no BlastPressure; "any joints" within DestroyJointRadiusPercent of BlastRadius destroyed "provided BlastPressure is greater
-- than 0", those further out kept; Terrain kept by NoCraters and dug by Craters; the Position "not influenced by the Explosion
-- parent". The parts are loose ones, high above the place, falling for the few frames of each check.
-- members: Explosion.Hit, Explosion.BlastRadius, Explosion.Position, Explosion.DestroyJointRadiusPercent
-- members: Explosion.ExplosionType, Explosion.BlastPressure
--- server
P.player()
P.meet("ready")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Origin = Vector3.new(3000, 2000, 0)
local function Block(Name, Offset)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Size = Vector3.new(2, 2, 2)
	Part.Position = Origin + Offset
	Part.Parent = workspace
	return Part
end
local function Explode(Set, Parent)
	local Explosion = Instance.new("Explosion")
	Explosion.Position = Origin
	Explosion.BlastRadius = 10
	Explosion.BlastPressure = 0
	Explosion.DestroyJointRadiusPercent = 0
	Explosion.ExplosionType = Enum.ExplosionType.NoCraters
	for Name, Value in Set do
		Explosion[Name] = Value
	end
	local Hits = {}
	Explosion.Hit:Connect(function(Part, Distance)
		Hits[Part] = Distance
	end)
	Explosion.Parent = Parent or workspace
	task.wait(0.25)
	return Hits
end
local function Reached(Set, Parent)
	local Parts = { Block("Near", Vector3.new(4, 0, 0)), Block("Behind", Vector3.new(8, 0, 0)), Block("Partly", Vector3.new(0, 0, 10.5)), Block("Out", Vector3.new(0, 0, -20)) }
	local Hits, Names = Explode(Set, Parent), {}
	for _, Part in Parts do
		if Hits[Part] then
			table.insert(Names, `{Part.Name} {math.round(Hits[Part])}`)
		end
		Part:Destroy()
	end
	return if #Names == 0 then "none" else table.concat(Names, ", ")
end
Show("hit", function()
	return Reached({ Position = Origin })
end)
Show("hit-small-radius", function()
	return Reached({ BlastRadius = 5 })
end)
Show("hit-parent-elsewhere", function()
	local Holder = Block("Holder", Vector3.new(300, 0, 0))
	Holder.Anchored = true
	return Reached({}, Holder)
end)
-- "Unanchored BaseParts will accelerate equally away from the origin"
Show("pressure", function()
	local East, West = Block("East", Vector3.new(6, 0, 0)), Block("West", Vector3.new(-6, 0, 0))
	Explode({})
	local Still = math.abs(East.AssemblyLinearVelocity.X) < 0.01
	East.CFrame, West.CFrame = CFrame.new(Origin + Vector3.new(6, 0, 0)), CFrame.new(Origin - Vector3.new(6, 0, 0))
	Explode({ BlastPressure = 10000 })
	local A, B = East.AssemblyLinearVelocity.X, West.AssemblyLinearVelocity.X
	East:Destroy()
	West:Destroy()
	return `none without it {Still}, away with it {A > 1 and B < -1}, equally {math.abs(A + B) < 0.01 * A}`
end)
-- "any joints within a radius of 50 studs would be broken. Any joints between the ranges of 50 and 100 studs wouldn't be destroyed"
Show("joints", function()
	local function Pair(Offset)
		local A, B = Block("A", Offset), Block("B", Offset + Vector3.new(0, 0, 2))
		local Weld = Instance.new("Weld")
		Weld.Part0, Weld.Part1 = A, B
		Weld.C0 = CFrame.new(0, 0, 2)
		Weld.Parent = A
		return A, Weld
	end
	local Kept = {}
	for _, Set in { { DestroyJointRadiusPercent = 0 }, { DestroyJointRadiusPercent = 0.5 } } do
		local Close, CloseWeld = Pair(Vector3.new(2, 0, 0))
		local Far, FarWeld = Pair(Vector3.new(-8.5, 0, 0))
		Set.BlastPressure = 1
		Explode(Set)
		table.insert(Kept, `percent {Set.DestroyJointRadiusPercent} near {CloseWeld.Parent == Close} far {FarWeld.Parent == Far}`)
	end
	return table.concat(Kept, ", ")
end)
-- "Provided BlastPressure is greater than 0 and ExplosionType isn't set to NoCraters"
Show("terrain", function()
	local Around = Region3.new(Origin - Vector3.one * 8, Origin + Vector3.one * 8):ExpandToGrid(4)
	local function Filled()
		local _, Occupancy = workspace.Terrain:ReadVoxels(Around, 4)
		local Sum = 0
		for X = 1, Occupancy.Size.X do
			for Y = 1, Occupancy.Size.Y do
				for Z = 1, Occupancy.Size.Z do
					Sum += Occupancy[X][Y][Z]
				end
			end
		end
		return Sum
	end
	workspace.Terrain:FillBlock(CFrame.new(Origin), Vector3.one * 24, Enum.Material.Ground)
	local Before = Filled()
	Explode({ BlastPressure = 1, ExplosionType = Enum.ExplosionType.NoCraters })
	local Same = Filled() == Before
	Explode({ BlastPressure = 1, ExplosionType = Enum.ExplosionType.Craters })
	return `NoCraters keeps {Same}, Craters digs {Filled() < Before}`
end)
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
