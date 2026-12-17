-- parity: loopback
-- Player:LoadCharacterWithAvatarRulesAsync as Roblox's reference states it (expected/loopback/docs_avatar_rules_load.txt names the
-- pages): "It can only be called from the server"; "The method raises an error if avatarRules is nil or isn't a valid tree", a tree
-- that "must contain at least one category object" where "Any other child, a second object of the same category, or a child of a
-- category object makes the tree invalid"; "the character's rig type follows AvatarBodyRules.AvatarType in avatarRules, or the
-- experience's avatar type when avatarRules has no AvatarBodyRules"; a table "with the same structure, keyed by class and property
-- name" in place of the tree, where "Enum properties accept an EnumItem, its name, or its value"; and "later spawns, including
-- automatic respawns, use the experience's Avatar Settings"
-- members: Player:LoadCharacterWithAvatarRulesAsync
--- server
local Player = P.player()
P.meet("ready")
local function Raises(Rules)
	return tostring(not pcall(Player.LoadCharacterWithAvatarRulesAsync, Player, Rules))
end
local function Tree(...)
	local Rules = Instance.new("AvatarRules")
	for _, Class in { ... } do
		Instance.new(Class).Parent = Rules
	end
	return Rules
end
local function Rig()
	local Humanoid = Player.Character and Player.Character:FindFirstChildOfClass("Humanoid")
	return if Humanoid then Humanoid.RigType else nil
end
print("nil-raises " .. Raises(nil))
print("empty-tree-raises " .. Raises(Instance.new("AvatarRules")))
print("other-child-raises " .. Raises(Tree("AvatarBodyRules", "Folder")))
print("second-category-raises " .. Raises(Tree("AvatarBodyRules", "AvatarBodyRules")))
local Nested = Tree("AvatarBodyRules")
Instance.new("Folder").Parent = Nested:FindFirstChild("AvatarBodyRules")
print("category-child-raises " .. Raises(Nested))
-- (the experience's avatar type, as a plain load spawns it; the rules below ask for the other rig)
Player:LoadCharacterAsync()
local Experience = Rig()
local Other = if Experience == Enum.HumanoidRigType.R6 then Enum.GameAvatarType.R15 else Enum.GameAvatarType.R6
Player:LoadCharacterWithAvatarRulesAsync({ AvatarRules = { AvatarBodyRules = { AvatarType = Other } } })
print("table-follows-avatar-type " .. tostring(Rig() ~= nil and Rig().Name == Other.Name))
local Instances = Tree("AvatarBodyRules")
Instances:FindFirstChild("AvatarBodyRules").AvatarType = Other
Player:LoadCharacterAsync()
Player:LoadCharacterWithAvatarRulesAsync(Instances)
print("tree-follows-avatar-type " .. tostring(Rig() ~= nil and Rig().Name == Other.Name))
Player:LoadCharacterAsync()
Player:LoadCharacterWithAvatarRulesAsync({ AvatarRules = { AvatarBodyRules = { AvatarType = Other.Name } } })
print("enum-name-follows-avatar-type " .. tostring(Rig() ~= nil and Rig().Name == Other.Name))
Player:LoadCharacterAsync()
print("later-spawn-experience " .. tostring(Rig() == Experience))
Player:LoadCharacterWithAvatarRulesAsync(Tree("AvatarCollisionRules"))
print("no-body-rules-experience " .. tostring(Rig() == Experience))
P.meet("done")
--- client
P.meet("ready")
local Own = game:GetService("Players").LocalPlayer
print("client-raises " .. tostring(not pcall(Own.LoadCharacterWithAvatarRulesAsync, Own, Instance.new("AvatarRules"))))
P.meet("done")
