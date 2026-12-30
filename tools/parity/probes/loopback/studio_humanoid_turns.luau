-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- In which order the Humanoids of one assembly take turns in a tick (studio_humanoids_in_one_assembly.luau), and what brakes a spin of
-- several that stand. The order is the one in which GetConnectedParts(true) lists their root parts from the assembly's root: over the
-- joints that hold it together, not a spare one that closes a ring, the joint that came last first, whichever was made last. Here it is
-- told by the speeds: each of three or four rigs (R6, 5 studs apart) walks its own way, and every order ends at speeds of its own. First
-- welds by name (A's root part is the root), then random graphs: up to two small parts among the rigs, joints of all kinds between any of
-- their parts, some of them spare, some switched off and on, the root by RootPriority. Then two Humanoids in one Model that hangs from A:
-- they share a root part and take turns as the Model lists them. Last two to six rigs in a row that stand, given a spin of 0.05 rad/s
-- about the vertical: by how much each tick multiplies it. All on the server, with Fixed stepping (a tick is always 1/240 s).
-- members: BasePart:GetConnectedParts
--- server
local RunService, Players = game:GetService("RunService"), game:GetService("Players")
local V = Vector3.new
local WALKS = { x = V(1, 0, 0), z = V(0, 0, 1), w = V(-1, 0, 0), s = V(0, 0, -1), o = Vector3.zero }
Players.CharacterAutoLoads = false
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(2000, 1, 2000), V(0, -0.5, 0), workspace
local Master = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R6)
if Master:FindFirstChild("Animate") then
	Master.Animate:Destroy()
end
local Rigs = Instance.new("Folder")
Rigs.Name, Rigs.Parent = "Rigs", workspace
local function Rig(Name, Position)
	local Model = Master:Clone()
	Model.Name = Name
	Model:PivotTo(CFrame.new(Position))
	Model.Humanoid.AutoRotate = false
	Model.Parent = Rigs
	return Model
end
local function Speed(Part)
	local Velocity = Part.AssemblyRootPart.AssemblyLinearVelocity
	local function One(Value)
		return (string.format("%.1f", Value):gsub("^%-(0%.0)$", "%1"))
	end
	return `{One(Velocity.X)} {One(Velocity.Z)}`
end
-- The rigs in the order GetConnectedParts lists their root parts in
local function Listed(Part)
	local Names = {}
	for _, Other in Part.AssemblyRootPart:GetConnectedParts(true) do
		if Other.Name == "HumanoidRootPart" then
			table.insert(Names, Other.Parent.Name)
		end
	end
	return table.concat(Names)
end
local function Join(Class, Part0, Part1)
	local Joint = Instance.new(Class)
	if Class == "RigidConstraint" or Class == "RopeConstraint" then
		local At0, At1 = Instance.new("Attachment"), Instance.new("Attachment")
		At0.Parent, At1.Parent = Part0, Part1
		if Class == "RopeConstraint" then
			Joint.Length = 100
		else
			At1.WorldCFrame = At0.WorldCFrame
		end
		Joint.Attachment0, Joint.Attachment1 = At0, At1
	else
		if Class ~= "WeldConstraint" then
			Joint.C0 = Part0.CFrame:ToObjectSpace(Part1.CFrame)
		end
		Joint.Part0, Joint.Part1 = Part0, Part1
	end
	Joint.Parent = Part0
	return Joint
end
local function Again(Joint)
	Joint.Enabled = false
	Joint.Enabled = true
end

