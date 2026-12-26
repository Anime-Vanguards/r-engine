-- parity: loopback signals=immediate physics=on
-- When an accessory a character holds unjoined gets its joint around a resize of its body, on rigs each side makes itself. One that a
-- Size handler adds while its rig comes into the Workspace is joined once the rig is resized, whatever the handler does to the scales,
-- or as the handler turns AutomaticScalingEnabled on. In the resize a scale's write makes, a handler's own write to the rig, or to
-- another, joins that one's accessories before it returns, and the interrupted rig's are joined at its own end. A
-- ResetPropertyToDefault is a write: it resizes and joins before it returns. A server joins each accessory as it comes in
-- members: Humanoid.AutomaticScalingEnabled, Humanoid:AddAccessory, Instance:ResetPropertyToDefault, BasePart.Size
local function Scale(Name, Value, Parent)
	local X = Instance.new("NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Parent
	return X
end
local function Rig()
	local Model, Humanoid, Point = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Attachment")
	for _, Name in { "HumanoidRootPart", "Head", "LowerTorso", "UpperTorso" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.Anchored, Part.Parent = Name, Vector3.new(2, 1, 1), Vector3.new(0, 300, 0), true, Model
	end
	Point.Name, Point.Parent = "HatAttachment", Model.Head
	Humanoid.RigType, Humanoid.Parent = Enum.HumanoidRigType.R15, Model
	return Model, Humanoid, Scale("BodyHeightScale", 1.5, Humanoid)
end
local function Dress(Humanoid)
	local Hat, Handle, Point = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Attachment")
	Handle.Name, Handle.Size, Handle.Parent = "Handle", Vector3.one, Hat
	Point.Name, Point.Parent = "HatAttachment", Handle
	Humanoid:AddAccessory(Hat)
	return Handle
end
local function See(Handle) return if Handle:FindFirstChildWhichIsA("Constraint") then "joined" else "loose" end
local function Heights(Model) return `{Model.HumanoidRootPart.Size.Y} {Model.LowerTorso.Size.Y} {Model.UpperTorso.Size.Y}` end
local function Once(Part, Do)
	local Done
	Part:GetPropertyChangedSignal("Size"):Connect(function()
		if Done then return end
		Done = true
		Do()
	end)
end
for _, What in { "nothing more", "the scale written", "a scale put in", "the scale out", "scaling off", "scaling off and on" } do
	local Model, Humanoid, Height = Rig()
	local Handle, Seen
	Once(Model.UpperTorso, function()
		Handle = Dress(Humanoid)
		if What == "the scale written" then Height.Value = 2
		elseif What == "a scale put in" then Scale("BodyWidthScale", 1.5, Humanoid)
		elseif What == "the scale out" then Height.Parent = nil
		elseif What == "scaling off" then Humanoid.AutomaticScalingEnabled = false
		elseif What == "scaling off and on" then Humanoid.AutomaticScalingEnabled = false; Humanoid.AutomaticScalingEnabled = true end
		Seen = See(Handle)
	end)
	Model.Parent = workspace
	print(`as it comes in, an accessory and {What} | in the handler: {Seen} | after: {See(Handle)}, {Heights(Model)}`)
	Model:Destroy()
end
-- An accessory the rig brings: one with no joint, one joined on the character it is a clone of, and one joined on another
for _, Brought in { "loose", "a clone's", "another's" } do
	for _, What in { "nothing", "scaling off", "the scale out" } do
		local Old, OldHumanoid = Rig()
		Scale("HeadScale", 1.5, OldHumanoid)
		local Handle = Dress(OldHumanoid)
		if Brought ~= "loose" then
			Old.Parent = workspace
			Handle:FindFirstChildWhichIsA("Constraint"):SetAttribute("Old", true)
		end
		local Model = Old:Clone()
		if Brought == "another's" then
			Model:FindFirstChildOfClass("Accessory"):Destroy()
			Handle.Parent:Clone().Parent = Model
		end
		local Humanoid, Seen = Model:FindFirstChildOfClass("Humanoid"), nil
		local Mine = Model:FindFirstChildOfClass("Accessory"):FindFirstChild("Handle")
		Humanoid.BodyHeightScale.Value, Humanoid.HeadScale.Value = 2, 2
		local function State()
			local All = {}
			for _, X in Mine:GetChildren() do
				if X:IsA("Constraint") then table.insert(All, `{if X:GetAttribute("Old") then "old" else "new"} to {if X.Attachment1:IsDescendantOf(Model) then "it" else "another"}`) end
			end
			return `{if #All == 0 then "loose" else table.concat(All, " and ")} {Mine.Size.Y}`
		end
		Once(Model.UpperTorso, function()
			if What == "scaling off" then Humanoid.AutomaticScalingEnabled = false
			elseif What == "the scale out" then Humanoid.HeadScale.Parent = nil end
			Seen = State()
		end)
		Model.Parent = workspace
		print(`as it comes in with one, {Brought}, {What} | in the handler: {Seen} | after: {State()}, {Heights(Model)}, head {Model.Head.Size.Y}`)
		Model:Destroy()
		Old:Destroy()
	end
end
for _, What in { "nothing", "a height of 3", "another's height", "another's scaling off and on", "another rig in" } do
	local A, _, AHeight = Rig()
	local B, BHumanoid, BHeight = Rig()
	A.Parent = workspace
	if What ~= "another rig in" then B.Parent = workspace end
	local Hat, Other, Seen, Joined = Dress(A.Humanoid), Dress(BHumanoid), nil, {}
	for Name, Handle in { first = Hat, second = Other } do
		Handle.ChildAdded:Connect(function(X)
			if X:IsA("Constraint") then table.insert(Joined, `the {Name}'s at {Heights(A)} and {Heights(B)}`) end
		end)
	end
	Once(A.LowerTorso, function()
		if What == "a height of 3" then AHeight.Value = 3
		elseif What == "another's height" then BHeight.Value = 3
		elseif What == "another's scaling off and on" then BHumanoid.AutomaticScalingEnabled = false; BHumanoid.AutomaticScalingEnabled = true
		elseif What == "another rig in" then B.Parent = workspace end
		Seen = `{See(Hat)} and {See(Other)}`
	end)
	AHeight.Value = 2
	print(`as a scale is written, {What} | in the handler: {Seen} | after: {See(Hat)} and {See(Other)} | made: {table.concat(Joined, ", ")}`)
	A:Destroy()
	B:Destroy()
end
for _, What in { "AutomaticScalingEnabled", "Value", "Name" } do
	local Model, Humanoid, Height = Rig()
	Model.Parent = workspace
	local Handle = Dress(Humanoid)
	if What == "AutomaticScalingEnabled" then Humanoid.AutomaticScalingEnabled = false; Height.Value = 2 end
	local Line = `reset of {What} | before: {See(Handle)}, {Heights(Model)}`
	local Item = if What == "AutomaticScalingEnabled" then Humanoid else Height
	Item:ResetPropertyToDefault(What)
	print(`{Line} | after: {See(Handle)}, {Heights(Model)}, {Height.Value}`)
	Model:Destroy()
end
P.meet("done")
