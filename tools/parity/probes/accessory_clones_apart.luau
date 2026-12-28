-- Two scaled R15 characters that stand 20 studs apart on a floor, unanchored or the first one anchored, and a hat cloned from the first
-- one's, with its joint, put on the second: before the second comes into the Workspace, or once it is there with a scale written after. Where
-- the heads are at once and later, which assemblies they are in, and what the hat's joints say. Beside them, a hat that is no clone
-- parity: physics=on
-- members: BasePart.AssemblyRootPart, Constraint.Active, Constraint.Enabled, Humanoid:AddAccessory, Instance:Clone
local Players = game:GetService("Players")
local Floor = Instance.new("Part")
Floor.Name, Floor.Size, Floor.Anchored, Floor.Position, Floor.Parent = "Floor", Vector3.new(200, 2, 200), true, Vector3.new(0, 299, 0), workspace
local function Whole(X) return (string.gsub(string.format("%.0f %.0f %.0f", X.X, X.Y, X.Z), "%-0%f[%D]", "0")) end
local function Hat()
	local Accessory, Handle, Point = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Attachment")
	Accessory.Name, Handle.Name, Handle.Size, Handle.Parent = "Hat", "Handle", Vector3.new(1, 0.5, 1), Accessory
	Point.Name, Point.Position, Point.Parent = "HatAttachment", Vector3.new(0, -0.25, 0), Handle
	return Accessory
end
local function Character(Name, At)
	local Model = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Model.Name = Name
	Model.Humanoid.HeadScale.Value = 1.5
	Model:PivotTo(CFrame.new(At, 303, 0))
	return Model
end
local function Run(Label, Anchored, Cloned, Late)
	local Rig, Npc = Character("Rig", 0), Character("Npc", 20)
	Rig.HumanoidRootPart.Anchored = Anchored
	Hat().Parent = Rig
	Rig.Parent = workspace
	local Given = if Cloned then Rig.Hat:Clone() else Hat()
	if Late then
		Npc.Parent = workspace
		Npc.Humanoid:AddAccessory(Given)
		Npc.Humanoid.HeadScale.Value = 1.25
	else
		Given.Parent = Npc
		Npc.Parent = workspace
	end
	local function Say(When)
		local Joints = {}
		for _, X in Given.Handle:GetChildren() do
			if X:IsA("Constraint") then
				table.insert(Joints, `{X.Name} to {if X.Attachment1 then X.Attachment1.Parent:GetFullName() else "nothing"} active {X.Active} enabled {X.Enabled}`)
			end
		end
		local function Of(Part) return `{Whole(Part.Position)} in {if Part.AssemblyRootPart then Part.AssemblyRootPart:GetFullName() else "none"}` end
		print(`{Label} | {When} | Npc's head {Of(Npc.Head)} | Rig's head {Of(Rig.Head)} | its hat {Of(Given.Handle)}, {string.format("%.3f", Given.Handle.Size.Y)} high`)
		print(`{Label} | {When} | {if #Joints > 0 then table.concat(Joints, " and ") else "no constraint"}`)
	end
	Say("at once")
	task.wait(0.2)
	Say("after 0.2 s")
	task.wait(1)
	Say("after 1.2 s")
	Rig:Destroy()
	Npc:Destroy()
	task.wait()
end
P.sync()
for _, Anchored in { true, false } do
	local Which = if Anchored then "Rig anchored" else "neither anchored"
	Run(`{Which}, a hat of its own`, Anchored, false, false)
	Run(`{Which}, a clone it brings`, Anchored, true, false)
	Run(`{Which}, a clone given there`, Anchored, true, true)
end
Floor:Destroy()
