-- parity: loopback place=studio
-- A HumanoidDescription's body part, clothing and animation ids, as a server and its client record them
-- (expected/loopback/description_ids.txt names the recording): each id's default on a new description, what an int64 id
-- keeps of a fraction, a negative and a number past 2^31, what a client reads of a description the server shares (the
-- pages tag the five body parts NotReplicated), and a character the server loads from a description with every id 0:
-- its clothing and the ids its applied description reads
-- members: HumanoidDescription.Torso, HumanoidDescription.LeftArm, HumanoidDescription.RightArm
-- members: HumanoidDescription.LeftLeg, HumanoidDescription.RightLeg
-- members: HumanoidDescription.Shirt, HumanoidDescription.Pants, HumanoidDescription.GraphicTShirt
-- members: HumanoidDescription.ClimbAnimation, HumanoidDescription.FallAnimation, HumanoidDescription.JumpAnimation
-- members: HumanoidDescription.RunAnimation, HumanoidDescription.SwimAnimation, HumanoidDescription.WalkAnimation
local NAMES = {
	"Torso",
	"LeftArm",
	"RightArm",
	"LeftLeg",
	"RightLeg",
	"Shirt",
	"Pants",
	"GraphicTShirt",
	"ClimbAnimation",
	"FallAnimation",
	"JumpAnimation",
	"RunAnimation",
	"SwimAnimation",
	"WalkAnimation",
}
local Storage = game:GetService("ReplicatedStorage")
--- server
local Player = P.player()
local Fresh = Instance.new("HumanoidDescription")
for _, Name in NAMES do
	print(Name .. " default " .. P.try(function()
		return Fresh[Name]
	end))
end
for _, Name in NAMES do
	local Description = Instance.new("HumanoidDescription")
	print(Name .. " writes " .. P.try(function()
		Description[Name] = 2.7
		local Fraction = Description[Name]
		Description[Name] = -3
		local Negative = Description[Name]
		Description[Name] = 2 ^ 40 + 1
		return Fraction, Negative, Description[Name]
	end))
end

-- a description the client reads: each id a number of its own
local Shared = Instance.new("HumanoidDescription")
Shared.Name = "SharedDescription"
for Index, Name in NAMES do
	Shared[Name] = 1000 + Index
end
Shared.Parent = Storage
P.meet("shared")

-- a character from a description with every id 0 (nothing to fetch)
print("load " .. P.try(function()
	Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
	return Player.Character ~= nil
end))
local Character = Player.Character
local Humanoid = Character and Character:FindFirstChildOfClass("Humanoid")
print("clothing " .. P.try(function()
	return Character:FindFirstChildOfClass("Shirt") ~= nil, Character:FindFirstChildOfClass("Pants") ~= nil,
		Character:FindFirstChildOfClass("ShirtGraphic") ~= nil
end))
local Applied = Humanoid and Humanoid:GetAppliedDescription()
for _, Name in NAMES do
	print(Name .. " applied " .. P.try(function()
		return Applied[Name]
	end))
end
P.meet("done")
--- client
P.meet("shared")
local Shared = Storage:WaitForChild("SharedDescription", 10)
for _, Name in NAMES do
	print(Name .. " shared " .. P.try(function()
		return Shared[Name]
	end))
end
P.meet("done")
