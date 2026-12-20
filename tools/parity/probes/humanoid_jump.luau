-- Humanoid.Jump: what a write does on a loose Humanoid, one without a root, an anchored rig and a free one standing on a floor of its
-- own: when the step takes it, from which states, what holds it, and the move into the Workspace. Each line says which step after the
-- case's first write it belongs to (step 0: before any) and where in it. How long a jump stays Jumping is physics and frame time, so a
-- case goes on until it is over, and from the step that leaves Jumping for Freefall on a line says "after the jump" in place of a
-- number. Each case ends before a jump would land (the fall and the landing are physics). Steps are counted by RunService's events: a
-- task.wait() covers one step or none. Running says only whether the body moves (its speed is physics), FloorMaterial is left out
P.sync()
local Run = game:GetService("RunService")
local S = Enum.HumanoidStateType
local Log, Frame, Phase = {}, 0, "?"
local Start = 0
local Poll, Last
local function PollNow()
	if Poll then
		local Text = Poll:GetState().Name .. " jump " .. tostring(Poll.Jump)
		if Text ~= Last then
			Last = Text
			table.insert(Log, { Frame - Start, Phase, "~" .. Text })
		end
	end
end
Run.PreAnimation:Connect(function() Frame += 1 Phase = "PreAnim" PollNow() end)
Run.Stepped:Connect(function() Phase = "Stepped" PollNow() end)
Run.PreSimulation:Connect(function() Phase = "PreSim" PollNow() end)
Run.Heartbeat:Connect(function() Phase = "Heart" PollNow() end)
local function Note(...)
	local Parts = table.pack(...)
	for I = 1, Parts.n do Parts[I] = tostring(Parts[I]) end
	table.insert(Log, { Frame - Start, Phase, table.concat(Parts, " ", 1, Parts.n) })
end
-- Waits whole steps, to PostSimulation, which no handler here listens to: what the script does then, and what it fires, says "script"
local function Step(Count)
	for _ = 1, Count or 1 do Run.PostSimulation:Wait() end
	Phase = "script"
end
local function Show(V)
	return if typeof(V) == "EnumItem" then V.Name elseif typeof(V) == "Instance" then V.Name elseif type(V) == "number" then string.format("%.2f", V) else tostring(V)
end
local function Watch(H)
	for _, Name in { "Died", "StateChanged", "Running", "Jumping", "FreeFalling", "FallingDown", "GettingUp", "Seated", "PlatformStanding" } do
		(H :: any)[Name]:Connect(function(...)
			local Args = table.pack(...)
			for I = 1, Args.n do Args[I] = if Name == "Running" then (if Args[I] < 0.1 then "still" else "moving") else Show(Args[I]) end
			Note(Name, "(" .. table.concat(Args, ",", 1, Args.n) .. ")")
		end)
	end
	H.Changed:Connect(function(Name)
		if Name ~= "Parent" and Name ~= "FloorMaterial" then Note("Changed", Name, Show((H :: any)[Name])) end
	end)
end
local function Read(H, Tag) Note(Tag, "jump", H.Jump, H:GetState().Name, "sit", H.Sit) end
local function Case(Name, Build, Do, Frames, NoWarm)
	table.clear(Log)
	local H = Build()
	if not NoWarm then Step(12) end
	Watch(H)
	Start, Last, Poll, Phase = Frame, nil, H, "script"
	Note("do", H:GetState().Name)
	local Ok, Err = pcall(Do, H)
	Note("after", "jump", H.Jump, "state", H:GetState().Name, if Ok then "" else P.err(Err))
	Step(Frames or 4)
	for _ = 1, 60 do
		if H:GetState() ~= S.Jumping then break end
		Step()
	end
	print("case", Name)
	local Over = math.huge
	for _, Line in Log do
		if Line[3] == "StateChanged (Jumping,Freefall)" then Over = Line[1] break end
	end
	for _, Line in Log do
		print(`  {if Line[1] >= Over then "after the jump" else "step " .. Line[1]}/{Line[2]}: {Line[3]}`)
	end
	print("  end", H:GetState().Name, "jump", H.Jump, "sit", H.Sit)
	Poll = nil
	local Top = H.Parent
	if Top and Top ~= workspace then Top:Destroy() else H:Destroy() end
	Step()
