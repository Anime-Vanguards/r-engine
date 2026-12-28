-- What an AnimationTrack's TimePosition and Priority writes and a FloatCurve's Name cost, in a client and a server (cost.rs
-- measured_write): os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a Sound's Volume written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- The track plays a clip of our own (KeyframeSequenceProvider:RegisterKeyframeSequence). A TimePosition write costs what a Priority write
-- does, 12 to 13 quiet writes, and one of the time it holds about 1.3. A FloatCurve's Name costs a Folder's within an eighth: 4.5 quiet
-- writes on a client, 6.9 on a server.
P.sync()
local Model = Instance.new("Model")
local Root = Instance.new("Part")
Root.Name = "HumanoidRootPart"
Root.Anchored = true
Root.CFrame = CFrame.new(0, 500, 0)
Root.Parent = Model
local Torso = Instance.new("Part")
Torso.Name = "LowerTorso"
Torso.Parent = Model
local Joint = Instance.new("Motor6D")
Joint.Name = "Root"
Joint.Part0, Joint.Part1 = Root, Torso
Joint.Parent = Torso
local Humanoid = Instance.new("Humanoid")
Humanoid.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Humanoid
Model.Parent = workspace
local Animation = Instance.new("Animation")
local Clip = Instance.new("KeyframeSequence")
for _, Time in { 0, 1, 2 } do
	local Frame = Instance.new("Keyframe")
	Frame.Time = Time
	Frame.Parent = Clip
	local RootPose = Instance.new("Pose")
	RootPose.Name = "HumanoidRootPart"
	RootPose.Weight = 0
	RootPose.Parent = Frame
	local TorsoPose = Instance.new("Pose")
	TorsoPose.Name = "LowerTorso"
	TorsoPose.CFrame = CFrame.new(0, Time % 2, 0)
	TorsoPose.Parent = RootPose
end
Animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(Clip)
local Track = Animator:LoadAnimation(Animation)
local Holder = Instance.new("Folder")
Holder.Parent = workspace
local Curve = Instance.new("FloatCurve")
Curve.Parent = Holder
local Folder = Instance.new("Folder")
Folder.Parent = Holder
local Sound = Instance.new("Sound")
Sound.Parent = Holder
local Action, Idle = Enum.AnimationPriority.Action, Enum.AnimationPriority.Idle
local Rounds = {
	empty = function(N)
		local T = os.clock()
		for _ = 1, N do
		end
		return os.clock() - T
	end,
	quiet = function(N)
		local T = os.clock()
		for _ = 1, N do
			Sound.Volume = 0.5
			Sound.Volume = 0.5
		end
		return os.clock() - T
	end,
	tp = function(N)
		local T = os.clock()
		for _ = 1, N do
			Track.TimePosition = 0.5
			Track.TimePosition = 1
		end
		return os.clock() - T
	end,
	tpHeld = function(N)
		local T = os.clock()
		for _ = 1, N do
			Track.TimePosition = 0.5
			Track.TimePosition = 0.5
		end
		return os.clock() - T
	end,
	priority = function(N)
		local T = os.clock()
		for _ = 1, N do
			Track.Priority = Action
			Track.Priority = Idle
		end
		return os.clock() - T
	end,
	curveName = function(N)
		local T = os.clock()
		for _ = 1, N do
			Curve.Name = "a"
			Curve.Name = "b"
		end
		return os.clock() - T
	end,
	folderName = function(N)
		local T = os.clock()
		for _ = 1, N do
			Folder.Name = "a"
			Folder.Name = "b"
		end
		return os.clock() - T
	end,
}
-- what one write of each row costs, in quiet writes: the least of 40 samples of about 0.4 ms each less an empty loop's, the rows sampled
-- in turn, so all of them share the computer's fast and slow moments and its speed drops out
local function Prices(Names)
	local Count, Least = {}, {}
	table.insert(Names, "empty")
	table.insert(Names, "quiet")
	for _, Name in Names do
		Rounds[Name](50)
		Count[Name] = math.clamp(math.floor(0.0004 / math.max(Rounds[Name](100) / 100, 1e-9)), 50, 4000)
		Least[Name] = math.huge
	end
	for _ = 1, 40 do
		task.wait()
		for _, Name in Names do
			Least[Name] = math.min(Least[Name], Rounds[Name](Count[Name]) / Count[Name])
		end
	end
	local Price = {}
	for _, Name in Names do
		Price[Name] = (Least[Name] - Least.empty) / (Least.quiet - Least.empty)
	end
	return Price
end
local function Report(State)
	local Price = Prices({ "tp", "tpHeld", "priority", "curveName", "folderName" })
	print(State, "track TimePosition write within a quarter of a Priority write", math.abs(Price.tp - Price.priority) < 0.25 * Price.priority)
	print(State, "track TimePosition write dearer than eight quiet writes", Price.tp > 8)
	print(State, "track TimePosition written the time it holds under 1.6 quiet writes", Price.tpHeld < 1.6)
	print(State, "FloatCurve Name write under 1.8 Folder Name writes", Price.curveName < 1.8 * Price.folderName)
	print(State, "FloatCurve Name write dearer than three quiet writes", Price.curveName > 3)
	print(State, "FloatCurve Name write dearer than 5.6 quiet writes", Price.curveName > 5.6)
	-- (NaN changes nothing: the time held reads on)
	Track.TimePosition = 0.5
	Track.TimePosition = 0 / 0
	print(State, "track TimePosition written NaN after 0.5 reads", P.num(Track.TimePosition))
end
Track.Looped = true
Track:Play(0)
task.wait()
Report("playing")
Track:Stop(0)
task.wait()
Report("stopped")
