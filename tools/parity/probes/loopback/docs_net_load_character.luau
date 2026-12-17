-- parity: loopback
-- Player:LoadCharacterAsync as the reference states it: Character is nil before the first spawn; the events fire in the page's
-- order; a second call removes the old character after CharacterRemoving, and clears the Backpack and the PlayerGui.
-- members: Player:LoadCharacterAsync, Player.Character, Player.CharacterAdded, Player.CharacterRemoving
-- members: Player.CharacterAppearanceLoaded, Player:HasAppearanceLoaded, Player.DisplayName
local Players = game:GetService("Players")
--- server
Players.CharacterAutoLoads = false
local Player = P.player()
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Character: "Initially this property is `nil` and it is set when the player's character first spawns."
print("Character before the first spawn: " .. tostring(Player.Character))
local Order = {}
local Passed = {}
Player.CharacterAdded:Connect(function(Character)
	table.insert(Order, "CharacterAdded")
	Passed.Added = Character
end)
Player.CharacterRemoving:Connect(function(Character)
	table.insert(Order, "CharacterRemoving")
	Passed.Removing = Character
end)
Player.Changed:Connect(function(Property)
	if Property == "Character" and Order[#Order] ~= "Changed" then
		table.insert(Order, "Changed")
	end
end)
Player.CharacterAppearanceLoaded:Connect(function(Character)
	table.insert(Order, "CharacterAppearanceLoaded")
	Passed.Loaded = Character
end)
local function Settled()
	local Deadline = time() + 20
	repeat
		task.wait()
	until Order[#Order] == "CharacterAppearanceLoaded" or time() > Deadline
	task.wait(0.5)
end
Player:LoadCharacterAsync()
Settled()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#LoadCharacterAsync: "2. `Class.Player.CharacterAdded` fires. 3. `Class.Object.Changed` fires on the `Class.Player` with a value of `Character`. 4. The character appearance initializes. 5. `Class.Player.CharacterAppearanceLoaded` fires."
print("events of the first LoadCharacterAsync: " .. table.concat(Order, " "))
local First = Player.Character
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#CharacterAdded: "An instance of the character that spawned/respawned."
print("CharacterAdded passed the character: " .. tostring(First ~= nil and Passed.Added == First) .. ", CharacterAppearanceLoaded too: " .. tostring(First ~= nil and Passed.Loaded == First))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Character: "The model is parented to the `Class.Workspace` but it may be moved."
print("the character's parent: " .. tostring(First and First.Parent) .. ", with a Humanoid: " .. tostring(First ~= nil and First:FindFirstChildOfClass("Humanoid") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#HasAppearanceLoaded: "This method returns whether or not the appearance of the player's `Class.Player.Character|Character` has loaded."
print("HasAppearanceLoaded: " .. tostring(Player:HasAppearanceLoaded()))
local Tool = Instance.new("Tool")
Tool.Name = "DocsTool"
Tool.Parent = Player:FindFirstChildOfClass("Backpack")
local Screen = Instance.new("ScreenGui")
Screen.Name = "DocsScreen"
Screen.Parent = Player:FindFirstChildOfClass("PlayerGui")
table.clear(Order)
Player:LoadCharacterAsync()
Settled()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#CharacterRemoving: "Fires right before a player's character is removed."
print("CharacterRemoving fired first: " .. tostring(Order[1] == "CharacterRemoving") .. ", with the old character: " .. tostring(Passed.Removing == First))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#LoadCharacterAsync: "This method creates a new character for the player, removing the old one."
print("a new character: " .. tostring(Player.Character ~= nil and Player.Character ~= First) .. ", the old one's parent: " .. tostring(First and First.Parent))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#LoadCharacterAsync: "It also clears the player's `Class.Backpack` and `Class.PlayerGui`."
local Backpack, PlayerGui = Player:FindFirstChildOfClass("Backpack"), Player:FindFirstChildOfClass("PlayerGui")
print("the tool still in the Backpack: " .. tostring(Backpack ~= nil and Backpack:FindFirstChild("DocsTool") ~= nil) .. ", the ScreenGui in the PlayerGui: " .. tostring(PlayerGui ~= nil and PlayerGui:FindFirstChild("DocsScreen") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#DisplayName: "will have their `Class.Humanoid.DisplayName` property assigned to the `Class.Player.DisplayName` property"
local Humanoid = Player.Character and Player.Character:FindFirstChildOfClass("Humanoid")
print("the Humanoid's DisplayName is the player's: " .. tostring(Humanoid ~= nil and Humanoid.DisplayName == Player.DisplayName) .. ", not empty " .. tostring(Player.DisplayName ~= ""))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
