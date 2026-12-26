-- Joints that disagree on where a part stands (weld_writes_order.luau): which one places it, with several between the same two parts or
-- two ways of the same length to the root, by the joints' classes, the order they were made in and the order they came into the world
-- in; and what a Position write to that part rewrites.
P.sync()
workspace.Gravity = 0
local Keys = { "A", "B", "C", "D" }
-- joints: { which parts (upper, lower), how far the lower one is, class }, in the order they are made. In: the order they are put in
local Shapes = {
	{ "made 6 8", { { "AB", 6 }, { "AB", 8 } } },
	{ "made 6 8, put in 8 6", { { "AB", 6 }, { "AB", 8 } }, In = { 2, 1 } },
	{ "made 8 6, put in 6 8", { { "AB", 8 }, { "AB", 6 } }, In = { 2, 1 } },
	{ "made 6 8 10, put in 8 10 6", { { "AB", 6 }, { "AB", 8 }, { "AB", 10 } }, In = { 2, 3, 1 } },
	{ "made 6 8, 6 off and on", { { "AB", 6 }, { "AB", 8 } }, Again = 1 },
	{ "made 6 8, no anchor", { { "AB", 6 }, { "AB", 8 } }, "" },
	{ "Weld Snap", { { "AB", 6 }, { "AB", 8, "Snap" } } },
	{ "Snap Weld", { { "AB", 6, "Snap" }, { "AB", 8 } } },
	{ "Weld ManualWeld", { { "AB", 6 }, { "AB", 8, "ManualWeld" } } },
	{ "ManualWeld Weld", { { "AB", 6, "ManualWeld" }, { "AB", 8 } } },
	{ "Weld Motor6D", { { "AB", 6 }, { "AB", 8, "Motor6D" } } },
	{ "Motor6D Weld", { { "AB", 6, "Motor6D" }, { "AB", 8 } } },
	{ "Weld Motor", { { "AB", 6 }, { "AB", 8, "Motor" } } },
	{ "Motor Weld", { { "AB", 6, "Motor" }, { "AB", 8 } } },
	{ "Motor Motor6D", { { "AB", 6, "Motor" }, { "AB", 8, "Motor6D" } } },
	{ "Motor6D Motor", { { "AB", 6, "Motor6D" }, { "AB", 8, "Motor" } } },
	{ "Motor6D Motor6D", { { "AB", 6, "Motor6D" }, { "AB", 8, "Motor6D" } } },
	{ "WeldConstraint Weld", { { "AB", 6, "WeldConstraint" }, { "AB", 8 } } },
	{ "WeldConstraint Motor6D", { { "AB", 6, "WeldConstraint" }, { "AB", 8, "Motor6D" } } },
	{ "Weld WeldConstraint, C0 to 8", { { "AB", 6 }, { "AB", 6, "WeldConstraint" } }, Then = function(Case) Case.J1.C0 = CFrame.new(0, 0, 8) end },
	{ "Motor6D WeldConstraint, C0 to 8", { { "AB", 6, "Motor6D" }, { "AB", 6, "WeldConstraint" } }, Then = function(Case) Case.J1.C0 = CFrame.new(0, 0, 8) end },
	{ "AB BC AB 8", { { "AB", 6 }, { "BC", 6 }, { "AB", 8 } } },
	{ "AB BC AB 8, put in last first", { { "AB", 6 }, { "BC", 6 }, { "AB", 8 } }, In = { 3, 2, 1 } },
	{ "BC AB AB 8 BD", { { "BC", 6 }, { "AB", 6 }, { "AB", 8 }, { "BD", 12 } } },
	{ "AB AD BC DC 9", { { "AB", 6 }, { "AD", 18 }, { "BC", 6 }, { "DC", -9 } } },
	{ "AB AD DC 9 BC", { { "AB", 6 }, { "AD", 18 }, { "DC", -9 }, { "BC", 6 } } },
	{ "BC DC 9 AB AD", { { "BC", 6 }, { "DC", -9 }, { "AB", 6 }, { "AD", 18 } } },
	{ "DC 9 BC AD AB", { { "DC", -9 }, { "BC", 6 }, { "AD", 18 }, { "AB", 6 } } },
	{ "AB AD BC DC 9, put in last first", { { "AB", 6 }, { "AD", 18 }, { "BC", 6 }, { "DC", -9 } }, In = { 4, 3, 2, 1 } },
	{ "AD AB BC DC 9, no anchor", { { "AD", 18 }, { "AB", 6 }, { "BC", 6 }, { "DC", -9 } }, "" },
	{ "AB AD BC Motor6D DC 9", { { "AB", 6 }, { "AD", 18 }, { "BC", 6, "Motor6D" }, { "DC", -9 } } },
	{ "AB AD BC DC 9 Motor6D", { { "AB", 6 }, { "AD", 18 }, { "BC", 6 }, { "DC", -9, "Motor6D" } } },
	{ "AB Motor6D BC AC 13 Motor6D", { { "AB", 6, "Motor6D" }, { "BC", 6 }, { "AC", 13, "Motor6D" } } },
}
local Ways = {
	{ "as made", function() end },
	{ "B.Position", function(Case) Case.B.Position += Vector3.new(0, 0, 4) end },
	{ "J1 off", function(Case) Case.J1.Enabled = false end },
	{ "J2 off", function(Case) Case.J2.Enabled = false end },
}
local function Number(Value)
	return string.format("%g", math.round(Value * 100) / 100 + 0)
