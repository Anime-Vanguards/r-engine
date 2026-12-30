--!nocheck
-- Rust engine: the avatar rigs Roblox builds, for both sides (lua/stubs.rs R.Rigs loads this the first time a run builds one): the
-- default R6 and R15 characters a server loads (server.luau "Characters"), the default Animate's values, the appearance put on a
-- loaded rig, and Players:CreateHumanoidModelFromDescription(Async)'s model (services.luau). Measured in Roblox 0.747 sessions
-- of a server and a client (tools/parity/probes/loopback/character_r15.luau, character_r15_motors.luau, description_rigs.luau,
-- description_rigs_motors.luau, tools/parity/probes/description_scales.luau; docs/engine.md "Characters"). Each rig is built once
-- a run, out of the DataModel, and cloned.

local R = ...
local Create, RawSet, RawGet, Missing, Mute, Charge, Cost = R.Create, R.RawSet, R.RawGet, R.Missing, R.Mute, R.Charge, R.Cost
local Rigs = {}

local function Make(Class, Name, Parent, Values)
	local X = Create(Class)
	X.Name = Name
	if Values then
		for Key, Value in Values do
			X[Key] = Value
		end
	end
	if Parent then
		R.SetParent(X, Parent)
	end
	return X
end
local function Attachment(Name, Parent, Position)
	return Make("Attachment", Name, Parent, { CFrame = CFrame.new(Position) })
end

-- The default Animate's values (its code is Roblox's: a run with the default player scripts reads it from the Studio install,
-- any other run's LocalScript holds none), by rig
local R6_ANIMATIONS = {
	{ "idle", { { "Animation1", 180435571, 9 }, { "Animation2", 180435792, 1 } } },
	{ "walk", { { "WalkAnim", 180426354 } } },
	{ "run", { { "RunAnim", 180426354 } } },
	{ "jump", { { "JumpAnim", 125750702 } } },
	{ "climb", { { "ClimbAnim", 180436334 } } },
	{ "toolnone", { { "ToolNoneAnim", 182393478 } } },
	{ "fall", { { "FallAnim", 180436148 } } },
	{ "sit", { { "SitAnim", 178130996 } } },
	{ "PlayEmote" },
	{ "ScaleDampeningPercent" },
}
local R15_MOOD = { "mood", { { "Animation1", 14366558676 } } }
-- The same order with both joint settings (description_rigs and description_rigs_motors).
local R15_ANIMATIONS = {
	R15_MOOD,
	{ "ScaleDampeningPercent" },
	{ "cheer", { { "CheerAnim", 507770677 } } },
	{ "climb", { { "ClimbAnim", 507765644 } } },
	{ "dance", { { "Animation1", 507771019, 10 }, { "Animation2", 507771955, 10 }, { "Animation3", 507772104, 10 } } },
	{ "dance2", { { "Animation1", 507776043, 10 }, { "Animation2", 507776720, 10 }, { "Animation3", 507776879, 10 } } },
	{ "dance3", { { "Animation1", 507777268, 10 }, { "Animation2", 507777451, 10 }, { "Animation3", 507777623, 10 } } },
	{ "fall", { { "FallAnim", 507767968 } } },
	{ "idle", { { "Animation1", 507766388, 9 }, { "Animation2", 507766666, 1 } } },
	{ "jump", { { "JumpAnim", 507765000 } } },
	{ "laugh", { { "LaughAnim", 507770818 } } },
	{ "point", { { "PointAnim", 507770453 } } },
	{ "run", { { "RunAnim", 913376220 } } },
	{ "sit", { { "SitAnim", 2506281703 } } },
	{ "swim", { { "Swim", 913384386 } } },
	{ "swimidle", { { "SwimIdle", 913389285 } } },
	{ "toollunge", { { "ToolLungeAnim", 522638767 } } },
	{ "toolnone", { { "ToolNoneAnim", 507768375 } } },
	{ "toolslash", { { "ToolSlashAnim", 522635514 } } },
	{ "walk", { { "WalkAnim", 913402848 } } },
	{ "wave", { { "WaveAnim", 507770239 } } },
	{ "PlayEmote" },
}
local function AnimateValues(Animate, List)
	for _, Entry in List do
		if Entry[1] == "ScaleDampeningPercent" then
			Make("NumberValue", "ScaleDampeningPercent", Animate, { Value = 1 })
		elseif Entry[1] == "PlayEmote" then
			Make("BindableFunction", "PlayEmote", Animate)
		else
			local Holder = Make("StringValue", Entry[1], Animate)
			for _, Animation in Entry[2] do
				local Made = Make("Animation", Animation[1], Holder, { AnimationId = `http://www.roblox.com/asset/?id={Animation[2]}` })
				if Animation[3] then
					Make("NumberValue", "Weight", Made, { Value = Animation[3] })
				end
			end
		end
	end
end

-- What a server puts into an R15 character's own Animate (StarterCharacterScripts'): the default mood in place of any it holds
-- (measured, a 0.747 and a 0.749 server: loopback/character_own_animate.luau)
function Rigs.Mood(Animate)
	for _, Child in Animate:GetChildren() do
		if Child.Name == "mood" then
			Child:Destroy()
		end
	end
	AnimateValues(Animate, { R15_MOOD })
end

