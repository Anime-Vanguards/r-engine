-- parity: physics=on
-- What states a Humanoid of a rig built in code goes through after ChangeState, and when, in simulated time; how high HipHeight
-- holds its root part; and what Humanoid.Touched fires for. Times are added-up PostSimulation steps, to a tenth of a second.
local RunService = game:GetService("RunService")
local Clock = 0
RunService.PostSimulation:Connect(function(Step)
	Clock += Step
end)
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += RunService.PostSimulation:Wait()
	end
	return Time
end
local Floor = Instance.new("Part")
Floor.Size, Floor.CFrame, Floor.Anchored = Vector3.new(2000, 2, 200), CFrame.new(0, 99, 0), true
Floor.Parent = workspace
local Column = 0
-- an R15 rig: a root part of 2 x 2 x 1 with a lower torso, an upper torso and a head, HipHeight 2
local function Rig(Anchored)
	Column += 1
	local Model = Instance.new("Model")
	local Place = Vector3.new(Column * 30, 103, 0)
	local function Part(Name, Size, Height)
		local Made = Instance.new("Part")
		Made.Name, Made.Size, Made.CFrame, Made.CanCollide = Name, Size, CFrame.new(Place + Vector3.new(0, Height, 0)), Name ~= "HumanoidRootPart"
		Made.Anchored = Anchored
		Made.Parent = Model
		return Made
	end
	local Root = Part("HumanoidRootPart", Vector3.new(2, 2, 1), 0)
	local Lower = Part("LowerTorso", Vector3.new(2, 0.4, 1), -0.8)
	local Upper = Part("UpperTorso", Vector3.new(2, 1.6, 1), 0.2)
	local Head = Part("Head", Vector3.new(1, 1, 1), 1.5)
	for Name, Pair in { Root = { Root, Lower }, Waist = { Lower, Upper }, Neck = { Upper, Head } } do
		local Joint = Instance.new("Motor6D")
		Joint.Name, Joint.Part0, Joint.Part1 = Name, Pair[1], Pair[2]
		Joint.C0 = Pair[1].CFrame:ToObjectSpace(Pair[2].CFrame)
		Joint.Parent = Pair[2]
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 2
	Humanoid.Parent = Model
	Model.PrimaryPart = Root
	Model.Parent = workspace
	return Humanoid, Root, Model
end
local function Stop(Model)
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") then
			Part.Anchored = true
		end
	end
end

do
	local Humanoid, Root, Model = Rig(false)
	Wait(2)
	print(`a free rig after 2 seconds: {Humanoid:GetState().Name}, its root part {string.format("%.2f", Root.Position.Y - 100)} over the floor at HipHeight 2`)
	Humanoid.HipHeight = 3.5
	Wait(2)
	print(`at HipHeight 3.5: {string.format("%.2f", Root.Position.Y - 100)}`)
	Stop(Model)
end
for _, Anchored in { false, true } do
	for _, State in { "FallingDown", "Ragdoll", "PlatformStanding", "GettingUp", "Physics", "StrafingNoPhysics", "RunningNoPhysics", "Flying", "Seated", "Landed" } do
		local Humanoid, _, Model = Rig(Anchored)
		Wait(2)
		local Seen, Start = {}, Clock
		Humanoid.StateChanged:Connect(function(_, New)
			table.insert(Seen, if State == "Landed" then New.Name else New.Name .. (if Clock - Start < 0.5 then " at once" else string.format(" after %.0f s", Clock - Start)))
		end)
		local Before = Humanoid:GetState().Name
		Humanoid:ChangeState(Enum.HumanoidStateType[State])
		Wait(5)
		print(`{if Anchored then "an anchored" else "a free"} rig in {Before}, ChangeState {State}: {if Seen[1] then table.concat(Seen, ", ") else "no state event"}; then {Humanoid:GetState().Name}, PlatformStand {Humanoid.PlatformStand}`)
		Stop(Model)
	end
end
do
	local Humanoid, _, Model = Rig(false)
	Wait(2)
	local Seen, Own = nil, 0
	Humanoid.Touched:Connect(function(Touching, Limb)
		if Touching:IsDescendantOf(Model) then
			Own += 1
		elseif Touching.Name == "Dropped" and not Seen then
			Seen = `{Touching.Name} touched {Limb.Name}`
		end
	end)
	local Dropped = Instance.new("Part")
	Dropped.Name, Dropped.Size, Dropped.Position = "Dropped", Vector3.one, Model.Head.Position + Vector3.new(0, 4, 0)
	Dropped.Parent = workspace
	Wait(1.5)
	print(`Humanoid.Touched, a part dropped on the head: {Seen or "no event"}; events for the rig's own parts {Own}`)
	Dropped:Destroy()
	Stop(Model)
end
print("done")
