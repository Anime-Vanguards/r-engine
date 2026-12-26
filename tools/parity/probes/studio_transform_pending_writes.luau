-- What a Position, Orientation or Rotation write gives a Motor6D's C0 and C1 while a Transform a script wrote waits for the simulation
-- step ("Old>New": the Transform the last step applied, and the one written since), and where a Motor6D's CurrentAngle turns its arm
-- between a Transform write and that step. Each line: the arm beside its base, C0 and C1 (place | turn, in thousandths), read at once,
-- and after the next step ("then").
-- parity: physics=on
local RunService = game:GetService("RunService")
local Count = 0
local function Part(Model, Name, Anchored)
	local New = Instance.new("Part")
	New.Name, New.CanCollide, New.Anchored, New.CFrame, New.Parent = Name, false, Anchored, CFrame.new(Count * 40, 900, 0), Model
	return New
end
local function Rounded(...)
	local Out = {}
	for _, Value in { ... } do
		table.insert(Out, tostring(math.round(Value * 1000) / 1000 + 0))
	end
	return table.concat(Out, " ")
end
local function Frame(At)
	local Turn = Rounded(At:ToEulerAnglesXYZ())
	return Rounded(At.X, At.Y, At.Z) .. (if Turn == "0 0 0" then "" else " | " .. Turn)
end
local function Rig(Setup)
	Count += 1
	local Model = Instance.new("Model")
	local Base, Arm = Part(Model, "Base", not Setup.Free), Part(Model, "Arm", false)
	local Joint = Instance.new(Setup.Class or "Motor6D")
	Joint.Part0, Joint.Part1 = if Setup.Swapped then Arm else Base, if Setup.Swapped then Base else Arm
	Joint.Name, Joint.Parent = "Joint", Base
	local Hand
	if Setup.Hand then
		Hand = Part(Model, "Hand", false)
		local Wrist = Instance.new("Weld")
		Wrist.C0, Wrist.Part0, Wrist.Part1, Wrist.Parent = CFrame.new(0, -2, 0), Arm, Hand, Arm
	end
	Model.Parent = workspace
	return { Model = Model, Base = Base, Arm = Arm, Joint = Joint, Hand = Hand }
end
local function Say(One)
	local Hand = if One.Hand then `, hand {Frame(One.Base.CFrame:ToObjectSpace(One.Hand.CFrame))}` else ""
	return `arm {Frame(One.Base.CFrame:ToObjectSpace(One.Arm.CFrame))}, c0 {Frame(One.Joint.C0)}, c1 {Frame(One.Joint.C1)}{Hand}`
end
local function Case(Name, Setup, Body)
	local One = Rig(Setup)
	if Setup.C0 then
		One.Joint.C0 = Setup.C0
	end
	if Setup.Angle then
		One.Joint.CurrentAngle = Setup.Angle
	end
	if Setup.Old then
		One.Joint.Transform = Setup.Old
	end
	RunService.PostSimulation:Wait()
	RunService.Heartbeat:Wait()
	Body(One, One.Joint)
	local Now = Say(One)
	RunService.PostSimulation:Wait()
	print(`{Name}: {Now} then {Say(One)}`)
	One.Model:Destroy()
end

local X5, Up3 = CFrame.new(5, 0, 0), CFrame.new(0, 3, 0)
local Turn, Tilt = CFrame.Angles(0, 0.6, 0), CFrame.Angles(0.3, 0, 0)
local Pairs = {
	{ "none>none" },
	{ "x5>none", X5 },
	{ "turn>none", Turn },
	{ "none>up3", nil, Up3 },
	{ "none>tilt", nil, Tilt },
	{ "x5>up3", X5, Up3 },
	{ "x5>tilt", X5, Tilt },
	{ "turn>up3", Turn, Up3 },
	{ "turn>tilt", Turn, Tilt },
}
local Writes = {
	{ "arm Position", function(One)
		One.Arm.Position += Vector3.new(0, 0, 4)
	end },
	{ "arm Orientation", function(One)
		One.Arm.Orientation = Vector3.new(0, 0, 30)
	end },
	{ "arm Rotation", function(One)
		One.Arm.Rotation = Vector3.new(0, 0, 30)
	end },
	{ "base Position", function(One)
		One.Base.Position += Vector3.new(0, 0, 4)
	end },
}
for _, Write in Writes do
	local Name, Do = Write[1], Write[2]
	for _, Pair in Pairs do
		Case(`{Pair[1]}, {Name}`, { Old = Pair[2] }, function(One, Joint)
			-- (">none": no Transform waits)
			if Pair[3] then
				Joint.Transform = Pair[3]
			end
			Do(One)
		end)
	end
	Case(`x5>up3, {Name} first`, { Old = X5 }, function(One, Joint)
		Do(One)
		Joint.Transform = Up3
	end)
	Case(`x5>up3, {Name} twice`, { Old = X5 }, function(One, Joint)
		Joint.Transform = Up3
		Do(One)
		Do(One)
	end)
	Case(`x5>up3, {Name}, C0 z2`, { Old = X5, C0 = CFrame.new(0, 0, 2) }, function(One, Joint)
		Joint.Transform = Up3
		Do(One)
	end)
	Case(`x5>up3, {Name}, arm Part0`, { Old = X5, Swapped = true }, function(One, Joint)
		Joint.Transform = Up3
		Do(One)
	end)
