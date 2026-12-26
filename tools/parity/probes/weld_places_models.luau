-- After weld_places_settled.luau: a model that holds only one of two joined parts is moved, or both of them are in it, and then the joint
-- goes with nothing reading either part. A holds B 3 studs off; B stood 13 off before the joint. "built" pairs were joined some frames
-- ago, "new" ones just now.
P.sync()
workspace.Gravity = 0
local At = 0
local Far = Vector3.new(0, 0, 100)
local function Pair(Inside)
	At += 40
	local M = Instance.new("Model")
	M.Parent = workspace
	local Set = { M = M }
	for Name, Z in { A = 0, B = 13 } do
		local Part = Instance.new("Part")
		Part.Name, Part.CanCollide, Part.Position = Name, false, Vector3.new(At, 50, Z)
		Part.Size = Vector3.one * (if Name == "A" then 4 else 2)
		Part.Parent = if string.find(Inside, Name) then M else workspace
		Set[Name] = Part
	end
	M.PrimaryPart = if string.find(Inside, "A") then Set.A else Set.B
	return Set
end
local function Join(Set)
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = Set.A, Set.B, CFrame.new(0, 0, 3), Set.A
	Set.J = Joint
end
local function Settle()
	for _ = 1, 4 do
		task.wait()
	end
end
local Moves = {
	{ "PivotTo", function(M) M:PivotTo(M:GetPivot() + Far) end },
	{ "TranslateBy", function(M) M:TranslateBy(Far) end },
	{ "SetPrimaryPartCFrame", function(M) M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame + Far) end },
	{ "ScaleTo", function(M) M:ScaleTo(2) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Far) end },
}
for _, Built in { true, false } do
	for _, Inside in { "A", "B", "AB" } do
		local Sets = {}
		for Index in Moves do
			Sets[Index] = Pair(Inside)
			if Built then
				Join(Sets[Index])
			end
		end
		Settle()
		for Index, Move in Moves do
			local Set = Sets[Index]
			if not Built then
				Join(Set)
			end
			Move[2](Set.M)
			Set.J.Enabled = false
			print(`{if Built then "built" else "new"}, a model of {Inside}, {Move[1]}, off: A {string.format("%.1f", Set.A.Position.Z)} B {string.format("%.1f", Set.B.Position.Z)}`)
		end
	end
end
-- a chain A, B, C of which the model holds the middle one, and one with a second assembly in the model
local Set = Pair("B")
Join(Set)
local C = Instance.new("Part")
C.Name, C.Size, C.CanCollide, C.Position, C.Parent = "C", Vector3.one, false, Vector3.new(At, 50, 60), workspace
local Second = Instance.new("Weld")
Second.Part0, Second.Part1, Second.C0, Second.Parent = Set.B, C, CFrame.new(0, 0, 3), Set.B
Settle()
Set.M:PivotTo(Set.M:GetPivot() + Far)
Second.Enabled = false
Set.J.Enabled = false
print("built, a model of the middle one of three, PivotTo, both off:", Set.A.Position.Z, Set.B.Position.Z, C.Position.Z)
