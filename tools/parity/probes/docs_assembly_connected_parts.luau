-- GetConnectedParts: rigid joints only (WeldConstraint, Weld, Motor6D), recursive returning the whole rigidly joined set,
-- a HingeConstraint not counted. Fresh parts A-B (WeldConstraint), B-C (Weld), C-D (Motor6D), D-E (hinge); A, E anchored.
local Made = {}
local function Part(Name)
	local Made1 = Instance.new("Part")
	Made1.Name = Name
	Made1.Size = Vector3.new(1, 1, 1)
	Made1.Anchored = Name == "A" or Name == "E"
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(1000 + #Made * 4, 200, 0)
	Made1.Parent = workspace
	table.insert(Made, Made1)
	return Made1
end
local function Has(List, Part)
	return table.find(List, Part) ~= nil
end
local A, B, C, D, E = Part("A"), Part("B"), Part("C"), Part("D"), Part("E")
local W = Instance.new("WeldConstraint")
W.Part0, W.Part1, W.Parent = A, B, A
local Classic = Instance.new("Weld")
Classic.Part0, Classic.Part1, Classic.Parent = B, C, B
local Motor = Instance.new("Motor6D")
Motor.Part0, Motor.Part1, Motor.Parent = C, D, C
local A0, A1 = Instance.new("Attachment"), Instance.new("Attachment")
A0.Parent, A1.Parent = D, E
local Hinge = Instance.new("HingeConstraint")
Hinge.Attachment0, Hinge.Attachment1, Hinge.Parent = A0, A1, D

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetConnectedParts: "Returns a table of parts connected to the object by any kind of rigid joint."
local Direct = A:GetConnectedParts()
print("A direct: B", Has(Direct, B))
local FromB = B:GetConnectedParts(false)
print("B direct: A", Has(FromB, A), "C", Has(FromB, C))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetConnectedParts: "This only applies to the following joint types: Weld, Snap, ManualWeld, Motor, Motor6D, WeldConstraint"
local FromD = D:GetConnectedParts()
print("D direct: C", Has(FromD, C), "E (hinge)", Has(FromD, E))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetConnectedParts: "If recursive is true this function will return all of the parts in the assembly rigidly connected to the BasePart."
local All = A:GetConnectedParts(true)
print("A recursive: B", Has(All, B), "C", Has(All, C), "D", Has(All, D), "E (hinge)", Has(All, E))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetConnectedParts: "If recursive is true, includes all parts in the assembly."
print("A recursive includes A:", Has(All, A))

for _, Each in Made do
	Each:Destroy()
end
