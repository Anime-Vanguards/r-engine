-- parity: loopback physics=on seconds=60
-- How soon after one side starts a body moving the other side's view of it moves (no expected file: Studio records it; the
-- reference names no delay). No character (CharacterAutoLoads off), Gravity 0, two free parts far from the spawn: one the
-- server owns (SetNetworkOwner(nil)), one the player owns (SetNetworkOwner(player)). Server to client: the server meets the
-- client, then writes its body's velocity; the client times, in game time (summed Heartbeat steps), from the meeting's arrival
-- until its view of that body has moved. Client to server: the client writes its body's velocity once the meeting reaches it;
-- the server times from its own meeting until its view has moved, which includes the meeting's trip to the client. Each prints
-- only whether it came within a quarter of a second (no line counts frames; the exact delay varies from take to take).
-- members: BasePart:SetNetworkOwner, BasePart.AssemblyLinearVelocity
local Heartbeat = game:GetService("RunService").Heartbeat
-- (this side's own game time, summed from each Heartbeat's step: no clock of the other side, no frame count)
local Elapsed = 0
local function Step()
	Elapsed += Heartbeat:Wait()
end
local function Now()
	return Elapsed
end
-- (game seconds from now until `Part` has moved in this side's view, at most `Limit`)
local function UntilMoved(Part, Limit)
	local From, Start = Part.Position, Now()
	while Part.Position == From and Now() - Start < Limit do
		Step()
	end
	return Now() - Start
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
P.meet("ready")
workspace.Gravity = 0
local function Part(Name, X)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.new(2, 2, 2)
	Made.Position = Vector3.new(X, 500, 0)
	Made.Parent = workspace
	return Made
end
local Servers, Clients = Part("MotionServers", 4000), Part("MotionClients", 4020)
Servers:SetNetworkOwner(nil)
Clients:SetNetworkOwner(Player)
task.wait(1)
P.meet("parts")
P.meet("server moves")
Servers.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
P.meet("client saw")
P.meet("client moves")
print("server saw the client's body move within a quarter of a second: " .. tostring(UntilMoved(Clients, 5) < 0.25))
print("the client's body is still the player's: " .. tostring(Clients:GetNetworkOwner() == Player))
P.meet("done")
Servers:Destroy()
Clients:Destroy()
workspace.Gravity = 196.2
--- client
P.meet("ready")
local Servers = workspace:WaitForChild("MotionServers", 30)
local Clients = workspace:WaitForChild("MotionClients", 30)
P.meet("parts")
P.meet("server moves")
print("client saw the server's body move within a quarter of a second: " .. tostring(UntilMoved(Servers, 5) < 0.25))
P.meet("client saw")
P.meet("client moves")
Clients.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
P.meet("done")
