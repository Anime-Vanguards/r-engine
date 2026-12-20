-- Which joints a Pose drives when names repeat or the poses' tree isn't the rig's. Roblox's reference: "the Pose's CFrame is applied to the
-- motor connecting the part associated with the pose to the part associated with the pose's parent" (Pose) and "animations require distinct
-- part names to play correctly" (Keyframe), so what happens without distinct names is the recording's to decide. Every joint starts with
-- a Transform of X -1, which one no pose drives keeps; each line is the joints' Transform.X while the clip plays, stopped. Cases:
--   siblings: two parts named Arm on one part, one Arm pose; with the parts, then the joints, made in the other order
--   branches: a Hand on the Torso and one on the Head; poses for one, for both, for a bare Hand, for one under a part the rig lacks, and for
--     a tree that starts at the Torso; chain: an Arm on an Arm
--   twice: two Arm poses in one Keyframe, on one Arm and on two; doubled: two joints between the same two parts
--   turned: a joint whose Part0 and Part1 are the other way round; below: a joint kept under its Part1
-- members: Pose.CFrame
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end
-- poses as {Name, X or nil (a pose of Weight 0), children}
local function Tree(Specs, Parent)
	for _, Spec in Specs do
		local Pose = Instance.new("Pose")
		Pose.Name = Spec[1]
		if Spec[2] then
			Pose.CFrame = CFrame.new(Spec[2], 0, 0)
		else
			Pose.Weight = 0
		end
		Tree(Spec[3] or {}, Pose)
		Pose.Parent = Parent
	end
end
-- parts as {key, name, key of the part it hangs on, options}, in the order they are made; the joints in JointOrder or the same
local Made = 0
local function Case(Label, Parts, Poses, JointOrder)
	local Ok, Message = pcall(function()
		local Model, Controller, Animator = Instance.new("Model"), Instance.new("AnimationController"), Instance.new("Animator")
		Controller.Parent = Model
		Animator.Parent = Controller
		pcall(function()
			Animator.PreferLodEnabled = false
		end)
		Made += 1
		local Root = Instance.new("Part")
		Root.Name = "Base"
		Root.Anchored = true
		Root.CFrame = CFrame.new(Made * 8, 40, 0)
		Root.Parent = Model
		local ByKey, Joints, Specs = { Base = Root }, {}, {}
		for _, Spec in Parts do
			Specs[Spec[1]] = Spec
			if not (Spec[4] and Spec[4].same) then
				local Part = Instance.new("Part")
				Part.Name = Spec[2]
				Part.CanCollide = false
				Part.CFrame = Root.CFrame
				Part.Parent = Model
				ByKey[Spec[1]] = Part
			else
				ByKey[Spec[1]] = ByKey[Spec[4].same]
			end
		end
		for _, Key in JointOrder or Parts do
			local Spec = if JointOrder then Specs[Key] else Key
			local Options = Spec[4] or {}
			local Joint = Instance.new("Motor6D")
			local Upper, Lower = ByKey[Spec[3]], ByKey[Spec[1]]
			Joint.Name = "Joint" .. Spec[1]
			Joint.Part0 = if Options.turned then Lower else Upper
			Joint.Part1 = if Options.turned then Upper else Lower
			Joint.Transform = CFrame.new(-1, 0, 0)
			Joint.Parent = if Options.below then Lower else Upper
			Joints[Spec[1]] = Joint
		end
		Model.Parent = workspace
		Settle()
		local Clip = Instance.new("KeyframeSequence")
		Clip.Loop = false
		for _, Time in { 0, 1 } do
			local Keyframe = Instance.new("Keyframe")
			Keyframe.Time = Time
			Tree(Poses, Keyframe)
			Keyframe.Parent = Clip
		end
		local Animation = Instance.new("Animation")
		Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Clip)
		local Track = Animator:LoadAnimation(Animation)
		local Start = os.clock()
		while Track.Length == 0 and os.clock() - Start < 10 do
			task.wait()
		end
		Track:Play(0, 1, 0)
		Settle()
		Track.TimePosition = 0.5
		Settle()
		Settle()
		local Out = {}
		for _, Spec in Parts do
			table.insert(Out, Spec[1] .. "=" .. string.format("%.3g", Joints[Spec[1]].Transform.X))
		end
		print(Label .. " " .. table.concat(Out, " "))
		Track:Stop(0)
		Model:Destroy()
	end)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
local Arm = { { "Base", nil, { { "Arm", 3 } } } }
Case("one", { { "A", "Arm", "Base" } }, Arm)
Case("siblings", { { "A", "Arm", "Base" }, { "B", "Arm", "Base" } }, Arm)
Case("siblings-joints-turned", { { "A", "Arm", "Base" }, { "B", "Arm", "Base" } }, Arm, { "B", "A" })
Case("siblings-three", { { "A", "Arm", "Base" }, { "B", "Arm", "Base" }, { "C", "Arm", "Base" } }, Arm)
Case("siblings-first-below", { { "A", "Arm", "Base", { below = true } }, { "B", "Arm", "Base" } }, Arm)
Case("siblings-second-below", { { "A", "Arm", "Base" }, { "B", "Arm", "Base", { below = true } } }, Arm)
local Branches = { { "Torso", "Torso", "Base" }, { "Head", "Head", "Base" }, { "T", "Hand", "Torso" }, { "H", "Hand", "Head" } }
Case("branches-torso", Branches, { { "Base", nil, { { "Torso", nil, { { "Hand", 3 } } } } } })
Case("branches-head", Branches, { { "Base", nil, { { "Head", nil, { { "Hand", 3 } } } } } })
Case("branches-both", Branches, {
	{ "Base", nil, { { "Torso", nil, { { "Hand", 3 } } }, { "Head", nil, { { "Hand", 5 } } } } },
})
Case("branches-driven", Branches, { { "Base", nil, { { "Torso", 2, { { "Hand", 3 } } } } } })
Case("bare-hand", Branches, { { "Hand", 3 } })
Case("bare-torso", Branches, { { "Torso", 3 } })
Case("hand-under-base", Branches, { { "Base", nil, { { "Hand", 3 } } } })
Case("missing-parent", Branches, { { "Base", nil, { { "Leg", nil, { { "Hand", 3 } } } } } })
Case("missing-root", Branches, { { "Spine", nil, { { "Torso", 2, { { "Hand", 3 } } } } } })
Case("from-torso", Branches, { { "Torso", nil, { { "Hand", 3 } } } })
local Chain = { { "A", "Arm", "Base" }, { "B", "Arm", "A" } }
Case("chain-one", Chain, Arm)
Case("chain-two", Chain, { { "Base", nil, { { "Arm", 3, { { "Arm", 5 } } } } } })
Case("chain-bare", Chain, { { "Arm", 3, { { "Arm", 5 } } } })
local Twice = { { "Base", nil, { { "Arm", 3 }, { "Arm", 5 } } } }
Case("twice-one", { { "A", "Arm", "Base" } }, Twice)
Case("twice-two", { { "A", "Arm", "Base" }, { "B", "Arm", "Base" } }, Twice)
Case("twice-trees", Branches, {
	{ "Base", nil, { { "Torso", 2, { { "Hand", 3 } } }, { "Torso", 4, { { "Hand", 5 } } } } },
})
Case("doubled", { { "A", "Arm", "Base" }, { "B", "Arm", "Base", { same = "A" } } }, Arm)
Case("turned", { { "A", "Arm", "Base", { turned = true } } }, Arm)
Case("below", { { "A", "Arm", "Base", { below = true } } }, Arm)
