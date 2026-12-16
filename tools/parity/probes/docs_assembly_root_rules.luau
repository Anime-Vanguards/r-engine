-- Which part the docs say roots an assembly: an anchored part always, then Massless false, then higher RootPriority, then
-- the larger part; a part outside the Workspace has no root. Parts are fresh, welded with WeldConstraints, no collisions.
local Made = {}
local function Part(Name, Size, Anchored)
	local Made1 = Instance.new("Part")
	Made1.Name = Name
	Made1.Size = Size
	Made1.Anchored = Anchored or false
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(500 + #Made * 20, 200, 0)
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
local Small, Big = Vector3.new(1, 1, 1), Vector3.new(4, 4, 4)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyRootPart: "If the part is not parented to the Workspace, this property will be nil."
local Loose = Part("Loose", Small)
print("outside workspace root is nil:", Loose.AssemblyRootPart == nil)

-- docs: https://create.roblox.com/docs/physics/assemblies#assembly-root-part: "An Anchored part will always be assigned as the root part."
local A1, B1 = Part("A1", Small, true), Part("B1", Big)
B1.RootPriority = 127
A1.Parent, B1.Parent = workspace, workspace
Weld(A1, B1)
print("anchored small part roots:", B1.AssemblyRootPart == A1, A1.AssemblyRootPart == A1)

-- docs: https://create.roblox.com/docs/physics/assemblies#assembly-root-part: "Parts with Massless set to false (default) take precedence."
local A2, B2 = Part("A2", Big), Part("B2", Small)
A2.Massless = true
A2.RootPriority = 127
A2.Parent, B2.Parent = workspace, workspace
Weld(A2, B2)
print("non-massless small part roots over massless big one:", A2.AssemblyRootPart == B2)

-- docs: https://create.roblox.com/docs/physics/assemblies#assembly-root-part: "Higher RootPriority values take precedence."
local A3, B3 = Part("A3", Big), Part("B3", Small)
B3.RootPriority = 1
A3.Parent, B3.Parent = workspace, workspace
Weld(A3, B3)
print("higher RootPriority small part roots:", A3.AssemblyRootPart == B3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyRootPart: "The root part can be changed by changing the RootPriority of the parts in the assembly."
A3.RootPriority = 2
print("raising the other part's RootPriority moves the root:", B3.AssemblyRootPart == A3)

-- docs: https://create.roblox.com/docs/physics/assemblies#assembly-root-part: "Precedence based on the part's size (largest face area)"
local A4, B4 = Part("A4", Small), Part("B4", Big)
A4.Parent, B4.Parent = workspace, workspace
Weld(A4, B4)
print("larger part roots:", A4.AssemblyRootPart == B4)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Massless: "Parts that are massless should never become an assembly root part unless all other parts in the assembly are also massless."
local A5, B5 = Part("A5", Big), Part("B5", Small)
A5.Massless, B5.Massless = true, true
B5.RootPriority = 5
A5.Parent, B5.Parent = workspace, workspace
Weld(A5, B5)
print("all massless: higher RootPriority roots:", A5.AssemblyRootPart == B5)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyRootPart: "Parts that all share the same AssemblyRootPart are in the same assembly."
local A6, B6 = Part("A6", Small), Part("B6", Small)
A6.Parent, B6.Parent = workspace, workspace
print("unwelded parts share a root:", A6.AssemblyRootPart == B6.AssemblyRootPart)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#RootPriority: "This property is an integer between -127 and 127"
local Range = Part("Range", Small)
pcall(function()
	Range.RootPriority = 500
end)
print("RootPriority after 500 in range:", Range.RootPriority >= -127 and Range.RootPriority <= 127)
pcall(function()
	Range.RootPriority = -500
end)
print("RootPriority after -500 in range:", Range.RootPriority >= -127 and Range.RootPriority <= 127)

for _, Each in Made do
	Each:Destroy()
end
