-- The size multipliers the docs give for root selection: Seats and VehicleSeats highest, then parts named
-- HumanoidRootPart, then parts named Torso, against a plain part of the same size. Fresh anchored-free parts, welded.
local Made = {}
local function Make(Class, Name)
	local Made1 = Instance.new(Class)
	Made1.Name = Name
	Made1.Size = Vector3.new(2, 2, 2)
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(600 + #Made * 10, 200, 0)
	table.insert(Made, Made1)
	return Made1
end
local function Pair(ClassA, NameA, ClassB, NameB)
	local A, B = Make(ClassA, NameA), Make(ClassB, NameB)
	A.Parent, B.Parent = workspace, workspace
	local W = Instance.new("WeldConstraint")
	W.Part0 = A
	W.Part1 = B
	W.Parent = A
	return A, B
end

-- docs: https://create.roblox.com/docs/physics/assemblies#assembly-root-part: "Seats and VehicleSeats receive the highest multiplier, followed by parts named HumanoidRootPart, then parts named Torso."
local A, B = Pair("Part", "Plain", "Seat", "Seat")
print("Seat over plain part:", A.AssemblyRootPart == B)
A, B = Pair("Part", "Plain", "VehicleSeat", "VehicleSeat")
print("VehicleSeat over plain part:", A.AssemblyRootPart == B)
A, B = Pair("Part", "Plain", "Part", "HumanoidRootPart")
print("HumanoidRootPart over plain part:", A.AssemblyRootPart == B)
A, B = Pair("Part", "Plain", "Part", "Torso")
print("Torso over plain part:", A.AssemblyRootPart == B)
A, B = Pair("Part", "Torso", "Part", "HumanoidRootPart")
print("HumanoidRootPart over Torso:", A.AssemblyRootPart == B)
A, B = Pair("Part", "HumanoidRootPart", "Seat", "Seat")
print("Seat over HumanoidRootPart:", A.AssemblyRootPart == B)

for _, Each in Made do
	Each:Destroy()
end
