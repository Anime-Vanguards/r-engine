-- parity: physics=on project=stepping-adaptive
-- parity-page: physics group="Documented: stepping"
-- Workspace.PhysicsSteppingMethod at Enum.PhysicsSteppingMethod.Adaptive, set in the place because no script can set it: "The engine attempts to assign optimal simulation rates for individual assemblies of either 240 Hz, 120 Hz, or 60 Hz".
-- How long a step is shows in a fall from rest: a body that takes its new velocity before it moves, h at a time, falls g T (T + h) / 2 in a
-- time T, not g T T / 2, and its velocity says T. Each frame's fall is read so by itself, and the rates seen while the body falls slower
-- than 50 studs/s, at 100 to 200 and faster than 260 are printed for single bodies small, large, thrown and spinning, for a welded pair,
-- a hinged pair and a pair on a rope.
-- (studio_stepping_fixed, _adaptive and _default are this text with the place's setting changed)
local Gravity = workspace.Gravity
local function Block(X, Size, Velocity, Spin)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = CFrame.new(X, 400, 0)
	Made.CanCollide = false
	Made.Parent = workspace
	Made.AssemblyLinearVelocity = Velocity or Vector3.zero
	Made.AssemblyAngularVelocity = Spin or Vector3.zero
	return Made
end
local function Pair(X, Class)
	local A, B = Block(X), Block(X + 4)
	local Joint = Instance.new(Class)
	if Class == "WeldConstraint" then
		Joint.Part0, Joint.Part1 = A, B
	else
		local First, Second = Instance.new("Attachment"), Instance.new("Attachment")
		First.Position, Second.Position = Vector3.new(2, 0, 0), Vector3.new(-2, 0, 0)
		First.Parent, Second.Parent = A, B
		Joint.Attachment0, Joint.Attachment1 = First, Second
		if Class == "RopeConstraint" then
			Joint.Length = 6
		end
	end
	Joint.Parent = A
	return A
end
local Bodies = {
	{ "from rest", Block(0) },
	{ "large", Block(30, Vector3.new(20, 20, 20)) },
	{ "sideways at 20", Block(60, nil, Vector3.new(0, 0, 20)) },
	{ "sideways at 400", Block(90, nil, Vector3.new(0, 0, 400)) },
	{ "spinning at 5", Block(120, nil, nil, Vector3.new(0, 5, 0)) },
	{ "spinning at 60", Block(150, nil, nil, Vector3.new(0, 60, 0)) },
	{ "welded pair", Pair(180, "WeldConstraint") },
	{ "hinged pair", Pair(210, "HingeConstraint") },
	{ "roped pair", Pair(240, "RopeConstraint") },
}
print("a script's read", P.try(function()
	return (workspace :: any).PhysicsSteppingMethod
end))
-- the length of the steps in which a body that fell at Speed fell on by Distance in Time seconds
local function Rate(Distance, Speed, Time)
	local Step = 2 * (Distance - Speed * Time) / (Gravity * Time) - Time
	for _, Hertz in { 60, 120, 240 } do
		if math.abs(Step * Hertz - 1) < 0.2 then
			return Hertz .. " Hz"
		end
	end
	return if math.abs(Step) < 1 / 4800 then "no step seen" else "another"
end
local Bands = { { "slower than 50", 0, 50 }, { "at 100 to 200", 100, 200 }, { "faster than 260", 260, math.huge } }
local Last, Seen = {}, {}
for Index in Bodies do
	Last[Index] = { 400, 0 }
	Seen[Index] = { {}, {}, {} }
end
local Elapsed = 0
while Elapsed < 1.7 do
	Elapsed += game:GetService("RunService").PostSimulation:Wait()
	for Index, Body in Bodies do
		local Height, Speed = Body[2].AssemblyCenterOfMass.Y, -Body[2].AssemblyLinearVelocity.Y
		local Was = Last[Index]
		local Time = (Speed - Was[2]) / Gravity
		if Time > 0.0005 then
			for At, Band in Bands do
				if Was[2] >= Band[2] and Speed <= Band[3] then
					local Name = Rate(Was[1] - Height, Was[2], Time)
					if not table.find(Seen[Index][At], Name) then
						table.insert(Seen[Index][At], Name)
					end
				end
			end
			Last[Index] = { Height, Speed }
		end
	end
end
for Index, Body in Bodies do
	for At, Band in Bands do
		print(Body[1], "falling", Band[1], table.concat(Seen[Index][At], " and "))
	end
end
