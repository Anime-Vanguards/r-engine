-- The last float32 digits of a part a joint holds, where the joint puts it a float step from where it is: a Weld, a Motor6D, a
-- ManualWeld, a WeldConstraint and a RigidConstraint made between a turned part and one beside it, near the origin and far from
-- it, with the turned part as either end, anchored or not. Every CFrame is read before the joint, right after it, a frame later,
-- after the root is written the CFrame it has, after the held part is, and after the pair moves.
-- members: JointInstance.C0, BasePart.CFrame
-- parity: physics=on
P.sync()
local Gravity = workspace.Gravity
workspace.Gravity = 0
local function Digits(Part)
	return P.f32s(Part.CFrame:GetComponents())
end
local function Place(Part)
	return P.f32s(Part.Position.X, Part.Position.Y, Part.Position.Z)
end
local function MakePart(Name, Size, Frame, Anchored)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.CanCollide, Part.Anchored, Part.CFrame = Name, Size, false, Anchored, Frame
	Part.Parent = workspace
	return Part
end
local function Joint(Kind, A, B)
	if Kind == "WeldConstraint" then
		local Weld = Instance.new("WeldConstraint")
		Weld.Part0, Weld.Part1 = A, B
		Weld.Parent = A
		return Weld
	elseif Kind == "RigidConstraint" then
		local First, Second = Instance.new("Attachment"), Instance.new("Attachment")
		First.CFrame = A.CFrame:ToObjectSpace(B.CFrame)
		First.Parent, Second.Parent = A, B
		local Rigid = Instance.new("RigidConstraint")
		Rigid.Attachment0, Rigid.Attachment1 = First, Second
		Rigid.Parent = A
		return Rigid
	end
	local Weld = Instance.new(Kind)
	Weld.Part0, Weld.Part1, Weld.C0 = A, B, A.CFrame:ToObjectSpace(B.CFrame)
	Weld.Parent = A
	return Weld
end
local Turn = CFrame.fromEulerAnglesXYZ(0.3, 0.5, 0.7)
for _, Kind in { "Weld", "Motor6D", "ManualWeld", "WeldConstraint", "RigidConstraint" } do
	for Index, At in { Vector3.zero, Vector3.new(310, 60, 40), Vector3.new(4010, 620, 1600) } do
		for _, Case in { "turned first", "turned second", "turned first, anchored", "turned second, anchored" } do
			local Anchored = string.find(Case, "anchored", 1, true) ~= nil
			local First = string.find(Case, "first", 1, true) ~= nil
			local Turned = MakePart("Turned", Vector3.new(2, 4, 6), CFrame.new(At) * Turn, Anchored)
			local Tip = MakePart("Tip", Vector3.one, CFrame.new(At + Vector3.new(2, 1, 0)), false)
			local Name = `{Kind} {Index} {Case}`
			if Index == 2 then
				print(Name, "before", Digits(Turned), Digits(Tip))
			end
			local Made = if First then Joint(Kind, Turned, Tip) else Joint(Kind, Tip, Turned)
			print(Name, "joined", Place(Turned), Place(Tip))
			if Index == 2 then
				print(Name, "joined turned", Digits(Turned))
				print(Name, "joined tip", Digits(Tip))
			end
			task.wait()
			print(Name, "a frame later", Place(Turned), Place(Tip))
			Turned.CFrame = Turned.CFrame
			print(Name, "turned part written", Place(Turned), Place(Tip))
			Tip.CFrame = Tip.CFrame
			print(Name, "tip written", Place(Turned), Place(Tip))
			Turned.CFrame += Vector3.new(0, 16, 0)
			print(Name, "moved up", Place(Turned), Place(Tip))
			Tip.CFrame = CFrame.new(At + Vector3.new(2, 1, 0))
			print(Name, "tip put back", Place(Turned), Place(Tip))
			Made:Destroy()
			print(Name, "joint gone", Place(Turned), Place(Tip))
			Turned:Destroy()
			Tip:Destroy()
		end
	end
end
workspace.Gravity = Gravity
