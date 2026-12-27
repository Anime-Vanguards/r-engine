-- parity: loopback signals=immediate physics=on
-- What a Size handler that runs inside a rig's resize (SignalBehavior Immediate) changes of it, on rigs each side makes itself. As the
-- rig comes into the Workspace, what the handler does to its scales resizes nothing. In the resize a scale's write makes, a handler's
-- own write is carried out at once, and the resize it interrupts then goes on with the scales it read: the parts after the handler's
-- end at the outer scale, those before it at the inner. Either way the joints are set last, over a C0 the handler wrote
-- members: Humanoid.AutomaticScalingEnabled, BasePart.Size, JointInstance.C0
local WRITTEN = CFrame.new(0.5, 0.25, 0)
local function Rig()
	local Model, Humanoid, Scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("NumberValue")
	local Holder
	for _, Limb in { { "HumanoidRootPart", 2 }, { "LowerTorso", 0.5, "Root" }, { "UpperTorso", 1.5, "Waist" } } do
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.CanCollide, Part.Anchored, Part.Parent = Limb[1], Vector3.new(2, Limb[2], 1), Vector3.new(0, 300, 0), false, not Holder, Model
		if Holder then
			local A0, A1, Motor = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("Motor6D")
			A0.Name, A1.Name, A0.Parent, A1.Parent = Limb[3] .. "RigAttachment", Limb[3] .. "RigAttachment", Holder, Part
			Motor.Name, Motor.Part0, Motor.Part1, Motor.Parent = Limb[3], Holder, Part, Part
		end
		Holder = Part
	end
	Scale.Name, Scale.Value, Scale.Parent = "BodyHeightScale", 1.5, Humanoid
	Humanoid.RigType, Humanoid.Parent, Model.PrimaryPart = Enum.HumanoidRigType.R15, Model, Model.HumanoidRootPart
	return Model, Humanoid, Scale
end
local function See(Model)
	local C0 = Model.UpperTorso.Waist.C0.Position
	return `{Model.HumanoidRootPart.Size.Y} {Model.LowerTorso.Size.Y} {Model.UpperTorso.Size.Y}, C0 {if C0.Magnitude < 1e-4 then "the attachment's" else "written"}`
end
for _, How in { "as it comes in", "as its scale is written" } do
	for _, What in { "nothing", "a height of 3", "a height of 1", "the scale out", "scaling off", "C0" } do
		local Model, Humanoid, Scale = Rig()
		if How ~= "as it comes in" then Model.Parent = workspace end
		Model.UpperTorso.Waist.C0 = WRITTEN
		local Seen
		Model.LowerTorso:GetPropertyChangedSignal("Size"):Connect(function()
			if Seen then return end
			Seen = See(Model)
			if What == "a height of 3" then Scale.Value = 3
			elseif What == "a height of 1" then Scale.Value = 1
			elseif What == "the scale out" then Scale.Parent = nil
			elseif What == "scaling off" then Humanoid.AutomaticScalingEnabled = false
			elseif What == "C0" then Model.UpperTorso.Waist.C0 = WRITTEN end
		end)
		if How == "as it comes in" then Model.Parent = workspace else Scale.Value = 2 end
		print(`{How}, {What} | in the handler: {Seen} | after: {See(Model)}`)
		Model:Destroy()
	end
end
P.meet("done")
