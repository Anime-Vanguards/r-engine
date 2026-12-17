-- parity: loopback physics=on
-- BasePart:BindToCollisionSummaries as Roblox's reference states it (expected/loopback/docs_collision_summaries.txt names the
-- page): "Once per frame, after the simulation has stepped" the callback "receives an array of summaries" of the part's contacts,
-- each with the subscribed part as Part0, the other as Part1, a "Unit contact normal", the velocity of Part1 "relative to" Part0,
-- an Area and a Time; none for a part with CanCollide false, and none once the connection is disconnected
-- members: BasePart:BindToCollisionSummaries
--- server
P.player()
P.meet("ready")
local Origin = Vector3.new(3000, 2000, 0)
local function Block(Name, Size, Offset, Anchored)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Size = Size
	Part.Position = Origin + Offset
	Part.Anchored = Anchored
	Part.Parent = workspace
	if not Anchored then
		Part:SetNetworkOwner(nil)
	end
	return Part
end
local Floor = Block("DocsFloor", Vector3.new(40, 2, 40), Vector3.zero, true)
local Falling = Block("DocsFalling", Vector3.new(2, 2, 2), Vector3.new(0, 6, 0), false)
local Ghost = Block("DocsGhost", Vector3.new(2, 2, 2), Vector3.new(10, 6, 0), false)
Ghost.CanCollide = false
local First, GhostCalls, Calls = nil, 0, 0
local Connection = Falling:BindToCollisionSummaries(function(Summaries)
	Calls += 1
	First = First or Summaries
end)
Ghost:BindToCollisionSummaries(function()
	GhostCalls += 1
end)
local Ends = os.clock() + 5
while not First and os.clock() < Ends do
	task.wait()
end
print("called " .. tostring(First ~= nil))
local Summary = First and First[1]
print("array " .. tostring(type(Summary) == "table"))
Summary = if type(Summary) == "table" then Summary else {}
print("parts " .. tostring(Summary.Part0 == Falling) .. " " .. tostring(Summary.Part1 == Floor))
print("normal-unit " .. tostring(typeof(Summary.Normal) == "Vector3" and math.abs(Summary.Normal.Magnitude - 1) < 0.001))
print("floor-rises-relative " .. tostring(typeof(Summary.RelativeVelocity) == "Vector3" and Summary.RelativeVelocity.Y > 1))
print("point-on-floor " .. tostring(typeof(Summary.Point) == "Vector3" and math.abs(Summary.Point.Y - (Origin.Y + 1)) < 1))
print("numbers " .. type(Summary.Area) .. " " .. type(Summary.Time))
Connection:Disconnect()
local Before = Calls
for _ = 1, 10 do
	task.wait()
end
print("disconnected " .. tostring(First ~= nil and Calls == Before))
print("no-collide " .. tostring(First ~= nil and GhostCalls == 0))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
