-- What the Player reference states about a player's character (expected/docs_player_character.txt names the pages), on one the
-- client made: DistanceFromCharacter 0 without a character, else from its head; ClearCharacterAppearance removing accessories,
-- shirts, pants, character meshes, body colors and the torso's T-shirt decal, the parts' colors and the face staying;
-- GetFriendsInServerAsync leaving the player themself out; and a team's TeamColor being its members' Player.TeamColor
-- members: Player:DistanceFromCharacter, Player:ClearCharacterAppearance, Player:GetFriendsInServerAsync, Team.TeamColor
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- a character of the local player's, made here: a Humanoid, a HumanoidRootPart, a Head, a Torso and a right arm
local Player = game:GetService("Players").LocalPlayer
if not Player then
	print("no local player")
	return
end
local function Rig()
	local Model = Instance.new("Model")
	Model.Name = "DocsRig"
	local Joined = {}
	for Name, Place in { HumanoidRootPart = Vector3.new(0, 500, 0), Torso = Vector3.new(0, 500, 0), Head = Vector3.new(0, 501.5, 0), ["Right Arm"] = Vector3.new(1.5, 500, 0) } do
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.Size = if Name == "Head" or Name == "Right Arm" then Vector3.one else Vector3.new(2, 2, 1)
		Part.Position = Place
		Part.Anchored = true
		Part.Parent = Model
		Joined[Name] = Part
	end
	Model.PrimaryPart = Joined.HumanoidRootPart
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	local Shoulder = Instance.new("Motor6D")
	Shoulder.Name = "Right Shoulder"
	Shoulder.Part0, Shoulder.Part1 = Joined.Torso, Joined["Right Arm"]
	Shoulder.C0 = CFrame.new(1.5, 0, 0)
	Shoulder.Parent = Joined.Torso
	Model.Parent = workspace
	return Model, Humanoid, Joined
end
Show("distance-no-character", function()
	Player.Character = nil
	return P.num(Player:DistanceFromCharacter(Vector3.new(100, 200, 300)))
end)
local Model, Humanoid, Parts = Rig()
Player.Character = Model
-- "the distance between the character's head and the given Vector3 point"
Show("distance-from-head", function()
	return P.num(Player:DistanceFromCharacter(Parts.Head.Position + Vector3.new(3, 4, 12)))
end)

-- "removes all Accessory, Shirt, Pants, CharacterMesh, and BodyColors ... In addition, it also removes the T-Shirt Decal on the
-- player's torso. The character's body part colors and face will remain unchanged"
local Face = Instance.new("Decal")
Face.Name = "face"
Face.Parent = Parts.Head
for _, Class in { "Accessory", "Accessory", "Shirt", "Pants", "CharacterMesh", "BodyColors" } do
	Instance.new(Class).Parent = Model
end
Show("clear-appearance", function()
	Parts.Torso.Color = Color3.new(1, 0, 0)
	Player:ClearCharacterAppearance()
	local Left = {}
	for _, Class in { "Accessory", "Shirt", "Pants", "CharacterMesh", "BodyColors", "Humanoid", "Part" } do
		local Count = 0
		for _, Child in Model:GetChildren() do
			if Child.ClassName == Class then
				Count += 1
			end
		end
		table.insert(Left, `{Class} {Count}`)
	end
	return table.concat(Left, ", ")
end)
Show("clear-appearance-keeps", function()
	return `face {Face.Parent == Parts.Head} torso red {Parts.Torso.Color == Color3.new(1, 0, 0)}`
end)
-- "This method does nothing if the player does not have a Character"
Show("clear-appearance-no-character", function()
	Player.Character = nil
	Player:ClearCharacterAppearance()
	return "no error"
end)
Model:Destroy()

-- "an array of Player objects for friends currently in the same server ... The player the method is called on is not included"
Show("friends-in-server", function()
	local Friends = Player:GetFriendsInServerAsync()
	return `{type(Friends)} self {table.find(Friends, Player) ~= nil}`
end)

-- Team.TeamColor: "Determines the Player.TeamColor property of players who are a member of the team"
Show("team-color", function()
	local Team = Instance.new("Team")
	Team.TeamColor = BrickColor.new("Bright violet")
	Team.Parent = game:GetService("Teams")
	Player.Team = Team
	local Name = Player.TeamColor.Name
	Player.Team = nil
	Team:Destroy()
	return Name
end)