end
local function Loose() return Instance.new("Humanoid") end
local function InWs() local H = Instance.new("Humanoid") H.Parent = workspace return H end
local Spot = 0
-- an R6 rig, anchored or standing on a floor of its own
local function R6(Options)
	return function()
		Spot += 40
		local Base = CFrame.new(300 + Spot, 50, 900)
		local M = Instance.new("Model")
		M.Name = "Rig"
		local function Part(Name, Size, CF, Collide)
			local X = Instance.new("Part") X.Name = Name X.Size = Size X.CFrame = Base * CF X.CanCollide = Collide X.Parent = M
			return X
		end
		local R = Part("HumanoidRootPart", Vector3.new(2, 2, 1), CFrame.new(0, 3, 0), false)
		R.Anchored = Options.Anchored == true
		local T = Part("Torso", Vector3.new(2, 2, 1), CFrame.new(0, 3, 0), true)
		local Hd = Part("Head", Vector3.new(2, 1, 1), CFrame.new(0, 4.5, 0), true)
		local LA = Part("Left Arm", Vector3.new(1, 2, 1), CFrame.new(-1.5, 3, 0), false)
		local RA = Part("Right Arm", Vector3.new(1, 2, 1), CFrame.new(1.5, 3, 0), false)
		local LL = Part("Left Leg", Vector3.new(1, 2, 1), CFrame.new(-0.5, 1, 0), false)
		local RL = Part("Right Leg", Vector3.new(1, 2, 1), CFrame.new(0.5, 1, 0), false)
		local function Joint(Name, A, B) local J = Instance.new("Motor6D") J.Name = Name J.Part0 = A J.Part1 = B J.C0 = A.CFrame:ToObjectSpace(B.CFrame) J.Parent = A end
		Joint("RootJoint", R, T) Joint("Neck", T, Hd) Joint("Left Shoulder", T, LA) Joint("Right Shoulder", T, RA) Joint("Left Hip", T, LL) Joint("Right Hip", T, RL)
		M.PrimaryPart = R
		local H = Instance.new("Humanoid")
		H.RigType = Enum.HumanoidRigType.R6
		if Options.Setup then Options.Setup(H, M) end
		H.Parent = M
		if not Options.Anchored then
			local F = Instance.new("Part") F.Name = "Floor" F.Size = Vector3.new(60, 2, 60) F.Anchored = true F.CFrame = Base * CFrame.new(0, -1, 0) F.Parent = workspace
			M.Destroying:Connect(function() F:Destroy() end)
		end
		M.Parent = workspace
		return H
	end
end
local Free, Anchored = R6({}), R6({ Anchored = true })
local function Jump(H) H.Jump = true Read(H, "now") end
local function From(State, Frames)
	return function(H) H:ChangeState(State) Step(Frames or 1) Read(H, "in") Jump(H) end
end

