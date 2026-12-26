-- parity: loopback place=studio clients=3
-- What becomes of a rig (a Humanoid, a HumanoidRootPart, a Torso and a Head) that a script gives a joining player as its Character, at the join and 16
-- frames after it, while the join's own load waits for the avatar (Players.CharacterAutoLoads, src/services/players.rs). Recorded with the web: without
-- it such a load can be over sooner than 16 frames, and a row counts only where the script's rig is added first.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
--- server
local function Limb(Rig, Name, Size, At)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.CFrame = Name, Size, CFrame.new(At)
	Part.Parent = Rig
	return Part
end
local function Joint(Name, A, B)
	local Motor = Instance.new("Motor6D")
	Motor.Name, Motor.Part0, Motor.Part1 = Name, A, B
	Motor.C0 = A.CFrame:ToObjectSpace(B.CFrame)
	Motor.Parent = A
end
local function Rig(X)
	local M = Instance.new("Model")
	M.Name = "Mine"
	local Root = Limb(M, "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(X, 50, 0))
	local Torso = Limb(M, "Torso", Vector3.new(2, 2, 1), Vector3.new(X, 50, 0))
	local Head = Limb(M, "Head", Vector3.new(2, 1, 1), Vector3.new(X, 51.5, 0))
	Root.Anchored = true
	Joint("RootJoint", Root, Torso)
	Joint("Neck", Torso, Head)
	Instance.new("Humanoid").Parent = M
	M.PrimaryPart = Root
	M.Parent = workspace
	return M
end
local Rigs = {}
local function Give(Player)
	Rigs[Player] = Rig(Player.UserId * 20)
	Player.Character = Rigs[Player]
end
local function After(Frames)
	return function(Player)
		for _ = 1, Frames do
			RunService.Heartbeat:Wait()
		end
		Give(Player)
	end
end
local Cases = {
	{ "nothing written", function() end },
	{ "a rig at the join", Give },
	{ "a rig 16 frames after the join", After(16) },
}
local Rows = {}
Players.PlayerAdded:Connect(function(Player)
	local Case, Log, Came = Cases[Player.UserId], {}, false
	local function Note(Text)
		table.insert(Log, Text)
	end
	local function Whose(M)
		return if M.Name == "Mine" then "the script's" else "the engine's"
	end
	Player.CharacterAdded:Connect(function(M)
		Came = Came or M.Name ~= "Mine"
		Note("added " .. Whose(M))
	end)
	Player.CharacterRemoving:Connect(function(M) Note("removing " .. Whose(M)) end)
	Case[2](Player)
	Note("the write returned")
	-- (until the engine's character is there, or 20 s; then one second more, for whatever follows)
	local Until = os.clock() + 20
	while not Came and os.clock() < Until do
		task.wait()
	end
	task.wait(1)
	local Held, Mine = Player.Character, Rigs[Player]
	local Left = if not Mine then "" elseif Mine:IsDescendantOf(game) then "; the rig is still in the game" else "; the rig is out of the game"
	Rows[Player.UserId] = `{Case[1]}: {table.concat(Log, ", ")}; in the end: {if Held then Whose(Held) else "nil"}{Left}`
end)
P.players()
while not (Rows[1] and Rows[2] and Rows[3]) do
	task.wait()
end
P.meet("end")
for _, Row in Rows do
	print(Row)
end
--- client
P.meet("end")
