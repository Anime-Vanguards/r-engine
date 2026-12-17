-- Clothing, Shirt, Pants and ShirtGraphic as Roblox's reference states them (expected/docs_clothing.txt names the
-- pages): Clothing.Color3 defaults to white (Color3.new(1, 1, 1)) on a Shirt and on Pants, each template's content id
-- and its Content twin update each other (an asset URI one way, a content id string the other), and ShirtGraphic's
-- Color3 holds the colour written
-- members: Clothing.Color3, Shirt.ShirtTemplate, Shirt.ShirtTemplateContent, Pants.PantsTemplate
-- members: Pants.PantsTemplateContent, ShirtGraphic.Graphic, ShirtGraphic.TextureContent
-- not counted (only type, existence, no-error or a read-back): ShirtGraphic.Color3
local function Rgb(Color)
	return P.nums(Color.R, Color.G, Color.B)
end
local function Twin(Object, IdName, ContentName, Key)
	-- the page's example asset ids
	Object[IdName] = "rbxassetid://86896487"
	local Value = Object[ContentName]
	print(Key .. "-id-to-content " .. typeof(Value) .. " " .. Value.SourceType.Name .. " " .. tostring(Value.Uri))
	Object[ContentName] = Content.fromUri("rbxassetid://86896501")
	print(Key .. "-content-to-id " .. Object[IdName])
	Object[ContentName] = Content.fromAssetId(1804747)
	print(Key .. "-asset-id-to-id " .. Object[IdName])
end

local Shirt = Instance.new("Shirt")
local Pants = Instance.new("Pants")
-- "The default colorization value is Color3.new(1, 1, 1) (white)"
print("shirt-color3-default " .. Rgb(Shirt.Color3))
print("pants-color3-default " .. Rgb(Pants.Color3))
Shirt.Color3 = Color3.new(0.5, 0.25, 0)
print("shirt-color3 " .. Rgb(Shirt.Color3))
print("clothing-base " .. tostring(Shirt:IsA("Clothing")) .. " " .. tostring(Pants:IsA("Clothing")))

Twin(Shirt, "ShirtTemplate", "ShirtTemplateContent", "shirt")
Twin(Pants, "PantsTemplate", "PantsTemplateContent", "pants")

local Graphic = Instance.new("ShirtGraphic")
Graphic.Color3 = Color3.new(0, 0.5, 1)
print("graphic-color3 " .. Rgb(Graphic.Color3))
Twin(Graphic, "Graphic", "TextureContent", "graphic")
