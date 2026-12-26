-- What a clone does not copy of its original, reading as a new instance does: a joint's and a bone's pose, every
-- LocalTransparencyModifier and others no place file holds; beside some it does copy, a FaceControls' channel among them, which no file
-- holds either. A property is written on an instance, which is then cloned; Instance.fromExisting and the copies of a registered
-- animation clip beside it.
-- members: Instance:Clone, Instance.fromExisting, Bone.Transform, Motor.CurrentAngle
local Pose = CFrame.new(1, 2, 3) * CFrame.Angles(0, 0, math.pi)
local Red = Color3.new(1, 0, 0)
for _, Case in {
	-- not copied
	{ "Part", "LocalTransparencyModifier", 0.5 }, { "MeshPart", "LocalTransparencyModifier", 0.5 }, { "Decal", "LocalTransparencyModifier", 0.5 },
	{ "Texture", "LocalTransparencyModifier", 0.5 }, { "Beam", "LocalTransparencyModifier", 0.5 }, { "Trail", "LocalTransparencyModifier", 0.5 },
	{ "ParticleEmitter", "LocalTransparencyModifier", 0.5 }, { "Explosion", "LocalTransparencyModifier", 0.5 }, { "Fire", "LocalTransparencyModifier", 0.5 },
	{ "Smoke", "LocalTransparencyModifier", 0.5 }, { "Sparkles", "LocalTransparencyModifier", 0.5 }, { "Motor", "CurrentAngle", 0.5 },
	{ "Motor6D", "CurrentAngle", 0.5 }, { "Motor6D", "Transform", Pose }, { "Bone", "Transform", Pose }, { "Part", "Elasticity", 0.25 },
	{ "Part", "Friction", 0.75 }, { "Decal", "Shiny", 21 }, { "Decal", "Specular", 1 }, { "AirController", "LinearImpulse", Vector3.one },
	{ "AnimationPlayer", "TimePosition", 1 }, { "BillboardGui", "DistanceStep", 1 }, { "Dialog", "InUse", true }, { "LocalizationTable", "Root", workspace },
	{ "PhysicsActivitySensor", "Position", Vector3.one }, { "PhysicsActivitySensor", "Size", Vector3.one }, { "Team", "AutoColorCharacters", false },
	{ "Team", "Score", 1 }, { "TextBox", "CursorPosition", 2 }, { "TextBox", "SelectionStart", 1 }, { "TextChatMessageProperties", "PrefixText", "a" },
	{ "TextChatMessageProperties", "Text", "a" }, { "TextChatMessageProperties", "Translation", "a" }, { "BubbleChatMessageProperties", "Text", "a" },
	{ "BubbleChatMessageProperties", "BackgroundColor3", Red }, { "BubbleChatMessageProperties", "BackgroundTransparency", 0.5 },
	{ "BubbleChatMessageProperties", "FontFace", Font.fromEnum(Enum.Font.Arcade) }, { "BubbleChatMessageProperties", "TailVisible", false },
	{ "BubbleChatMessageProperties", "TextColor3", Red }, { "BubbleChatMessageProperties", "TextSize", 17 }, { "Humanoid", "CameraOffset", Vector3.one },
	{ "Humanoid", "PlatformStand", true }, { "Humanoid", "Sit", true }, { "Humanoid", "Jump", true }, { "Humanoid", "TargetPoint", Vector3.one },
	{ "Humanoid", "WalkToPoint", Vector3.one },
	-- copied
	{ "AnimationConstraint", "Transform", Pose }, { "Motor6D", "DesiredAngle", 0.5 }, { "Motor6D", "MaxVelocity", 0.5 }, { "Motor6D", "C0", Pose },
	{ "Bone", "CFrame", Pose }, { "Part", "Transparency", 0.5 }, { "Sound", "TimePosition", 1 }, { "Decal", "Transparency", 0.5 }, { "Humanoid", "WalkSpeed", 5 },
	{ "FaceControls", "JawDrop", 0.5 },
} :: { any } do
	local Original = Instance.new(Case[1]) :: any
	local New = Original[Case[2]]
	Original[Case[2]] = Case[3]
	local Got, Other = Original:Clone()[Case[2]], (Instance :: any).fromExisting(Original)[Case[2]]
	print(Case[1], Case[2], if Got == Original[Case[2]] then "copied" elseif Got == New then "not copied" else "neither", (string.gsub(tostring(Got), "%s+", " ")), if Other == Got then "fromExisting alike" else tostring(Other))
