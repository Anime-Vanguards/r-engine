-- parity: physics=on
-- Humanoid.HipHeight of R15 rigs whose leg pivots and sizes are seeded random numbers, at several body heights: legs alike, one leg
-- longer, and hips at two heights. Beside each height are the pivots' heights it is worked out from, root to sole.
-- members: Humanoid.HipHeight
local V = Vector3.new
local Rng = Random.new(20261223)
local function Near(Middle: number, Spread: number): number
	return Middle + Rng:NextNumber(-Spread, Spread)
end
local function Show(Value: number): string
	return string.format("%.9g", Value)
end

type Leg = { Hip: number, Top: number, Thigh: number, KneeUp: number, Shin: number, AnkleUp: number, Foot: number }
local function RandomLeg(): Leg
	return { Hip = Near(-0.2, 0.1), Top = Near(0.42, 0.1), Thigh = Near(-0.4, 0.1), KneeUp = Near(0.38, 0.1), Shin = Near(-0.55, 0.1),
		AnkleUp = Near(0.1, 0.05), Foot = Near(0.3, 0.08) }
end

local Made = 0
local function Rig(RootSize: number, RootUp: number, TorsoUp: number, Legs: { [string]: Leg })
	Made += 1
	local Model = Instance.new("Model")
	local Parts = {}
	local function Part(Name: string, Height: number)
		local Item = Instance.new("Part")
		Item.Name, Item.Size, Item.CanCollide = Name, V(1, Height, 1), false
		Item.Position = V(Made * 12, 60, 0)
		Item.Parent = Model
		Parts[Name] = Item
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
	local Root = Part("HumanoidRootPart", RootSize)
	Root.Anchored = true
	local Lower, Upper, Head = Part("LowerTorso", 0.4), Part("UpperTorso", 1.6), Part("Head", 1.2)
	Join("Root", Root, RootUp, Lower, TorsoUp)
	Join("Waist", Lower, 0.2, Upper, -0.8)
	Join("Neck", Upper, 0.8, Head, -0.6)
	for _, Side in { "Left", "Right" } do
		local Arm, Fore, Hand = Part(Side .. "UpperArm", 0.9), Part(Side .. "LowerArm", 0.8), Part(Side .. "Hand", 0.3)
		Join(Side .. "Shoulder", Upper, 0.5, Arm, 0.4)
		Join(Side .. "Elbow", Arm, -0.4, Fore, 0.4)
		Join(Side .. "Wrist", Fore, -0.4, Hand, 0.1)
	end
	for Side, Leg in Legs do
		local Thigh, Shin, Foot = Part(Side .. "UpperLeg", 1.2), Part(Side .. "LowerLeg", 1.2), Part(Side .. "Foot", Leg.Foot)
		Join(Side .. "Hip", Lower, Leg.Hip, Thigh, Leg.Top)
		Join(Side .. "Knee", Thigh, Leg.Thigh, Shin, Leg.KneeUp)
		Join(Side .. "Ankle", Shin, Leg.Shin, Foot, Leg.AnkleUp)
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 0.5
	Model.PrimaryPart = Root
	Humanoid.Parent, Model.Parent = Model, workspace
	return Model, Humanoid
end
local function Chain(Model: Model, Side: string): string
	local function Y(Part: string, Name: string): string
		return Show((Model :: any)[Part][Name .. "RigAttachment"].Position.Y)
	end
	local Thigh, Shin, Foot = Side .. "UpperLeg", Side .. "LowerLeg", Side .. "Foot"
	return table.concat({ Y("LowerTorso", Side .. "Hip"), Y(Thigh, Side .. "Hip"), Y(Thigh, Side .. "Knee"), Y(Shin, Side .. "Knee"),
		Y(Shin, Side .. "Ankle"), Y(Foot, Side .. "Ankle"), Show((Model :: any)[Foot].Size.Y) }, " ")
end

local function Case(Label: string, Legs: { [string]: Leg })
	local Model, Humanoid = Rig(Near(2, 0.3), Near(-0.9, 0.2), Near(-0.1, 0.15), Legs)
	local Height = Instance.new("NumberValue")
	Height.Name, Height.Value = "BodyHeightScale", 1
	Height.Parent = Humanoid
	for _, Scale in { 1, Near(0.8, 0.1), Near(1.4, 0.2) } do
		Height.Value = Scale
		local Root, Lower = Model:FindFirstChild("HumanoidRootPart") :: any, Model:FindFirstChild("LowerTorso") :: any
		print(`{Label} at {Show(Scale)}: HipHeight {Show(Humanoid.HipHeight)}, root {Show(Root.Size.Y)} {Show(Root.RootRigAttachment.Position.Y)} {Show(Lower.RootRigAttachment.Position.Y)}, left {Chain(Model, "Left")}, right {Chain(Model, "Right")}`)
	end
	Model:Destroy()
end
for Index = 1, 24 do
	local Leg = RandomLeg()
	Case(`legs alike {Index}`, { Left = Leg, Right = Leg })
end
for Index = 1, 16 do
	local Left, Right = RandomLeg(), RandomLeg()
	Right.Hip = Left.Hip
	Case(`one leg longer {Index}`, { Left = Left, Right = Right })
end
for Index = 1, 12 do
	Case(`hips at two heights {Index}`, { Left = RandomLeg(), Right = RandomLeg() })
end
