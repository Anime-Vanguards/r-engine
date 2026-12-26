-- What Model:MoveTo and Model:move do with a WeldConstraint to a part outside the model: when it holds again afterwards, by what can
-- collide, what is anchored, how far they go and what they meet; which joints Model:move makes with what it then touches; whether a
-- model inside another keeps the pivot it is moved to; and where turned parts end to the bit.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local function Block(Name, Size, At, Parent, Values)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.Anchored = Name, Vector3.one * Size, At, true
	for Key, Value in Values or {} do
		(Part :: any)[Key] = Value
	end
	Part.Parent = Parent
	return Part
end
local function Names(Part)
	local List = {}
	for _, Joint in Part:GetJoints() do
		local Other = if Joint.Part0 == Part then Joint.Part1 else Joint.Part0
		table.insert(List, `{Joint.ClassName} {Other.Name}`)
	end
	table.sort(List)
	return if #List == 0 then "none" else table.concat(List, ", ")
end
local Ways = {
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
	{ "MoveTo as it is", function(M) M:MoveTo(M:GetPivot().Position) end },
	{ "move", function(M) (M :: any):move(M:GetPivot().Position + Step) end },
}
local No = { CanCollide = false }
-- { what differs, the outer part's, the held part's, the values of another part in the model (none without), more }
local Cases = {
	{ "alike", {}, {}, {} },
	{ "alone", {}, {} },
	{ "the outer part can't collide", No, {}, {} },
	{ "the held part can't collide", {}, No, {} },
	{ "the held part alone can't collide", {}, No },
	{ "the other part can't collide", {}, {}, No },
	{ "neither part of the model can collide", {}, No, No },
	{ "nothing can collide", No, No, No },
	{ "nothing answers queries", { CanQuery = false }, { CanQuery = false }, { CanQuery = false } },
	{ "nothing touches", { CanTouch = false }, { CanTouch = false }, { CanTouch = false } },
	{ "the outer part free", { Anchored = false }, {}, {} },
	{ "the held part free", {}, { Anchored = false }, {} },
	{ "all free", { Anchored = false }, { Anchored = false }, { Anchored = false } },
	{ "all free, can't collide", { Anchored = false, CanCollide = false }, { Anchored = false, CanCollide = false }, { Anchored = false, CanCollide = false } },
	{ "far", {}, {}, {}, Far = true },
	{ "into a wall", {}, {}, {}, Wall = true },
	{ "into a wall, can't collide", {}, No, No, Wall = true },
	{ "the constraint in the model", {}, {}, {}, Within = true },
	{ "the constraint the other way round", {}, {}, {}, Reversed = true },
	{ "two constraints", {}, {}, {}, Second = true },
	{ "two constraints, the held part can't collide", {}, No, {}, Second = true },
	{ "two constraints, the other part can't collide", {}, {}, No, Second = true },
	{ "switched off before", {}, {}, {}, Off = true },
	{ "touching the outer part", {}, {}, {}, Near = true },
	{ "touching the outer part, can't collide", No, No, No, Near = true },
	{ "a Weld beside it", {}, {}, {}, Weld = true },
	{ "a Weld beside it, can't collide", {}, No, No, Weld = true },
}
local All = {}
for CaseIndex, Spec in Cases do
	for WayIndex, Way in Ways do
		local At = Vector3.new(CaseIndex * 60, 100, WayIndex * 100)
		local M, Rest = Instance.new("Model"), Instance.new("Folder")
		local Outer = Block("Outer", 2, At, Rest, Spec[2])
		local Held = Block("Held", 2, At + Vector3.zAxis * (if Spec.Near then 2 else 6), M, Spec[3])
		local Other = if Spec[4] then Block("Other", 2, At + Vector3.zAxis * 12, M, Spec[4]) else nil
		if Spec.Wall then
			Block("Wall", 3, At + Vector3.zAxis * 11, Rest)
		end
		local Heard = {}
		local function Hold(Name, From, To, Class)
			local Joint = Instance.new(Class or "WeldConstraint")
			Joint.Name = Name
			Joint.Part0, Joint.Part1 = From, To
			if Joint:IsA("Weld") then
				Joint.C0 = From.CFrame:ToObjectSpace(To.CFrame)
			end
			Joint.Enabled = not Spec.Off
			Joint.Parent = if Spec.Within then M else Rest
			Joint.Changed:Connect(function(Property)
				table.insert(Heard, `{Name} {Property} {tostring((Joint :: any)[Property])}`)
			end)
			return Joint
		end
		local Joint = if Spec.Reversed then Hold("J1", Held, Outer) else Hold("J1", Outer, Held)
		if Spec.Second then
			Hold("J2", Outer, Other)
		end
		if Spec.Weld then
			Hold("J3", Outer, Held, "Weld")
		end
		Rest.Parent = workspace
		M.Parent = workspace
		table.insert(All, { Label = `{Spec[1]}: {Way[1]}`, Model = M, Held = Held, Outer = Outer, Other = Other, Joint = Joint, Heard = Heard, At = At, Do = Way[2], Far = Spec.Far })
	end
end
for _ = 1, 3 do
	task.wait()
end
for _, Case in All do
	table.clear(Case.Heard)
	if Case.Far then
		Case.Model:MoveTo(Case.Model:GetPivot().Position + Vector3.xAxis * 3000)
	else
		Case.Do(Case.Model)
	end
	Case.Now = `{tostring(Case.Joint.Enabled)} {tostring(Case.Joint.Active)} {Names(Case.Held)}`
end
for _ = 1, 3 do
	task.wait()
end
local function Offset(Part, At)
	local From = Part.Position - At
	return string.format("%.2f %.2f %.2f", From.X + 0, math.round(From.Y * 100) / 100 + 0, From.Z + 0)