end
-- below what is cloned too, and what poses a part with it: the clone's joint puts it back at once
local Rig = Instance.new("Model")
local Base, Arm = Instance.new("Part"), Instance.new("Part")
Base.Anchored, Base.CFrame, Arm.CFrame = true, CFrame.new(0, 3000, 0), CFrame.new(0, 3000, 0)
local Joint = Instance.new("Motor6D")
Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = Base, Arm, CFrame.new(0, 2, 0), Base
Base.Parent, Arm.Parent, Rig.Parent = Rig, Rig, workspace
Base.Name, Arm.Name = "Base", "Arm"
Joint.Transform, Arm.LocalTransparencyModifier = CFrame.new(1, 0, 0), 0.5
task.wait(0.2)
print("the original", P.f32s(Arm.Position.X, Arm.Position.Y, Arm.Position.Z), P.f32s(Joint.Transform.X), P.f32s(Arm.LocalTransparencyModifier))
local Copy = Rig:Clone() :: any
print("its clone", P.f32s(Copy.Arm.Position.X, Copy.Arm.Position.Y, Copy.Arm.Position.Z), P.f32s(Copy.Base.Motor6D.Transform.X), P.f32s(Copy.Arm.LocalTransparencyModifier))
Copy.Parent = workspace
print("in the Workspace", P.f32s(Copy.Arm.Position.X, Copy.Arm.Position.Y, Copy.Arm.Position.Z))
task.wait(0.2)
print("later", P.f32s(Copy.Arm.Position.X, Copy.Arm.Position.Y, Copy.Arm.Position.Z), P.f32s(Copy.Base.Motor6D.Transform.X))
Rig:Destroy()
Copy:Destroy()
-- the copies of a registered clip, which hold what the clip held when it was registered, whether or not it has changed since
local Clips, Sequences = game:GetService("AnimationClipProvider"), game:GetService("KeyframeSequenceProvider")
for _, Changed in { false, true } do
	for _, Case in { { "KeyframeSequence", "GetAnimationClipAsync" }, { "KeyframeSequence", "GetKeyframeSequenceAsync" }, { "CurveAnimation", "GetAnimationClipAsync" } } do
		local Clip = Instance.new(Case[1]) :: any
		Clip.Name = `Probe {Case[2]} {Changed}`
		local Held, Motor = Instance.new("Part"), Instance.new("Motor6D")
		Held.Name, Held.Transparency, Held.LocalTransparencyModifier, Held.Parent = "Held", 0.25, 0.5, Clip
		Motor.MaxVelocity, Motor.Transform, Motor.Parent = 0.5, Pose, Held
		local Mine = Case[2] == "GetKeyframeSequenceAsync"
		local Id = if Mine then Sequences:RegisterKeyframeSequence(Clip) else Clips:RegisterAnimationClip(Clip)
		if Changed then
			Clip.Name = "Renamed"
		end
		local Given = (if Mine then (Sequences :: any):GetKeyframeSequenceAsync(Id) else Clips:GetAnimationClipAsync(Id)) :: any
		local Its = Given.Held
		print(Case[1], Case[2], if Changed then "changed since" else "as registered", Given.Name, Its.Transparency, Its.LocalTransparencyModifier, Its.Motor6D.MaxVelocity, Its.Motor6D.Transform == CFrame.identity)
	end
end
