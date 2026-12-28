-- parity: loopback
-- An R15 body its server made, on a client that writes a scale of its copy, takes the copy out of the Workspace and puts it back, or
-- brings one the server keeps in ReplicatedStorage into it; and the client's own clone of such a body. Each wears a hat, which has no joint
-- where the server keeps its character in ReplicatedStorage
-- members: Humanoid.AutomaticScalingEnabled, BasePart.Size, NumberValue.Value
local Storage = game:GetService("ReplicatedStorage")
local function Part(Name, Size, Parent)
	local P = Instance.new("Part")
	P.Name, P.Size, P.Anchored, P.CanCollide, P.Position, P.Parent = Name, Size, true, false, Vector3.new(0, 300, 0), Parent
	return P
end
local function N(X) return (string.format("%.3f", X):gsub("%.?0+$", "")) end
local function Hat(Model)
	local Handle, Joints = Model.Hat.Handle, {}
	for _, X in Handle:GetChildren() do
		if X:IsA("JointInstance") or X:IsA("Constraint") then
			local To = if X:IsA("Constraint") then X.Attachment1 else X.Part1
			table.insert(Joints, `{X.Name} to {if not To then "nothing" elseif To:IsDescendantOf(Model) then "it" else "another"}`)
		end
	end
	return `hat {N(Handle.Size.X)} {N(Handle.Size.Y)}, {if #Joints > 0 then table.concat(Joints, " and ") else "no joint"}`
end
local function See(Label, Model)
	local Torso = Model:FindFirstChild("UpperTorso")
	if not Torso then print(`{Label} | no body`) return end
	print(`{Label} | torso {N(Torso.Size.X)} {N(Torso.Size.Y)} {N(Torso.Size.Z)} | point {N(Torso.Point.Position.Y)} | hip {N(Model.Humanoid.HipHeight)} | height {Model.Humanoid.BodyHeightScale.Value} | {if Torso:FindFirstChild("OriginalSize") then "an original" else "no original"} | {Hat(Model)}`)
end
local PLACES = { "the Workspace", "ReplicatedStorage" }
--- server
P.player()
for _, Place in PLACES do
	for _, Height in { 1, 1.5 } do
		local Model, Humanoid, Scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("NumberValue")
		Part("HumanoidRootPart", Vector3.new(2, 2, 1), Model)
		local Torso, Point = Part("UpperTorso", Vector3.new(2, 1.5, 1), Model), Instance.new("Attachment")
		Point.Name, Point.Position, Point.Parent = "Point", Vector3.new(0, 0.75, 0), Torso
		Scale.Name, Scale.Value, Scale.Parent = "BodyHeightScale", Height, Humanoid
		local Accessory, Handle = Instance.new("Accessory"), Part("Handle", Vector3.new(1, 0.5, 1))
		Accessory.Name, Handle.Parent, Accessory.Parent = "Hat", Accessory, Model
		local Meets = Point:Clone()
		Meets.Position, Meets.Parent = Vector3.new(0, -0.25, 0), Handle
		Humanoid.RigType, Humanoid.EvaluateStateMachine, Humanoid.Parent = Enum.HumanoidRigType.R15, false, Model
		Model.Name, Model.PrimaryPart, Model.Parent = "Body", Model.HumanoidRootPart, if Place == "the Workspace" then workspace else Storage
		local Label = `in {Place}, height {Height}`
		P.meet(Label)
		See(Label, Model)
		P.meet(`{Label} done`)
		See(`{Label}, after the client's`, Model)
		Model:Destroy()
		P.meet(`{Label} gone`)
	end
end
P.meet("done")
--- client
for _, Place in PLACES do
	for _, Height in { 1, 1.5 } do
		local Label = `in {Place}, height {Height}`
		P.meet(Label)
		local Holder = if Place == "the Workspace" then workspace else Storage
		local Model = Holder:WaitForChild("Body", 10)
		local Scale = Model:WaitForChild("Humanoid"):WaitForChild("BodyHeightScale")
		Model:WaitForChild("UpperTorso"):WaitForChild("Point")
		Model:WaitForChild("Hat"):WaitForChild("Handle"):WaitForChild("Point")
		for _ = 1, 20 do game:GetService("RunService").Heartbeat:Wait() end
		See(`{Label}, as it comes`, Model)
		local Copy = Model:Clone()
		See(`{Label}, a clone`, Copy)
		Copy.Parent = workspace
		See(`{Label}, the clone in the Workspace`, Copy)
		Copy.Humanoid.BodyHeightScale.Value = 2
		See(`{Label}, the clone's height 2`, Copy)
		Copy:Destroy()
		if Holder == workspace then
			Scale.Value = 2
			See(`{Label}, 2 written`, Model)
			Scale.Value = Height
			Model.Parent = nil
			Model.Parent = workspace
			See(`{Label}, out and in`, Model)
			Model.Parent = nil
			Scale.Value = 2
			See(`{Label}, 2 written out of the game`, Model)
			Model.Parent = workspace
			See(`{Label}, in again`, Model)
			Scale.Value = 2.5
			See(`{Label}, 2.5 written there`, Model)
			Model.Parent = Storage
			Model.Parent = workspace
			See(`{Label}, by ReplicatedStorage`, Model)
		else
			Model.Parent = workspace
			See(`{Label}, moved into the Workspace`, Model)
			Scale.Value = 2
			See(`{Label}, 2 written there`, Model)
			Model.Parent = nil
			Model.Parent = workspace
			See(`{Label}, out and in`, Model)
		end
		P.meet(`{Label} done`)
		P.meet(`{Label} gone`)
	end
end
P.meet("done")