-- By name: the rigs, the welds in turn, and what else is done to them
local WELDS = {
	{ 3, "AB AC" },
	{ 3, "AB AC, made in that order, joined the other way round", Late = true },
	{ 3, "AB AC, the first off and on", Then = function(Joints) Again(Joints[1]) end },
	{ 3, "AB AC AB" },
	{ 3, "AB BC CA" },
	{ 3, "BC CA AB" },
	{ 4, "AB BC CD DA" },
	{ 4, "BC CD DA AB" },
	{ 4, "CD AB DA BC" },
	{ 4, "AB DA CD BC" },
	{ 4, "AB BC CD DA AC" },
	{ 4, "AB AC BD CD" },
	{ 4, "AB AC CD BD" },
	{ 4, "AB AC CD, the first off and on", Then = function(Joints) Again(Joints[1]) end },
}
local LIMBS = { "HumanoidRootPart", "HumanoidRootPart", "HumanoidRootPart", "Torso", "Left Arm", "Right Leg" }
local KINDS = { "WeldConstraint", "WeldConstraint", "Weld", "Motor6D", "RigidConstraint" }
local GRAPHS = 14
local Runs = {}
local function Place(Index)
	return V((Index - 1) % 14 * 90 - 600, 3.1, (Index - 1) // 14 * 70 - 250)
end
for _, Case in WELDS do
	for _, Walks in if Case[1] == 3 then { "xzw" } else { "xzsw", "xzws" } do
		local Nodes = {}
		table.insert(Runs, { Name = Case[2], Walks = Walks, Nodes = Nodes, Weld = function()
			local Joints = {}
			for One, Other in Case[2]:match("^[%u ]+"):gmatch("(%u)(%u)") do
				local Part0, Part1 = Nodes[One:byte() - 64].HumanoidRootPart, Nodes[Other:byte() - 64].HumanoidRootPart
				if Case.Late then
					table.insert(Joints, 1, { Instance.new("WeldConstraint"), Part0, Part1 })
				else
					table.insert(Joints, Join("WeldConstraint", Part0, Part1))
				end
			end
			if Case.Late then
				for _, Joint in Joints do
					Joint[1].Part0, Joint[1].Part1, Joint[1].Parent = Joint[2], Joint[3], Joint[2]
				end
			end
			if Case.Then then
				Case.Then(Joints)
			end
		end })
		for Index = 1, Case[1] do
			Nodes[Index] = Rig(string.char(64 + Index), Place(#Runs) + V(0, 0, Index * 5))
		end
		Nodes[1].HumanoidRootPart.RootPriority = 5
	end
end
for Graph = 1, GRAPHS do
	for _, Walks in { "xzsw", "xzws" } do
		local Rng, Nodes = Random.new(Graph), {}
		local At = Place(#Runs + 1)
		for Index = 1, 4 do
			Nodes[Index] = Rig(string.char(64 + Index), At + V(0, 0, Index * 5))
			if Rng:NextInteger(1, 3) == 1 then
				Nodes[Index].HumanoidRootPart.RootPriority = Rng:NextInteger(1, 3)
			end
		end
		for Index = 1, Rng:NextInteger(0, 2) do
			local Part = Instance.new("Part")
			Part.Size, Part.CanCollide = V(1, 1, 1), false
			Part.CustomPhysicalProperties, Part.Massless = PhysicalProperties.new(0.01, 0.3, 0.5), Rng:NextInteger(1, 2) == 1
			Part.Position = At + V(0, 6 + Index * 2, Index * 5)
			table.insert(Nodes, Part)
		end
		-- (a tree of all of them, and up to four more joints)
		local Order, Links = {}, {}
		for Index = 1, #Nodes do
			Order[Index] = Index
		end
		Rng:Shuffle(Order)
		for Index = 2, #Order do
			table.insert(Links, { Order[Index], Order[Rng:NextInteger(1, Index - 1)], KINDS[Rng:NextInteger(1, #KINDS)] })
		end
		for _ = 1, Rng:NextInteger(1, 4) do
			local One, Other = Rng:NextInteger(1, #Nodes), Rng:NextInteger(1, #Nodes)
			if One ~= Other then
				table.insert(Links, { One, Other, if Rng:NextInteger(1, 3) == 1 then "RopeConstraint" else KINDS[Rng:NextInteger(1, #KINDS)] })
			end
		end
		Rng:Shuffle(Links)
		for _, Link in Links do
			Link[4], Link[5] = LIMBS[Rng:NextInteger(1, #LIMBS)], LIMBS[Rng:NextInteger(1, #LIMBS)]
		end
		local Switched = {}
		for Index = 1, Rng:NextInteger(0, 2) do
			Switched[Index] = Rng:NextInteger(1, #Links)
		end
		table.insert(Runs, { Name = `graph {Graph}, {#Nodes - 4} parts, {#Links} joints, {#Switched} off and on`, Walks = Walks, Nodes = Nodes, Weld = function()
			local Joints = {}
			for Index = 5, #Nodes do
				Nodes[Index].Parent = Rigs
			end
			local function End(Index, Limb)
				local Node = Nodes[Index]
				return if Node:IsA("Model") then Node[Limb] else Node
			end
			for _, Link in Links do
				table.insert(Joints, Join(Link[3], End(Link[1], Link[4]), End(Link[2], Link[5])))
			end
			for _, Index in Switched do
				Again(Joints[Index])
			end
		end })
	end
end
-- Two Humanoids in one Model that hangs from A, by their walks (A's first)
local function Second(Model)
	local Humanoid = Model.Humanoid:Clone()
	Humanoid.Name, Humanoid.Parent = "Second", Model
	return Humanoid
end
local Twos = {}
for _, Case in {
	{ "oxo" }, { "oox" }, { "oxz" }, { "ozx" }, { "xzs" }, { "xsz" },
	{ "xzs", "the first out of it and in again", function(Model, First) First.Parent = nil First.Parent = Model end },
	{ "xzs", "the Model out of the Workspace and in again", function(Model) Model.Parent = nil Model.Parent = Rigs end },
} do
	local Position = Place(#Runs + #Twos + 1)
	local A, B = Rig("A", Position), Rig("B", Position + V(0, 0, 5))
	local Humanoids = { A.Humanoid, B.Humanoid, Second(B) }
	A.HumanoidRootPart.RootPriority = 5
	if Case[3] then
		Case[3](B, B.Humanoid)
	end
	table.insert(Twos, { Case = Case, A = A, B = B, Humanoids = Humanoids })
end
local Rows = {}
for Count = 2, 6 do
	Rows[Count] = {}
	for Index = 1, Count do
		Rows[Count][Index] = Rig("A", Place(#Runs + #Twos + 14 + Count) + V(0, 0, Index * 5)).HumanoidRootPart
	end
end
task.wait(1.5)

for _, Run in Runs do
	Run.Weld()
	for Index = 1, #Run.Walks do
		Run.Nodes[Index].Humanoid:Move(WALKS[Run.Walks:sub(Index, Index)])
	end
end
for _, Two in Twos do
	Join("WeldConstraint", Two.A.HumanoidRootPart, Two.B.HumanoidRootPart)
	for Index, Humanoid in Two.Humanoids do
		Humanoid:Move(WALKS[Two.Case[1]:sub(Index, Index)])
	end
end
for _, Row in Rows do
	for Index = 2, #Row do
		Join("WeldConstraint", Row[Index - 1], Row[Index])
	end
end
task.wait(1.5)
for _, Run in Runs do
	print(`{Run.Name}: {Listed(Run.Nodes[1].HumanoidRootPart)}, walk {Run.Walks}: {Speed(Run.Nodes[1].HumanoidRootPart)}`)
end
for _, Two in Twos do
	print(`two Humanoids hanging from A, walk {Two.Case[1]}{if Two.Case[2] then `, {Two.Case[2]}` else ""}: {Speed(Two.B.HumanoidRootPart)}`)
end
-- (a part that flies on at 240 studs/s counts the ticks)
local Clock = Instance.new("Part")
Clock.CanCollide, Clock.Position, Clock.Parent = false, V(0, 2000, 0), workspace
RunService.PreSimulation:Wait()
Clock.CFrame, Clock.AssemblyLinearVelocity = CFrame.new(0, 2000, 0), V(240, 0, 0)
for _, Row in Rows do
	Row[1].AssemblyRootPart.AssemblyAngularVelocity = V(0, 0.05, 0)
end
RunService.PostSimulation:Wait()
local Ticks = math.round(Clock.Position.X)
for Count, Row in Rows do
	print(string.format("%d standing: a tick multiplies their spin by %.2f", Count, (math.abs(Row[1].AssemblyAngularVelocity.Y) / 0.05) ^ (1 / Ticks)))
end
P.meet("over")
--- client
P.meet("over")