local AnimateTemplates = {}
function Rigs.Animate(Rigged6)
	local List = if Rigged6 then R6_ANIMATIONS else R15_ANIMATIONS
	local Template = AnimateTemplates[List]
	if not Template then
		Template = Make("LocalScript", "Animate", nil)
		AnimateValues(Template, List)
		-- (its code: Roblox's, from the Studio install, in a run that has the default player scripts: player_scripts.rs)
		R.DefaultAnimate(Template, Rigged6)
		AnimateTemplates[List] = Template
	end
	return Template:Clone()
end

local function BuildR6()
	local Model = Create("Model")
	local function Body(Name, Size, Position, Collides, Bottom, Top)
		return Make("Part", Name, Model, { Size = Size, CFrame = CFrame.new(Position), CanCollide = Collides, Locked = true, BottomSurface = Bottom, TopSurface = Top })
	end
	local S = Enum.SurfaceType
	local Head = Body("Head", Vector3.new(2, 1, 1), Vector3.new(0, 4.5, 0), true, S.Inlet, S.Smooth)
	Make("SpecialMesh", "Mesh", Head, { MeshType = Enum.MeshType.Head, Scale = Vector3.new(1.25, 1.25, 1.25) })
	Make("Decal", "face", Head, { Texture = "rbxasset://textures/face.png" })
	Attachment("HairAttachment", Head, Vector3.new(0, 0.6, 0))
	Attachment("HatAttachment", Head, Vector3.new(0, 0.6, 0))
	Attachment("FaceFrontAttachment", Head, Vector3.new(0, 0, -0.6))
	Attachment("FaceCenterAttachment", Head, Vector3.zero)
	local Torso = Body("Torso", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), true, S.Inlet, S.Studs)
	Make("Decal", "roblox", Torso)
	for _, Spot in { { "NeckAttachment", 0, 1, 0 }, { "BodyFrontAttachment", 0, 0, -0.5 }, { "BodyBackAttachment", 0, 0, 0.5 }, { "LeftCollarAttachment", -1, 1, 0 }, { "RightCollarAttachment", 1, 1, 0 }, { "WaistFrontAttachment", 0, -1, -0.5 }, { "WaistCenterAttachment", 0, -1, 0 }, { "WaistBackAttachment", 0, -1, 0.5 } } do
		Attachment(Spot[1], Torso, Vector3.new(Spot[2], Spot[3], Spot[4]))
	end
	local LeftArm = Body("Left Arm", Vector3.new(1, 2, 1), Vector3.new(-1.5, 3, 0), false, S.Inlet, S.Studs)
	Attachment("LeftShoulderAttachment", LeftArm, Vector3.new(0, 1, 0))
	Attachment("LeftGripAttachment", LeftArm, Vector3.new(0, -1, 0))
	local RightArm = Body("Right Arm", Vector3.new(1, 2, 1), Vector3.new(1.5, 3, 0), false, S.Inlet, S.Studs)
	Attachment("RightShoulderAttachment", RightArm, Vector3.new(0, 1, 0))
	Attachment("RightGripAttachment", RightArm, Vector3.new(0, -1, 0))
	local LeftLeg = Body("Left Leg", Vector3.new(1, 2, 1), Vector3.new(-0.5, 1, 0), false, S.Smooth, S.Studs)
	Attachment("LeftFootAttachment", LeftLeg, Vector3.new(0, -1, 0))
	local RightLeg = Body("Right Leg", Vector3.new(1, 2, 1), Vector3.new(0.5, 1, 0), false, S.Smooth, S.Studs)
	Attachment("RightFootAttachment", RightLeg, Vector3.new(0, -1, 0))
	local Humanoid = Make("Humanoid", "Humanoid", Model, { RigType = Enum.HumanoidRigType.R6, HipHeight = 0 })
	Make("Status", "Status", Humanoid)
	Make("Animator", "Animator", Humanoid)
	local Root = Body("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), false, S.Smooth, S.Smooth)
	Root.Transparency = 1
	Attachment("RootAttachment", Root, Vector3.zero)
	-- (each joint's C0 and C1 as read, their rotations' signed zeros too: description_rigs.luau)
	local Up = { -1, -0, -0, 0, 0, 1, 0, 1, 0 }
	local Right = { 0, 0, 1, 0, 1, 0, -1, -0, -0 }
	local Left = { -0, -0, -1, 0, 1, 0, 1, 0, 0 }
	local function At(X, Y, Z, Turn)
		return CFrame.new(X, Y, Z, table.unpack(Turn))
	end
	local function Joint(Name, Parent, Part0, Part1, C0, C1)
		Make("Motor6D", Name, Parent, { Part0 = Part0, Part1 = Part1, C0 = C0, C1 = C1, MaxVelocity = 0.1 })
	end
	Joint("Right Shoulder", Torso, Torso, RightArm, At(1, 0.5, 0, Right), At(-0.5, 0.5, 0, Right))
	Joint("Left Shoulder", Torso, Torso, LeftArm, At(-1, 0.5, 0, Left), At(0.5, 0.5, 0, Left))
	Joint("Right Hip", Torso, Torso, RightLeg, At(1, -1, 0, Right), At(0.5, 1, 0, Right))
	Joint("Left Hip", Torso, Torso, LeftLeg, At(-1, -1, 0, Left), At(-0.5, 1, 0, Left))
	Joint("Neck", Torso, Torso, Head, At(0, 1, 0, Up), At(0, -0.5, 0, Up))
	Joint("RootJoint", Root, Root, Torso, At(0, 0, 0, Up), At(0, 0, 0, Up))
	Model.PrimaryPart = Head
	return Model
end
local R6Template
function Rigs.R6()
	R6Template = R6Template or BuildR6()
	local Model = R6Template:Clone()
	return Model, Model:FindFirstChildOfClass("Humanoid")
end

-- The default R15 body (StarterPlayer.GameSettingsAvatar R15, no StarterCharacter): what a 0.747 server builds without the
-- avatar's appearance in a place that upgrades its characters' joints, in its order, each value as read off the live instances
-- (tools/parity/probes/loopback/character_r15.luau, two captures alike; a value its class has by default is left out). These are measured numbers: the meshes', the face's and the
-- cages' ids are the content ids a client reads as text, and r-engine stores no asset of them nor fetches one. Each { class, name,
-- values, children }; a value { "<path>" } names another instance of the body (a joint's attachment, a NoCollisionConstraint's
-- part). The parts take their places from their joints, walked from the root part (R15Rig).
local V, F = Vector3.new, CFrame.new
local R15_BODY = {
	{ "Part", "HumanoidRootPart", { Size = V(2, 2, 1), Transparency = 1 }, {
		{ "Attachment", "RootRigAttachment", { CFrame = F(0, -1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, -0.349999994, 0) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(2, 2, 1) } },
		{ "Attachment", "RootAttachment", {} },
	} },
	{ "MeshPart", "LeftHand", { Size = V(1, 0.300100327, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430070991", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftHand", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071100", CageOrigin = F(-0.00420951843, -0.0136560798, -0.00600343943, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(1.50420952, -0.132810175, 0.0062533021, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftWristRigAttachment", { CFrame = F(0.000478982925, 0.125045404, 5.96046448e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.000478982925, 0.125045404, 5.96046448e-08) } },
		} },
		{ "Attachment", "LeftGripAttachment", { CFrame = F(0, -0.149954513, -1.46306121e-07, 1, 0, -0, 0, 6.12323426e-17, 1, 0, -1, 6.12323426e-17) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, -0.149954513, -1.46306121e-07) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 0.300100327, 1) } },
		{ "AnimationConstraint", "LeftWrist", { Attachment0 = { "LeftLowerArm.LeftWristRigAttachment" }, Attachment1 = { "LeftHand.LeftWristRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftWristBallSocket", { Attachment0 = { "LeftLowerArm.LeftWristRigAttachment" }, Attachment1 = { "LeftHand.LeftWristRigAttachment" }, LimitsEnabled = true, UpperAngle = 30, TwistLimitsEnabled = true, TwistLowerAngle = -10, TwistUpperAngle = 10, MaxFrictionTorque = 15.1932898 } },
	} },
	{ "MeshPart", "RightHand", { Size = V(1, 0.300100327, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430070997", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightHand", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071147", CageOrigin = F(0.00420951843, -0.0136560798, -0.00600343943, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-1.50420952, -0.132810175, 0.0062533021, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightWristRigAttachment", { CFrame = F(3.57627869e-07, 0.125045404, 5.96046448e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(3.57627869e-07, 0.125045404, 5.96046448e-08) } },
		} },
		{ "Attachment", "RightGripAttachment", { CFrame = F(0, -0.149954513, -1.46306121e-07, 1, 0, -0, 0, 6.12323426e-17, 1, 0, -1, 6.12323426e-17) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, -0.149954513, -1.46306121e-07) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 0.300100327, 1) } },
		{ "AnimationConstraint", "RightWrist", { Attachment0 = { "RightLowerArm.RightWristRigAttachment" }, Attachment1 = { "RightHand.RightWristRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightWristBallSocket", { Attachment0 = { "RightLowerArm.RightWristRigAttachment" }, Attachment1 = { "RightHand.RightWristRigAttachment" }, LimitsEnabled = true, UpperAngle = 30, TwistLimitsEnabled = true, TwistLowerAngle = -10, TwistUpperAngle = 10, MaxFrictionTorque = 15.1932898 } },
	} },
	{ "MeshPart", "LeftLowerArm", { Size = V(1, 1.05189896, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071005", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftLowerArm", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071121", CageOrigin = F(-0.00421285629, -0.258845925, -0.00600349903, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(1.50421286, -0.513620734, 0.0062533617, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftElbowRigAttachment", { CFrame = F(0.000478625298, 0.258688211, 7.64462551e-20, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.000478625298, 0.258688211, 7.64462551e-20) } },
		} },
		{ "Attachment", "LeftWristRigAttachment", { CFrame = F(0.000478625298, -0.5009287, 7.64462551e-20, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.000478625298, -0.5009287, 7.64462551e-20) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.05189896, 1) } },
		{ "AnimationConstraint", "LeftElbow", { Attachment0 = { "LeftUpperArm.LeftElbowRigAttachment" }, Attachment1 = { "LeftLowerArm.LeftElbowRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftElbowBallSocket", { Attachment0 = { "LeftUpperArm.LeftElbowRigAttachment" }, Attachment1 = { "LeftLowerArm.LeftElbowRigAttachment" }, LimitsEnabled = true, UpperAngle = 20, TwistLimitsEnabled = true, TwistLowerAngle = 5, TwistUpperAngle = 120, MaxFrictionTorque = 52.4477539 } },
	} },
	{ "MeshPart", "RightLowerArm", { Size = V(1, 1.05189896, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071013", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightLowerArm", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071157", CageOrigin = F(0.00421285629, -0.258845925, -0.00600349903, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-1.50421286, -0.513620734, 0.0062533617, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightElbowRigAttachment", { CFrame = F(1.1920929e-07, 0.258579493, 7.64462551e-20, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(1.1920929e-07, 0.258579493, 7.64462551e-20) } },
		} },
		{ "Attachment", "RightWristRigAttachment", { CFrame = F(1.1920929e-07, -0.5009287, -6.86244753e-18, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(1.1920929e-07, -0.5009287, -6.86244753e-18) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.05189896, 1) } },
		{ "AnimationConstraint", "RightElbow", { Attachment0 = { "RightUpperArm.RightElbowRigAttachment" }, Attachment1 = { "RightLowerArm.RightElbowRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightElbowBallSocket", { Attachment0 = { "RightUpperArm.RightElbowRigAttachment" }, Attachment1 = { "RightLowerArm.RightElbowRigAttachment" }, LimitsEnabled = true, UpperAngle = 20, TwistLimitsEnabled = true, TwistLowerAngle = 5, TwistUpperAngle = 120, MaxFrictionTorque = 52.4477539 } },
	} },
	{ "MeshPart", "LeftUpperArm", { Size = V(1, 1.16869926, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071044", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftUpperArm", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071112", CageOrigin = F(-0.00420308113, 0.133502245, -0.00600352883, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(1.50420308, -1.49866891, 0.0062533915, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftShoulderRigAttachment", { CFrame = F(0.500000358, 0.394326687, 8.94069672e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.500000358, 0.394326687, 8.94069672e-08) } },
			{ "Attachment", "JointRotation", { CFrame = F(0, 0, 0, 0, -1, -0, -1, 0, -0, 0, 0, -1) } },
		} },
		{ "Attachment", "LeftElbowRigAttachment", { CFrame = F(0.000479221344, -0.334056377, 8.94069672e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.000479221344, -0.334056377, 8.94069672e-08) } },
		} },
		{ "Attachment", "LeftShoulderAttachment", { CFrame = F(2.38418579e-07, 0.584326625, -2.70968314e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(2.38418579e-07, 0.584326625, -2.70968314e-08) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.16869926, 1) } },
		{ "NoCollisionConstraint", "LeftHandNoCollision", { Part0 = { "LeftUpperArm" }, Part1 = { "LeftHand" } } },
		{ "AnimationConstraint", "LeftShoulder", { Attachment0 = { "UpperTorso.LeftShoulderRigAttachment" }, Attachment1 = { "LeftUpperArm.LeftShoulderRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftShoulderBallSocket", { Attachment0 = { "UpperTorso.LeftShoulderRigAttachment.JointRotation" }, Attachment1 = { "LeftUpperArm.LeftShoulderRigAttachment.JointRotation" }, LimitsEnabled = true, UpperAngle = 110, TwistLimitsEnabled = true, TwistLowerAngle = -85, TwistUpperAngle = 85, MaxFrictionTorque = 44.9903984 } },
	} },
	{ "MeshPart", "RightUpperArm", { Size = V(1, 1.16869926, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071041", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightUpperArm", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071148", CageOrigin = F(0.00421094894, 0.133502245, -0.00600349903, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-1.50421095, -1.49866891, 0.0062533617, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightShoulderRigAttachment", { CFrame = F(-0.500000715, 0.394326687, 8.94069672e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0.500000715, 0.394326687, 8.94069672e-08) } },
			{ "Attachment", "JointRotation", { CFrame = F(0, 0, 0, 0, 1, -0, -1, 0, 0, 0, 0, 1) } },
		} },
		{ "Attachment", "RightElbowRigAttachment", { CFrame = F(-5.96046448e-07, -0.334165096, 8.94069672e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.96046448e-07, -0.334165096, 8.94069672e-08) } },
		} },
		{ "Attachment", "RightShoulderAttachment", { CFrame = F(-8.34465027e-07, 0.584326625, -2.70968314e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-8.34465027e-07, 0.584326625, -2.70968314e-08) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.16869926, 1) } },
		{ "NoCollisionConstraint", "RightHandNoCollision", { Part0 = { "RightUpperArm" }, Part1 = { "RightHand" } } },
		{ "AnimationConstraint", "RightShoulder", { Attachment0 = { "UpperTorso.RightShoulderRigAttachment" }, Attachment1 = { "RightUpperArm.RightShoulderRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightShoulderBallSocket", { Attachment0 = { "UpperTorso.RightShoulderRigAttachment.JointRotation" }, Attachment1 = { "RightUpperArm.RightShoulderRigAttachment.JointRotation" }, LimitsEnabled = true, UpperAngle = 110, TwistLimitsEnabled = true, TwistLowerAngle = -85, TwistUpperAngle = 85, MaxFrictionTorque = 44.9903984 } },
	} },
	{ "MeshPart", "LeftFoot", { Size = V(1, 0.299999237, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071039", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftFoot", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071146", CageOrigin = F(-0.00130337477, -0.0306925774, -0.00650319457, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0.501303375, 1.88417578, 0.0062533319, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftAnkleRigAttachment", { CFrame = F(-1.78813934e-07, 0.101939693, -1.7222776e-06, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.78813934e-07, 0.101939678, -1.7222776e-06) } },
		} },
		{ "Attachment", "LeftFootAttachment", { CFrame = F(0.0182774365, -0.153460264, -0.0502638631, 1, 1.22464685e-16, -1.22464685e-16, -1.22464685e-16, 1, -1.22464685e-16, 1.22464685e-16, 1.22464685e-16, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.0182774365, -0.153460264, -0.0502638631) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 0.299999237, 1) } },
		{ "AnimationConstraint", "LeftAnkle", { Attachment0 = { "LeftLowerLeg.LeftAnkleRigAttachment" }, Attachment1 = { "LeftFoot.LeftAnkleRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftAnkleBallSocket", { Attachment0 = { "LeftLowerLeg.LeftAnkleRigAttachment" }, Attachment1 = { "LeftFoot.LeftAnkleRigAttachment" }, LimitsEnabled = true, UpperAngle = 10, TwistLimitsEnabled = true, TwistLowerAngle = -10, TwistUpperAngle = 10, MaxFrictionTorque = 24.0429726 } },
	} },
	{ "MeshPart", "LeftLowerLeg", { Size = V(1, 1.19309998, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071049", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftLowerLeg", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071153", CageOrigin = F(-0.00129973888, -0.08555305, -0.00650322437, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0.501299739, 1.28998649, 0.0062533617, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftKneeRigAttachment", { CFrame = F(2.98023224e-08, 0.379018486, -1.60860594e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(2.98023224e-08, 0.379018426, -1.60860594e-07) } },
		} },
		{ "Attachment", "LeftAnkleRigAttachment", { CFrame = F(-1.1920929e-07, -0.547157228, -2.21401592e-06, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.1920929e-07, -0.547157168, -2.21401592e-06) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.19309998, 1) } },
		{ "AnimationConstraint", "LeftKnee", { Attachment0 = { "LeftUpperLeg.LeftKneeRigAttachment" }, Attachment1 = { "LeftLowerLeg.LeftKneeRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftKneeBallSocket", { Attachment0 = { "LeftUpperLeg.LeftKneeRigAttachment" }, Attachment1 = { "LeftLowerLeg.LeftKneeRigAttachment" }, LimitsEnabled = true, UpperAngle = 5, TwistLimitsEnabled = true, TwistLowerAngle = -120, TwistUpperAngle = -5, MaxFrictionTorque = 63.8612785 } },
	} },
	{ "MeshPart", "UpperTorso", { Size = V(2, 1.60000038, 1), MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071038", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "UpperTorso", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071117", CageOrigin = F(0, -0.022911191, -0.00824287534, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0, -1.1736058, 0.00799301267, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "WaistRigAttachment", { CFrame = F(-5.96046448e-08, -0.799985707, 1.1920929e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.96046448e-08, -0.799985707, 1.1920929e-07) } },
		} },
		{ "Attachment", "NeckRigAttachment", { CFrame = F(-5.96046448e-08, 0.800017118, 1.1920929e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.96046448e-08, 0.800017118, 1.1920929e-07) } },
		} },
		{ "Attachment", "LeftShoulderRigAttachment", { CFrame = F(-1, 0.56301713, 1.1920929e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1, 0.56301713, 1.1920929e-07) } },
			{ "Attachment", "JointRotation", { CFrame = F(0, 0, 0, -1, 0, 0, 0, 1, 0, 0, 0, -1) } },
		} },
		{ "Attachment", "RightShoulderRigAttachment", { CFrame = F(0.99999994, 0.56301713, 1.1920929e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.99999994, 0.56301713, 1.1920929e-07) } },
			{ "Attachment", "JointRotation", {} },
		} },
		{ "Attachment", "BodyFrontAttachment", { CFrame = F(-5.96046448e-08, -0.199985683, -0.499999881, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.96046448e-08, -0.199985683, -0.499999881) } },
		} },
		{ "Attachment", "BodyBackAttachment", { CFrame = F(-5.96046448e-08, -0.199985683, 0.5, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.96046448e-08, -0.199985683, 0.5) } },
		} },
		{ "Attachment", "LeftCollarAttachment", { CFrame = F(-0.999999881, 0.800016999, -7.27397378e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0.999999881, 0.800016999, -7.27397378e-08) } },
		} },
		{ "Attachment", "NeckAttachment", { CFrame = F(-5.05859497e-08, 0.800017118, 7.11172419e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-5.05859497e-08, 0.800017118, 7.11172419e-08) } },
		} },
		{ "Attachment", "RightCollarAttachment", { CFrame = F(0.99999994, 0.800016761, 4.61295997e-08, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.99999994, 0.800016761, 4.61295997e-08) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(2, 1.60000038, 1) } },
		{ "NoCollisionConstraint", "HumanoidRootPartNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "HumanoidRootPart" } } },
		{ "NoCollisionConstraint", "RightUpperLegNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "RightUpperLeg" } } },
		{ "NoCollisionConstraint", "LeftUpperLegNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "LeftUpperLeg" } } },
		{ "NoCollisionConstraint", "LeftLowerLegNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "LeftLowerLeg" } } },
		{ "NoCollisionConstraint", "RightLowerLegNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "RightLowerLeg" } } },
		{ "NoCollisionConstraint", "LeftLowerArmNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "LeftLowerArm" } } },
		{ "NoCollisionConstraint", "RightLowerArmNoCollision", { Part0 = { "UpperTorso" }, Part1 = { "RightLowerArm" } } },
		{ "AnimationConstraint", "Waist", { Attachment0 = { "LowerTorso.WaistRigAttachment" }, Attachment1 = { "UpperTorso.WaistRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "WaistBallSocket", { Attachment0 = { "LowerTorso.WaistRigAttachment" }, Attachment1 = { "UpperTorso.WaistRigAttachment" }, LimitsEnabled = true, UpperAngle = 20, TwistLimitsEnabled = true, TwistLowerAngle = -40, TwistUpperAngle = 20, MaxFrictionTorque = 39.1395149 } },
	} },
	{ "MeshPart", "LeftUpperLeg", { Size = V(1, 1.21660042, 0.999898911), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071065", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LeftUpperLeg", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071131", CageOrigin = F(-0.00064766407, 0.0472739041, -0.00645262003, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0.500647664, 0.377009124, 0.0062533021, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "LeftHipRigAttachment", { CFrame = F(5.96046448e-08, 0.420782208, -1.63912773e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(5.96046448e-08, 0.420782149, -1.63912773e-07) } },
		} },
		{ "Attachment", "LeftKneeRigAttachment", { CFrame = F(8.94069672e-08, -0.401102424, -4.29081496e-07, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(8.94069672e-08, -0.401102364, -4.29081496e-07) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.21660042, 0.999898911) } },
		{ "NoCollisionConstraint", "RightUpperLegNoCollision", { Part0 = { "LeftUpperLeg" }, Part1 = { "RightUpperLeg" } } },
		{ "NoCollisionConstraint", "LeftFootNoCollision", { Part0 = { "LeftUpperLeg" }, Part1 = { "LeftFoot" } } },
		{ "AnimationConstraint", "LeftHip", { Attachment0 = { "LowerTorso.LeftHipRigAttachment" }, Attachment1 = { "LeftUpperLeg.LeftHipRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "LeftHipBallSocket", { Attachment0 = { "LowerTorso.LeftHipRigAttachment" }, Attachment1 = { "LeftUpperLeg.LeftHipRigAttachment" }, LimitsEnabled = true, UpperAngle = 40, TwistLimitsEnabled = true, TwistLowerAngle = -5, TwistUpperAngle = 80, MaxFrictionTorque = 22.2042618 } },
	} },
	{ "MeshPart", "RightFoot", { Size = V(1, 0.299999237, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071082", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightFoot", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071175", CageOrigin = F(0.00130337477, -0.030693531, -0.00650319457, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-0.501303375, 1.88417673, 0.0062533319, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightAnkleRigAttachment", { CFrame = F(-0, 0.101939559, 7.64477954e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0, 0.101939559, 7.64477954e-05) } },
		} },
		{ "Attachment", "RightFootAttachment", { CFrame = F(-0.0182774365, -0.153460264, -0.0502638631, 1, 1.22464685e-16, -1.22464685e-16, -1.22464685e-16, 1, -1.22464685e-16, 1.22464685e-16, 1.22464685e-16, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0.0182774365, -0.153460264, -0.0502638631) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 0.299999237, 1) } },
		{ "AnimationConstraint", "RightAnkle", { Attachment0 = { "RightLowerLeg.RightAnkleRigAttachment" }, Attachment1 = { "RightFoot.RightAnkleRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightAnkleBallSocket", { Attachment0 = { "RightLowerLeg.RightAnkleRigAttachment" }, Attachment1 = { "RightFoot.RightAnkleRigAttachment" }, LimitsEnabled = true, UpperAngle = 10, TwistLimitsEnabled = true, TwistLowerAngle = -10, TwistUpperAngle = 10, MaxFrictionTorque = 24.0429726 } },
	} },
	{ "MeshPart", "RightLowerLeg", { Size = V(1, 1.19309998, 1), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071105", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightLowerLeg", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071172", CageOrigin = F(0.00129973888, -0.0855529308, -0.00650322437, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-0.501299739, 1.28998637, 0.0062533617, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightKneeRigAttachment", { CFrame = F(-0, 0.379174292, 2.5553607e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0, 0.379174292, 2.5553607e-05) } },
		} },
		{ "Attachment", "RightAnkleRigAttachment", { CFrame = F(-0, -0.547157168, 7.62689815e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0, -0.547157168, 7.62689815e-05) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.19309998, 1) } },
		{ "AnimationConstraint", "RightKnee", { Attachment0 = { "RightUpperLeg.RightKneeRigAttachment" }, Attachment1 = { "RightLowerLeg.RightKneeRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightKneeBallSocket", { Attachment0 = { "RightUpperLeg.RightKneeRigAttachment" }, Attachment1 = { "RightLowerLeg.RightKneeRigAttachment" }, LimitsEnabled = true, UpperAngle = 5, TwistLimitsEnabled = true, TwistLowerAngle = -120, TwistUpperAngle = -5, MaxFrictionTorque = 63.8612785 } },
	} },
	{ "MeshPart", "LowerTorso", { Size = V(2, 0.400100708, 1), MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071109", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "LowerTorso", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071134", CageOrigin = F(0, -0.0171577632, -0.00650313497, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0, -0.179308683, 0.00625327229, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RootRigAttachment", { CFrame = F(-1.1920929e-07, -0.199972257, -0, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.1920929e-07, -0.199972257, -0) } },
		} },
		{ "Attachment", "WaistRigAttachment", { CFrame = F(-1.1920929e-07, 0.200024918, 7.64462551e-20, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.1920929e-07, 0.200024918, 7.64462551e-20) } },
		} },
		{ "Attachment", "LeftHipRigAttachment", { CFrame = F(-0.500000119, -0.199972257, -0, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0.500000119, -0.199972257, -0) } },
		} },
		{ "Attachment", "RightHipRigAttachment", { CFrame = F(0.499999881, -0.199972257, -1.91208565e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0.499999881, -0.199972257, -1.91208565e-05) } },
		} },
		{ "Attachment", "WaistBackAttachment", { CFrame = F(-1.46413214e-07, -0.199972257, 0.50000006, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.46413214e-07, -0.199972257, 0.50000006) } },
		} },
		{ "Attachment", "WaistCenterAttachment", { CFrame = F(-4.2200088e-07, -0.199972257, -1.65436123e-24, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-4.2200088e-07, -0.199972257, -1.65436123e-24) } },
		} },
		{ "Attachment", "WaistFrontAttachment", { CFrame = F(-1.32219867e-07, -0.199972257, -0.50000006, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-1.32219867e-07, -0.199972257, -0.50000006) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(2, 0.400100708, 1) } },
		{ "NoCollisionConstraint", "LeftUpperArmNoCollision", { Part0 = { "LowerTorso" }, Part1 = { "LeftUpperArm" } } },
		{ "NoCollisionConstraint", "RightUpperArmNoCollision", { Part0 = { "LowerTorso" }, Part1 = { "RightUpperArm" } } },
		{ "NoCollisionConstraint", "LeftLowerLegNoCollision", { Part0 = { "LowerTorso" }, Part1 = { "LeftLowerLeg" } } },
		{ "NoCollisionConstraint", "RightLowerLegNoCollision", { Part0 = { "LowerTorso" }, Part1 = { "RightLowerLeg" } } },
		{ "AnimationConstraint", "Root", { Attachment0 = { "HumanoidRootPart.RootRigAttachment" }, Attachment1 = { "LowerTorso.RootRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
	} },
	{ "MeshPart", "RightUpperLeg", { Size = V(1, 1.21660042, 0.999898911), CanCollide = false, MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071119", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "WrapTarget", "RightUpperLeg", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=7430071161", CageOrigin = F(0.00064766407, 0.0472739041, -0.00645262003, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(-0.500647664, 0.377009124, 0.0062533021, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "Attachment", "RightHipRigAttachment", { CFrame = F(-0, 0.420782268, -6.67300628e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0, 0.420782268, -6.67300628e-05) } },
		} },
		{ "Attachment", "RightKneeRigAttachment", { CFrame = F(-0, -0.400946498, -2.18767891e-05, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(-0, -0.400946498, -2.18767891e-05) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1, 1.21660042, 0.999898911) } },
		{ "NoCollisionConstraint", "RightFootNoCollision", { Part0 = { "RightUpperLeg" }, Part1 = { "RightFoot" } } },
		{ "AnimationConstraint", "RightHip", { Attachment0 = { "LowerTorso.RightHipRigAttachment" }, Attachment1 = { "RightUpperLeg.RightHipRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "RightHipBallSocket", { Attachment0 = { "LowerTorso.RightHipRigAttachment" }, Attachment1 = { "RightUpperLeg.RightHipRigAttachment" }, LimitsEnabled = true, UpperAngle = 40, TwistLimitsEnabled = true, TwistLowerAngle = -5, TwistUpperAngle = 80, MaxFrictionTorque = 22.2042618 } },
	} },
	{ "Humanoid", "Humanoid", { RigType = Enum.HumanoidRigType.R15, HipHeight = 2 }, {
		{ "Status", "Status", {} },
		{ "Animator", "Animator", {} },
	} },
	{ "MeshPart", "Head", { Size = V(1.19619513, 1.2029438, 1.19790912), MeshId = "https://assetdelivery.roblox.com/v1/asset/?id=123480233606534", TextureID = "https://assetdelivery.roblox.com/v1/asset/?id=111092388570647", RenderFidelity = Enum.RenderFidelity.Precise }, {
		{ "Attachment", "FaceCenterAttachment", { CFrame = F(0, -0.0939999968, 0, 1, -1.4997599e-32, 0, 1.4997599e-32, 1, -0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, -0.0939999968, 0) } },
		} },
		{ "Attachment", "FaceFrontAttachment", { CFrame = F(0, 0, -0.600000024, 1, -1.4997599e-32, 0, 1.4997599e-32, 1, -0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, 0, -0.600000024) } },
		} },
		{ "Attachment", "HairAttachment", { CFrame = F(0, 0.600000024, 0, 1, -1.4997599e-32, 0, 1.4997599e-32, 1, -0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, 0.600000024, 0) } },
		} },
		{ "Attachment", "HatAttachment", { CFrame = F(0, 0.600000024, 0, 1, -1.4997599e-32, 0, 1.4997599e-32, 1, -0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, 0.600000024, 0) } },
		} },
		{ "Attachment", "NeckRigAttachment", { CFrame = F(0, -0.586000025, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1) }, {
			{ "Vector3Value", "OriginalPosition", { Value = V(0, -0.586000025, 0) } },
		} },
		{ "Vector3Value", "OriginalSize", { Value = V(1.19619513, 1.2029438, 1.19790912) } },
		{ "WrapTarget", "Head", { CageMeshId = "https://assetdelivery.roblox.com/v1/asset/?id=76523574292282", CageOrigin = F(-3.57627869e-06, 0.0353240967, 0.0122354031, 1, 0, 0, 0, 1, 0, 0, 0, 1), ImportOrigin = F(0, -2.57237291, -0.0122298598, 1, 0, 0, 0, 1, 0, 0, 0, 1) } },
		{ "FaceControls", "FaceControls", {} },
		{ "NoCollisionConstraint", "HumanoidRootPartNoCollision", { Part0 = { "Head" }, Part1 = { "HumanoidRootPart" } } },
		{ "NoCollisionConstraint", "LeftUpperArmNoCollision", { Part0 = { "Head" }, Part1 = { "LeftUpperArm" } } },
		{ "NoCollisionConstraint", "RightUpperArmNoCollision", { Part0 = { "Head" }, Part1 = { "RightUpperArm" } } },
		{ "AnimationConstraint", "Neck", { Attachment0 = { "UpperTorso.NeckRigAttachment" }, Attachment1 = { "Head.NeckRigAttachment" }, IsKinematic = true, MaxForce = 0, MaxTorque = 3000 } },
		{ "BallSocketConstraint", "NeckBallSocket", { Attachment0 = { "UpperTorso.NeckRigAttachment" }, Attachment1 = { "Head.NeckRigAttachment" }, LimitsEnabled = true, TwistLimitsEnabled = true, TwistLowerAngle = -40, TwistUpperAngle = 40, MaxFrictionTorque = 40.8765182 } },
	} },
}
-- (stored as read: a game script may not write a mesh's or cage's ids and fidelities, and an Attachment's CFrame write would
-- make its rotation orthonormal again, which the rig's float32 values already are only to the last bit)
local STORED = { MeshId = true, TextureID = true, RenderFidelity = true, CollisionFidelity = true, CageMeshId = true, CageOrigin = true, ImportOrigin = true }
-- (the parts whose Motor6D is their last child, after OriginalSize, as Roblox's body parts hold them)
local MOTOR_LAST = { Head = true, LeftFoot = true, LeftLowerLeg = true, LeftUpperLeg = true }
local function BuildR15(Upgraded)
	local Model = Create("Model")
	local Made, Links = {}, {}
	local function Build(Entry, Parent, Above)
		local X = Create(Entry[1])
		local Path = if Above then Above .. "." .. Entry[2] else Entry[2]
		X.Name = Entry[2]
		for Key, Value in Entry[3] do
			if type(Value) == "table" then
				table.insert(Links, { X, Key, Value[1] })
			elseif STORED[Key] or (Key == "CFrame" and Entry[1] == "Attachment") then
				RawSet(X, Key, Value, true)
			else
				X[Key] = Value
			end
		end
		-- (a body MeshPart's InitialSize, the size its mesh was made at, which MeshSize reads and a client scales the mesh by
		-- (Size / InitialSize): each part's Size here, its mesh's box to the last float32 bit (each mesh's vertices read in r-object);
		-- a scaled body keeps it. Without it a renderer took MeshPart's default, 1 x 1 x 1, and drew the meshes Size times too big)
		if Entry[1] == "MeshPart" then
			RawSet(X, "InitialSize", Entry[3].Size, true)
		end
		Made[Path] = X
		for _, Kid in Entry[4] or {} do
			Build(Kid, X, Path)
		end
		R.SetParent(X, Parent)
	end
	for _, Entry in R15_BODY do
		Build(Entry, Model)
	end
	for _, Link in Links do
		Link[1][Link[2]] = Made[Link[3]]
	end
	-- (a joint's lower part where its attachments meet: Part1 = Part0 * Attachment0 * Attachment1^-1, from the root part down)
	local Root = Made.HumanoidRootPart
	Root.CFrame = CFrame.new(0, 3, 0)
	local Placed, Joints = { [Root] = true }, {}
	for _, X in Model:GetDescendants() do
		if X:IsA("AnimationConstraint") then
			table.insert(Joints, X)
		end
	end
	repeat
		local Moved = false
		for _, Joint in Joints do
			local A0, A1 = Joint.Attachment0, Joint.Attachment1
			if Placed[A0.Parent] and not Placed[A1.Parent] then
				A1.Parent.CFrame = A0.Parent.CFrame * A0.CFrame * A1.CFrame:Inverse()
				Placed[A1.Parent], Moved = true, true
			end
		end
	until not Moved
	Model.PrimaryPart = Root
	if not Upgraded then
		-- (StarterPlayer.AvatarJointUpgrade off: each AnimationConstraint a Motor6D of its name, joining its attachments' parts at
		-- their CFrames, MaxVelocity 0, just before its part's OriginalSize, last in the Head and the left leg's parts; no
		-- BallSocketConstraint, NoCollisionConstraint or JointRotation attachment; the Humanoid's Animator before its Status.
		-- Measured: character_r15_motors.luau)
		for _, X in Model:GetDescendants() do
			if X:IsA("BallSocketConstraint") or X:IsA("NoCollisionConstraint") or (X:IsA("Attachment") and X.Name == "JointRotation") then
				X:Destroy()
			end
		end
		for _, Joint in Model:GetDescendants() do
			if Joint:IsA("AnimationConstraint") then
				local A0, A1, Holder = Joint.Attachment0, Joint.Attachment1, Joint.Parent
				local Motor = Create("Motor6D")
				Motor.Name = Joint.Name
				Motor.Part0, Motor.Part1 = A0.Parent, A1.Parent
				RawSet(Motor, "C0", RawGet(A0, "CFrame"), true)
				RawSet(Motor, "C1", RawGet(A1, "CFrame"), true)
				Motor.MaxVelocity = 0
				Joint:Destroy()
				R.SetParent(Motor, Holder)
				local Size = Holder:FindFirstChild("OriginalSize")
				if Size and not MOTOR_LAST[Holder.Name] then
					R.SetParent(Size, nil)
					R.SetParent(Size, Holder)
				end
			end
		end
		local Status = Made["Humanoid.Status"]
		R.SetParent(Status, nil)
		R.SetParent(Status, Made.Humanoid)
	end
	return Model
end
-- Whether the place upgrades its characters' joints (StarterPlayer.AvatarJointUpgrade: Default, which a 0.747 server runs as on,
-- and Enabled; Disabled is off). Cached in Rust by StarterPlayer's instance version so any runtime write takes effect at once.
Rigs.Upgraded = R.JointUpgraded
-- (built once a run for each joint setting, out of the DataModel, then cloned: a load copies 262 instances natively instead of
-- making them in Luau)
local R15Templates = {}
local function R15Body(Upgraded)
	local Template = R15Templates[Upgraded]
	if not Template then
		Template = BuildR15(Upgraded)
		R15Templates[Upgraded] = Template
	end
	local Model = Template:Clone()
	return Model, Model:FindFirstChildOfClass("Humanoid")
end
function Rigs.R15()
	return R15Body(Rigs.Upgraded())
end

-- The avatar's appearance put on a default rig: the description's copy (R15's scale values before it, in the order a server
-- makes them) under the Humanoid and Body Colors after the scripts (an R6 rig's parts coloured so). Offline the avatar is a blank
-- HumanoidDescription; its body, clothes and accessories are assets r-engine does not load.
local SCALES = { { "BodyTypeScale", "BodyTypeScale" }, { "BodyProportionScale", "ProportionScale" }, { "BodyWidthScale", "WidthScale" }, { "BodyHeightScale", "HeightScale" }, { "BodyDepthScale", "DepthScale" }, { "HeadScale", "HeadScale" } }
function Rigs.Dress(Model, Humanoid, Description, R6)
	if Humanoid then
		if not R6 then
			for _, Scale in SCALES do
				local Value = Create("NumberValue")
				Value.Name = Scale[1]
				Value.Value = Description[Scale[2]]
				R.SetParent(Value, Humanoid)
			end
		end
		local Copy = Description:Clone()
		Copy.Name = "HumanoidDescription"
		R.SetParent(Copy, Humanoid)
	end
	local HeadColor = Description.HeadColor
	local TorsoColor = Description.TorsoColor
	local LeftArmColor = Description.LeftArmColor
	local RightArmColor = Description.RightArmColor
	local LeftLegColor = Description.LeftLegColor
	local RightLegColor = Description.RightLegColor
	local Colours = Create("BodyColors")
	Colours.Name = "Body Colors"
	Colours.HeadColor3 = HeadColor
	Colours.TorsoColor3 = TorsoColor
	Colours.LeftArmColor3 = LeftArmColor
	Colours.RightArmColor3 = RightArmColor
	Colours.LeftLegColor3 = LeftLegColor
	Colours.RightLegColor3 = RightLegColor
	R.SetParent(Colours, Model)
	if R6 then
		local Part = Model:FindFirstChild("Head")
		if Part then Part.Color = HeadColor end
		Part = Model:FindFirstChild("Torso")
		if Part then Part.Color = TorsoColor end
		Part = Model:FindFirstChild("Left Arm")
		if Part then Part.Color = LeftArmColor end
		Part = Model:FindFirstChild("Right Arm")
		if Part then Part.Color = RightArmColor end
		Part = Model:FindFirstChild("Left Leg")
		if Part then Part.Color = LeftLegColor end
		Part = Model:FindFirstChild("Right Leg")
		if Part then Part.Color = RightLegColor end
	end
end

-- Players:CreateHumanoidModelFromDescription(Async): the rig of a HumanoidDescription, on a client as on a server. Measured
-- (description_rigs, description_rigs_motors: three captures alike; description_scales: two; client and server alike): the
-- call does not yield; R15 is the default body of the place's joint setting (Rigs.R15) with its root at the origin, R6 the default
-- R6 rig with its Head at (0, 19.5, 22.5) turned to +Z; the model is named "Player" (before any player joined too); then the
-- description's body scales (R15), the default Animate, under the Humanoid the scale values (R15) and the description's copy, Body
-- Colors last, and each body part coloured by the description. The parts stay where the unscaled joints put them (a script reads
-- them so until the model is in the world).
--
-- The scaling, bit for bit in float32 for every case measured: each body part's factor is lerp(1, lerp(Normal, Slender,
-- ProportionScale), BodyTypeScale), the two clamped to 0..1, from its kind's measured Normal and Slender (SCALING); its Size is
-- (OriginalSize * factor) * (WidthScale, HeightScale, DepthScale) (the Head's HeadScale on every axis), each of its attachments'
-- positions (OriginalPosition * factor) * the same, rotations kept; HumanoidRootPart's factor is 1, its attachments scaled from
-- where they are. Every attachment without an OriginalPosition gets one first: its position in its part (a JointRotation's, in its
-- shoulder attachment, the shoulder's). A Motor6D rig's joints then take their attachments' CFrames. A ball socket's
-- MaxFrictionTorque follows the volume of its part (within two float steps; the default description's values are as measured), and
-- HipHeight the lesser of the two legs' lengths from the root's bottom to the foot's (unchanged when no part changes height).
local SCALING = {
	-- { Normal, Slender }: measured at BodyTypeScale 1 with ProportionScale 0 and 1 (each factor's float32 bits)
	Head = { V(0.942, 0.942, 0.942), V(0.8962892293930054, 0.942, 0.8962892293930054) },
	UpperTorso = { V(1.033, 1.309, 1.14), V(0.905346155166626, 1.204231858253479, 1.0133333206176758) },
	LowerTorso = { V(1.033, 1.309, 1.14), V(0.9856870174407959, 1.0046048164367676, 1.0133333206176758) },
	UpperArm = { V(1.129, 1.342, 1.132), V(1.0035555362701416, 1.2079209089279175, 1.0062222480773926) },
	LowerArm = { V(1.129, 1.342, 1.132), V(1.0035555362701416, 1.2079209089279175, 1.0062222480773926) },
	Hand = { V(1.066, 1.174, 1.231), V(0.9475555419921875, 1.174, 1.0942221879959106) },
	UpperLeg = { V(1.023, 1.506, 1.023), V(0.9761450886726379, 1.4009301662445068, 0.909333348274231) },
	LowerLeg = { V(1.023, 1.506, 1.023), V(0.9761450886726379, 1.3005181550979614, 0.909333348274231) },
	Foot = { V(1.079, 1.267, 1.129), V(1.0295801162719727, 1.1332736015319824, 1.0035555362701416) },
}
local KINDS = { "UpperTorso", "LowerTorso", "UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot" }
local function KindOf(Name)
	if Name == "Head" then
		return "Head"
	end
	for _, Kind in KINDS do
		if string.sub(Name, -#Kind) == Kind then
			return Kind
		end
	end
	return nil
end
-- Each kind of part's ball socket by its name (after the part's side), and the part's mass at which its friction torque is 50
-- (SetTorque below)
local SOCKETS = {
	Hand = { "WristBallSocket", 0.691325665 }, LowerArm = { "ElbowBallSocket", 0.701964557 }, UpperArm = { "ShoulderBallSocket", 0.90918225 },
	Foot = { "AnkleBallSocket", 0.436716944 }, LowerLeg = { "KneeBallSocket", 0.653893888 }, UpperLeg = { "HipBallSocket", 1.91750169 },
	UpperTorso = { "WaistBallSocket", 2.86155868 }, Head = { "NeckBallSocket", 1.02492344 },
}
for _, Entry in SOCKETS do
	Entry[2] = V(Entry[2], 0, 0).X -- (the float32 its nine digits name)
end
-- The description's colour of each body part (R15's and R6's)
local COLOURS = {
	Head = "HeadColor", UpperTorso = "TorsoColor", LowerTorso = "TorsoColor", Torso = "TorsoColor", LeftUpperArm = "LeftArmColor",
	LeftLowerArm = "LeftArmColor", LeftHand = "LeftArmColor", ["Left Arm"] = "LeftArmColor", RightUpperArm = "RightArmColor",
	RightLowerArm = "RightArmColor", RightHand = "RightArmColor", ["Right Arm"] = "RightArmColor", LeftUpperLeg = "LeftLegColor",
	LeftLowerLeg = "LeftLegColor", LeftFoot = "LeftLegColor", ["Left Leg"] = "LeftLegColor", RightUpperLeg = "RightLegColor",
	RightLowerLeg = "RightLegColor", RightFoot = "RightLegColor", ["Right Leg"] = "RightLegColor",
}
Mute(true)
local BLACK = Color3.new(0, 0, 0)
local DEFAULT_PART_COLOR = Color3.fromRGB(163, 162, 165)
Mute(false)
local DEFAULT_BODY_TYPE = 0.30000001192092896
local R15_COLOR_PARTS = {
	Head = { "Head" },
	Torso = { "UpperTorso", "LowerTorso" },
	LeftArm = { "LeftUpperArm", "LeftLowerArm", "LeftHand" },
	RightArm = { "RightUpperArm", "RightLowerArm", "RightHand" },
	LeftLeg = { "LeftUpperLeg", "LeftLowerLeg", "LeftFoot" },
	RightLeg = { "RightUpperLeg", "RightLowerLeg", "RightFoot" },
}
local R6_COLOR_PARTS = {
	Head = { "Head" },
	Torso = { "Torso" },
	LeftArm = { "Left Arm" },
	RightArm = { "Right Arm" },
	LeftLeg = { "Left Leg" },
	RightLeg = { "Right Leg" },
}
local R6_DESCRIPTION_PIVOT = CFrame.new(0, 19.5, 22.5, -1, 0, 0, 0, 1, 0, 0, 0, -1)

-- An attachment's position in its part (through the attachment it is in, for one inside another), and a position in the part as the
-- attachment it is in has it
local function PositionOf(Attachment)
	local At = RawGet(Attachment, "CFrame")
	local Above = Attachment.Parent
	if Above and Above:IsA("Attachment") then
		At = RawGet(Above, "CFrame") * At
	end
	return At.Position
end
local function PlaceIn(Attachment, At)
	local Above = Attachment.Parent
	return if Above and Above:IsA("Attachment") then RawGet(Above, "CFrame"):PointToObjectSpace(At) else At
end
-- (stored as computed: an Attachment's CFrame write would make its rotation orthonormal again)
local function MoveTo(Attachment, To, Notify)
	local _, _, _, R00, R01, R02, R10, R11, R12, R20, R21, R22 = RawGet(Attachment, "CFrame"):GetComponents()
	RawSet(Attachment, "CFrame", CFrame.new(To.X, To.Y, To.Z, R00, R01, R02, R10, R11, R12, R20, R21, R22), not Notify)
end
-- The MaxFrictionTorque a scaling gives a body part's ball socket: 50 times the part's Mass over its kind's mass in SOCKETS, the
-- product and the quotient each a float32 (a vector's component is one). Fitted on recordings alone (Studio 0.751, a client and a server
-- alike, tools/parity/probes/description_masses.luau): of the ways to round it this one gives all 378 torques, 50 is the only number (but
-- for powers of two of it) that can, and each mass the only float32. The 280 of description_scales.luau agree. Every scaling writes it,
-- over whatever the torque was, also where the part's size stays and where the socket is not Enabled; the Mass counts the part's own
-- density and is 0 where the part is Massless; Workspace.Gravity plays no part. The socket is the part's child of that name: another one
-- in the part, the body's under another name and one in a part that is not the body's keep theirs (ragdoll_torques.luau). A scale value
-- (Live) writes only that of a part an AnimationConstraint holds: on a body of Motor6Ds they stay (live_body_scale_ends.luau).
local function SetTorque(Kind, Part, Live)
	local Entry = SOCKETS[Kind]
	if not Entry then return end
	local Name = (string.match(Part.Name, "^Left") or string.match(Part.Name, "^Right") or "") .. Entry[1]
	if Live then
		local Joint = Part:FindFirstChild((string.gsub(Name, "BallSocket$", "")))
		if not (Joint and Joint:IsA("AnimationConstraint") and Joint.Attachment0 and Joint.Attachment1) then return end
	end
	local Socket = Part:FindFirstChild(Name)
	if Socket and Socket:IsA("BallSocketConstraint") then
		Socket.MaxFrictionTorque = V(50 * Part.Mass, 0, 0).X / Entry[2]
	end
end
local function BodyFactor(Kind, BodyType, Proportion)
	local Normal, Slender = SCALING[Kind][1], SCALING[Kind][2]
	return Vector3.one + BodyType * ((Normal + Proportion * (Slender - Normal)) - Vector3.one)
end
local function SaveVector(Item, Name, Current)
	local Kept = Create("Vector3Value")
	Kept.Name, Kept.Value = Name, Current
	R.SetParent(Kept, Item)
	return Current
end
local function KeepVector(Item, Name, Current)
	local Kept = Item:FindFirstChild(Name)
	if Kept then return if Kept:IsA("Vector3Value") then Kept.Value else Current end
	return SaveVector(Item, Name, Current)
end
-- The height a root or a foot stands with: its size, from the 0.05 studs a part is simulated with at least (tools/parity/probes/live_body_scale_ends.luau)
local function Standing(Part)
	return math.max(Part.Size.Y, 0.05)
end
-- From the root's lower face down to a foot's sole, added up from the sole in float32: half the foot and its ankle pivot, then each
-- limb's upper pivot before its lower one, then the lower torso's root pivot before its hip's, the root's pivot and half the root
-- (studio_hip_height_sums: all 156 heights of 52 random rigs at three body heights).
local function LegHipHeight(Model, Root, Foot, Side)
	local function Y(Part, Name)
		local Holder = Model:FindFirstChild(Part)
		local A = Holder and Holder:FindFirstChild(Name)
		return V(0, if A and A:IsA("Attachment") then RawGet(A, "CFrame").Y else 0, 0)
	end
	local Hip, Knee, Ankle = Side .. "HipRigAttachment", Side .. "KneeRigAttachment", Side .. "AnkleRigAttachment"
	local Thigh, Shin = Side .. "UpperLeg", Side .. "LowerLeg"
	local Up = V(0, Standing(Foot), 0) / 2 + Y(Side .. "Foot", Ankle)
	Up = Up + Y(Shin, Knee) - Y(Shin, Ankle)
	Up = Up + Y(Thigh, Hip) - Y(Thigh, Knee)
	Up = Up + Y("LowerTorso", "RootRigAttachment") - Y("LowerTorso", Hip)
	return (Up - Y("HumanoidRootPart", "RootRigAttachment") - V(0, Standing(Root), 0) / 2).Y
end
-- With both legs the body stands at the lesser of their two heights, and at the greater when they are more than a twentieth apart (hip
-- sockets well apart): every height the Studio 0.751 play-test recordings give, client and server (studio_leg_correction,
-- studio_hip_levels, studio_hip_height_sums, humanoid_descriptions and description_scales). studio_leg_near_level: two heights 0.0495
-- of the greater apart gave the lesser, 0.0505 the greater, on legs of three lengths.
local LEVEL_HEIGHTS = 0.05
local function EitherHeight(Left, Right)
	if Left and Right then
		local Less, More = math.min(Left, Right), math.max(Left, Right)
		return if More - Less > LEVEL_HEIGHTS * More then More else Less
	end
	return Left or Right
end
-- The HipHeight of a body a description has just sized, from its legs' parts by name; nil without a foot
local function SizedHipHeight(Model, Root)
	local Left, Right = Model:FindFirstChild("LeftFoot"), Model:FindFirstChild("RightFoot")
	return EitherHeight(Left and LegHipHeight(Model, Root, Left, "Left"), Right and LegHipHeight(Model, Root, Right, "Right"))
end
local function JointParts(Joint)
	if Joint:IsA("Motor6D") then return Joint.Part0, Joint.Part1 end
	if Joint:IsA("AnimationConstraint") then
		local A0, A1 = Joint.Attachment0, Joint.Attachment1
		return A0 and A0.Parent, A1 and A1.Parent
	end
end
local function BoundChild(Model, Parent, ChildName, JointName)
	if not Parent then return end
	local Child = Model:FindFirstChild(ChildName)
	local Joint = Child and Child:FindFirstChild(JointName)
	if Joint then
		local P0, P1 = JointParts(Joint)
		if P0 == Parent and P1 == Child then return Child end
	end
end
local function BoundLeg(Model, Lower, Side)
	local Thigh = BoundChild(Model, Lower, Side .. "UpperLeg", Side .. "Hip")
	local Shin = BoundChild(Model, Thigh, Side .. "LowerLeg", Side .. "Knee")
	return Thigh, Shin, BoundChild(Model, Shin, Side .. "Foot", Side .. "Ankle")
end
local function RigAttachment(Part, JointName)
	local A = Part and Part:FindFirstChild(JointName .. "RigAttachment")
	return if A and A:IsA("Attachment") then A else nil
end
-- studio_leg_near_level: a part's size or a pivot that evening the legs out, or the root's pivot over the hips, would move by up to
-- 0.00315 studs stayed where it was, and one of 0.0036 moved.
local NEAR = math.sqrt(1e-5)
local function StandingHipHeight(Model, Root, Lower)
	if Lower then
		-- (either child-owned leg works on its own)
		local Heights = {}
		for _, Side in { "Left", "Right" } do
			local _, _, Foot = BoundLeg(Model, Lower, Side)
			Heights[Side] = if Foot then LegHipHeight(Model, Root, Foot, Side) else nil
		end
		return EitherHeight(Heights.Left, Heights.Right) or 0
	end
	local Pivot = RigAttachment(Root, "Root")
	local PivotY = if Pivot then RawGet(Pivot, "CFrame").Y else 0
	return -PivotY - Standing(Root) / 2
end

-- `Next`, unless it is near enough to `Now` to leave that
local function Unless(Now, Next)
	return if math.abs(Next - Now) < NEAR then Now else Next
end

local function VerticalFactor(Kind, BodyType, Proportion)
	return if Kind and BodyType ~= 0 then BodyFactor(Kind, BodyType, Proportion).Y else 1
end

-- A height scaled by a part's factor and the body's scale, each product in float32, as a description sizes the body
local function ScaledHeight(Y, Factor, Height)
	return ((V(0, Y, 0) * V(0, Factor, 0)) * V(0, Height, 0)).Y
end

-- A shorter leg is stretched from its hip pivot to its sole until it is as long as the other (Studio 0.751, a play test's client and
-- server: every size, pivot and leg length studio_leg_correction and studio_hip_levels print). Both legs are scaled first; the ratio
-- is their two lengths', each added up from the sole in float32, so it is worked out again at each scale. A part's size and its pivots
-- are their saved values times (scaled size / saved size) * ratio: every digit of the 52 rigs of studio_hip_height_sums at three
-- heights each. The torso's hips and the saved originals stay, and so does every size and pivot that would change by less than NEAR
-- (the default body's legs are 2.2e-6 of their length apart and keep their own). Returns each stretched part's ratio.
local function LegCorrection(Model, Lower, BodyType, Proportion, Height)
	if not Lower then return end
	local function SavedY(Item, Name, Current)
		local Original = Item:FindFirstChild(Name)
		return if Original and Original:IsA("Vector3Value") then Original.Value.Y else Current
	end
	local function PivotY(Part, Name, Factor)
		local A = RigAttachment(Part, Name)
		return if A then V(0, ScaledHeight(SavedY(A, "OriginalPosition", RawGet(A, "CFrame").Y), Factor, Height), 0) else nil
	end
	local function Read(Side)
		local Thigh, Shin, Foot = BoundLeg(Model, Lower, Side)
		if not Foot then return end
		local Hip, Knee, Ankle = Side .. "Hip", Side .. "Knee", Side .. "Ankle"
		local OfThigh, OfShin, OfFoot = VerticalFactor("UpperLeg", BodyType, Proportion), VerticalFactor("LowerLeg", BodyType, Proportion), VerticalFactor("Foot", BodyType, Proportion)
		local ThighTop, ThighBottom = PivotY(Thigh, Hip, OfThigh), PivotY(Thigh, Knee, OfThigh)
		local ShinTop, ShinBottom, FootTop = PivotY(Shin, Knee, OfShin), PivotY(Shin, Ankle, OfShin), PivotY(Foot, Ankle, OfFoot)
		if not (ThighTop and ThighBottom and ShinTop and ShinBottom and FootTop) then return end
		local Sole = V(0, ScaledHeight(SavedY(Foot, "OriginalSize", Foot.Size.Y), OfFoot, Height), 0) / 2
		local Length = (ThighTop + ((ShinTop + (FootTop + Sole)) - ShinBottom) - ThighBottom).Y
		if Length > 0 then return { Length = Length, Thigh = Thigh, Shin = Shin, Foot = Foot } end
	end
	local A, B = Read("Left"), Read("Right")
	if not A or not B then return end
	if B.Length < A.Length then A, B = B, A end
	if not (B.Length > A.Length) then return end -- (level, or neither has an end)
	local Ratio = (V(0, B.Length, 0) / V(1, A.Length, 1)).Y
	return { [A.Thigh] = Ratio, [A.Shin] = Ratio, [A.Foot] = Ratio }
end

-- scaling-metadata called BuildRigFromAttachments on a connected R15 before the
-- first scale existed. It recalculated HipHeight and created no scale metadata.
function Rigs.RebuildStandingHeight(Humanoid)
	local function Unavailable() Missing("Humanoid", "BuildRigFromAttachments") end
	local Model = Humanoid.Parent
	local Root = Model and Model:FindFirstChild("HumanoidRootPart")
	if Humanoid.RigType ~= Enum.HumanoidRigType.R15 or not Root or not Root:IsA("BasePart") then return Unavailable() end
	local First, Linked, Found = {}, {}, false
	for _, X in Model:GetDescendants() do
		local P0, P1 = JointParts(X)
		if P0 and P1 then
			Linked[P0] = Linked[P0] or {}
			Linked[P0][P1] = true
		end
	end
	for _, Part in Model:GetChildren() do
		if not Part:IsA("BasePart") then continue end
		for _, A in Part:GetChildren() do
			if not A:IsA("Attachment") or A.Name:sub(-13) ~= "RigAttachment" then continue end
			local Other = First[A.Name]
			if Other then
				if not ((Linked[Part] and Linked[Part][Other]) or (Linked[Other] and Linked[Other][Part])) then return Unavailable() end
				Found = true
			else
				First[A.Name] = Part
			end
		end
	end
	if not Found then return Unavailable() end
	Humanoid.HipHeight = StandingHipHeight(Model, Root, BoundChild(Model, Root, "LowerTorso", "Root"))
end
local function Finite(Vector)
	return math.abs(Vector.X) + math.abs(Vector.Y) + math.abs(Vector.Z) < math.huge
end
-- (as a write of C0 keeps it: one that holds an infinity or a NaN is the identity. live_body_scale_ends, rig_two_humanoids "no number")
local function JointFrame(Attachment)
	local Frame = RawGet(Attachment, "CFrame")
	return if Finite(Frame.Position) and Finite(Frame.RightVector) and Finite(Frame.UpVector) and Finite(Frame.LookVector) then Frame else CFrame.identity
end
local function SupportsBody(Part)
	local Kind = KindOf(Part.Name)
	return Kind == "Foot" or Kind == "LowerTorso" or Kind == "LowerLeg" or Kind == "UpperLeg" or Part.Name == "HumanoidRootPart"
end
local function UpdateMotorOffsets(Model, Live, StandingOnly)
	for _, Joint in Model:GetDescendants() do
		if Joint:IsA("Motor6D") and Joint.Part0 and Joint.Part1 and (not Live or Joint.Parent == Joint.Part1) then
			if StandingOnly and not SupportsBody(Joint.Part1) then continue end
			local A0, A1 = Joint.Part0:FindFirstChild(Joint.Name .. "RigAttachment"), Joint.Part1:FindFirstChild(Joint.Name .. "RigAttachment")
			if A0 and A1 and (not Live or (A0:IsA("Attachment") and A1:IsA("Attachment"))) then
				RawSet(Joint, "C0", JointFrame(A0), not Live)
				RawSet(Joint, "C1", JointFrame(A1), not Live)
			end
		end
	end
end
local function Scale(Model, Humanoid, BodyType, Proportion, Width, Height, Depth, HeadScale)
	local Type, ProportionClamped = math.clamp(BodyType, 0, 1), math.clamp(Proportion, 0, 1)
	local Body = V(Width, Height, Depth)
	local Root = Model:FindFirstChild("HumanoidRootPart")
	for _, Part in Model:GetChildren() do
		local Kind = KindOf(Part.Name)
		if not Part:IsA("BasePart") or (Kind == nil and Part ~= Root) then
			continue
		end
		local Factor, Axes = Vector3.one, Body
		if Kind then
			Factor = BodyFactor(Kind, Type, ProportionClamped)
			if Kind == "Head" then
				Axes = V(HeadScale, HeadScale, HeadScale)
			end
		end
		for _, X in Part:GetDescendants() do
			if X:IsA("Attachment") and X:FindFirstChild("OriginalPosition") == nil then
				SaveVector(X, "OriginalPosition", PositionOf(X))
			end
		end
		local Original = Part:FindFirstChild("OriginalSize")
		local Before = if Original then Original.Value else Part.Size
		if Factor * Axes == Vector3.one then
			-- (a part scaled by 1 on every axis is left as it is: its attachments where they are, not at their OriginalPosition)
			continue
		end
		Part.Size = (Before * Factor) * Axes
		for _, X in Part:GetChildren() do
			if X:IsA("Attachment") then
				MoveTo(X, if Kind then (X.OriginalPosition.Value * Factor) * Axes else PositionOf(X) * Axes)
			end
		end
		SetTorque(Kind, Part)
	end
	UpdateMotorOffsets(Model, false)
	if Type ~= 0 or Height ~= 1 then
		local Hip = Root and SizedHipHeight(Model, Root)
		if Hip then
			Humanoid.HipHeight = Hip
		end
	end
end

-- A live R15 body sized by its scale values, from the originals it keeps: as it comes into the Workspace and at each change of a
-- scale (world/physics/humanoid/scale.rs). Every size, position, original, joint offset and HipHeight Studio 0.751 gives on a client
-- and a server for tools/parity/probes/live_body_scales.luau:
-- - A missing height, width, depth or head scale is 1, a missing type or proportion 0. None of the four is under 0.01 (their values are
--   held there: scale.rs), and a height, width or depth of NaN is that; type and proportion are held in 0 to 1.
-- - Every BasePart directly in the model is sized: OriginalSize * factor * axes, the factor its kind's (1 for HumanoidRootPart and
--   any other part), the axes width, height and depth, HeadScale for the Head. So is every attachment below one of them, in another
--   part too: OriginalPosition * factor * axes, in its part's space.
-- - A part without an OriginalSize keeps the size it has as that. An attachment without an OriginalPosition is taken as scaled
--   already, its position over the axes kept, unless the Humanoid holds a child named BodyProportionScale, of any class: then the
--   position is kept as it is.
-- - A size with an axis that is infinite (a scale no float32 holds) or NaN is not written, and the part keeps the one it has; its
--   attachments go there (recorded for an infinite one, taken to for a NaN).
-- - A limb held by an AnimationConstraint has its socket's MaxFrictionTorque written (SetTorque).
-- - A size, a place or a HipHeight that nearly holds already is not written, a last bit off it stays (studio_scale_to_kept "clone" and
--   "replace"). How much more counts as nearly is not measured: Vector3:FuzzyEq's own 1e-5.
-- - Without a HumanoidRootPart the joints and HipHeight stay. The root's own pivot stays for a move of less than 0.0032 studs, and
--   HipHeight is never past 2048. That pivot keeps the X and Z it has, unlike any other attachment on the root (live_root_attachments).
-- - Only a Model holds a body, and a Tool and the Workspace are Models: a Humanoid in a Folder, a Part or an Accessory sizes nothing.
local function LiveScales(Humanoid, Entering)
	local function Read(Name, Missing, Least, Most, NotNumber)
		local Setting = Humanoid:FindFirstChild(Name)
		if not Setting or not Setting:IsA("NumberValue") then return Missing end
		-- A value held at its minimum starts its next ScaleTo from there if the rig came back into the Workspace
		-- in between (live_body_scale_ends "before" and "there").
		if Entering and Least > 0 and Setting.Value <= Least then R.ForgetScale(Setting) end
		return if Setting.Value == Setting.Value then math.clamp(Setting.Value, Least, Most) else NotNumber
	end
	local HeadScale = Read("HeadScale", 1, 0.01, math.huge, 0 / 0)
	return {
		Body = V(Read("BodyWidthScale", 1, 0.01, math.huge, 0.01), Read("BodyHeightScale", 1, 0.01, math.huge, 0.01), Read("BodyDepthScale", 1, 0.01, math.huge, 0.01)),
		Head = V(HeadScale, HeadScale, HeadScale),
		BodyType = Read("BodyTypeScale", 0, 0, 1, 0 / 0),
		Proportion = Read("BodyProportionScale", 0, 0, 1, 0 / 0),
		Whole = Humanoid:FindFirstChild("BodyProportionScale") ~= nil,
	}
end
-- A part of such a body and its attachments, with the originals they keep from here on
local function LiveLimb(Part, Scales)
	local Kind = KindOf(Part.Name)
	local Axes, Points = if Kind == "Head" then Scales.Head else Scales.Body, {}
	local Original = KeepVector(Part, "OriginalSize", Part.Size)
	for _, A in Part:GetDescendants() do
		if A:IsA("Attachment") then
			if not A:FindFirstChild("OriginalPosition") then SaveVector(A, "OriginalPosition", if Scales.Whole then PositionOf(A) else PositionOf(A) / Axes) end
			table.insert(Points, A)
		end
	end
	local Factor = if Kind and Scales.BodyType ~= 0 then BodyFactor(Kind, Scales.BodyType, Scales.Proportion) else Vector3.one
	return { Part = Part, Kind = Kind, Original = Original, Points = Points, Factor = Factor, Axes = Axes }
end
local function Holds(Has, Wants)
	return Has == Wants or Finite(Wants) and Has:FuzzyEq(Wants)
end
-- Sizes it, `Stretch` the ratio of a shorter leg's part, but for the attachment `Left`; whether its scales ask for another size
local function SizeLimb(Limb, Stretch, Left)
	local Part, Original, Factor, Axes = Limb.Part, Limb.Original, Limb.Factor, Limb.Axes
	local Size, Grown = (Original * Factor) * Axes, nil
	if Stretch then
		-- (what a stretched part's size and pivots are multiplied by: its scaled size over its saved one, times the ratio)
		Grown = (V(0, Size.Y, 0) / V(1, Original.Y, 1)) * V(0, Stretch, 0)
		Size = V(Size.X, Unless(Size.Y, (V(0, Original.Y, 0) * Grown).Y), Size.Z)
	end
	local Sized = not Holds(Part.Size, Size)
	if Sized and Finite(Size) then Part.Size = Size end
	SetTorque(Limb.Kind, Part, true)
	for _, A in Limb.Points do
		if A == Left then continue end
		local Saved = KeepVector(A, "OriginalPosition", PositionOf(A))
		local To = (Saved * Factor) * Axes
		if Grown then To = V(To.X, Unless(To.Y, (V(0, Saved.Y, 0) * Grown).Y), To.Z) end
		To = PlaceIn(A, To)
		if not Holds(RawGet(A, "CFrame").Position, To) then MoveTo(A, To, true) end
	end
	return Sized
end
-- Returns whether its scales ask for another size of a part (its accessories' Handles go with it then, and not at a look that changes
-- nothing: services/accessories.rs fit).
function Rigs.ChangeHeight(Humanoid, Entering, StandingOnly)
	if Humanoid.RigType ~= Enum.HumanoidRigType.R15 or not Humanoid.AutomaticScalingEnabled then return end
	local Model = Humanoid.Parent
	if not Model or not Model:IsA("Model") then return end
	local Scales, Limbs = LiveScales(Humanoid, Entering), {}
	local Root = Model:FindFirstChild("HumanoidRootPart")
	if Root and not Root:IsA("BasePart") then Root = nil end
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") and (not StandingOnly or SupportsBody(Part)) then table.insert(Limbs, LiveLimb(Part, Scales)) end
	end
	local Lower = Root and BoundChild(Model, Root, "LowerTorso", "Root")
	local TorsoPivot = RigAttachment(Lower, "Root")
	local LeftHip, RightHip = RigAttachment(Lower, "LeftHip"), RigAttachment(Lower, "RightHip")
	local RootPivot = RigAttachment(Root, "Root")
	local Follows = RootPivot and TorsoPivot and LeftHip and RightHip
	local Correction = LegCorrection(Model, Lower, Scales.BodyType, Scales.Proportion, Scales.Body.Y)
	local Sized = false
	for _, Limb in Limbs do
		Sized = SizeLimb(Limb, Correction and Correction[Limb.Part], if Follows or not Lower then RootPivot else nil) or Sized
	end
	if not Root then return Sized end
	if Follows then
		-- hip-root-anchor: lowering either socket by 0.3 moved only the root-side
		-- pivot from -0.700001 to -0.400002. A socket counts even if its leg's
		-- joints are parented to Part0. The stored original and rotation survive.
		local HipY = math.min(RawGet(LeftHip, "CFrame").Y, RawGet(RightHip, "CFrame").Y)
		-- (the lower socket taken off first, then half the root, each in float32: every root pivot studio_hip_root_anchor and
		-- humanoid_descriptions give, Studio 0.751, client and server; the other way round is a step off on a description's body)
		local Y = ((V(0, RawGet(TorsoPivot, "CFrame").Y, 0) - V(0, HipY, 0)) - V(0, Standing(Root) / 2, 0)).Y
		local P = RawGet(RootPivot, "CFrame").Position
		if Unless(P.Y, Y) ~= P.Y then MoveTo(RootPivot, V(P.X, Y, P.Z), true) end
	end
	UpdateMotorOffsets(Model, true, StandingOnly)
	-- scaling-joint-owner and hip-levels: either child-owned leg can supply the
	-- height. A child-owned root on its own gave zero HipHeight.
	-- A height that differs from the one it has by float noise is not written: a body of HipHeight 2 whose legs come to 1.99999857 keeps
	-- 2 at a scale of 1, and reads 1.99999857 once it has been another height in between (Studio 0.751, client and server:
	-- studio_leg_correction "motor-equal"). The limit is r-engine's own.
	local Hip = StandingHipHeight(Model, Root, Lower)
	if math.abs(Hip) < math.huge and math.abs(Hip - Humanoid.HipHeight) > 1e-5 then Humanoid.HipHeight = math.clamp(Hip, -2048, 2048) end
	return Sized
end

-- Marks a cached description body template with static properties that create no instances ("Player" name and black body parts
-- via RawSet, keeping cloned InstanceIds identical to an un-dressed template while letting blank descriptions skip part writes).
local function PrepareDescriptionTemplate(Body)
	Body.Name = "Player"
	for _, Part in Body:GetChildren() do
		if COLOURS[Part.Name] and Part:IsA("BasePart") then
			RawSet(Part, "Color", BLACK, true)
		end
	end
	return Body
end

local R6DescriptionTemplate, R6PivotCharge
local function DescriptionR6()
	if not R6DescriptionTemplate then
		local Body = BuildR6()
		local Others = R.DescendantCount(Body) - 7
		R6PivotCharge = Cost.PivotBase + 7 * Cost.PivotLoose + Others * Cost.PivotDescendant + 7 * R.ModelLevel
		Body:PivotTo(R6_DESCRIPTION_PIVOT)
		R6DescriptionTemplate = PrepareDescriptionTemplate(Body)
	else
		Charge(R6PivotCharge)
	end
	local Model = R6DescriptionTemplate:Clone()
	return Model, Model:FindFirstChildOfClass("Humanoid")
end

-- Where CreateHumanoidModelFromDescription's R15 rig has its parts as it is made, its root at the origin: every part carries one turn, a
-- few 1e-7 off the axes, and stands unscaled whatever the description's scales (Studio 0.751, a play test's client and server, the
-- default and a scaled rig alike: tools/parity/probes/description_rig_frames.luau "made"). What PivotTo and the joints make of them
-- follows from these. Measured with the upgraded joints alone.
local DESCRIPTION_TURN = { 1.00000381, -5.96048721e-08, 2.38419005e-07, -5.96048721e-08, 1.00000381, -5.96047585e-08, 2.38419005e-07, -5.96047585e-08, 1 }
local DESCRIPTION_PLACES = {
	Head = V(-9.45333198e-08, 1.58600593, -9.45331493e-08),
	HumanoidRootPart = V(0, 0, 0),
	LeftFoot = V(-0.500001609, -2.85001087, -5.45382363e-07),
	LeftHand = V(-1.50000584, -0.850048542, -3.66566439e-07),
	LeftLowerArm = V(-1.50000548, -0.224072039, -3.44272735e-07),
	LeftLowerLeg = V(-0.500001729, -2.20091152, -9.23333232e-08),
	LeftUpperArm = V(-1.50000608, 0.368674815, -4.69010246e-07),
	LeftUpperLeg = V(-0.500001848, -1.42078757, 1.29388638e-07),
	LowerTorso = V(1.6689529e-07, -0.800030768, 4.76854893e-08),
	RightFoot = V(0.500002146, -2.85001087, 2.89084056e-07),
	RightHand = V(1.50000548, -0.850048721, 3.48690577e-07),
	RightLowerArm = V(1.50000572, -0.224072218, 3.70984253e-07),
	RightLowerLeg = V(0.500002086, -2.20091152, 4.2920874e-07),
	RightUpperArm = V(1.50000644, 0.368674636, 2.46247055e-07),
	RightUpperLeg = V(0.500002027, -1.42078781, 4.78131042e-05),
	UpperTorso = V(4.76848925e-08, 0.199983656, -1.31129212e-07),
}
local function PlaceDescriptionBody(Body)
	for Name, Place in DESCRIPTION_PLACES do
		RawSet(Body[Name], "CFrame", F(Place.X, Place.Y, Place.Z, table.unpack(DESCRIPTION_TURN)), true)
	end
end

-- (the scaled R15 body of each joint setting and set of scales, built once and cloned: default scales keyed by boolean with no
-- string formatting, custom scales capped at 8; returns the read scales and joint flag so FromDescription avoids re-reading them)
local DefaultScaledBodies = {}
local ScaledBodies, ScaledCount = {}, 0
local function DescriptionR15(Description)
	local Upgraded = Rigs.Upgraded()
	local BodyType, Proportion = Description.BodyTypeScale, Description.ProportionScale
	local Width, Height, Depth, HeadScale = Description.WidthScale, Description.HeightScale, Description.DepthScale, Description.HeadScale
	local Body
	if BodyType == DEFAULT_BODY_TYPE and Proportion == 1 and Width == 1 and Height == 1 and Depth == 1 and HeadScale == 1 then
		Body = DefaultScaledBodies[Upgraded]
		if not Body then
			local Humanoid
			Body, Humanoid = R15Body(Upgraded)
			Body:PivotTo(CFrame.identity)
			if Upgraded then PlaceDescriptionBody(Body) end
			Scale(Body, Humanoid, BodyType, Proportion, Width, Height, Depth, HeadScale)
			PrepareDescriptionTemplate(Body)
			DefaultScaledBodies[Upgraded] = Body
		end
	else
		local Key = `{Upgraded} {BodyType} {Proportion} {Width} {Height} {Depth} {HeadScale}`
		Body = ScaledBodies[Key]
		if not Body then
			if ScaledCount >= 8 then
				ScaledBodies, ScaledCount = {}, 0
			end
			local Humanoid
			Body, Humanoid = R15Body(Upgraded)
			Body:PivotTo(CFrame.identity)
			if Upgraded then PlaceDescriptionBody(Body) end
			Scale(Body, Humanoid, BodyType, Proportion, Width, Height, Depth, HeadScale)
			PrepareDescriptionTemplate(Body)
			ScaledBodies[Key], ScaledCount = Body, ScaledCount + 1
		end
	end
	local Model = Body:Clone()
	return Model, Model:FindFirstChildOfClass("Humanoid"), Upgraded, BodyType, Proportion, Width, Height, Depth, HeadScale
end

local function ApplyColorParts(Model, Color, Parts)
	local DefaultColor = Color == DEFAULT_PART_COLOR
	for _, Name in Parts do
		local Part = Model:FindFirstChild(Name)
		if Part then
			if DefaultColor then
				RawSet(Part, "Color", Color, true)
			else
				Part.Color = Color
			end
		end
	end
end

local function AddScale(Humanoid, Name, Number)
	local Value = Create("NumberValue")
	Value.Name = Name
	Value.Value = Number
	R.SetParent(Value, Humanoid)
end

function Rigs.FromDescription(Description, R6)
	local Named = R.DescriptionAssets(Description)
	if Named then
		Missing("Players", `CreateHumanoidModelFromDescription (the description's assets: {Named})`)
	end
	Mute(true)
	local Model, Humanoid, Upgraded, BodyType, Proportion, Width, Height, Depth, HeadScale
	if R6 then
		Model, Humanoid = DescriptionR6()
	else
		Model, Humanoid, Upgraded, BodyType, Proportion, Width, Height, Depth, HeadScale = DescriptionR15(Description)
	end
	-- The returned Humanoid replaces its Animator. Neither a script's clone nor the template owns that behavior.
	R.DescriptionHumanoid(Humanoid)
	R.SetParent(Rigs.Animate(R6), Model)
	if not R6 then
		AddScale(Humanoid, "BodyTypeScale", BodyType)
		AddScale(Humanoid, "BodyProportionScale", Proportion)
		AddScale(Humanoid, "BodyWidthScale", Width)
		AddScale(Humanoid, "BodyHeightScale", Height)
		AddScale(Humanoid, "BodyDepthScale", Depth)
		AddScale(Humanoid, "HeadScale", HeadScale)
		-- (a Motor6D rig's Status after them: description_rigs_motors.luau)
		local Status = Humanoid:FindFirstChildOfClass("Status")
		if Status and not Upgraded then
			R.SetParent(Status, nil)
			R.SetParent(Status, Humanoid)
		end
	end
	local Copy = Description:Clone()
	Copy.Name = "HumanoidDescription"
	R.SetParent(Copy, Humanoid)
	local HeadColor = Description.HeadColor
	local TorsoColor = Description.TorsoColor
	local LeftArmColor = Description.LeftArmColor
	local RightArmColor = Description.RightArmColor
	local LeftLegColor = Description.LeftLegColor
	local RightLegColor = Description.RightLegColor
	local Colours = Create("BodyColors")
	Colours.Name = "Body Colors"
	Colours.HeadColor3 = HeadColor
	Colours.TorsoColor3 = TorsoColor
	Colours.LeftArmColor3 = LeftArmColor
	Colours.RightArmColor3 = RightArmColor
	Colours.LeftLegColor3 = LeftLegColor
	Colours.RightLegColor3 = RightLegColor
	R.SetParent(Colours, Model)
	local ColoredParts = 0
	if HeadColor ~= BLACK or TorsoColor ~= BLACK or LeftArmColor ~= BLACK or RightArmColor ~= BLACK or LeftLegColor ~= BLACK or RightLegColor ~= BLACK then
		local PartMap = if R6 then R6_COLOR_PARTS else R15_COLOR_PARTS
		if HeadColor ~= BLACK then ApplyColorParts(Model, HeadColor, PartMap.Head); ColoredParts += #PartMap.Head end
		if TorsoColor ~= BLACK then ApplyColorParts(Model, TorsoColor, PartMap.Torso); ColoredParts += #PartMap.Torso end
		if LeftArmColor ~= BLACK then ApplyColorParts(Model, LeftArmColor, PartMap.LeftArm); ColoredParts += #PartMap.LeftArm end
		if RightArmColor ~= BLACK then ApplyColorParts(Model, RightArmColor, PartMap.RightArm); ColoredParts += #PartMap.RightArm end
		if LeftLegColor ~= BLACK then ApplyColorParts(Model, LeftLegColor, PartMap.LeftLeg); ColoredParts += #PartMap.LeftLeg end
		if RightLegColor ~= BLACK then ApplyColorParts(Model, RightLegColor, PartMap.RightLeg); ColoredParts += #PartMap.RightLeg end
	end
	local SkippedParts = (if R6 then 6 else 15) - ColoredParts
	if SkippedParts > 0 then
		Charge(SkippedParts * R.ModelLevel)
	end
	Mute(false)
	return Model
end

-- A loaded character's avatar on an R15 body (server.luau Load: the web's, a client profile's, a description's, the client's stand-in
-- when the web cannot be reached): the body takes the description's scales and each part its colour, as CreateHumanoidModelFromDescription's
-- does (Scale above), then the values, the description's copy and Body Colors (Rigs.Dress). Measured, a 0.747 server with the web
-- unreachable (tools/parity/probes/loopback/character_appearance_offline.luau, two takes alike): the stand-in's parts at the blank
-- description's scales (BodyTypeScale 0.3: the Head 1.1589776, 1.1820126, 1.1606383, HipHeight 2.1924231) in the classic colours,
-- for a join, LoadCharacter and LoadCharacterAsync alike. The Body Colors writes its six colours to the parts as it comes in, black too.
local DressValues = Rigs.Dress
function Rigs.Dress(Model, Humanoid, Description, R6)
	if not R6 and Humanoid then
		Scale(Model, Humanoid, Description.BodyTypeScale, Description.ProportionScale, Description.WidthScale, Description.HeightScale,
			Description.DepthScale, Description.HeadScale)
	end
	DressValues(Model, Humanoid, Description, R6)
	if not R6 then
		for _, Limb in { "Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg" } do
			local Color = Description[Limb .. "Color"]
			if Color ~= BLACK then
				ApplyColorParts(Model, Color, R15_COLOR_PARTS[Limb])
			end
		end
	end
end

-- A live R15 body sized by its six scales from its saved originals (Humanoid:ApplyDescription, below): each body part's Size is
-- (OriginalSize * factor) * (WidthScale, HeightScale, DepthScale) (the Head's HeadScale on every axis) and each attachment in it at
-- (OriginalPosition * factor) * the same, HumanoidRootPart's factor 1, as Scale above makes a description's body; the originals are
-- saved first where they are missing (the part's Size, the attachment's position), the joints follow their attachments and HipHeight
-- the lesser of the legs' heights. Unlike Scale it starts from the originals every time, so a body scaled before comes back to its default size.
-- HumanoidRootPart's attachments move as its Size does, from where they are (their position over Size / OriginalSize, times the
-- scales): its root attachment's OriginalPosition is no unscaled position (measured (0, -0.35, 0) against (0, -1, 0)), and the
-- probe's root attachment reads (0, -1, 0) times BodyHeightScale after each apply.
-- (RescalePart: one part of it, a body part's Kind or the root's nil)
local function RescalePart(Part, Kind, BodyType, Proportion, Width, Height, Depth, HeadScale)
	local Factor, Axes = Vector3.one, V(Width, Height, Depth)
	if Kind then
		Factor = BodyFactor(Kind, math.clamp(BodyType, 0, 1), math.clamp(Proportion, 0, 1))
		if Kind == "Head" then
			Axes = V(HeadScale, HeadScale, HeadScale)
		end
	end
	for _, X in Part:GetDescendants() do
		if X:IsA("Attachment") then
			KeepVector(X, "OriginalPosition", PositionOf(X))
		end
	end
	local Before = Part.Size
	local Original = KeepVector(Part, "OriginalSize", Before)
	local Size = (Original * Factor) * Axes
	local Was = Before / Original
	if Size ~= Before then
		Part.Size = Size
	end
	for _, X in Part:GetChildren() do
		if X:IsA("Attachment") then
			local To = if Kind then (KeepVector(X, "OriginalPosition", PositionOf(X)) * Factor) * Axes else (PositionOf(X) / Was) * Axes
			if RawGet(X, "CFrame").Position ~= To then
				MoveTo(X, To, true)
			end
		end
	end
	SetTorque(Kind, Part)
end
local function Rescale(Model, Humanoid, BodyType, Proportion, Width, Height, Depth, HeadScale)
	local Root = Model:FindFirstChild("HumanoidRootPart")
	for _, Part in Model:GetChildren() do
		local Kind = KindOf(Part.Name)
		if Part:IsA("BasePart") and (Kind ~= nil or Part == Root) then
			RescalePart(Part, Kind, BodyType, Proportion, Width, Height, Depth, HeadScale)
		end
	end
	UpdateMotorOffsets(Model, true)
	local Hip = Root and SizedHipHeight(Model, Root)
	if Hip then
		Humanoid.HipHeight = Hip
	end
end

-- Humanoid:ReplaceBodyPartR15's new part takes the size the body's scale values give it at once, from its OriginalSize or, without one,
-- the Size it came with, which is saved then (Studio 0.751, client and server: studio_scale_to_kept "replace"). A body without the
-- values, or whose AutomaticScalingEnabled is off, leaves it as it is.
function Rigs.SizeReplaced(Humanoid, Part, Old)
	local Setting = Humanoid:FindFirstChild("BodyHeightScale")
	if not Setting or not Setting:IsA("NumberValue") or not Humanoid.AutomaticScalingEnabled then return end
	SizeLimb(LiveLimb(Part, LiveScales(Humanoid)))
	-- Once its joints lead to the replacement, even the legs out again. The small pivots left alone by SizeLimb
	-- make the difference between the unchanged HipHeight at scale 1 and the rise at 2 (studio_scale_to_kept).
	return Part.Size.Y ~= Old.Size.Y and SupportsBody(Part)
end

-- ApplyDescriptionReset(Async)'s body: each R15 part but the HumanoidRootPart is destroyed and a default one put in its place, one
-- after the other in this order, then each of these values of its Animate (Studio 0.751, a play test's client and server alike:
-- humanoid_descriptions.luau "r15 reset", what DescendantAdded and DescendantRemoving hear). The scales come after it.
local RESET_PARTS = {
	"Head", "LowerTorso", "UpperTorso", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand",
	"LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot",
}
local RESET_ANIMATIONS = { "climb", "fall", "idle", "jump", "run", "swim", "swimidle", "walk", "mood" }
local function ResetBody(Model)
	local Root = Model:FindFirstChild("HumanoidRootPart")
	if not Root then
		return
	end
	Mute(true)
	local Fresh, Animations = R15Body(Rigs.Upgraded()), Rigs.Animate(false)
	Mute(false)
	-- What stands for what now: an old part and its attachments, and the new one's
	local Now = {}
	local function Stands(Old, New)
		Now[Old] = New
		for _, X in Old:GetChildren() do
			local Other = X:IsA("Attachment") and New:FindFirstChild(X.Name)
			if Other then
				Stands(X, Other)
			end
		end
	end
	Stands(Fresh.HumanoidRootPart, Root)
	for _, Name in RESET_PARTS do
		local Old, New = Model:FindFirstChild(Name), Fresh:FindFirstChild(Name)
		if Old and Old:IsA("BasePart") then
			Stands(Old, New)
			New.CFrame = Old.CFrame
			Old:Destroy()
		end
		New.Parent = Model
	end
	-- (the joints between a new part and the root, and what else held an old part, an accessory's joint say)
	for _, X in Model:GetDescendants() do
		local Ends = if X:IsA("Constraint") then { "Attachment0", "Attachment1" }
			elseif X:IsA("JointInstance") or X:IsA("WeldConstraint") or X:IsA("NoCollisionConstraint") then { "Part0", "Part1" }
			else {}
		for _, End in Ends do
			local At = X[End]
			if At and Now[At] then
				X[End] = Now[At]
			end
		end
	end
	local Animate = Model:FindFirstChild("Animate")
	if Animate then
		for _, Name in RESET_ANIMATIONS do
			local Old = Animate:FindFirstChild(Name)
			if Old then
				Old:Destroy()
			end
			Animations:FindFirstChild(Name).Parent = Animate
		end
	end
end

-- Humanoid:ApplyDescription, ApplyDescriptionAsync, ApplyDescriptionReset and ApplyDescriptionResetAsync with what a description
-- holds that needs no asset. Measured in a 0.747 server and a playing client, alike, two takes of each
-- (tools/parity/probes/humanoid_descriptions.luau): the call does not yield; a Humanoid out of the DataModel raises
-- "Humanoid::ApplyDescription() DataModel was not available". An R15 Humanoid's six scale values (BodyTypeScale, BodyProportionScale,
-- BodyWidthScale, BodyHeightScale, BodyDepthScale, HeadScale) take the description's scales, the same NumberValues when they are
-- there and new ones when not, and its automatic scaling sizes the body from them (none when AutomaticScalingEnabled is off; an R6
-- Humanoid has no scale values). The model's BodyColors (a new "Body Colors" when it has none) and each body part take the
-- description's six colours, black too. The Humanoid's HumanoidDescription is replaced by a copy of the description named
-- HumanoidDescription, including the body part descriptions its properties created (derived.rs). ApplyDescriptionReset builds an R15 body's default
-- parts again first (ResetBody). What needs an asset (body parts, accessories, clothes, animations, the face) is reported, not
-- loaded; so is the R6 body ApplyDescriptionReset builds again, which was not measured.
function Rigs.ApplyDescription(Humanoid, Description, Method)
	if not Humanoid:IsDescendantOf(game) then
		error("Humanoid::ApplyDescription() DataModel was not available", 0)
	end
	local Named = R.DescriptionAssets(Description)
	if Named then
		Missing("Humanoid", `{Method} (the description's assets: {Named})`)
	end
	local Model = Humanoid.Parent
	if Method == "ApplyDescriptionReset" or Method == "ApplyDescriptionResetAsync" then
		if Model and Humanoid.RigType == Enum.HumanoidRigType.R15 then
			ResetBody(Model)
		else
			Missing("Humanoid", `{Method} (the default body parts and Animate built again)`)
		end
	end
	if Humanoid.RigType == Enum.HumanoidRigType.R15 then
		local Values = {}
		for Index, Scale in SCALES do
			local Value = Humanoid:FindFirstChild(Scale[1])
			if not Value or not Value:IsA("NumberValue") then
				Value = Create("NumberValue")
				Value.Name = Scale[1]
				Value.Parent = Humanoid
			end
			Value.Value = Description[Scale[2]]
			Values[Index] = Value.Value
		end
		if Model and Humanoid.AutomaticScalingEnabled then
			Rescale(Model, Humanoid, Values[1], Values[2], Values[3], Values[4], Values[5], Values[6])
		end
	end
	if Model then
		local Colours = Model:FindFirstChildOfClass("BodyColors")
		if not Colours then
			Colours = Create("BodyColors")
			Colours.Name = "Body Colors"
			Colours.Parent = Model
		end
		Colours.HeadColor3 = Description.HeadColor
		Colours.TorsoColor3 = Description.TorsoColor
		Colours.LeftArmColor3 = Description.LeftArmColor
		Colours.RightArmColor3 = Description.RightArmColor
		Colours.LeftLegColor3 = Description.LeftLegColor
		Colours.RightLegColor3 = Description.RightLegColor
		for _, Part in Model:GetChildren() do
			local Field = COLOURS[Part.Name]
			if Field and Part:IsA("BasePart") then
				Part.Color = Description[Field]
			end
		end
	end
	local Old = Humanoid:FindFirstChildOfClass("HumanoidDescription")
	if Old then
		Old:Destroy()
	end
	local Copy = Description:Clone()
	Copy.Name = "HumanoidDescription"
	-- A saved description can still carry colours directly. Write those through the same views as a script so Apply
	-- keeps its part descriptions too, without replacing a child the file already supplied.
	for _, Limb in { "Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg" } do
		local Field = Limb .. "Color"
		local Saved = RawGet(Copy, Field, true)
		if Saved and Saved ~= BLACK and Saved == Copy[Field] then Copy[Field] = Saved end
	end
	Copy.Parent = Humanoid
	-- "Fires when the Humanoid finishes applying a HumanoidDescription to the character, at the end of
	-- Humanoid:ApplyDescriptionAsync() or Humanoid:ApplyDescriptionResetAsync()" (Roblox's reference)
	if Method == "ApplyDescriptionAsync" or Method == "ApplyDescriptionResetAsync" then
		R.FireEvent(Humanoid, "ApplyDescriptionFinished", Description)
	end
end

-- Humanoid:GetAppliedDescription (measured as above): a new copy of the Humanoid's HumanoidDescription each call, out of the
-- DataModel and named HumanoidDescription. A Humanoid in the DataModel that has none gets a blank one first, which the next
-- ApplyDescription takes away (Studio 0.751, client and server: "r15 stripped" and "plain"); one out of it answers a blank one.
function Rigs.AppliedDescription(Humanoid)
	local Kept = Humanoid:FindFirstChildOfClass("HumanoidDescription")
	if not Kept and Humanoid:IsDescendantOf(game) then
		Kept = Create("HumanoidDescription")
		R.SetParent(Kept, Humanoid)
	end
	local Copy = if Kept then Kept:Clone() else nil
	if not Copy then
		return Create("HumanoidDescription")
	end
	Copy.Name = "HumanoidDescription"
	return Copy
end

return Rigs
