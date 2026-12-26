-- What a model's own moves do to the models in it that have a PrimaryPart, to the bit (weld_model_moves_last.luau has those without
-- one); which moves work on a model that is in no world; and whether the WeldConstraints that MoveTo switched off wait together or
-- each in its own world.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local Storage = game:GetService("ReplicatedStorage")
local Row = 0
local function Place()
	Row += 1
	return Vector3.new((Row % 40) * 60, 100, (Row // 40) * 80)
end
local function Block(Name, Size, At, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.Anchored = Name, Vector3.one * Size, At, true
	Part.Parent = Parent
	return Part
end
local function Bits(Value)
	local List = {}
	for _, Each in { Value:GetComponents() } do
		table.insert(List, string.format("%.9g", Each))
	end
	return table.concat(List, " ")
end
local Turned = CFrame.new(3.137, 101.7, 0.913) * CFrame.Angles(0.7, 1.3, 0.37)
local Targets = {
	CFrame.new(-7.31, 63.17, 22.9) * CFrame.Angles(-1.1, 0.4, 2.2),
	CFrame.new(41.07, 80.33, -12.6) * CFrame.Angles(0.3, 2.9, -0.8),
	CFrame.new(3.6, 90.21, 7.77) * CFrame.Angles(2.1, -0.6, 0.9),
}
local Ways = {
	{ "PivotTo", function(M) M:PivotTo(Targets[1]) end },
	{ "SetPrimaryPartCFrame", function(M) M:SetPrimaryPartCFrame(Targets[1]) end },
	{ "SetPrimaryPartCFrame to 2", function(M) M:SetPrimaryPartCFrame(Targets[2]) end },
	{ "SetPrimaryPartCFrame to 3", function(M) M:SetPrimaryPartCFrame(Targets[3]) end },
	{ "MoveTo", function(M) M:MoveTo(Vector3.new(-7.31, 263.17, 22.9)) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.7) end },
	{ "a part above it", function(_, Above) Above:PivotTo(Targets[1]) end },
	{ "a part above it to 2", function(_, Above) Above:PivotTo(Targets[2]) end },
}
for _, Way in Ways do
	for _, Primary in { "no PrimaryPart", "a PrimaryPart", "a PrimaryPart with an offset" } do
		for _, Within in { "never set", "set" } do
			local Above, M, Inner = Instance.new("Part"), Instance.new("Model"), Instance.new("Model")
			Above.CFrame, Above.PivotOffset, Above.Anchored = Turned * CFrame.new(9, 0, 0), CFrame.new(0.3, 0.1, -0.7) * CFrame.Angles(0.2, 0, 0), true
			local First = Block("First", 2, Vector3.zero, M)
			First.CFrame = Turned
			M.PrimaryPart = First
			local Large, Small = Block("Large", 3, Vector3.zero, Inner), Block("Small", 1, Vector3.zero, Inner)
			Large.CFrame = Turned * CFrame.new(1.3, 4.1, -5.7) * CFrame.Angles(0.31, -0.7, 1.9)
			Small.CFrame = Turned * CFrame.new(4.4, 1.1, -7.2) * CFrame.Angles(-0.4, 0.23, 0.6)
			if Primary ~= "no PrimaryPart" then
				Inner.PrimaryPart = Small
			end
			if Primary == "a PrimaryPart with an offset" then
				Small.PivotOffset = CFrame.new(0.7, -0.3, 1.1) * CFrame.Angles(0, 0.9, 0.1)
			end
			if Within == "set" then
				Inner.WorldPivot = Turned * CFrame.new(-2.1, 0.7, 1.9) * CFrame.Angles(1.7, 0.2, -0.4)
			end
			Inner.Parent = M
			M.Parent = Above
			Above.Parent = workspace
			local Label = `{Way[1]}, inner {Within} with {Primary}:`
			if Way == Ways[1] then
				print(Label, "before", Bits(Inner.WorldPivot), "|", Bits(Large.CFrame), "|", Bits(Small.CFrame))
			end
			Way[2](M, Above)
			print(Label, "inner", Bits(Inner.WorldPivot))
			if Primary == "a PrimaryPart with an offset" then
				print(Label, "parts", Bits(First.CFrame), "|", Bits(Large.CFrame), "|", Bits(Small.CFrame))
			end
			Above:Destroy()
		end
	end
end

-- a model held by a constraint
local function Held(Parent, At)
	local Folder, M = Instance.new("Folder"), Instance.new("Model")
	local Outer, Part = Block("Outer", 2, At, Folder), Block("Held", 2, At + Vector3.zAxis * 6, M)
	Block("Other", 2, At + Vector3.zAxis * 12, M)
	local Joint = Instance.new("WeldConstraint")
	Joint.Name, Joint.Part0, Joint.Part1 = "J", Outer, Part
	Joint.Parent = Folder
	M.Parent = Folder
	Folder.Parent = Parent
	return { Folder = Folder, Model = M, Outer = Outer, Held = Part, Joint = Joint, At = At }
end
local function MoveTo(Case)
	Case.Model:MoveTo(Case.Model:GetPivot().Position + Step)
end
local function World(Parent)
	local It = Instance.new("WorldModel")
	It.Parent = Parent
	return It
end

-- which moves work where
local Moves = {
	{ "MoveTo", MoveTo },
	{ "move", function(Case) Case.Model:move(Case.Model:GetPivot().Position + Step) end },
	{ "TranslateBy", function(Case) Case.Model:TranslateBy(Step) end },
	{ "PivotTo", function(Case) Case.Model:PivotTo(Case.Model:GetPivot() + Step) end },
	{ "ScaleTo", function(Case) Case.Model:ScaleTo(2) end },
	{ "SetPrimaryPartCFrame", function(Case)
		Case.Model.PrimaryPart = Case.Held
		Case.Model:SetPrimaryPartCFrame(Case.Held.CFrame + Step)
	end },
}
local Wheres = {
	{ "in ReplicatedStorage", function() return Storage end },
	{ "in Lighting", function() return game:GetService("Lighting") end },
	{ "in nothing", function() return nil end },
	{ "in a WorldModel of ReplicatedStorage", function() return World(Storage) end },
	{ "in a WorldModel in nothing", function() return World(nil) end },
	{ "in a WorldModel of a WorldModel", function() return World(World(workspace)) end },
}
for _, Move in Moves do
	for _, Where in Wheres do
		local Case = Held(Where[2](), Place())
		task.wait()
		local Heard = {}
		for Name, It in { J = Case.Joint, M = Case.Model } do
			It.Changed:Connect(function(Property)
				table.insert(Heard, `{Name} {Property}`)
			end)
		end
		local Ok = pcall(Move[2], Case)
		local Now = `{tostring(Ok)} {tostring(Case.Joint.Enabled)} {string.format("%.2f", Case.Held.Position.Z - Case.At.Z)} {string.format("%.2f", Case.Model.WorldPivot.Position.Z - Case.At.Z)}`
		task.wait()
		print(`{Move[1]} {Where[1]}:`, Now, "heard", if #Heard == 0 then "nothing" else table.concat(Heard, ", "))
		Case.Folder:Destroy()
	end
end

-- move joins what its parts touch: in a WorldModel, at a WorldModel's own parts and at the Workspace's
for _, Where in { "in the Workspace", "in a WorldModel" } do
	local Parent: any = if Where == "in a WorldModel" then World(workspace) else workspace
	for _, Beside in { "in the same world", "in another world" } do
		local At = Place()
		local M = Instance.new("Model")
		local Part = Block("Part", 2, At, M)
		M.Parent = Parent
		local Other = Block("Beside", 2, At + Vector3.new(2, 0, 4), if Beside == "in the same world" then Parent elseif Parent == workspace then World(workspace) else workspace)
		M:move(At + Step)
		local Joints = {}
		for _, Joint in Part:GetJoints() do
			table.insert(Joints, `{Joint.ClassName} in {if Joint.Parent then Joint.Parent.Name else "nothing"}`)
		end
		print(`move {Where} beside a part {Beside}:`, string.format("%.2f %.2f", Part.Position.Y - At.Y, Part.Position.Z - At.Z), if #Joints == 0 then "no joint" else table.concat(Joints, ", "))
		M:Destroy()
		Other:Destroy()
	end
end

-- constraints that wait in the Workspace and in two WorldModels: which of them a call switches on again
local function Position(Parent)
	local Part = Block("New", 2, Place(), Parent)
	Part.Position += Step
end
local function MakeJoints(Parent)
	Block("New", 2, Place(), Parent):MakeJoints()
end
local function Move(Parent)
	local M = Instance.new("Model")
	Block("New", 2, Place(), M)
	M.Parent = Parent
	M:move(M:GetPivot().Position + Step)
end
local Calls = {
	{ "nothing", function() end },
	{ "a Position in the Workspace", function() Position(workspace) end },
	{ "a Position in the first WorldModel", function(One) Position(One) end },
	{ "a Position in the second WorldModel", function(_, Two) Position(Two) end },
	{ "MakeJoints in the Workspace", function() MakeJoints(workspace) end },
	{ "MakeJoints in the first WorldModel", function(One) MakeJoints(One) end },
	{ "move in the Workspace", function() Move(workspace) end },
	{ "move in the first WorldModel", function(One) Move(One) end },
	{ "JoinToOutsiders of nothing", function() workspace:JoinToOutsiders({}, Enum.JointCreationMode.All) end },
	{ "JoinToOutsiders of a part in the first WorldModel", function(One) workspace:JoinToOutsiders({ Block("New", 2, Place(), One) }, Enum.JointCreationMode.All) end },
}
for _, Call in Calls do
	local One, Two = World(workspace), World(workspace)
	local Cases = { Held(workspace, Place()), Held(One, Place()), Held(Two, Place()) }
	task.wait()
	for _, Case in Cases do
		MoveTo(Case)
	end
	Call[2](One, Two)
	local List = {}
	for Index, Name in { "Workspace", "first", "second" } do
		table.insert(List, `{Name} {tostring(Cases[Index].Joint.Enabled)}`)
	end
	print(`{Call[1]}:`, table.concat(List, ", "))
	for _, Case in Cases do
		Case.Folder:Destroy()
	end
	One:Destroy()
	Two:Destroy()
end

-- moved between the worlds while it waits
for _, Way in { "taken into a WorldModel", "taken out of a WorldModel" } do
	for _, Call in { "a Position in the Workspace", "a Position in the WorldModel" } do
		local It = World(workspace)
		local Case = Held(if Way == "taken into a WorldModel" then workspace else It, Place())
		task.wait()
		MoveTo(Case)
		Case.Folder.Parent = if Way == "taken into a WorldModel" then It else workspace
		Position(if Call == "a Position in the Workspace" then workspace else It)
		print(`{Way}, {Call}:`, tostring(Case.Joint.Enabled))
		Case.Folder:Destroy()
		It:Destroy()
	end
end
