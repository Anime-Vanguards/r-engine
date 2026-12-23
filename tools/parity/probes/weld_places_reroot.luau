-- Which parts of an assembly move by a float step when its root changes or a joint is written (src/world/joints.rs settle): a chain
-- of four parts, turned at random, one of them put a float step from where its joint has it by a CFrame write; its root cut off,
-- a part anchored and freed, a bigger part joined, a RootPriority, a joint's own C0 and Enabled. "same" for a part that didn't move.
P.sync()
workspace.Gravity = 0
local Dice = Random.new(77)
local function Number(Most)
	return Dice:NextNumber(-Most, Most)
end
local function Place(Most)
	return CFrame.new(Number(Most), Number(Most), Number(Most)) * CFrame.Angles(Number(3), Number(1.5), Number(3))
end
local function Part(Size, At)
	local Made = Instance.new("Part")
	Made.Size = Vector3.one * Size
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.CFrame = At
	Made.Parent = workspace
	return Made
end
local function Weld(A, B, C0)
	local Joint = Instance.new("Weld")
	Joint.C0, Joint.C1 = C0, Place(1)
	Joint.Part0, Joint.Part1 = A, B
	Joint.Parent = A
	return Joint
end
for _, Scale in { 10, 1000 } do
	for Index = 1, 3 do
		local Label = Scale .. " " .. Index
		local R = Part(6, Place(Scale))
		local A, B, C = Part(4, R.CFrame), Part(2, R.CFrame), Part(1, R.CFrame)
		local Parts = { R, A, B, C }
		local Names = { "R", "A", "B", "C", "D" }
		local At = {}
		local function Show(Step)
			local Out = {}
			for I, Each in Parts do
				local Now = Each.CFrame
				table.insert(Out, Names[I] .. " " .. (if At[I] == Now then "same" else P.f32s(Now:GetComponents())))
				At[I] = Now
			end
			print(Label, Step, "root", Names[table.find(Parts, R.AssemblyRootPart) or 0], Names[table.find(Parts, B.AssemblyRootPart) or 0], "|", table.concat(Out, " | "))
		end
		local RA, AB, BC = Weld(R, A, Place(4)), Weld(A, B, Place(4)), Weld(B, C, Place(4))
		Show("linked")
		B.CFrame = Place(Scale)
		Show("B written")
		RA.Enabled = false
		Show("R cut off")
		RA.Enabled = true
		Show("R back")
		B.CFrame = Place(Scale)
		Show("B written again")
		C.Anchored = true
		Show("C anchored")
		C.Anchored = false
		Show("C freed")
		B.CFrame = Place(Scale)
		Show("B written a third time")
		local D = Part(8, Place(Scale))
		table.insert(Parts, D)
		local CD = Weld(C, D, Place(4))
		Show("bigger joined")
		CD.Enabled = false
		Show("bigger left")
		D.Parent = nil
		table.remove(Parts)
		B.CFrame = Place(Scale)
		Show("B written a fourth time")
		A.RootPriority = 5
		Show("A first")
		A.RootPriority = 0
		Show("A last")
		B.CFrame = Place(Scale)
		Show("B written a fifth time")
		AB.Enabled = false
		Show("B cut off")
		AB.Enabled = true
		Show("B back")
		B.CFrame = Place(Scale)
		Show("B written a sixth time")
		BC.C0 = Place(4)
		Show("C's C0")
		B.CFrame = Place(Scale)
		Show("B written a seventh time")
		RA.C0 = Place(4)
		Show("A's C0")
		B.CFrame = Place(Scale)
		Show("B written an eighth time")
		R.Anchored = true
		Show("R anchored")
		R.Anchored = false
		Show("R freed")
		B.Size += Vector3.one
		Show("B resized")
		B.Massless = true
		Show("B massless")
		for _, Each in Parts do
			Each:Destroy()
		end
		D:Destroy()
	end
end