-- who jumps
Case("loose", Loose, Jump, 3)
Case("rootless", InWs, Jump, 3)
Case("anchored", Anchored, Jump, 3)
Case("free", Free, Jump, 4)
Case("false at once", Free, function(H) H.Jump = true H.Jump = false Read(H, "now") end, 3)
Case("twice", Free, function(H) H.Jump = true Step() Read(H, "next") H.Jump = true Read(H, "again") end, 3)
Case("move and jump", Free, function(H) H:Move(Vector3.xAxis) Jump(H) end, 3)
Case("root anchored later", Free, function(H) H.RootPart.Anchored = true Jump(H) end, 3)
Case("anchored then free", Free, function(H) H.RootPart.Anchored = true H.Jump = true Step(2) Read(H, "held") H.RootPart.Anchored = false Read(H, "free") end, 3)
-- what holds it
Case("jumping off", R6({ Setup = function(H) H:SetStateEnabled(S.Jumping, false) end }), Jump, 3)
Case("jumping off then on", R6({ Setup = function(H) H:SetStateEnabled(S.Jumping, false) end }), function(H) Jump(H) Step(2) H:SetStateEnabled(S.Jumping, true) Read(H, "on") end, 3)
Case("jumppower 0", R6({ Setup = function(H) H.UseJumpPower = true H.JumpPower = 0 end }), Jump, 3)
Case("jumppower 0 then 50", R6({ Setup = function(H) H.UseJumpPower = true H.JumpPower = 0 end }), function(H) Jump(H) Step(2) H.JumpPower = 50 Read(H, "power") end, 3)
Case("jumpheight 0", R6({ Setup = function(H) H.UseJumpPower = false H.JumpHeight = 0 end }), Jump, 3)
Case("jumpheight 0 with jumppower", R6({ Setup = function(H) H.UseJumpPower = true H.JumpPower = 50 H.JumpHeight = 0 end }), Jump, 3)
Case("jumppower 0 with jumpheight", R6({ Setup = function(H) H.UseJumpPower = false H.JumpPower = 0 H.JumpHeight = 7 end }), Jump, 3)
Case("evaluate off then on", Free, function(H) H.EvaluateStateMachine = false Jump(H) Step(2) H.EvaluateStateMachine = true Read(H, "on") end, 3)
Case("dead", Free, function(H) H.Health = 0 Step(2) Jump(H) end, 3)
-- from which states
Case("seated", Free, function(H) H.Sit = true Step(2) Read(H, "sat") Jump(H) end, 3)
Case("seated anchored", Anchored, function(H) H.Sit = true Step(2) Read(H, "sat") Jump(H) end, 3)
Case("seated jumping off", Free, function(H) H.Sit = true Step(2) H:SetStateEnabled(S.Jumping, false) Jump(H) end, 3)
Case("platform", Free, function(H) H.PlatformStand = true Step(2) Read(H, "stood") Jump(H) end, 3)
Case("platform jumping off", Free, function(H) H.PlatformStand = true Step(2) H:SetStateEnabled(S.Jumping, false) Jump(H) end, 3)
Case("fallingdown", Free, From(S.FallingDown), 3)
Case("physics", Free, From(S.Physics), 3)
Case("gettingup", Free, From(S.GettingUp), 3)
-- with something else at the same step
Case("and killed", Free, function(H) H.Jump = true H.Health = 0 Read(H, "now") end, 3)
Case("and asked fallingdown", Free, function(H) H.Jump = true H:ChangeState(S.FallingDown) Read(H, "now") end, 3)
Case("and asked gettingup", Free, function(H) H.Jump = true H:ChangeState(S.GettingUp) Read(H, "now") end, 3)
Case("and asked swimming", Free, function(H) H.Jump = true H:ChangeState(S.Swimming) Read(H, "now") end, 3)
Case("and asked climbing", Free, function(H) H.Jump = true H:ChangeState(S.Climbing) Read(H, "now") end, 3)
Case("and asked jumping", Free, function(H) H.Jump = true H:ChangeState(S.Jumping) Read(H, "now") end, 3)
Case("and asked running", R6({ Setup = function(H) H:SetStateEnabled(S.Jumping, false) end }), function(H) H.Jump = true H:ChangeState(S.Running) Read(H, "now") end, 3)
Case("and sit", Free, function(H) H.Jump = true H.Sit = true Read(H, "now") end, 3)
Case("and platform", Free, function(H) H.Jump = true H.PlatformStand = true Read(H, "now") end, 3)
Case("and sit jumping off", R6({ Setup = function(H) H:SetStateEnabled(S.Jumping, false) end }), function(H) H.Jump = true H.Sit = true Read(H, "now") end, 3)
Case("fallingdown then asked running", Free, function(H) H:ChangeState(S.FallingDown) Step(2) H.Jump = true H:ChangeState(S.Running) end, 3)
Case("fallingdown then sit", Free, function(H) H:ChangeState(S.FallingDown) Step(2) H.Jump = true H.Sit = true end, 3)
Case("dead then asked running", R6({ Setup = function(H) H.BreakJointsOnDeath = false end }), function(H) H.Health = 0 Step(2) H.Jump = true H:ChangeState(S.Running) end, 3)
Case("anchored sit", Anchored, function(H) H.Jump = true H.Sit = true Read(H, "now") end, 3)
Case("anchored seated stands", Anchored, function(H) H.Sit = true Step(2) H.Jump = true H.Sit = false end, 3)
Case("anchored killed", R6({ Anchored = true, Setup = function(H) H.BreakJointsOnDeath = false end }), function(H) H.Jump = true H.Health = 0 Read(H, "now") end, 3)
Case("rootless sit", InWs, function(H) H.Jump = true H.Sit = true end, 3)
Case("evaluate off asked", Free, function(H) H.EvaluateStateMachine = false H.Jump = true H:ChangeState(S.Seated) Read(H, "now") end, 3)
-- the first step after coming into the Workspace
Case("first step", Free, function(H) local M = H.Parent M.Parent = nil Step() M.Parent = workspace H.Jump = true Read(H, "now") end, 3, true)
Case("first step anchored", Anchored, function(H) local M = H.Parent M.Parent = nil Step() M.Parent = workspace H.Jump = true Read(H, "now") end, 3, true)
Case("first step sit", Free, function(H) local M = H.Parent M.Parent = nil Step() M.Parent = workspace H.Jump = true H.Sit = true H:SetStateEnabled(S.Jumping, false) end, 3, true)
Case("set before", R6({ Setup = function(H) H.Jump = true end }), function(H) Read(H, "now") end, 3, true)
Case("cloned", Anchored, function(H) H.Jump = true local C = H:Clone() Note("clone", C.Jump) C:Destroy() end, 1)
do
	local Out = {}
	local H = Instance.new("Humanoid")
	local M = Instance.new("Model")
	H.Parent = M
	H.Changed:Connect(function(Key) if Key ~= "Parent" then table.insert(Out, "Changed " .. Key .. " " .. tostring((H :: any)[Key])) end end)
	H:GetPropertyChangedSignal("Jump"):Connect(function() table.insert(Out, "signal " .. tostring(H.Jump)) end)
	local function Mark(Text) table.insert(Out, Text .. " " .. tostring(H.Jump)) end
	H.Jump = true
	M.Parent = game:GetService("ReplicatedStorage")
	Mark("storage")
	M.Parent = workspace
	Mark("workspace")
	Step()
	H.Jump = true
	H.Parent = workspace.Terrain
	Mark("within the workspace")
	M.Parent = nil
	H.Parent = M
	Mark("out")
	H.Parent = workspace
	Mark("humanoid in")
	H.Jump = true
	H.Parent = game:GetService("Lighting")
	Mark("lighting")
	Step()
	print("moves", table.concat(Out, ", "))
	H:Destroy()
	M:Destroy()
end
