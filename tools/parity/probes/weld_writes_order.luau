-- A part's Position written while joints hold it (weld_writes.luau, weld_writes_shapes.luau): which of its joints are rewritten and which
-- parts it takes along, by the order its joints were made, put in, switched on or pointed at it; with several joints between the same two
-- parts, and in loops, whose joints don't agree on where a part stands.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local Keys = { "A", "B", "C", "D", "E" }
local function Again(Joint)
	Joint.Enabled = false
	Joint.Enabled = true
end
-- joints: { which parts (upper, lower), how far the lower one is, class }, in the order they are made. Roots: the anchored parts
local Shapes = {
	{ "BC AB", { { "BC" }, { "AB" } } },
	{ "AB BC BD BE", { { "AB" }, { "BC" }, { "BD", 12 }, { "BE", 18 } } },
	{ "BC AB BD BE", { { "BC" }, { "AB" }, { "BD", 12 }, { "BE", 18 } } },
	{ "BC BD BE AB", { { "BC" }, { "BD", 12 }, { "BE", 18 }, { "AB" } } },
	{ "BC AB BD BE, from below", { { "BC" }, { "AB" }, { "BD", 12 }, { "BE", 18 } }, Below = true },
	{ "AB BC BD, put in last first", { { "AB" }, { "BC" }, { "BD", 12 } }, In = { 3, 2, 1 } },
	{ "BC AB BD, put in AB first", { { "BC" }, { "AB" }, { "BD", 12 } }, In = { 2, 1, 3 } },
	{ "AB BC BD, AB off and on", { { "AB" }, { "BC" }, { "BD", 12 } }, Then = function(Case) Again(Case.J1) end },
	{ "BC AB BD, BC off and on", { { "BC" }, { "AB" }, { "BD", 12 } }, Then = function(Case) Again(Case.J1) end },
	{ "AB BC BD, AB out and in", { { "AB" }, { "BC" }, { "BD", 12 } }, Then = function(Case)
		local Old = Case.J1.Parent
		Case.J1.Parent = nil
		Case.J1.Parent = Old
	end },
	{ "AB BC BD, AB pointed again", { { "AB" }, { "BC" }, { "BD", 12 } }, Then = function(Case)
		Case.J1.Part1 = nil
		Case.J1.Part1 = Case.B
	end },
	{ "AB BC BD, B out and in", { { "AB" }, { "BC" }, { "BD", 12 } }, Then = function(Case)
		local Old = Case.B.Parent
		Case.B.Parent = nil
		Case.B.Parent = Old
	end },
	{ "BC AB, C anchored", { { "BC" }, { "AB" } }, "C" },
	{ "BD AB BC, A and D anchored", { { "BD", 12 }, { "AB" }, { "BC" } }, "AD" },
	{ "BC BD AB, A and D anchored", { { "BC" }, { "BD", 12 }, { "AB" } }, "AD" },
	{ "AB 6 8", { { "AB", 6 }, { "AB", 8 } } },
	{ "AB 8 6", { { "AB", 8 }, { "AB", 6 } } },
	{ "AB 6 8 10", { { "AB", 6 }, { "AB", 8 }, { "AB", 10 } } },
	{ "AB 10 8 6, BC", { { "AB", 10 }, { "AB", 8 }, { "AB", 6 }, { "BC" } } },
	{ "BC, AB 6 8", { { "BC" }, { "AB", 6 }, { "AB", 8 } } },
	{ "AB 6 8, one from below", { { "AB", 6 }, { "BA", -8 } } },
	{ "AB BC AC 13", { { "AB" }, { "BC" }, { "AC", 13 } } },
	{ "AB AC BC 7", { { "AB" }, { "AC", 12 }, { "BC", 7 } } },
	{ "BC 7 AC AB", { { "BC", 7 }, { "AC", 12 }, { "AB" } } },
	{ "AB BC CD AD 20", { { "AB" }, { "BC" }, { "CD" }, { "AD", 20 } } },
	{ "CD 9 AB BC AD", { { "CD", 9 }, { "AB" }, { "BC" }, { "AD", 18 } } },
	{ "AB, BC held, BD", { { "AB" }, { "BC", 6, "WeldConstraint" }, { "BD", 12 } } },
	{ "AB held, BC BD", { { "AB", 6, "WeldConstraint" }, { "BC" }, { "BD", 12 } } },
	{ "AB held, BD BC", { { "AB", 6, "WeldConstraint" }, { "BD", 12 }, { "BC" } } },
	{ "AB held, BC BD, B larger", { { "AB", 6, "WeldConstraint" }, { "BC" }, { "BD", 12 } }, Large = "B" },
	{ "AB and AB held", { { "AB" }, { "AB", 6, "WeldConstraint" } } },
	{ "AB held twice, BC", { { "AB", 6, "WeldConstraint" }, { "AB", 6, "WeldConstraint" }, { "BC" } } },
}
local Ways = { { "as made", function() end } }
for _, Key in { "A", "B", "C", "D" } do
	table.insert(Ways, { Key .. ".Position", function(Case) Case[Key].Position += Step end, Key })
