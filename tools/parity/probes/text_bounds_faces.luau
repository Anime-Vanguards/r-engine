-- TextService:GetTextBoundsAsync, part 2 of 4 (text_bounds.luau): every Enum.Font face against GetTextSize (asked after the
-- bounds, which wait for the face), faces no Enum.Font names (a family without the weight or style measures with one it has),
-- faces of their own, and the family files a client has, their paths read as Windows reads them.
local TextService = game:GetService("TextService")
local Families = "rbxasset://fonts/families/"

local function Params(Text, Face, Size, Width, Rich)
	local Made = Instance.new("GetTextBoundsParams")
	Made.Text = Text
	if Face then
		Made.Font = Face
	end
	if Size then
		Made.Size = Size
	end
	if Width then
		Made.Width = Width
	end
	if Rich ~= nil then
		Made.RichText = Rich
	end
	return Made
end

local function Show(Value)
	if typeof(Value) == "Vector2" then
		return `{P.f32(Value.X)} {P.f32(Value.Y)}`
	end
	return `{typeof(Value)} {tostring(Value)}`
end

local function Bounds(Made)
	local Ok, Result = pcall(function()
		return TextService:GetTextBoundsAsync(Made)
	end)
	return if Ok then Show(Result) else "error " .. P.err(Result)
end

-- a call from a metamethod, which cannot yield
local function FromMetamethod(Made)
	local Meta = setmetatable({}, {
		__index = function()
			return Show(TextService:GetTextBoundsAsync(Made))
		end,
	})
	local Ok, Result = pcall(function()
		return Meta.Bounds
	end)
	return if Ok then "ok " .. Result else "error " .. P.err(Result)
end

local function FaceText(Face)
	return `{string.gsub(Face.Family, "^" .. Families, "")} {Face.Weight.Name} {Face.Style.Name}`
end
-- Every Enum.Font face against GetTextSize (asked after the bounds, which wait for the face): the same measurement but for
-- SourceSansItalic, which GetTextSize measures upright
local Pangram = "The quick brown fox jumps over the lazy dog"
local Ascii = {}
for Code = 33, 126 do
	table.insert(Ascii, string.char(Code))
end
local Samples = { Pangram, table.concat(Ascii) }
local function Signature(Face)
	local Parts = {}
	for _, Text in Samples do
		for _, Size in { 14, 20, 48 } do
			table.insert(Parts, Bounds(Params(Text, Face, Size)))
		end
	end
	return table.concat(Parts, " | ")
end
local EnumFaces = {}
for _, Item in Enum.Font:GetEnumItems() do
	local Ok, Face = pcall(Font.fromEnum, Item)
	if not Ok or Item.Name == "Unknown" then
		continue
	end
	local Measured = Signature(Face)
	local Parts = {}
	for _, Text in Samples do
		for _, Size in { 14, 20, 48 } do
			table.insert(Parts, Show(TextService:GetTextSize(Text, Size, Item, Vector2.new(1e6, 1e6))))
		end
	end
	table.insert(EnumFaces, { Item = Item, Face = Face, Measured = Measured })
	print("Enum.Font." .. Item.Name, if Measured == table.concat(Parts, " | ") then "measures as GetTextSize does" else "measures otherwise")
end

-- Faces no Enum.Font names: a family without the weight or style measures with one it has
local Faces = {
	{ "FredokaOne.json", "Bold", "Normal" },
	{ "FredokaOne.json", "Heavy", "Italic" },
	{ "SourceSansPro.json", "Medium", "Normal" },
	{ "SourceSansPro.json", "Thin", "Normal" },
	{ "SourceSansPro.json", "ExtraBold", "Normal" },
	{ "SourceSansPro.json", "Heavy", "Normal" },
	{ "SourceSansPro.json", "Bold", "Italic" },
	{ "GothamSSm.json", "Light", "Normal" },
	{ "GothamSSm.json", "SemiBold", "Normal" },
	{ "BuilderSans.json", "Heavy", "Normal" },
	{ "BuilderSans.json", "SemiBold", "Normal" },
	{ "Bangers.json", "Bold", "Italic" },
	{ "Arial.json", "Regular", "Italic" },
	{ "Roboto.json", "Bold", "Normal" },
}
for _, Entry in Faces do
	local Face = Font.new(Families .. Entry[1], Enum.FontWeight[Entry[2]], Enum.FontStyle[Entry[3]])
	local Measured = Signature(Face)
	local Same = "no Enum.Font face"
	for _, Known in EnumFaces do
		if Known.Face.Family == Face.Family and Known.Measured == Measured then
			Same = "Enum.Font." .. Known.Item.Name
			break
		end
	end
	print("face", FaceText(Face), "measures as", Same)
end
print("FredokaOne Bold:", Bounds(Params("Hello world", Font.new(Families .. "FredokaOne.json", Enum.FontWeight.Bold), 20)))

-- Faces of their own, a weight a family lacks (Bold from SemiBold up, else Regular), and the family files a client has, their
-- paths read as Windows reads them
for _, Entry in { { "Montserrat.json", "SemiBold" }, { "GothamSSm.json", "SemiBold" }, { "Roboto.json", "Bold" }, { "SourceSansPro.json", "Heavy" } } do
	print("face", Entry[1], Entry[2], Bounds(Params("Hello world, Level 12", Font.new(Families .. Entry[1], Enum.FontWeight[Entry[2]]), 20)))
end
for _, Pair in {
	{ "Roboto.json ExtraBold Normal", "Roboto.json Bold Normal" },
	{ "Roboto.json ExtraLight Normal", "Roboto.json Regular Normal" },
	{ "Roboto.json Thin Normal", "Roboto.json Regular Normal" },
	{ "SourceSansPro.json ExtraBold Normal", "SourceSansPro.json Bold Normal" },
	{ "GrenzeGotisch.json SemiBold Italic", "GrenzeGotisch.json Bold Normal" },
	{ "Montserrat.json Regular Normal", "GothamSSm.json Regular Normal" },
	{ "LegacyArimo.json Bold Normal", "Arimo.json Bold Normal" },
	{ "BuilderMono.json Regular Normal", "Inconsolata.json Regular Normal" },
} do
	local Faces = {}
	for Index, Name in Pair do
		local Family, Weight, Style = string.match(Name, "^(%S+) (%S+) (%S+)$")
		Faces[Index] = Font.new(Families .. Family, Enum.FontWeight[Weight], Enum.FontStyle[Style])
	end
	print("face", Pair[1], "measures as", Pair[2], Signature(Faces[1]) == Signature(Faces[2]))
end
for _, Family in { "roboto.json", "ROBOTO.JSON", "Roboto.json ", "../families/Roboto.json", "Roboto", "Gotham.json", "SourceSans.json" } do
	print("family", `"{Family}"`, Bounds(Params("Hello world", Font.new(Families .. Family), 20)))
end
print("a family with no scheme:", Bounds(Params("Hi", Font.new("Roboto"))))
