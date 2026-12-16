-- Font as Roblox's reference states it (expected/docs_font.txt names the page): Font.new keeps its family and defaults to
-- Regular weight and Normal style, fromEnum maps every Enum.Font the page lists to its family and throws for Unknown,
-- fromName turns a name into the content folder's family asset, fromId keeps the defaults, and Bold follows the weight
-- (true from SemiBold up) while setting Bold sets the weight to Bold or Regular
-- members: Font.new, Font.fromEnum, Font.fromName, Font.fromId, Font.Family, Font.Weight, Font.Style, Font.Bold
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
local function Show(Value)
	return Value.Family .. " " .. Value.Weight.Name .. " " .. Value.Style.Name .. " " .. tostring(Value.Bold)
end
local Arimo = "rbxasset://fonts/families/Arimo.json"

-- weight defaults to Enum.FontWeight.Regular and style to Enum.FontStyle.Normal
Line("new", function()
	return Show(Font.new(Arimo))
end)
Line("new-asset-id", function()
	return Show(Font.new("rbxassetid://12187365364"))
end)
Line("new-bold", function()
	return Show(Font.new(Arimo, Enum.FontWeight.Bold))
end)
-- "Bold ... becomes true if the weight is Enum.FontWeight.SemiBold or thicker"
Line("new-semibold", function()
	return Show(Font.new(Arimo, Enum.FontWeight.SemiBold))
end)
Line("new-italic", function()
	return Show(Font.new(Arimo, Enum.FontWeight.Regular, Enum.FontStyle.Italic))
end)
Line("new-bold-italic", function()
	return Show(Font.new(Arimo, Enum.FontWeight.Bold, Enum.FontStyle.Italic))
end)
Line("typeof", function()
	return typeof(Font.new(Arimo))
end)
-- "Sets Font.Weight to Enum.FontWeight.Bold when true, or to Enum.FontWeight.Regular otherwise"
Line("set-bold-true", function()
	local Value = Font.new(Arimo)
	Value.Bold = true
	return Show(Value)
end)
Line("set-bold-false", function()
	local Value = Font.new(Arimo, Enum.FontWeight.SemiBold)
	Value.Bold = false
	return Show(Value)
end)
-- Weight: "When set, Font.Bold is updated and becomes true if the weight is Enum.FontWeight.SemiBold or thicker"
Line("set-weight-semibold", function()
	local Value = Font.new(Arimo)
	Value.Weight = Enum.FontWeight.SemiBold
	return Show(Value)
end)
Line("set-weight-regular", function()
	local Value = Font.new(Arimo, Enum.FontWeight.Bold)
	Value.Weight = Enum.FontWeight.Regular
	return Show(Value)
end)
-- the page's table of each Enum.Font value's family
for _, Name in {
	"AmaticSC", "Antique", "Arcade", "Arimo", "ArimoBold", "Bangers", "Bodoni", "BuilderSans",
	"BuilderSansMedium", "BuilderSansBold", "BuilderSansExtraBold", "Cartoon", "Code", "Creepster", "DenkOne", "Fantasy",
	"Fondamento", "FredokaOne", "Garamond", "GrenzeGotisch", "Highway", "IndieFlower", "JosefinSans", "Jura",
	"Kalam", "Legacy", "LuckiestGuy", "Merriweather", "Michroma", "Nunito", "Oswald", "PatrickHand",
	"PermanentMarker", "Roboto", "RobotoCondensed", "RobotoMono", "Sarpanch", "SciFi", "SourceSans", "SourceSansBold",
	"SourceSansItalic", "SourceSansLight", "SourceSansSemibold", "SpecialElite", "TitilliumWeb", "Ubuntu",
} do
	Line("from-enum-" .. Name, function()
		return Font.fromEnum(Enum.Font[Name]).Family
	end)
end
-- "Throws an error when called with Enum.Font.Unknown"
print("from-enum-unknown-throws " .. tostring(not pcall(Font.fromEnum, Enum.Font.Unknown)))
-- "The name you pass in will be converted into an asset ID like rbxasset://fonts/families/BuilderSans.json"
Line("from-name", function()
	return Show(Font.fromName("BuilderSans"))
end)
Line("from-name-fredoka", function()
	return Show(Font.fromName("FredokaOne"))
end)
Line("from-name-weight-style", function()
	return Show(Font.fromName("BuilderSans", Enum.FontWeight.Bold, Enum.FontStyle.Italic))
end)
-- "a convenience method for creating fonts from an asset ID number": the family is that asset, weight and style default
Line("from-id-defaults", function()
	local Value = Font.fromId(12187365364)
	return Value.Weight.Name .. " " .. Value.Style.Name .. " " .. tostring(Value.Bold)
end)
Line("from-id-family", function()
	local Family = Font.fromId(12187365364).Family
	return tostring(string.find(Family, "rbxasset", 1, true) == 1) .. " " .. tostring(string.find(Family, "12187365364", 1, true) ~= nil)
end)
Line("from-id-weight-style", function()
	local Value = Font.fromId(12187365364, Enum.FontWeight.SemiBold, Enum.FontStyle.Italic)
	return Value.Weight.Name .. " " .. Value.Style.Name .. " " .. tostring(Value.Bold)
end)