end
table.insert(Ways, { "B.Position twice", function(Case) Case.B.Position += Step Case.B.Position += Step end, "B" })
table.insert(Ways, { "B.Position, C.Position", function(Case) Case.B.Position += Step Case.C.Position += Step end, "C" })
local function Number(Value)
	return string.format("%g", math.round(Value * 100) / 100 + 0)
end
local function Places(Case)
	local List = {}
	for _, Key in Keys do
		if not Case[Key] then
			continue
		end
		local At = Case[Key].CFrame
		local Offset = At.Position - Case.Origin
		local _, Y = At:ToEulerAnglesYXZ()
		table.insert(List, `{Number(Offset.X)} {Number(Offset.Z)}{if math.abs(Y) > 0.01 then " turned " .. Number(math.deg(Y)) else ""}`)
	end
	return table.concat(List, " | ")
end
local function Offset(Value)
	local _, Y = Value:ToEulerAnglesYXZ()
	return `{Number(Value.X)} {Number(Value.Z)}{if math.abs(Y) > 0.01 then " turned " .. Number(math.deg(Y)) else ""}`
end
local function Holds(Case)
	local List = {}
	for _, Key in { "J1", "J2", "J3", "J4" } do
		local Joint = Case[Key]
		if Joint and Joint:IsA("JointInstance") then
			table.insert(List, `{Offset(Joint.C0)} / {Offset(Joint.C1)}`)
		end
	end
	return table.concat(List, " | ")
end
-- the five properties a moved part names, in their order, as one word
local function Said(Heard)
	local List, Index = {}, 1
	while Index <= #Heard do
		local Whole = true
		for Ahead, Key in All do
			local Next = Heard[Index + Ahead - 1]
			if not Next or Next[1] ~= Heard[Index][1] or Next[2] ~= Key then
				Whole = false
				break
			end
		end
		table.insert(List, if Whole then `{Heard[Index][1]} moved` else `{Heard[Index][1]} {Heard[Index][2]}`)
		Index += if Whole then #All else 1
	end
	return if #List == 0 then "nothing" else table.concat(List, ", ")
end
local Cases = {}
for ShapeIndex, Shape in Shapes do
	local Named = ""
	for _, Spec in Shape[2] do
		Named ..= Spec[1]
	end
	for WayIndex, Way in Ways do
		if Way[3] and not string.find(Named, Way[3]) then
			continue
		end
		local Origin = Vector3.new(WayIndex * 40, 100, ShapeIndex * 100)
		local M = Instance.new("Model")
		local Case = { Origin = Origin, Label = `{Shape[1]}: {Way[1]}`, Way = Way, Heard = {} }
		for Index, Key in Keys do
			if not string.find(Named, Key) then
				continue
			end
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.CanCollide = false
			Part.Size = Vector3.one * (if Key == "A" then 4 elseif Key == Shape.Large then 3 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.Anchored = string.find(Shape[3] or "A", Key) ~= nil
			Part.Parent = M
			Case[Key] = Part
		end
		M.Parent = workspace
		local Joints = {}
		for Index, Spec in Shape[2] do
			local Joint = Instance.new(Spec[3] or "Weld")
			local Upper, Lower = Case[string.sub(Spec[1], 1, 1)], Case[string.sub(Spec[1], 2, 2)]
			local Offset = CFrame.new(0, 0, Spec[2] or 6)
			Joint.Part0, Joint.Part1 = if Shape.Below then Lower else Upper, if Shape.Below then Upper else Lower
			if Joint:IsA("JointInstance") then
				Joint.C0 = if Shape.Below then Offset:Inverse() else Offset
			end
			Joints[Index] = Joint
			Case["J" .. Index] = Joint
		end
		for Index in Joints do
			Joints[if Shape.In then Shape.In[Index] else Index].Parent = M
		end
		if Shape.Then then
			Shape.Then(Case)
		end
		for _, Key in { "A", "B", "C", "D", "E", "J1", "J2", "J3", "J4" } do
			if Case[Key] then
				Case[Key].Changed:Connect(function(Name)
					table.insert(Case.Heard, { Key, Name })
				end)
			end
		end
		table.insert(Cases, Case)
	end
end
for _ = 1, 5 do
	task.wait()
end
for _, Case in Cases do
	table.clear(Case.Heard)
end
for _, Case in Cases do
	Case.Way[2](Case)
	Case.Now = Places(Case)
end
task.wait()
task.wait()
for _, Case in Cases do
	print(Case.Label, "said", Said(Case.Heard))
	local Then = Places(Case)
	print(Case.Label, "stands", Case.Now, if Then == Case.Now then "" else `then {Then}`, "joints", Holds(Case))
end
