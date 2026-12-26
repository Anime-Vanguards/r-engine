-- Seeded graphs of joints that disagree on where their parts stand: which joints place the parts (each joint's offset is a power of two, so
-- a part's place is the sum of those it hangs by), which are Active and which part each assembly's root is, with no part anchored, one and
-- two, parts of three sizes, some Massless or with a RootPriority, joints of one class and of several, put in as made or in another order;
-- then with a joint switched off, and on again, and with a part anchored or let go.
-- members: JointInstance.Active, BasePart.AssemblyRootPart
P.sync()
workspace.Gravity = 0
local Keys = { "A", "B", "C", "D", "E" }
local Kinds = { "Weld", "Snap", "ManualWeld", "Motor", "Motor6D" }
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
for Graph = 1, 96 do
	State = Graph * 7919
	for _ = 1, 5 do
		Pick(2)
	end
	local Origin = Vector3.new(Graph % 12 * 60, 100, math.floor(Graph / 12) * 1000)
	local Case = { Origin = Origin, Parts = {}, Joints = {} }
	local M = Instance.new("Model")
	local Anchored, Notes = Graph % 3, {}
	for Index, Slot in Shuffled(#Keys) do
		local Key, Size = Keys[Index], Pick(3)
		local Part = Instance.new("Part")
		Part.Name = Key
		Part.CanCollide, Part.CanTouch, Part.CanQuery = false, false, false
		Part.Size = Vector3.one * Size
		Part.Position = Origin + Vector3.zAxis * -20 * Index
		Part.Anchored = Slot <= Anchored
		local Note = `{Key}{Size}{if Part.Anchored then " anchored" else ""}`
		if Graph > 60 and Pick(4) == 1 then
			Part.Massless = true
			Note ..= " massless"
		end
		if Graph > 60 and Pick(5) == 1 then
			Part.RootPriority = 5
			Note ..= " first"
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
		local Joint = Instance.new(if Graph > 36 then Kinds[Pick(#Kinds)] else "Weld")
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
	Case.Changed = Pick(Count)
	Case.Part = Keys[Pick(#Keys)]
	Case.Label = `graph {Graph}`
	table.insert(Cases, Case)
end
local function Shown(What)
	for _, Case in Cases do
		print(Case.Label, What, Show(Case))
	end
end
Shown("at once")
for _ = 1, 5 do
	task.wait()
end
Shown("stands")
for _, Case in Cases do
	Case.Joints[Case.Changed].Enabled = false
	print(Case.Label, "joint", Case.Changed, "off", Show(Case))
end
for _, Case in Cases do
	Case.Joints[Case.Changed].Enabled = true
	print(Case.Label, "joint", Case.Changed, "on", Show(Case))
end
for _, Case in Cases do
	local Part = Case.Parts[Case.Part]
	Part.Anchored = not Part.Anchored
	print(Case.Label, Case.Part, if Part.Anchored then "anchored" else "let go", Show(Case))
end
task.wait()
task.wait()
Shown("at last")
