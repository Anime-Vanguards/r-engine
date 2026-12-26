-- Which joints of a ring place its parts (weld_rings.luau), by what their two parts are: most of them Massless, with a RootPriority of
-- several values, seats, and parts whose face, volume and length rank them differently.
-- members: JointInstance.Active, BasePart.AssemblyRootPart
P.sync()
workspace.Gravity = 0
local Keys = { "A", "B", "C", "D", "E" }
local Kinds = { "Weld", "Snap", "ManualWeld", "Motor", "Motor6D" }
local Sizes = { Vector3.new(4, 4, 0.5), Vector3.new(3, 3, 3), Vector3.new(6, 1, 1), Vector3.new(2, 2, 2), Vector3.new(1, 1, 1) }
local State = 0
local function Pick(Count)
	State = State * 48271 % 2147483647
	return State % Count + 1
end
local function Shuffled(Count)
	local List = table.create(Count)
	for Index = 1, Count do
		List[Index] = Index
	end
	for Index = Count, 2, -1 do
		local Other = Pick(Index)
		List[Index], List[Other] = List[Other], List[Index]
	end
	return List
end
local function Show(Case)
	local Places, Roots, Left = {}, {}, {}
	for _, Key in Keys do
		local Part = Case.Parts[Key]
		table.insert(Places, string.format("%g", math.round((Part.Position.Z - Case.Origin.Z) * 100) / 100 + 0))
		table.insert(Roots, Part.AssemblyRootPart.Name)
	end
	for Index, Joint in Case.Joints do
		if Joint.Enabled and not Joint.Active then
			table.insert(Left, Index)
		end
	end
	return `{table.concat(Places, " ")} roots {table.concat(Roots, "")} left out {table.concat(Left, " ")}`
end
local Cases = {}
for Graph = 1, 160 do
	State = Graph * 104729
	for _ = 1, 5 do
		Pick(2)
	end
	local Origin = Vector3.new(Graph % 12 * 60, 100, math.floor(Graph / 12) * 1000)
	local Case = { Origin = Origin, Parts = {}, Joints = {} }
	local M = Instance.new("Model")
	local Anchored, Notes = Graph % 3, {}
	for Index, Slot in Shuffled(#Keys) do
		local Key, Size = Keys[Index], Pick(#Sizes)
		local Class = if Pick(8) == 1 then "Seat" else "Part"
		local Part = Instance.new(Class)
		Part.Name = Key
		Part.CanCollide, Part.CanTouch, Part.CanQuery = false, false, false
		Part.Size = Sizes[Size]
		Part.Position = Origin + Vector3.zAxis * -20 * Index
		Part.Anchored = Slot <= Anchored
		local Note = `{Key}{Size}{if Part.Anchored then " anchored" else ""}{if Class == "Seat" then " seat" else ""}`
		if Pick(5) <= 3 then
			Part.Massless = true
			Note ..= " massless"
		end
		if Pick(3) == 1 then
			Part.RootPriority = Pick(3) * 5 - 10
			Note ..= ` first {Part.RootPriority}`
		end
		table.insert(Notes, Note)
		Part.Parent = M
		Case.Parts[Key] = Part
	end
	M.Parent = workspace
	local Count = 4 + Pick(4)
	local Made = {}
	for Index = 1, Count do
		local First = Pick(#Keys)
		local Second = (First + Pick(#Keys - 1) - 1) % #Keys + 1
		local Joint = Instance.new(if Graph > 110 then Kinds[Pick(#Kinds)] else "Weld")
		Joint.Part0, Joint.Part1 = Case.Parts[Keys[First]], Case.Parts[Keys[Second]]
		Joint.C0 = CFrame.new(0, 0, 2 ^ Index)
		Case.Joints[Index] = Joint
		table.insert(Made, `{Keys[First]}{Keys[Second]}{if Joint.ClassName == "Weld" then "" else " " .. Joint.ClassName}`)
	end
	local In = if Graph % 2 == 0 then Shuffled(Count) else nil
	for Index = 1, Count do
		Case.Joints[if In then In[Index] else Index].Parent = M
	end
	print(`graph {Graph}:`, table.concat(Notes, ", "), "|", table.concat(Made, ", "), if In then "| put in " .. table.concat(In, " ") else "")
	Case.Label = `graph {Graph}`
	table.insert(Cases, Case)
end
local function Shown(What)
	for _, Case in Cases do
		print(Case.Label, What, Show(Case))
	end
end
for _ = 1, 5 do
	task.wait()
end
Shown("stands")
