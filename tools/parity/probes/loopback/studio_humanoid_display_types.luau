-- parity: loopback physics=on
-- parity-page: physics group="Documented: humanoids and seats"
-- The ways a Humanoid shows its name and health (HumanoidDisplayDistanceType: Viewer, Subject, None; HumanoidHealthDisplayType:
-- DisplayWhenDamaged, AlwaysOn, AlwaysOff) say what is drawn over its head and nothing else: what a new Humanoid starts with; for each
-- item a server writes, which properties its Humanoid says changed, that its display distances, health and state stay, and what a client
-- gets; and that six rigs, each with an item of its own, walk alike.
local Displays = {
	{ "DisplayDistanceType", Enum.HumanoidDisplayDistanceType.Subject },
	{ "DisplayDistanceType", Enum.HumanoidDisplayDistanceType.None },
	{ "DisplayDistanceType", Enum.HumanoidDisplayDistanceType.Viewer },
	{ "HealthDisplayType", Enum.HumanoidHealthDisplayType.AlwaysOn },
	{ "HealthDisplayType", Enum.HumanoidHealthDisplayType.AlwaysOff },
	{ "HealthDisplayType", Enum.HumanoidHealthDisplayType.DisplayWhenDamaged },
}
local function Shows(Humanoid)
	return `{Humanoid.DisplayDistanceType.Name} {Humanoid.HealthDisplayType.Name}`
end
local function Rest(Humanoid)
	return `name to {Humanoid.NameDisplayDistance}, health to {Humanoid.HealthDisplayDistance}, health {Humanoid.Health} of {Humanoid.MaxHealth}, occluded {Humanoid.NameOcclusion.Name}`
end
print("a new Humanoid", Shows(Instance.new("Humanoid")), Rest(Instance.new("Humanoid")))
--- server
local Floor = Instance.new("Part")
Floor.Anchored = true
Floor.Size = Vector3.new(200, 2, 200)
Floor.CFrame = CFrame.new(500, 99, 500)
Floor.Parent = workspace
local function Rig(Name, Z)
	local Model = Instance.new("Model")
	Model.Name = Name
	local Root = Instance.new("Part")
	Root.Name = "HumanoidRootPart"
	Root.Size = Vector3.new(2, 2, 1)
	Root.CFrame = CFrame.new(500, 103, Z)
	Root.Parent = Model
	local Head = Instance.new("Part")
	Head.Name = "Head"
	Head.Size = Vector3.new(2, 1, 1)
	Head.CFrame = Root.CFrame * CFrame.new(0, 1.5, 0)
	Head.Parent = Model
	local Neck = Instance.new("Weld")
	Neck.Name = "Neck"
	Neck.Part0, Neck.Part1 = Root, Head
	Neck.C0 = CFrame.new(0, 1.5, 0)
	Neck.Parent = Root
	local Humanoid = Instance.new("Humanoid")
	Humanoid.HipHeight = 2
	Humanoid.Parent = Model
	Model.PrimaryPart = Root
	Model.Parent = workspace
	Root:SetNetworkOwner(nil)
	return Humanoid, Root
end
local One = Rig("Shown", 480)
P.player()
P.meet("there")
task.wait(1)
local Changed = {}
One.Changed:Connect(function(Name)
	-- (what its floor and motion make of it from frame to frame is no part of the question)
	if Name ~= "MoveDirection" and Name ~= "FloorMaterial" then
		table.insert(Changed, Name)
	end
end)
for Index, Display in Displays do
	table.clear(Changed)
	local State = One:GetState();
	(One :: any)[Display[1]] = Display[2]
	task.wait(0.2)
	print(Display[1], Display[2].Name, "- shows", Shows(One), "Changed", table.concat(Changed, ","), "state kept", One:GetState() == State)
	P.meet("set" .. Index)
	P.meet("got" .. Index)
end
print("after all", Rest(One))
-- six walkers, one an item, on a flat floor until the first is 12 studs on (a busy computer steps less than the clock says: 20 s at most)
local Walkers = {}
for Index, Display in Displays do
	local Humanoid, Root = Rig("Walker" .. Index, 480 + Index * 8);
	(Humanoid :: any)[Display[1]] = Display[2]
	Walkers[Index] = { Humanoid, Root }
end
task.wait(1)
for _, Walker in Walkers do
	Walker[1]:Move(Vector3.xAxis)
end
local From = os.clock()
while Walkers[1][2].Position.X < 512 and os.clock() - From < 20 do
	game:GetService("RunService").PostSimulation:Wait()
end
local First = Walkers[1][2].Position.X
for Index, Walker in Walkers do
	print(Displays[Index][2].Name, "walks", Walker[2].Position.X > 510, "as far as the first", math.abs(Walker[2].Position.X - First) < 0.01, "state", Walker[1]:GetState().Name)
end
P.meet("done")
--- client
local One = workspace:WaitForChild("Shown"):WaitForChild("Humanoid")
print("joined", Shows(One), Rest(One))
P.meet("there")
for Index, Display in Displays do
	P.meet("set" .. Index)
	task.wait(0.5)
	print("gets", Display[2].Name, "- shows", Shows(One), Rest(One))
	P.meet("got" .. Index)
end
P.meet("done")
