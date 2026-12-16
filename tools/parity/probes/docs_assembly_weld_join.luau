-- A WeldConstraint joining an unanchored part to an anchored one: one assembly rooted at the anchored part, Active,
-- grounded, listed by GetJoints; disabled or re-pointed it lets go; two anchored parts or a part outside the Workspace
-- leave it inactive. A classic Weld joins the same way. Fresh parts, no collisions.
local Made = {}
local function Part(Name, Anchored)
	local Made1 = Instance.new("Part")
	Made1.Name = Name
	Made1.Size = Vector3.new(1, 1, 1)
	Made1.Anchored = Anchored or false
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(800 + #Made * 4, 200, 0)
	Made1.Parent = workspace
	table.insert(Made, Made1)
	return Made1
end

local A, B, C = Part("A", true), Part("B"), Part("C")
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyRootPart: "Parts that all share the same AssemblyRootPart are in the same assembly."
print("before weld, B in A's assembly:", B.AssemblyRootPart == A)
local W = Instance.new("WeldConstraint")
W.Part0 = A
W.Part1 = B
W.Parent = A
-- docs: https://create.roblox.com/docs/physics/assemblies#anchoring-behavior: "When one of an assembly's parts is anchored, that part becomes the root part"
print("welded, B in A's assembly:", B.AssemblyRootPart == A)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Active: "True if the WeldConstraint is currently active in the world."
print("welded, Active:", W.Active)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#IsGrounded: "In an assembly that has an Anchored part, every other part is grounded."
print("welded, B grounded:", B:IsGrounded(), "C grounded:", C:IsGrounded())
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetJoints: "Returns an array of all Joints and Constraints connected to this part that are active in the simulation."
local Joints = B:GetJoints()
print("B joints:", #Joints, Joints[1] == W)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetRootPart: "Returns the base part of an assembly."
print("GetRootPart matches:", B:GetRootPart() == A)

-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Enabled: "The Enabled property of a WeldConstraint sets whether the constraint is active or not."
W.Enabled = false
print("disabled, Active:", W.Active, "B in A's assembly:", B.AssemblyRootPart == A, "B grounded:", B:IsGrounded())
W.Enabled = true
print("re-enabled, Active:", W.Active, "B in A's assembly:", B.AssemblyRootPart == A)

-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Part0: "If Part0 or Part1 are ever set to new parts, then the WeldConstraint will instantly link the new part. The old part will no longer be constrained."
W.Part1 = C
print("re-pointed, C in A's assembly:", C.AssemblyRootPart == A, "B in A's assembly:", B.AssemblyRootPart == A)

-- docs: https://create.roblox.com/docs/physics/assemblies#anchoring-behavior: "the WeldConstraint between the two assemblies deactivates, since you cannot have an active weld between two anchored assemblies."
local D, E = Part("D", true), Part("E", true)
local W2 = Instance.new("WeldConstraint")
W2.Part0 = D
W2.Part1 = E
W2.Parent = D
print("two anchored, Active:", W2.Active, "own roots:", D.AssemblyRootPart == D, E.AssemblyRootPart == E)

-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Active: "If the WeldConstraint or one of its parts is not in Workspace the weld will be inactive."
local F, G = Part("F", true), Part("G")
G.Parent = nil
local W3 = Instance.new("WeldConstraint")
W3.Part0 = F
W3.Part1 = G
W3.Parent = F
print("part outside workspace, Active:", W3.Active)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetJoints: "GetJoints() does not include that joint on either part"
print("part outside workspace, F joints:", #F:GetJoints())

-- docs: https://create.roblox.com/docs/reference/engine/classes/JointInstance#Enabled: "the joint will ensure that its two parts will be connected and behave according to joint type."
local H, I = Part("H", true), Part("I")
local Classic = Instance.new("Weld")
Classic.Part0 = H
Classic.Part1 = I
Classic.Parent = H
print("Weld, I in H's assembly:", I.AssemblyRootPart == H, "Active:", Classic.Active)

for _, Each in Made do
	Each:Destroy()
end
