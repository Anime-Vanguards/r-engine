-- parity: loopback
-- What a client is told when its server moves one part of an assembly (weld_writes.luau says what the server's own side does): what the
-- parts and joints of its copy say, where they stand and what the joints hold.
local Step, Turn = Vector3.new(0, 0, 4), Vector3.new(0, 90, 0)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local function Moved(Part)
	return Part.CFrame + Step
end
local function Bulk(Parts, Mode)
	local Places = {}
	for Index, Part in Parts do
		Places[Index] = Moved(Part)
	end
	workspace:BulkMoveTo(Parts, Places, Mode)
end
local Fire, Quiet = Enum.BulkMoveMode.FireAllEvents, Enum.BulkMoveMode.FireCFrameChanged
local Ways = {
	{ "A.CFrame", function(A) A.CFrame = Moved(A) end },
	{ "A.Position", function(A) A.Position += Step end },
	{ "A.Orientation", function(A) A.Orientation = Turn end },
	{ "A:PivotTo", function(A) A:PivotTo(Moved(A)) end },
	{ "B.CFrame", function(_, B) B.CFrame = Moved(B) end },
	{ "B.CFrame turned", function(_, B) B.CFrame *= CFrame.Angles(0, math.pi / 2, 0) end },
	{ "B.Position", function(_, B) B.Position += Step end },
	{ "B.Orientation", function(_, B) B.Orientation = Turn end },
	{ "B.Rotation", function(_, B) B.Rotation = Turn end },
	{ "B.Position as it is", function(_, B) B.Position = B.Position end },
	{ "B:PivotTo", function(_, B) B:PivotTo(Moved(B)) end },
	{ "C.CFrame", function(_, _, C) C.CFrame = Moved(C) end },
	{ "C.Position", function(_, _, C) C.Position += Step end },
	{ "C.Orientation", function(_, _, C) C.Orientation = Turn end },
	{ "B.Position, B.CFrame", function(_, B) B.Position += Step B.CFrame = Moved(B) end },
	{ "B.CFrame, B.Position", function(_, B) B.CFrame = Moved(B) B.Position += Step end },
	{ "bulk A", function(A) Bulk({ A }, Fire) end },
	{ "bulk B", function(_, B) Bulk({ B }, Fire) end },
	{ "bulk B, CFrame only", function(_, B) Bulk({ B }, Quiet) end },
	{ "bulk C", function(_, _, C) Bulk({ C }, Fire) end },
	{ "bulk A B", function(A, B) Bulk({ A, B }, Fire) end },
	{ "bulk B A", function(A, B) Bulk({ B, A }, Fire) end },
	{ "bulk A B C", function(A, B, C) Bulk({ A, B, C }, Fire) end },
	{ "bulk B C", function(_, B, C) Bulk({ B, C }, Fire) end },
	{ "model:PivotTo", function(A) A.Parent:PivotTo(A.Parent:GetPivot() + Step) end },
	{ "model:TranslateBy", function(A) A.Parent:TranslateBy(Step) end },
	{ "model:MoveTo", function(A) A.Parent:MoveTo(A.Parent:GetPivot().Position + Step) end },
	{ "J1.C0", function(_, _, _, J) if J:IsA("JointInstance") then J.C0 += Step end end },
	{ "J1.C1", function(_, _, _, J) if J:IsA("JointInstance") then J.C1 += Step end end },
}
-- the two joints' classes, and whether the part nearer the root is Part0
local Kinds = {
	{ "Weld", "Weld", "Weld", true },
	{ "loose Weld", "Weld", "Weld", true },
	{ "Weld from below", "Weld", "Weld", false },
	{ "Motor6D", "Motor6D", "Motor6D", true },
	{ "WeldConstraint", "WeldConstraint", "WeldConstraint", true },
	{ "Weld, WeldConstraint", "Weld", "WeldConstraint", true },
	{ "WeldConstraint, Weld", "WeldConstraint", "Weld", true },
}
local function Name(Kind, Way)
	return `{Kind}_{Way}`
end
local function Number(Value)
	return string.format("%g", math.round(Value * 100) / 100 + 0)
end
local function Places(Case)
	local List = {}
	for _, Key in { "A", "B", "C" } do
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
	for _, Key in { "J1", "J2" } do
		local Joint = Case[Key]
		if Joint:IsA("JointInstance") then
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
local function Listen(Case)
	Case.Heard = {}
	for _, Key in { "A", "B", "C", "J1", "J2" } do
		Case[Key].Changed:Connect(function(Property)
			table.insert(Case.Heard, { Key, Property })
		end)
	end
end
--- server
workspace.Gravity = 0
local Cases = {}
for KindIndex, Kind in Kinds do
	for WayIndex, Way in Ways do
		local Origin = Vector3.new(WayIndex * 40, 60, KindIndex * 60)
		local M = Instance.new("Model")
		M.Name = Name(KindIndex, WayIndex)
		M:SetAttribute("Origin", Origin)
		local Case = { Origin = Origin, Kind = Kind, Way = Way }
		for Index, Key in { "A", "B", "C" } do
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.Anchored = Key == "A" and Kind[1] ~= "loose Weld"
			Part.Parent = M
			Case[Key] = Part
		end
		for Index, Pair in { { "A", "B" }, { "B", "C" } } do
			local Joint = Instance.new(Kind[Index + 1])
			Joint.Name = "J" .. Index
			local Upper, Lower = Case[Pair[1]], Case[Pair[2]]
			Joint.Part0, Joint.Part1 = if Kind[4] then Upper else Lower, if Kind[4] then Lower else Upper
			if Joint:IsA("JointInstance") then
				Joint.C0 = CFrame.new(0, 0, if Kind[4] then 6 else -6)
			end
			Joint.Parent = M
			Case["J" .. Index] = Joint
		end
		M.Parent = workspace
		if Kind[1] == "loose Weld" then
			Case.A:SetNetworkOwner(nil)
		end
		table.insert(Cases, Case)
	end
end
P.meet("made")
P.meet("listening")
for _, Case in Cases do
	Case.Way[2](Case.A, Case.B, Case.C, Case.J1)
end
P.meet("done")
P.meet("over")
--- client
P.meet("made")
local Cases = {}
for KindIndex, Kind in Kinds do
	for WayIndex, Way in Ways do
		local M = workspace:WaitForChild(Name(KindIndex, WayIndex), 30)
		local Case = { Origin = M:GetAttribute("Origin"), Kind = Kind, Way = Way }
		for _, Key in { "A", "B", "C", "J1", "J2" } do
			Case[Key] = M:WaitForChild(Key, 30)
		end
		Listen(Case)
		table.insert(Cases, Case)
	end
end
for _ = 1, 10 do
	task.wait()
end
for _, Case in Cases do
	table.clear(Case.Heard)
end
P.meet("listening")
P.meet("done")
for _ = 1, 60 do
	task.wait()
end
for _, Case in Cases do
	local Label = `{Case.Kind[1]}: {Case.Way[1]}`
	print(Label, "said", Said(Case.Heard))
	print(Label, "stands", Places(Case), "joints", Holds(Case))
end
P.meet("over")
