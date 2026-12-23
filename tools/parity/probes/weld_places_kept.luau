-- Whether a joint moves the parts it joins by a float step (src/world/joints.rs settle): a WeldConstraint and a Weld between two
-- turned parts, near the world's zero and far from it: linked, its anchored part freed, switched off and on, the part that isn't the
-- root moved, and another part joined on. "same" for a part that is where it was before that step.
P.sync()
workspace.Gravity = 0
local Dice = Random.new(1223)
local function Number(Most)
	return Dice:NextNumber(-Most, Most)
end
local function Turn()
	return CFrame.Angles(Number(3), Number(1.5), Number(3))
end
local function Part(Size, At)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.Anchored = true
	Made.CFrame = At
	Made.Parent = workspace
	return Made
end
local function Text(At)
	return P.f32s(At:GetComponents())
end
for _, Kind in { "WeldConstraint", "Weld" } do
	for _, Scale in { 10, 300, 8000 } do
		for Index = 1, 4 do
			local From = CFrame.new(Number(Scale), Number(Scale), Number(Scale)) * Turn()
			local A = Part(Vector3.new(4, 4, 4), From)
			local B = Part(Vector3.new(1, 1, 2), From * CFrame.new(Number(4), Number(4), Number(4)) * Turn())
			local Label = Kind .. " " .. Scale .. " " .. Index
			local AtA, AtB = A.CFrame, B.CFrame
			print(Label, "start", Text(AtA), "|", Text(AtB))
			local function Show(Step)
				local NowA, NowB = A.CFrame, B.CFrame
				print(Label, Step, if NowA == AtA then "same" else Text(NowA), "|", if NowB == AtB then "same" else Text(NowB))
				AtA, AtB = NowA, NowB
			end
			B.Anchored = false
			local Joint = Instance.new(Kind)
			if Kind == "Weld" then
				Joint.C0 = AtA:ToObjectSpace(AtB)
			end
			Joint.Part0, Joint.Part1 = A, B
			Joint.Parent = A
			Show("linked")
			A.Anchored = false
			Show("freed")
			Joint.Enabled = false
			Show("off")
			Joint.Enabled = true
			Show("on")
			B.CFrame = AtB * CFrame.new(1.25, -0.5, 3) * CFrame.Angles(0.3, 0.2, 0.1)
			Show("moved")
			local C = Part(Vector3.new(1, 1, 1), AtA * CFrame.new(0, 3, 0))
			C.Anchored = false
			local Other = Instance.new("Weld")
			Other.C0 = CFrame.new(0, 3, 0)
			Other.Part0, Other.Part1 = A, C
			Other.Parent = A
			Show("another joined")
			Other.Enabled = false
			Show("another left")
			A.CFrame = AtA * CFrame.new(-2, 1, 0.75)
			Show("root moved")
			A:Destroy()
			B:Destroy()
			C:Destroy()
		end
	end
end
