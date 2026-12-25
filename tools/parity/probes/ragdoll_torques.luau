-- What an R15 body's ball sockets take their MaxFrictionTorque from as the body is scaled: the mass of the part that holds them (its
-- density and Massless with it), Workspace.Gravity, or what the torque was; for a description's model, a description applied to a live
-- body and its scale values written by hand (src/lua/rigs.luau SetTorque).
-- parity: physics=on
-- members: BallSocketConstraint.MaxFrictionTorque, BasePart.Mass, Humanoid:ApplyDescriptionAsync
do
	P.sync()
	local Players = game:GetService("Players")
	local PARTS = { "Head", "UpperTorso", "LeftUpperArm", "LeftHand", "RightHand", "LeftUpperLeg", "LeftFoot", "RightFoot" }
	local function Rig(Scales)
		local Description = Instance.new("HumanoidDescription")
		for Key, Value in Scales or {} do
			Description[Key] = Value
		end
		return Players:CreateHumanoidModelFromDescriptionAsync(Description, Enum.HumanoidRigType.R15), Description
	end
	local function SocketOf(Part)
		return Part:FindFirstChildWhichIsA("BallSocketConstraint")
	end
	local function Say(Label, Model)
		for _, Name in PARTS do
			local Part = Model:FindFirstChild(Name)
			print(Label, Name, "torque", P.f32(SocketOf(Part).MaxFrictionTorque), "mass", P.f32(Part.Mass), P.f32(Part:GetMass()), "size", P.f32s(Part.Size.X, Part.Size.Y, Part.Size.Z))
		end
	end
	local function Stand(Model, X)
		Model.HumanoidRootPart.Anchored = true
		Model:PivotTo(CFrame.new(X, 500, 0))
		Model.Parent = workspace
		task.wait(0.2)
	end
	local function Apply(Model, Description)
		local Fine, Problem = pcall(function()
			Model.Humanoid:ApplyDescriptionAsync(Description)
		end)
		if not Fine then
			print("apply", P.err(Problem))
		end
		task.wait(0.2)
	end
	-- a model as it's made
	Say("made", (Rig()))
	Say("made low", (Rig({ HeightScale = 0.9 })))
	local Before = workspace.Gravity
	workspace.Gravity = 50
	Say("made low, gravity 50", (Rig({ HeightScale = 0.9 })))
	workspace.Gravity = Before
	-- a live body: its torques, densities and Massless written, then a description
	local Model, Description = Rig()
	Stand(Model, 400)
	SocketOf(Model.LeftHand).MaxFrictionTorque = 7
	SocketOf(Model.LeftFoot).MaxFrictionTorque = 0
	Model.UpperTorso.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5)
	Model.LeftUpperArm.Material = Enum.Material.Wood
	Model.RightFoot.Massless = true
	Model.RightHand.CustomPhysicalProperties = PhysicalProperties.new(0.0001, 0.3, 0.5)
	Say("written", Model)
	Apply(Model, Description)
	Say("same description", Model)
	Description.HeightScale = 0.9
	Apply(Model, Description)
	Say("low", Model)
	Description.HeightScale = 1
	Apply(Model, Description)
	Say("back", Model)
	Description.HeadScale = 0.95
	Apply(Model, Description)
	Say("small head", Model)
	Model:Destroy()
	-- a live body whose scale values are written
	Model = Rig()
	Stand(Model, 440)
	SocketOf(Model.LeftHand).MaxFrictionTorque = 7
	Model.UpperTorso.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5)
	Model.Humanoid.BodyHeightScale.Value = 0.9
	task.wait(0.3)
	Say("low by value", Model)
	Model.LeftUpperLeg.Size *= 1.5
	task.wait(0.2)
	Say("leg sized by hand", Model)
	Model:Destroy()
	-- which sockets: a script's own beside the body's, in a part without one, further down, the body's under another name, and in parts
	-- that are no part of the body
	Model, Description = Rig()
	Stand(Model, 480)
	local Own = {}
	local function Add(Label, Parent, Name)
		local Socket = Instance.new("BallSocketConstraint")
		Socket.Name, Socket.MaxFrictionTorque, Socket.Parent = Name, 5, Parent
		table.insert(Own, { Label, Socket })
	end
	Add("own in LeftHand", Model.LeftHand, "Own")
	Add("own in LowerTorso", Model.LowerTorso, "Own")
	Add("own in HumanoidRootPart", Model.HumanoidRootPart, "Own")
	Add("own in the Head, named as the body's", Model.Head, SocketOf(Model.Head).Name)
	local Folder = Instance.new("Folder")
	Folder.Parent = Model.LeftFoot
	Add("own in a Folder of LeftFoot", Folder, SocketOf(Model.LeftFoot).Name)
	local Extra = Instance.new("Part")
	Extra.Name, Extra.Anchored, Extra.Parent = "Extra", true, Model
	Add("own in a part more", Extra, "Own")
	local Renamed, Disabled = SocketOf(Model.RightHand), SocketOf(Model.RightFoot)
	Renamed.Name, Renamed.MaxFrictionTorque = "Renamed", 5
	Disabled.Enabled, Disabled.MaxFrictionTorque = false, 5
	table.insert(Own, { "RightHand's, renamed", Renamed })
	table.insert(Own, { "RightFoot's, not Enabled", Disabled })
	Description.HeightScale = 0.9
	Apply(Model, Description)
	for _, Entry in Own do
		print(Entry[1], P.f32(Entry[2].MaxFrictionTorque))
	end
	Model:Destroy()
end
