-- parity: loopback physics=on
-- parity-page: physics group="Studio: constraints"
-- What a joint holds and has come to rest, while something else comes into the Workspace far away or leaves it: how many parts are awake.
-- Two parts held by a BallSocketConstraint, whose attachments are in the parts or in other attachments of theirs, and a character whose
-- Humanoid does nothing (its shoulders' attachments are in attachments). The server's own, then a client's own.
-- members: Workspace:GetNumAwakeParts
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local V = Vector3.new
local function Two(Nested)
	return function(At)
		local Held = Instance.new("Model")
		local Ends = {}
		for Index, Side in { -1, 1 } do
			local Part = Instance.new("Part")
			Part.Size, Part.CFrame, Part.Parent = V(4, 1, 2), CFrame.new(At + V(2.1 * Side, 1.5, 0)), Held
			local End = Instance.new("Attachment")
			End.CFrame, End.Parent = CFrame.new(-2.1 * Side, 0, 0), Part
			if Nested then
				local Holder = Instance.new("Attachment")
				Holder.CFrame = CFrame.new(-1.3 * Side, 0.2, 0.4) * CFrame.Angles(0.5, 1.1, -0.2)
				End.CFrame = Holder.CFrame:Inverse() * End.CFrame
				Holder.Parent, End.Parent = Part, Holder
			end
			Ends[Index] = End
		end
		local Joint = Instance.new("BallSocketConstraint")
		Joint.Attachment0, Joint.Attachment1, Joint.Parent = Ends[1], Ends[2], Held
		Held.Parent = workspace
		return Held, Ends[1]:FindFirstAncestorWhichIsA("BasePart")
	end
end
local function Rig(At)
	local Character = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Character:PivotTo(CFrame.new(At))
	return Character
end
local CASES = {
	{ "attachments in the parts", Two(false) },
	{ "attachments in attachments", Two(true) },
	{ "a character", function(At)
		local Character = Rig(At + V(0, 3.5, 0))
		Character.Parent = workspace
		task.delay(0.5, function()
			Character.Humanoid:ChangeState(Enum.HumanoidStateType.Physics)
		end)
		return Character, Character.HumanoidRootPart
	end },
}
local CHANGES = {
	{ "nothing", function() end },
	{ "a Folder with a Folder comes", function()
		local Folder = Instance.new("Folder")
		Instance.new("Folder").Parent = Folder
		Folder.Parent = workspace
		return Folder
	end },
	{ "it leaves", function(Was)
		Was:Destroy()
	end },
	{ "an anchored part with an Attachment comes", function()
		local Part = Instance.new("Part")
		Part.Anchored, Part.Position = true, V(3000, 300, 0)
		Instance.new("Attachment").Parent = Part
		Part.Parent = workspace
		return Part
	end },
	{ "it leaves", function(Was)
		Was:Destroy()
	end },
	{ "an anchored character comes", function()
		local Character = Rig(V(3000, 300, 0))
		for _, Part in Character:GetDescendants() do
			if Part:IsA("BasePart") then
				Part.Anchored = true
			end
		end
		Character.Parent = workspace
		return Character
	end },
	{ "it leaves", function(Was)
		Was:Destroy()
	end },
}
local function Most()
	local Awake = 0
	for _ = 1, 10 do
		RunService.Heartbeat:Wait()
		Awake = math.max(Awake, workspace:GetNumAwakeParts())
	end
	return Awake
end
local function RunAll(At, Server)
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(40, 2, 40), At - V(0, 1, 0), workspace
	for _, Case in CASES do
		local Held, Part = Case[2](At)
		if Server then
			Part:SetNetworkOwner(nil)
		end
		task.wait(4)
		local Was
		for _, Change in CHANGES do
			Was = Change[2](Was)
			print(`{Case[1]}, {Change[1]}: {Most()} awake`)
			task.wait(1)
		end
		Held:Destroy()
		task.wait(0.5)
	end
	Floor:Destroy()
end
--- server
Players.CharacterAutoLoads = false
P.meet("ready")
for _, Player in Players:GetPlayers() do
	if Player.Character then
		Player.Character:Destroy()
	end
end
task.wait(1)
RunAll(V(0, 300, 4000), true)
P.meet("server done")
P.meet("end")
--- client
P.meet("ready")
P.meet("server done")
task.wait(1)
RunAll(V(0, 300, 6000), false)
P.meet("end")
