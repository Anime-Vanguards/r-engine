-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- Who makes a player's character jump off an anchored Seat, or from the floor: its client, whichever side sets Jump. The client gives
-- its copy of the Humanoid a JumpPower of 80, the server's stays 50, and both sides see the root above Y = 15: 50 takes it to about 10,
-- 80 to about 21. The server has it as the player's in the frame the SeatWeld goes, and its own Jump is off at the first Heartbeat its
-- copy's root is above Y = 8 (the floor is at 0), so a second one works too. Beside it the ways off the seat without a jump: Sit off, and the SeatWeld destroyed.
-- members: Humanoid.Jump, Humanoid.JumpPower, Humanoid.Sit, BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- { what happens, whether on a seat }
local CASES = {
	{ "the client's Jump", true },
	{ "the server's Jump", true },
	{ "the server's Sit off", true },
	{ "the SeatWeld destroyed", true },
	{ "the client's Jump", false },
	{ "the server's Jump", false },
	{ "the server's second Jump", false },
}
local function Title(Case)
	return `{if Case[2] then "on a Seat" else "standing"}, {Case[1]}`
end
-- (a JumpPower of 50 takes the root up to about 10 studs, one of 80 to about 21)
local function Watch(Root, Humanoid, Each)
	local Top, Jump = 0, nil
	local Loop = Heartbeat:Connect(function()
		Top = math.max(Top, Root.Position.Y)
		if Top > 8 and Jump == nil then
			Jump = Humanoid.Jump
		end
		if Each then
			Each()
		end
	end)
	return function()
		Loop:Disconnect()
		return if Top > 8 then `rose by the client's JumpPower {Top > 15}, Jump {Jump} on the way up` else "stayed down"
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local function Owner(Part)
	local Ok, Who = pcall(Part.GetNetworkOwner, Part)
	if not Ok then
		return "none"
	end
	return (if Who == Player then "player" elseif Who == nil then "server" else "other") .. (if Part:GetNetworkOwnershipAuto() then " (automatic)" else "")
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(200, 1, 200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
local Root, Humanoid = Player.Character:WaitForChild("HumanoidRootPart"), Player.Character:WaitForChild("Humanoid")
P.meet("loaded")
while Owner(Root) ~= "player (automatic)" do
	Heartbeat:Wait()
end
for Index, Case in CASES do
	local Seat, Loose
	if Case[2] then
		Seat = Instance.new("Seat")
		Seat.Name, Seat.Size, Seat.Position, Seat.Anchored, Seat.Parent = "Seat" .. Index, V(4, 1, 4), V(20 * Index, 0.5, 0), true, workspace
		Hold(0.3)
		Seat:Sit(Humanoid)
	end
	Hold(1)
	local Sat = Humanoid.SeatPart ~= nil and Humanoid.SeatPart == Seat
	local Rose = Watch(Root, Humanoid, function()
		if Seat and not Loose and not Seat:FindFirstChild("SeatWeld") then
			Loose = Owner(Root)
		end
	end)
	P.meet("go " .. Index)
	Hold(0.2)
	if Case[1] == "the server's Sit off" then
		Humanoid.Sit = false
	elseif Case[1] == "the SeatWeld destroyed" then
		Seat.SeatWeld:Destroy()
	elseif Case[1] ~= "the client's Jump" then
		Humanoid.Jump = true
	end
	Hold(1.3)
	print(`{Title(Case)}: {if Case[2] then `sat {Sat}, loose {Loose}, ` else ""}{Rose()}, Jump {Humanoid.Jump} at the end, sits {Humanoid.Sit}`)
	P.meet("done " .. Index)
	if Seat then
		Seat:Destroy()
	end
end
--- client
local Player = P.player()
P.meet("ready")
P.meet("loaded")
local Character = Player.Character or Player.CharacterAdded:Wait()
local Root, Humanoid = Character:WaitForChild("HumanoidRootPart"), Character:WaitForChild("Humanoid")
Humanoid.UseJumpPower, Humanoid.JumpPower = true, 80
for Index, Case in CASES do
	P.meet("go " .. Index)
	local Rose = Watch(Root, Humanoid)
	Hold(0.2)
	if Case[1] == "the client's Jump" then
		-- (after PreRender, where the player's own control script sets Jump)
		RunService.PreAnimation:Wait()
		Humanoid.Jump = true
	end
	Hold(1.2)
	print(`{Title(Case)}: {Rose()}, Jump {Humanoid.Jump} at the end, sits {Humanoid.Sit}`)
	P.meet("done " .. Index)
end
