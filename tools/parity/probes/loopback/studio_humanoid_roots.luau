-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- Several Humanoids in one assembly that a constraint also holds to a part outside it: which part they steer and take turns from
-- (studio_humanoids_in_one_assembly.luau, studio_humanoid_turns.luau). A constraint to a part that ranks higher as a root makes the part
-- it is at the AssemblyRootPart (part_walk_constraints.luau), though a slack rope or a spring without stiffness holds nothing.
-- R6 rigs in a row, 5 studs apart, welded by their root parts, made in the order A, B, C, so the last one's root part is the root by
-- itself. "listed" is the order GetConnectedParts(true) lists their root parts in. They walk without turning: then the speeds tell the
-- order they take turns in. Under a torque they spin, and the velocity they steer is the one that is at their walk, 0 or 16 along X: the
-- lines have how far from it the velocity is at each root part, and at a small part welded on 8 studs beside the row ("the pole"), that is
-- the root by its RootPriority or not. Last whether a pair moves within five frames of its Move, and the rope off and on while it walks.
-- All on the server, with Fixed stepping (Adaptive isn't measured).
-- members: BasePart.AssemblyRootPart, BasePart.RootPriority, BasePart:GetConnectedParts
--- server
local RunService, Players = game:GetService("RunService"), game:GetService("Players")
local V = Vector3.new
local WALKS = { x = V(1, 0, 0), z = V(0, 0, 1), w = V(-1, 0, 0), o = Vector3.zero }
Players.CharacterAutoLoads = false
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(2000, 1, 2000), V(0, -0.5, 0), workspace
local Master = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R6)
if Master:FindFirstChild("Animate") then
	Master.Animate:Destroy()
end
local function One(Value, Places)
	return (string.format(`%.{Places}f`, Value):gsub("^%-(0%.0+)$", "%1"))
end
local function Speed(Part)
	local Velocity = Part.AssemblyLinearVelocity
	return `{One(Velocity.X, 2)} {One(Velocity.Z, 2)}`
end
local function Listed(Part)
	local Names = {}
	for _, Other in Part.AssemblyRootPart:GetConnectedParts(true) do
		if Other.Name == "HumanoidRootPart" then
			table.insert(Names, Other.Parent.Name)
		end
	end
	return table.concat(Names)
