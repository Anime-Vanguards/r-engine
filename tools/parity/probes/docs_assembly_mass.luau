-- Mass as density times volume, GetMass, AssemblyMass as the sum of the assembly's parts, and Massless parts adding
-- nothing unless they are the root. Fresh block parts with integer densities, so every mass is a whole number.
local Made = {}
local function Part(Size, Density)
	local Made1 = Instance.new("Part")
	Made1.Size = Size
	Made1.CustomPhysicalProperties = PhysicalProperties.new(Density, 0.5, 0.5)
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(700 + #Made * 10, 200, 0)
	Made1.Parent = workspace
	table.insert(Made, Made1)
	return Made1
end
local function Weld(A, B)
	local W = Instance.new("WeldConstraint")
	W.Part0 = A
	W.Part1 = B
	W.Parent = A
	return W
end
local Cube2 = Vector3.new(2, 2, 2)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Mass: "Mass is a read-only property that describes the product of a part's volume and density."
local Single = Part(Cube2, 1)
print("2x2x2 density 1 Mass:", P.num(Single.Mass))
local Other = Part(Vector3.new(2, 3, 4), 0.5)
print("2x3x4 density 0.5 Mass:", P.num(Other.Mass))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetMass: "GetMass returns the value of the read-only Mass property."
print("GetMass equals Mass:", Other:GetMass() == Other.Mass, P.num(Other:GetMass()))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#Density: "Acceptable range is 0.0001 to 100.0 and values outside this range will be clamped."
local Dense = Part(Vector3.new(1, 1, 1), 1000)
print("1x1x1 density 1000 Mass:", P.num(Dense.Mass))

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyMass: "The sum of the mass of all the BaseParts in this part's assembly."
print("lone part AssemblyMass:", P.num(Single.AssemblyMass))
local A, B = Part(Cube2, 1), Part(Cube2, 2)
Weld(A, B)
print("welded 8 + 16 AssemblyMass:", P.num(A.AssemblyMass), P.num(B.AssemblyMass))

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyMass: "Parts that are Massless and are not the assembly's root part will not contribute to the AssemblyMass."
B.Massless = true
print("Massless non-root part dropped:", P.num(A.AssemblyMass), "root is A:", A.AssemblyRootPart == A)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Mass: "the product of a part's volume and density"
-- (Studio: 0 while it is massless and not the root)
print("Massless part's own Mass:", P.num(B.Mass))

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Massless: "If the part is its own root part according to AssemblyRootPart, this will be ignored for that part"
local Lone = Part(Cube2, 3)
Lone.Massless = true
print("lone Massless part AssemblyMass:", P.num(Lone.AssemblyMass))
local C, D = Part(Cube2, 1), Part(Cube2, 2)
C.Massless, D.Massless = true, true
D.RootPriority = 1
Weld(C, D)
print("all Massless, root D (16) only:", D.AssemblyRootPart == D, P.num(C.AssemblyMass))

for _, Each in Made do
	Each:Destroy()
end
