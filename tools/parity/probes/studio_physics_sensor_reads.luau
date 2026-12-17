-- parity: physics=on
-- When a ControllerPartSensor with UpdateType OnRead works its outputs out again: after the parts around it change in the same frame, after one of its own properties or its parent changes, and after a frame.
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = if typeof(Place) == "CFrame" then Place else CFrame.new(Place)
	Made.Anchored = Anchored ~= false
	Made.Parent = workspace
	return Made
end
local function Sensor(Place, Mode, Distance, Size)
	local Root = Block(Place, Size or Vector3.new(2, 2, 1))
	local Made = Instance.new("ControllerPartSensor")
	Made.SensorMode = Mode
	Made.SearchDistance = Distance
	Made.UpdateType = Enum.SensorUpdateType.OnRead
	Made.Parent = Root
	return Made, Root
end
local RunService = game:GetService("RunService")
local Column = 0
-- a floor sensor of SearchDistance 5 on an anchored part, and where its floor goes: 2.5 under the part's centre
local function Make()
	Column += 1
	local Place = Vector3.new(Column * 40, 300, 0)
	local Made, Root = Sensor(Place, Enum.SensorMode.Floor, 5)
	return Made, Root, Place - Vector3.new(0, 3, 0)
end
local function Floor(Place)
	return Block(Place, Vector3.new(8, 1, 8))
end
local function Finds(Made)
	return Made.SensedPart ~= nil
end
do
	local Made, _, Under = Make()
	Floor(Under)
	print(`never read, its floor made right after it: finds it {Finds(Made)}`)
end
do
	local Made, _, Under = Make()
	Wait(0.1)
	Floor(Under)
	print(`never read, its floor made a tenth of a second later: finds it at once {Finds(Made)}`)
end
do
	local Made, _, Under = Make()
	local Before = Finds(Made)
	Wait(0.1)
	Floor(Under)
	print(`read ({Before}), then its floor made a tenth of a second later: finds it at once {Finds(Made)}`)
end
local function After(Name, Work)
	local Made, Root, Under = Make()
	Wait(0.1)
	local Before = Finds(Made)
	Floor(Under)
	local First = Finds(Made)
	Work(Made, Root)
	print(`read ({Before}), its floor made in the same frame: finds it {First}; after {Name}: {Finds(Made)}`)
end
After("nothing more", function() end)
After("SearchDistance written the value it has", function(Made)
	Made.SearchDistance = 5
end)
After("SearchDistance 6", function(Made)
	Made.SearchDistance = 6
end)
After("SensorMode ClassicFloor", function(Made)
	Made.SensorMode = Enum.SensorMode.ClassicFloor
end)
After("its part moved a hundredth of a stud", function(_, Root)
	Root.CFrame += Vector3.new(0, 0.01, 0)
end)
After("its part's Transparency 0.5", function(_, Root)
	Root.Transparency = 0.5
end)
After("a PostSimulation", function()
	RunService.PostSimulation:Wait()
end)
After("a PreSimulation", function()
	RunService.PreSimulation:Wait()
end)
After("a Heartbeat", function()
	RunService.Heartbeat:Wait()
end)
After("task.wait()", function()
	task.wait()
end)
After("task.defer", function()
	local Thread = coroutine.running()
	task.defer(Thread)
	coroutine.yield()
end)
do
	local Made, _, Under = Make()
	local Under = Floor(Under)
	Wait(0.1)
	local Before = Finds(Made)
	Under:Destroy()
	local First = Made.SensedPart
	RunService.PostSimulation:Wait()
	print(`its floor found ({Before}), then destroyed: SensedPart at once {First}, after a PostSimulation {Made.SensedPart}`)
end
do
	local Made, _, Place = Make()
	local Under = Floor(Place)
	Wait(0.1)
	local Before = Made.HitFrame.Position.Y - Place.Y
	Under.CFrame -= Vector3.new(0, 1, 0)
	local First = Made.HitFrame.Position.Y - Place.Y
	RunService.PostSimulation:Wait()
	print(`its floor's top read at {Num(Before, 2)}, then the floor moved 1 down: at once {Num(First, 2)}, after a PostSimulation {Num(Made.HitFrame.Position.Y - Place.Y, 2)}`)
end
do
	local Made, _, Under = Make()
	Made.UpdateType = Enum.SensorUpdateType.Manual
	Wait(0.1)
	local Before = Finds(Made)
	Floor(Under)
	Wait(0.1)
	local Kept = Finds(Made)
	Made.UpdateType = Enum.SensorUpdateType.OnRead
	print(`UpdateType Manual ({Before}), its floor made, a tenth of a second: {Kept}; UpdateType OnRead then: {Finds(Made)}`)
end
print("done")
