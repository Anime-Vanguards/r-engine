-- parity: loopback web
-- A user's avatar and an outfit, as the reference says a script gets them: a HumanoidDescription, a dictionary and a rig made from the
-- same avatar (web-profile.json: the ids it wears by kind, its colours and scales; no real user, and no request).
-- members: Players:GetHumanoidDescriptionFromUserIdAsync, Players:GetHumanoidDescriptionFromOutfitIdAsync
-- members: Players:GetCharacterAppearanceInfoAsync, Players:CreateHumanoidModelFromUserIdAsync
local Players = game:GetService("Players")
--- server
local function Hex(Color)
	return Color:ToHex()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetHumanoidDescriptionFromUserIdAsync: "Returns a HumanoidDescription which specifies everything equipped for the avatar of the user specified by the passed in userId. Also includes scales and body colors."
-- docs: https://create.roblox.com/docs/reference/engine/classes/HumanoidDescription#HatAccessory: "A comma-separated list of asset IDs"
local Description = Players:GetHumanoidDescriptionFromUserIdAsync(900000002)
print(Description.ClassName .. ": hats " .. Description.HatAccessory .. ", face " .. Description.FaceAccessory .. ", shirt " .. P.num(Description.Shirt) .. ", pants " .. P.num(Description.Pants))
print("body parts: torso " .. P.num(Description.Torso) .. ", left arm " .. P.num(Description.LeftArm) .. ", right arm " .. P.num(Description.RightArm) .. "; animations: run " .. P.num(Description.RunAnimation) .. ", walk " .. P.num(Description.WalkAnimation))
print(string.format("scales: height %.2f, width %.2f, depth %.2f, head %.2f, body type %.2f", Description.HeightScale, Description.WidthScale, Description.DepthScale, Description.HeadScale, Description.BodyTypeScale))
print("colors: head " .. Hex(Description.HeadColor) .. ", torso " .. Hex(Description.TorsoColor) .. ", left leg " .. Hex(Description.LeftLegColor))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetHumanoidDescriptionFromOutfitIdAsync: "Returns the HumanoidDescription for a specified outfitId, which will be set with the parts/colors/Animations etc of the outfit."
local Outfit = Players:GetHumanoidDescriptionFromOutfitIdAsync(995000011)
print("outfit: pants " .. P.num(Outfit.Pants) .. ", right leg " .. P.num(Outfit.RightLeg) .. ", back " .. Outfit.BackAccessory .. ", swim " .. P.num(Outfit.SwimAnimation) .. ", head " .. Hex(Outfit.HeadColor) .. ", shirt " .. P.num(Outfit.Shirt))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetCharacterAppearanceInfoAsync: "The asset ID of the equipped asset", "each describing the kind of asset equipped", "The name of the equipped asset"
local Info = Players:GetCharacterAppearanceInfoAsync(900000002)
table.sort(Info.assets, function(A, B)
	return A.id < B.id
end)
local Worn = {}
for _, Asset in Info.assets do
	table.insert(Worn, `{Asset.id} {Asset.assetType.name} {Asset.assetType.id} {Asset.name}`)
end
print("info: " .. Info.playerAvatarType .. " " .. #Worn .. " assets: " .. table.concat({ Worn[1], Worn[3], Worn[4], Worn[7] }, "; "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetCharacterAppearanceInfoAsync: "each a number corresponding to one `Class.Humanoid` scaling property: `bodyType`, `head`, `height`, `proportion`, `depth`, `width`."
print(string.format("its scales: bodyType %.2f, head %.2f, height %.2f, proportion %.2f, depth %.2f, width %.2f", Info.scales.bodyType, Info.scales.head, Info.scales.height, Info.scales.proportion, Info.scales.depth, Info.scales.width))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetCharacterAppearanceInfoAsync: "to a `Datatype.BrickColor` ID number which can be used with `Datatype.BrickColor.new(id)`: `leftArmColorId`, `torsoColorId`, `rightArmColorId`, `headColorId`, `leftLegColorId`, `rightLegColorId`."
local Names = {}
for _, Key in { "headColorId", "torsoColorId", "leftArmColorId", "rightArmColorId", "leftLegColorId", "rightLegColorId" } do
	table.insert(Names, BrickColor.new(Info.bodyColors[Key]).Name)
end
print("its body colors: " .. table.concat(Names, ", "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#CreateHumanoidModelFromUserIdAsync: "Returns a character Model set-up with everything equipped to match the avatar of the user specified by the passed in userId. This includes whether that character is currently R6 or R15."
for _, UserId in { 900000003, 900000004 } do
	local Model = Players:CreateHumanoidModelFromUserIdAsync(UserId)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Torso = Model:FindFirstChild("Torso") or Model:FindFirstChild("UpperTorso")
	local Height = Humanoid:FindFirstChild("BodyHeightScale")
	print(`model of {UserId}: {Model.ClassName} {Humanoid.RigType.Name}, head {Hex(Model.Head.Color)}, torso {Hex(Torso.Color)}{if Height then string.format(", height %.2f", Height.Value) else ""}`)
end
