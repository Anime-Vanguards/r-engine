-- BodyColors as Roblox's reference states it (expected/docs_body_colors.txt names the pages): setting a limb's
-- BrickColor also sets its Color3 (to that BrickColor's colour), and setting its Color3 also sets the BrickColor to the
-- closest one (BrickColor.new(Color3) is documented as the same closest match)
-- members: BodyColors.HeadColor, BodyColors.HeadColor3, BodyColors.LeftArmColor, BodyColors.LeftArmColor3
-- members: BodyColors.LeftLegColor, BodyColors.LeftLegColor3, BodyColors.RightArmColor, BodyColors.RightArmColor3
-- members: BodyColors.RightLegColor, BodyColors.RightLegColor3, BodyColors.TorsoColor, BodyColors.TorsoColor3
local Limbs = { "Head", "LeftArm", "LeftLeg", "RightArm", "RightLeg", "Torso" }
local Bricks = { "Really red", "Bright blue", "Lime green", "New Yeller", "Really black", "Institutional white" }
local Off = { Color3.new(0.9, 0.1, 0.1), Color3.new(0.1, 0.2, 0.8), Color3.new(0.2, 0.9, 0.1), Color3.new(1, 1, 0.1), Color3.new(0.05, 0.05, 0.05), Color3.new(0.95, 0.95, 0.95) }

local Colors = Instance.new("BodyColors")
for Index, Limb in Limbs do
	local Key = string.lower(Limb)
	-- "Setting this will also set BodyColors.<Limb>Color3."
	local Brick = BrickColor.new(Bricks[Index])
	Colors[Limb .. "Color"] = Brick
	print(Key .. "-brick " .. Colors[Limb .. "Color"].Name .. " " .. tostring(Colors[Limb .. "Color3"] == Brick.Color))
	-- "Setting this will also set <Limb>Color to the closest BrickColor."
	Colors[Limb .. "Color3"] = Off[Index]
	local Color3Value = Colors[Limb .. "Color3"]
	print(Key .. "-color3 " .. typeof(Color3Value) .. " " .. string.format("%.5f %.5f %.5f", Color3Value.R, Color3Value.G, Color3Value.B))
	print(Key .. "-closest " .. tostring(Colors[Limb .. "Color"] == BrickColor.new(Off[Index])))
end
