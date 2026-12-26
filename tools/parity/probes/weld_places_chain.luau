-- After weld_places_pivots.luau: which parts of a new assembly a read of one part's place puts in place. Parts are joined just now, one
-- of them is read, and then every joint goes. A part that was placed stands where its joint held it, another one where it stood before.
P.sync()
workspace.Gravity = 0
local At = 0
local function Made(Name, Size, Z)
	local Part = Instance.new("Part")
	Part.Name, Part.CanCollide, Part.Size, Part.Position = Name, false, Vector3.one * Size, Vector3.new(At, 50, Z)
	Instance.new("Attachment").Parent = Part
	Part.Parent = workspace
	return Part
end
-- each part's parent in the tree; the first is the root, and part n stood at 20 n before
local Trees = {
	{ "a chain of five", { 0, 1, 2, 3, 4 } },
	{ "two arms of two", { 0, 1, 2, 1, 4 } },
}
local Reads = {
	{ "CFrame", function(Part) return Part.CFrame end },
	{ "GetPivot", function(Part) return Part:GetPivot() end },
	{ "an attachment's WorldPosition", function(Part) return Part.Attachment.WorldPosition end },
	{ "a clone", function(Part) return Part:Clone() end },
}
for _, Tree in Trees do
	for _, Read in Reads do
		for Which = 1, 5 do
			At += 40
			local Parts, Joints = {}, {}
			for Index = 1, 5 do
				Parts[Index] = Made(`P{Index}`, if Index == 1 then 4 else 2, Index * 20)
			end
			for Index = 2, 5 do
				local Joint = Instance.new("Weld")
				Joint.Part0, Joint.Part1, Joint.C0 = Parts[Tree[2][Index]], Parts[Index], CFrame.new(0, 0, 3)
				Joint.Parent = Parts[1]
				Joints[Index - 1] = Joint
			end
			Read[2](Parts[Which])
			for Index = 4, 1, -1 do
				Joints[Index].Enabled = false
			end
			local Placed = {}
			for Index = 2, 5 do
				table.insert(Placed, if Parts[Index].Position.Z == Index * 20 then "-" else tostring(Index))
			end
			print(`{Tree[1]}, {Read[1]} of part {Which}: placed`, table.concat(Placed, " "))
		end
	end
end