end
for _, Case in All do
	print(Case.Label, "at once", Case.Now)
	print(Case.Label, "then", tostring(Case.Joint.Enabled), tostring(Case.Joint.Active), "held", Names(Case.Held), "outer", Names(Case.Outer), "other", if Case.Other then Names(Case.Other) else "-")
	print(Case.Label, "heard", if #Case.Heard == 0 then "nothing" else table.concat(Case.Heard, ", "))
	print(Case.Label, "stands", Offset(Case.Outer, Case.At), "|", Offset(Case.Held, Case.At), "|", if Case.Other then Offset(Case.Other, Case.At) else "-")
end

-- the joints Model:move makes with what the model touches after it: by the touching faces' surfaces and by what is joined already
local function Joints(Under)
	local List = {}
	for _, Each in Under:GetDescendants() do
		if Each:IsA("JointInstance") or Each:IsA("WeldConstraint") then
			local C0, C1 = if Each:IsA("JointInstance") then Each.C0 else CFrame.identity, if Each:IsA("JointInstance") then Each.C1 else CFrame.identity
			local function Frame(Value)
				local X, Y, Z = Value:ToEulerAnglesXYZ()
				return string.format("%.2f %.2f %.2f / %.0f %.0f %.0f", Value.X + 0, Value.Y + 0, Value.Z + 0, math.deg(X) + 0, math.deg(Y) + 0, math.deg(Z) + 0)
			end
			table.insert(List, `{Each.ClassName} {Each.Name} in {Each.Parent.Name}: {tostring(Each.Part0)} {Frame(C0)}, {tostring(Each.Part1)} {Frame(C1)}`)
		end
	end
	table.sort(List)
	return if #List == 0 then "none" else table.concat(List, "; ")
end
local Surfaces = { "Smooth", "Glue", "Weld", "Studs", "Inlet", "Universal", "Hinge", "Motor", "SmoothNoOutlines" }
for Index, Surface in Surfaces do
	for _, Method in { "move", "MoveTo" } do
		local At = Vector3.new(Index * 40, 300, if Method == "move" then 0 else 100)
		local Folder, M = Instance.new("Folder"), Instance.new("Model")
		local Base = Block("Base", 4, At, Folder)
		local Top, Side = Block("Top", 2, At + Vector3.new(0, 10, 0), M), Block("Side", 2, At + Vector3.new(0, 10, 2), M)
		Top.BottomSurface = Enum.SurfaceType[Surface]
		M.Parent, Folder.Parent = Folder, workspace
		M.PrimaryPart = Top;
		(M :: any)[Method](M, At + Vector3.new(0, 3, 0))
		print(`{Method} onto a part, {Surface}:`, string.format("%.2f", Top.Position.Y - At.Y), Joints(Folder))
		Side:Destroy()
	end
end

-- a model in the moved one: whether it has a pivot of its own from then on
local Pivots = {
	{ "PivotTo", function(M) M:PivotTo(M:GetPivot() + Step) end },
	{ "PivotTo as it is", function(M) M:PivotTo(M:GetPivot()) end },
	{ "TranslateBy", function(M) M:TranslateBy(Step) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.5) end },
	{ "a part above it", function(_, Above) Above:PivotTo(Above.CFrame + Step) end },
	{ "nothing", function() end },
}
for Index, Way in Pivots do
	for Kind, Set in { "never set", "set", "empty" } do
		local At = Vector3.new(Index * 40, 500, Kind * 60)
		local Folder = Instance.new("Folder")
		local Above = Block("Above", 2, At, Folder)
		local M = Instance.new("Model")
		M.Parent = Above
		Block("First", 2, At + Vector3.zAxis * 6, M)
		local Inner = Instance.new("Model")
		Inner.Parent = M
		local Part = if Set ~= "empty" then Block("Part", 2, At + Vector3.zAxis * 12, Inner) else nil
		if Set == "set" then
			Inner.WorldPivot = CFrame.new(At + Vector3.zAxis * 9)
		end
		Folder.Parent = workspace
		local Heard = {}
		for _, Each in { M, Inner } do
			Each.Changed:Connect(function(Property)
				table.insert(Heard, `{if Each == M then "model" else "inner"} {Property}`)
			end)
		end
		Way[2](M, Above)
		local function Z(Model)
			return string.format("%.2f", Model:GetPivot().Position.Z - At.Z)
		end
		local After = `{Z(M)} {Z(Inner)}`
		Block("New", 2, At + Vector3.zAxis * 30, Inner)
		local Grown = `{Z(M)} {Z(Inner)}`
		task.wait()
		print(`inner model, {Set}, {Way[1]}:`, After, "with one part more", Grown, "heard", table.concat(Heard, ", "))
		Folder:Destroy()
	end
end

-- where turned parts go, to the bit
for Index, Way in { Pivots[1], Pivots[3], Pivots[4] } do
	local M = Instance.new("Model")
	local Made = {}
	for At = 1, 4 do
		local Part = Block("Part", 1, Vector3.zero, M, { CanCollide = false })
		Part.CFrame = CFrame.new(At * 3.137 + 0.1, 700 + At * 1.7 + Index * 50, At * 0.913) * CFrame.Angles(At * 0.7, At * 1.3, At * 0.37)
		Made[At] = Part
	end
	M.Parent = workspace
	Way[2](M)
	M:TranslateBy(Vector3.new(0.123, -0.456, 0.789))
	for At, Part in Made do
		local List = {}
		for _, Value in { Part.CFrame:GetComponents() } do
			table.insert(List, string.format("%.9g", Value))
		end
		print(`{Way[1]}, then TranslateBy: part {At}`, table.concat(List, " "))
	end
end
