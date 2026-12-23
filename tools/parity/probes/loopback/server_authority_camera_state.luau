-- parity: loopback project=server-authority
-- parity-page: networking group="Replication"
-- Player:GetCameraState in a place under Server Authority (places/server-authority): the keys and types of what it returns,
-- how its CFrame, FieldOfView and ViewportSize follow the local player's camera on the client, and what the server reads of
-- them once the client's camera has stood still for a while. No character comes, so the default camera script leaves the
-- camera where the probe puts it.
-- https://create.roblox.com/docs/reference/engine/classes/Player#GetCameraState
-- members: Player:GetCameraState
local STEPS = {
	{ "moved", CFrame.new(10, 20, 30), 70 },
	{ "turned", CFrame.new(-4, 12, 8) * CFrame.Angles(0, math.rad(90), 0), 70 },
	{ "narrowed", CFrame.new(-4, 12, 8) * CFrame.Angles(math.rad(-30), 0, 0), 40 },
	{ "back", CFrame.new(0, 50, 0) * CFrame.Angles(math.rad(-90), 0, 0), 90 },
}
local function Round(Value)
	return string.format("%.2f", math.round(Value * 100) / 100 + 0)
end
local function Place(Value)
	local Look = Value.LookVector
	return `({Round(Value.X)}, {Round(Value.Y)}, {Round(Value.Z)}) looking ({Round(Look.X)}, {Round(Look.Y)}, {Round(Look.Z)})`
end
local function Fields(State)
	local Names = {}
	for Name, Value in State do
		table.insert(Names, `{Name}: {typeof(Value)}`)
	end
	table.sort(Names)
	return table.concat(Names, ", ")
end
local function Show(Label, Player)
	local Ok, State = pcall(Player.GetCameraState, Player)
	if not Ok then
		print(`{Label}: error {P.err(State)}`)
	elseif type(State) ~= "table" then
		print(`{Label}: {typeof(State)}`)
	else
		print(`{Label}: {Place(State.CFrame)} field of view {Round(State.FieldOfView)}`)
	end
	return Ok and State or nil
end
--- server
local Player = P.player()
print(`AuthorityMode {workspace.AuthorityMode.Name}`)
P.meet("ready")
local First = Show("standing", Player)
if type(First) == "table" then
	print(`fields {Fields(First)}`)
end
P.meet("stood")
for _, Step in STEPS do
	P.meet(Step[1])
	task.wait(1)
	Show(Step[1], Player)
	P.meet(`{Step[1]} read`)
end
--- client
local Player = P.player()
local Camera = workspace.CurrentCamera
print(`AuthorityMode {workspace.AuthorityMode.Name}`)
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.new(1, 2, 3)
Camera.FieldOfView = 60
task.wait(1)
P.meet("ready")
local First = Show("standing", Player)
if type(First) == "table" then
	print(`fields {Fields(First)}`)
	print(`the camera's own size {First.ViewportSize == Camera.ViewportSize}`)
	print(`a new table each call {First ~= Player:GetCameraState()}`)
end
P.meet("stood")
for _, Step in STEPS do
	Camera.CFrame = Step[2]
	Camera.FieldOfView = Step[3]
	Show(`{Step[1]} at once`, Player)
	task.wait(0.5)
	Show(`{Step[1]} half a second on`, Player)
	P.meet(Step[1])
	P.meet(`{Step[1]} read`)
end