end
-- (what hangs below the arm, a rig with nothing anchored, and a legacy Motor turned by its angle)
for _, Write in Writes do
	local Name, Do = Write[1], Write[2]
	Case(`x5, {Name}, a hand below`, { Old = X5, Hand = true }, Do)
	Case(`x5, {Name}, free base`, { Old = X5, Free = true }, Do)
	Case(`Motor turned, {Name}`, { Class = "Motor", Angle = 0.4 }, Do)
	Case(`Motor turned, {Name}, C0 x2`, { Class = "Motor", Angle = 0.4, C0 = CFrame.new(2, 0, 0) }, Do)
	Case(`Motor turned, {Name}, arm Part0`, { Class = "Motor", Angle = 0.4, Swapped = true }, Do)
end

local function BaseMoved(One)
	One.Base.CFrame += Vector3.new(0, 0, 7)
end
Case("angle, base moved", { Angle = 0.4 }, BaseMoved)
Case("angle, written", { Angle = 0.4 }, function(_, Joint)
	Joint.Transform = X5
end)
Case("angle, written, base moved", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	BaseMoved(One)
end)
Case("angle, written, C0", { Angle = 0.4 }, function(_, Joint)
	Joint.Transform = X5
	Joint.C0 = Up3
end)
Case("angle, written, rig out and back", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	One.Model.Parent = nil
	One.Model.Parent = workspace
end)
Case("angle, written, disabled and enabled", { Angle = 0.4 }, function(_, Joint)
	Joint.Transform = X5
	Joint.Enabled = false
	Joint.Enabled = true
end)
Case("angle, written as it was, base moved", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = CFrame.identity
	BaseMoved(One)
end)
Case("angle, written and back, base moved", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	Joint.Transform = CFrame.identity
	BaseMoved(One)
end)
Case("angle, written, reset, base moved", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	Joint:ResetPropertyToDefault("Transform")
	BaseMoved(One)
end)
Case("applied, angle written, base moved", { Old = X5 }, function(One, Joint)
	Joint.CurrentAngle = 0.4
	BaseMoved(One)
end)
Case("written, angle written, base moved", {}, function(One, Joint)
	Joint.Transform = X5
	Joint.CurrentAngle = 0.4
	BaseMoved(One)
end)
-- (an angle written while a Transform waits)
Case("written, angle written", {}, function(_, Joint)
	Joint.Transform = X5
	Joint.CurrentAngle = 0.4
end)
Case("written, angle written as it was, base moved", {}, function(One, Joint)
	Joint.Transform = X5
	Joint.CurrentAngle = 0
	BaseMoved(One)
end)
Case("x5>up3, angle written, base moved", { Old = X5 }, function(One, Joint)
	Joint.Transform = Up3
	Joint.CurrentAngle = 0.4
	BaseMoved(One)
end)
Case("angle, written, another angle written, base moved", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	Joint.CurrentAngle = 0.8
	BaseMoved(One)
end)
Case("angle, written, another angle written, C0", { Angle = 0.4 }, function(_, Joint)
	Joint.Transform = X5
	Joint.CurrentAngle = 0.8
	Joint.C0 = Up3
end)
Case("angle, written, arm Position", { Angle = 0.4 }, function(One, Joint)
	Joint.Transform = X5
	One.Arm.Position += Vector3.new(0, 0, 4)
end)
Case("angle, written outside, back 3 steps later, base moved", { Angle = 0.4 }, function(One, Joint)
	One.Model.Parent = nil
	Joint.Transform = X5
	for _ = 1, 3 do
		RunService.PostSimulation:Wait()
	end
	RunService.Heartbeat:Wait()
	One.Model.Parent = workspace
	BaseMoved(One)
end)
