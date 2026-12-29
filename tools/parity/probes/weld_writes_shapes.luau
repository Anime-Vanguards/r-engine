-- parity: physics=on
-- weld_writes.luau for other shapes of assembly: a loop, two welds between the same parts, a star, two anchored parts, a root chosen by
-- RootPriority, a longer chain, and models that hold a part of the assembly or parts that nothing joins. Which parts and joints say
-- Changed, where the parts stand at once and two frames later, and what the joints hold then.
P.sync()
workspace.Gravity = 0
local Step, Turn = Vector3.new(0, 0, 4), Vector3.new(0, 90, 0)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local Keys = { "A", "B", "C", "D" }
local function Bulk(Parts, Mode)
	local Places = {}
	for Index, Part in Parts do
		Places[Index] = Part.CFrame + Step
	end
	workspace:BulkMoveTo(Parts, Places, Mode)
end
-- joints as { upper, lower }: the lower one is Part1
local Shapes = {
	{ "loop", { "AB", "BC", "AC" }, "A" },
	{ "loop, C first", { "AC", "BC", "AB" }, "A" },
	{ "two welds", { "AB", "AB", "BC" }, "A" },
	{ "star", { "AB", "AC" }, "A" },
	{ "chain of four", { "AB", "BC", "CD" }, "A" },
	{ "A and B anchored", { "AB", "BC" }, "AB" },
	{ "A and C anchored", { "AB", "BC" }, "AC" },
	{ "C by RootPriority", { "AB", "BC" }, "", Priority = "C" },
	{ "C anchored", { "AB", "BC" }, "C" },
	{ "nothing joined", {}, "A" },
}
local Ways = {}
for _, Key in { "A", "B", "C" } do
	table.insert(Ways, { Key .. ".CFrame", function(Case) Case[Key].CFrame += Step end })
	table.insert(Ways, { Key .. ".Position", function(Case) Case[Key].Position += Step end })
	table.insert(Ways, { Key .. ".Orientation", function(Case) Case[Key].Orientation = Turn end })
	table.insert(Ways, { "bulk " .. Key, function(Case) Bulk({ Case[Key] }) end })
end
table.insert(Ways, { "C.Position, B.Position", function(Case) Case.C.Position += Step Case.B.Position += Step end })
table.insert(Ways, { "B.Position, A.CFrame", function(Case) Case.B.Position += Step Case.A.CFrame += Step end })
-- what the model holds, for each of its own moves
local Held = { "ABCD", "AB", "BC", "C" }
local Moves = {
	{ "PivotTo", function(Model) Model:PivotTo(Model:GetPivot() + Step) end },
	{ "PivotTo turned", function(Model) Model:PivotTo(Model:GetPivot() * CFrame.Angles(0, math.pi / 2, 0)) end },
	{ "TranslateBy", function(Model) Model:TranslateBy(Step) end },
	{ "MoveTo", function(Model) Model:MoveTo(Model:GetPivot().Position + Step) end },
	{ "ScaleTo", function(Model) Model:ScaleTo(1.5) end },
	{ "PivotTo as it is", function(Model) Model:PivotTo(Model:GetPivot()) end },
}
for _, Hold in Held do
	for _, Move in Moves do
		table.insert(Ways, { `{Hold}:{Move[1]}`, function(Case) Move[2](Case.Model) end, Hold = Hold })
	end
end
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
	for _, Key in { "J1", "J2", "J3" } do
		local Joint = Case[Key]
		if Joint then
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
	for WayIndex, Way in Ways do
		local Origin = Vector3.new(WayIndex * 40, 100, ShapeIndex * 80)
		local M, Rest = Instance.new("Model"), Instance.new("Folder")
		local Case = { Origin = Origin, Label = `{Shape[1]}: {Way[1]}`, Way = Way, Heard = {}, Model = M }
		for Index, Key in Keys do
			if Key == "D" and Shape[1] ~= "chain of four" then
				continue
			end
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.Anchored = string.find(Shape[3], Key) ~= nil
			Part.RootPriority = if Shape.Priority == Key then 1 else 0
			Part.Parent = if not Way.Hold or string.find(Way.Hold, Key) then M else Rest
			Case[Key] = Part
		end
		for Index, Pair in Shape[2] do
			local Joint = Instance.new("Weld")
			local Upper, Lower = Case[string.sub(Pair, 1, 1)], Case[string.sub(Pair, 2, 2)]
			Joint.Part0, Joint.Part1 = Upper, Lower
			Joint.C0 = CFrame.new(Lower.Position - Upper.Position)
			Joint.Parent = Rest
			Case["J" .. Index] = Joint
		end
		Rest.Parent = workspace
		M.Parent = workspace
		for _, Key in { "A", "B", "C", "D", "J1", "J2", "J3" } do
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