end
local Spot = 0
local function Make(Case)
	Case.At = V(Spot % 12 * 150 - 850, 3.1, Spot // 12 * 90 - 400)
	Spot += 1
	Case.Rigs = {}
	for Index = 1, #Case.Walks do
		local Model = Master:Clone()
		Model.Name = string.char(64 + Index)
		Model:PivotTo(CFrame.new(Case.At + V(0, 0, Index * 5)))
		Model.Humanoid.AutoRotate = false
		Model.Parent = workspace
		Case.Rigs[Index] = Model
	end
end
local function Weld(Part0, Part1)
	local Joint = Instance.new("WeldConstraint")
	Joint.Part0, Joint.Part1, Joint.Parent = Part0, Part1, Part0
end
local function At(Part)
	local Attachment = Instance.new("Attachment")
	Attachment.Parent = Part
	return Attachment
end
local function Join(Case)
	local Rigs = Case.Rigs
	for Index = 2, #Rigs do
		Weld(Rigs[Index - 1].HumanoidRootPart, Rigs[Index].HumanoidRootPart)
	end
	if Case.Pole then
		local Pole = Instance.new("Part")
		Pole.Name, Pole.Size, Pole.CanCollide = "Pole", V(1, 1, 1), false
		Pole.CustomPhysicalProperties = PhysicalProperties.new(0.01, 0.3, 0.5)
		Pole.Position, Pole.RootPriority, Pole.Parent = Case.At + V(8, 3, 5), Case.Pole, workspace
		Weld(Rigs[1].HumanoidRootPart, Pole)
		Case.PolePart = Pole
	end
	if Case.From then
		local Other = Instance.new("Part")
		Other.Name, Other.Size, Other.Position = "Other", V(4, 4, 4), Case.At + V(0, -1.1, -30)
		Other.RootPriority, Other.Anchored, Other.Parent = Case.Rank or 10, Case.Anchored == true, workspace
		local From = if Case.From == "Pole" then Case.PolePart else Rigs[Case.From:byte() - 64][Case.Limb or "HumanoidRootPart"]
		local Joint = Instance.new(if Case.Spring then "SpringConstraint" else "RopeConstraint")
		if Case.Spring then
			Joint.Stiffness, Joint.Damping = 0, 0
		else
			Joint.Length = 120
		end
		Joint.Attachment0, Joint.Attachment1, Joint.Enabled, Joint.Parent = At(From), At(Other), not Case.Off, From
		Case.Joint = Joint
	end
	if Case.Torque then
		local Root = Rigs[1].HumanoidRootPart
		local Body = Instance.new("Torque")
		Body.Attachment0, Body.RelativeTo, Body.Torque, Body.Parent = At(Root), Enum.ActuatorRelativeTo.World, V(0, 40000, 0), Root
	end
end
local function Go(Case)
	for Index, Rig in Case.Rigs do
		Rig.Humanoid:Move(WALKS[Case.Walks:sub(Index, Index)])
	end
end

local Cases = {}
for _, Outside in {
	{ Name = "nothing outside" },
	{ Name = "a rope from A", From = "A" },
	{ Name = "a rope from B", From = "B" },
	{ Name = "a rope from A's Left Arm", From = "A", Limb = "Left Arm" },
	{ Name = "a rope from A to an anchored part", From = "A", Anchored = true },
	{ Name = "a rope from A to a part of a lower rank", From = "A", Rank = -10 },
	{ Name = "a spring from A", From = "A", Spring = true },
} do
	for _, Walks in { "xo", "ox", "xz" } do
		local Case = table.clone(Outside)
		Case.Walks = Walks
		table.insert(Cases, Case)
	end
	for _, Walks in { "oo", "xx" } do
		local Case = table.clone(Outside)
		Case.Walks, Case.Torque = Walks, true
		table.insert(Cases, Case)
	end
end
for _, From in { false, "A", "B", "C" } do
	for _, Walks in { "xzw", "zwx" } do
		table.insert(Cases, { Name = if From then `a rope from {From}` else "nothing outside", Walks = Walks, From = From })
	end
	table.insert(Cases, { Name = if From then `a rope from {From}` else "nothing outside", Walks = "ooo", From = From, Torque = true })
end
for _, From in { false, "A", "Pole" } do
	for _, Rank in { -5, 5 } do
		local Name = `the pole's RootPriority {Rank}, {if From == "Pole" then "a rope from the pole" elseif From then "a rope from A" else "nothing outside"}`
		table.insert(Cases, { Name = Name, Walks = "xo", From = From, Pole = Rank })
		table.insert(Cases, { Name = Name, Walks = "oo", From = From, Pole = Rank, Torque = true })
	end
end
local Firsts, Switched = {}, {}
for _, From in { false, "A" } do
	table.insert(Firsts, { Walks = "xo", From = From })
	table.insert(Switched, { Walks = "xo", From = "A", Off = not From, Out = {} })
end
local function All(Do)
	for _, List in { Cases, Firsts, Switched } do
		for _, Case in List do
			Do(Case)
		end
	end
end
All(Make)
task.wait(1.5)
All(Join)
task.wait(1)
RunService.PreSimulation:Wait()
All(Go)
-- (the Move is taken up a frame later, and a frame can be shorter than a step: how many steps these frames had isn't counted, only that
-- the pair goes at more than 1 stud/s after them or not)
for _ = 1, 5 do
	RunService.PostSimulation:Wait()
end
for _, Case in Firsts do
	local Root = Case.Rigs[1].HumanoidRootPart
	Case.Text = `walk xo, {if Case.From then "a rope from A" else "nothing outside"}: listed {Listed(Root)}, its first steps move it {Root.AssemblyLinearVelocity.X > 1}`
end
for Round = 1, 4 do
	task.wait(1)
	for _, Case in Switched do
		local Root = Case.Rigs[1].HumanoidRootPart
		table.insert(Case.Out, `{if Case.Joint.Enabled then "on" else "off"} {Listed(Root)} {One(Root.AssemblyLinearVelocity.X, 2)}`)
		Case.Joint.Enabled = not Case.Joint.Enabled
	end
	if Round == 1 then
		for _, Case in Cases do
			local Root = Case.Rigs[1].HumanoidRootPart
			local Shown = Root.AssemblyRootPart
			local Text = `walk {Case.Walks}, {Case.Name}: root {if Shown.Name == "Pole" then "the pole" else `{Shown.Parent.Name}'s {Shown.Name}`}, listed {Listed(Root)}, `
			if Case.Torque then
				local Walk = V(if Case.Walks == "xx" then 16 else 0, 0, 0)
				local function Off(Part)
					return One(((Root:GetVelocityAtPosition(Part.Position) - Walk) * V(1, 0, 1)).Magnitude, 1)
				end
				Text ..= `spins at {One(Root.AssemblyAngularVelocity.Y, 2)}, off the walk by`
				for Index, Rig in Case.Rigs do
					Text ..= `{if Index > 1 then "," else ""} {Off(Rig.HumanoidRootPart)} at {Rig.Name}`
				end
				Text ..= if Case.PolePart then `, {Off(Case.PolePart)} at the pole` else ""
			else
				Text ..= Speed(Root)
			end
			print(Text)
		end
	end
end
for _, Case in Firsts do
	print(Case.Text)
end
for _, Case in Switched do
	print(`walk xo, a rope from A off and on: {table.concat(Case.Out, ", ")}`)
end
P.meet("over")
--- client
P.meet("over")
