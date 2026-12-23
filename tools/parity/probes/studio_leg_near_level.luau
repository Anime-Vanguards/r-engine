-- parity: physics=on
-- How near to level counts as level for an R15 body's legs under BodyHeightScale: legs a little longer than each other, body heights a
-- little apart, and hip sockets a little apart on short, plain and long legs.
-- members: Humanoid.HipHeight
local V = Vector3.new
local function Show(Value: number): string
	return string.format("%.9g", Value)
end

type Leg = { Hip: number, Top: number, Thigh: number, KneeUp: number, Shin: number, AnkleUp: number, Foot: number }
local function PlainLeg(Size: number, Longer: number, Drop: number): Leg
	return { Hip = (-0.2 - Drop) * Size, Top = 0.42 * Size, Thigh = -0.4 * Size, KneeUp = 0.38 * Size, Shin = (-0.55 - Longer) * Size,
		AnkleUp = 0.1 * Size, Foot = 0.3 * Size }
end

local Made = 0
local function Rig(Size: number, Legs: { [string]: Leg })
	Made += 1
	local Model = Instance.new("Model")
	local function Part(Name: string, Height: number)
		local Item = Instance.new("Part")
		Item.Name, Item.Size, Item.CanCollide = Name, V(1, Height, 1), false
		Item.Position = V(Made * 12, 60, 0)
		Item.Parent = Model
		return Item
	end
	local function Join(Name: string, Above: BasePart, AboveY: number, Below: BasePart, BelowY: number)
		local Pivots = {}
		for Index, Side in { { Above, AboveY }, { Below, BelowY } } do
			local Pivot = Instance.new("Attachment")
			Pivot.Name, Pivot.Position, Pivot.Parent = Name .. "RigAttachment", V(0, Side[2] :: number, 0), Side[1] :: BasePart
			Pivots[Index] = Pivot
		end
		local Joint = Instance.new("Motor6D")
		Joint.Name, Joint.Part0, Joint.Part1 = Name, Above, Below
		Joint.C0, Joint.C1 = Pivots[1].CFrame, Pivots[2].CFrame
		Joint.Parent = Below
	end
	local Root = Part("HumanoidRootPart", 2 * Size)
	Root.Anchored = true
	local Lower, Upper, Head = Part("LowerTorso", 0.4 * Size), Part("UpperTorso", 1.6 * Size), Part("Head", 1.2)
	Join("Root", Root, -0.9 * Size, Lower, -0.1 * Size)
	Join("Waist", Lower, 0.2 * Size, Upper, -0.8 * Size)
	Join("Neck", Upper, 0.8 * Size, Head, -0.6)
	for _, Side in { "Left", "Right" } do
		local Arm, Fore, Hand = Part(Side .. "UpperArm", 0.9), Part(Side .. "LowerArm", 0.8), Part(Side .. "Hand", 0.3)
		Join(Side .. "Shoulder", Upper, 0.5, Arm, 0.4)
		Join(Side .. "Elbow", Arm, -0.4, Fore, 0.4)
		Join(Side .. "Wrist", Fore, -0.4, Hand, 0.1)
		local Leg = Legs[Side]
		local Thigh, Shin, Foot = Part(Side .. "UpperLeg", 1.2 * Size), Part(Side .. "LowerLeg", 1.2 * Size), Part(Side .. "Foot", Leg.Foot)
		Join(Side .. "Hip", Lower, Leg.Hip, Thigh, Leg.Top)
		Join(Side .. "Knee", Thigh, Leg.Thigh, Shin, Leg.KneeUp)
		Join(Side .. "Ankle", Shin, Leg.Shin, Foot, Leg.AnkleUp)
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 0.5
	Model.PrimaryPart = Root
	Humanoid.Parent, Model.Parent = Model, workspace
	local Height = Instance.new("NumberValue")
	Height.Name, Height.Value = "BodyHeightScale", 1
	return Model :: any, Humanoid, Height
end
local function Chain(Model: any, Side: string): string
	local function Y(Part: string, Name: string): string
		return Show(Model[Part][Name .. "RigAttachment"].Position.Y)
	end
	local Thigh, Shin, Foot = Side .. "UpperLeg", Side .. "LowerLeg", Side .. "Foot"
	return table.concat({ Y("LowerTorso", Side .. "Hip"), Y(Thigh, Side .. "Hip"), Y(Thigh, Side .. "Knee"), Y(Shin, Side .. "Knee"),
		Y(Shin, Side .. "Ankle"), Y(Foot, Side .. "Ankle") }, " ") .. " sizes " .. table.concat({ Show(Model[Thigh].Size.Y),
		Show(Model[Shin].Size.Y), Show(Model[Foot].Size.Y) }, " ")
end

for _, Longer in { 0.0005, 0.001, 0.002, 0.003, 0.0033, 0.005, 0.0075, 0.01, 0.015, 0.02, 0.03, 0.05 } do
	local Model, Humanoid, Height = Rig(1, { Left = PlainLeg(1, 0, 0), Right = PlainLeg(1, Longer, 0) })
	Height.Parent = Humanoid
	print(`right leg {Longer} longer: HipHeight {Show(Humanoid.HipHeight)}, left {Chain(Model, "Left")}, right {Chain(Model, "Right")}`)
	Model:Destroy()
end
-- a level body's height changed by a little: from 1 each time, and by many small steps
for _, Step in { 0.0005, 0.001, 0.002, 0.003, 0.004, 0.006, 0.008, 0.01, 0.02, 0.03 } do
	local Model, Humanoid, Height = Rig(1, { Left = PlainLeg(1, 0, 0), Right = PlainLeg(1, 0, 0) })
	Height.Parent = Humanoid
	local Before = Humanoid.HipHeight
	Height.Value = 1 + Step
	print(`height 1 to {1 + Step}: HipHeight {Show(Before)} to {Show(Humanoid.HipHeight)}, root {Show(Model.HumanoidRootPart.Size.Y)} {Show(Model.HumanoidRootPart.RootRigAttachment.Position.Y)} {Show(Model.LowerTorso.RootRigAttachment.Position.Y)}, left {Chain(Model, "Left")}`)
	Model:Destroy()
end
do
	local Model, Humanoid, Height = Rig(1, { Left = PlainLeg(1, 0, 0), Right = PlainLeg(1, 0, 0) })
	Height.Parent = Humanoid
	for _ = 1, 20 do Height.Value += 0.001 end
	print(`height 1 to 1.02 by 0.001: HipHeight {Show(Humanoid.HipHeight)}, left {Chain(Model, "Left")}`)
	Model:Destroy()
end
-- hip sockets apart by a part of the leg's length: which leg the body stands on
for _, Size in { 0.5, 1, 2 } do
	for _, Drop in { 0.01, 0.03, 0.05, 0.07, 0.08, 0.09, 0.095, 0.099, 0.101, 0.105, 0.11, 0.12, 0.15 } do
		local Model, Humanoid, Height = Rig(Size, { Left = PlainLeg(Size, 0, 0), Right = PlainLeg(Size, 0, Drop) })
		Height.Parent = Humanoid
		print(`legs times {Size}, right hip {Drop} lower: HipHeight {Show(Humanoid.HipHeight)}, root {Show(Model.HumanoidRootPart.RootRigAttachment.Position.Y)}, left {Chain(Model, "Left")}, right {Chain(Model, "Right")}`)
		Model:Destroy()
	end
end