end
local function Places(Case)
	local List = {}
	for _, Key in Keys do
		if Case[Key] then
			local Offset = Case[Key].Position - Case.Origin
			table.insert(List, `{Number(Offset.X)} {Number(Offset.Z)}`)
		end
	end
	return table.concat(List, " | ")
end
local function Holds(Case)
	local List = {}
	for _, Key in { "J1", "J2", "J3", "J4" } do
		local Joint = Case[Key]
		if Joint and Joint:IsA("JointInstance") then
			table.insert(List, `{Number(Joint.C0.Z)} / {Number(Joint.C1.Z)}`)
		end
	end
	return table.concat(List, " | ")
end
local Cases = {}
for ShapeIndex, Shape in Shapes do
	local Named = ""
	for _, Spec in Shape[2] do
		Named ..= Spec[1]
	end
	for WayIndex, Way in Ways do
		local Origin = Vector3.new(WayIndex * 40, 100, ShapeIndex * 100)
		local M = Instance.new("Model")
		local Case = { Origin = Origin, Label = `{Shape[1]}: {Way[1]}`, Way = Way }
		for Index, Key in Keys do
			if not string.find(Named, Key) then
				continue
			end
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.CanCollide = false
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.Anchored = string.find(Shape[3] or "A", Key) ~= nil
			Part.Parent = M
			Case[Key] = Part
		end
		M.Parent = workspace
		local Joints = {}
		for Index, Spec in Shape[2] do
			local Joint = Instance.new(Spec[3] or "Weld")
			Joint.Part0, Joint.Part1 = Case[string.sub(Spec[1], 1, 1)], Case[string.sub(Spec[1], 2, 2)]
			if Joint:IsA("JointInstance") then
				Joint.C0 = CFrame.new(0, 0, Spec[2])
			end
			Joints[Index] = Joint
			Case["J" .. Index] = Joint
		end
		local Steps = {}
		for Index in Joints do
			local Joint = Joints[if Shape.In then Shape.In[Index] else Index]
			Joint.Parent = M
			table.insert(Steps, (Places(Case)))
		end
		if Shape.Again then
			Joints[Shape.Again].Enabled = false
			table.insert(Steps, (Places(Case)))
			Joints[Shape.Again].Enabled = true
			table.insert(Steps, (Places(Case)))
		end
		if Shape.Then then
			Shape.Then(Case)
			table.insert(Steps, (Places(Case)))
		end
		if WayIndex == 1 then
			print(`{Shape[1]}: put in`, table.concat(Steps, " then "))
		end
		table.insert(Cases, Case)
	end
end
for _ = 1, 5 do
	task.wait()
end
for _, Case in Cases do
	Case.Way[2](Case)
	Case.Now = Places(Case)
end
task.wait()
task.wait()
for _, Case in Cases do
	local Then = Places(Case)
	print(Case.Label, "stands", Case.Now, if Then == Case.Now then "" else `then {Then}`, "joints", Holds(Case))
end
