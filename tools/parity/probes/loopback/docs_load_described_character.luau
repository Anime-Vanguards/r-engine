-- parity: loopback
-- Player:LoadCharacterWithHumanoidDescriptionAsync as Roblox's reference states it
-- (expected/loopback/docs_load_described_character.txt names the page): it "spawns a player character with everything equipped in
-- the passed in HumanoidDescription"
-- members: Player:LoadCharacterWithHumanoidDescriptionAsync
--- server
local Player = P.player()
P.meet("ready")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Show("load", function()
	local Description = Instance.new("HumanoidDescription")
	Description.HeadColor = Color3.fromRGB(255, 0, 0)
	Description.TorsoColor = Color3.fromRGB(0, 0, 255)
	local Before = Player.Character
	Player:LoadCharacterWithHumanoidDescriptionAsync(Description)
	local Character = Player.Character
	local Colors = Character:FindFirstChildOfClass("BodyColors")
	local function Of(Color)
		return `{math.round(Color.R * 255)} {math.round(Color.G * 255)} {math.round(Color.B * 255)}`
	end
	return `a new character {Character ~= nil and Character ~= Before} in the Workspace {Character:IsDescendantOf(workspace)}, head {Of(Colors.HeadColor3)}, torso {Of(Colors.TorsoColor3)}`
end)
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
