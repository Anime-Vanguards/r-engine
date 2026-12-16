-- BrickColor as Roblox's reference states it (expected/docs_brick_color.txt names the page): every row of the page's color
-- table (each Number's Name and 0-255 color, each unique Name's Number, each exact color's match, each Palette Index's
-- color), r, g and b equal to Color's components, unknown numbers and names falling back to "Medium stone grey", the
-- closest-color match for nearby colors, palette's out-of-range error, random's palette colors and the named constructors
-- members: BrickColor.new, BrickColor.palette, BrickColor.random, BrickColor.White, BrickColor.Gray, BrickColor.DarkGray
-- members: BrickColor.Black, BrickColor.Red, BrickColor.Yellow, BrickColor.Green, BrickColor.Blue
-- members: BrickColor.Number, BrickColor.r, BrickColor.g, BrickColor.b, BrickColor.Name, BrickColor.Color
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
-- a color as the table's 0-255 column (the table's 0-1 column rounds to the same integers)
local function Byte(Value)
	return tostring(math.floor(Value * 255 + 0.5))
end
local function Show(Brick)
	local Color = Brick.Color
	return P.num(Brick.Number) .. " " .. Brick.Name .. " | " .. Byte(Color.R) .. " " .. Byte(Color.G) .. " " .. Byte(Color.B)
end

-- "Constructs a BrickColor from its numerical index (Number in color reference table)"
for _, Number in {
	1, 2, 3, 5, 6, 9, 11, 12, 18, 21, 22, 23,
	24, 25, 26, 27, 28, 29, 36, 37, 38, 39, 40, 41,
	42, 43, 44, 45, 47, 48, 49, 50, 100, 101, 102, 103,
	104, 105, 106, 107, 108, 110, 111, 112, 113, 115, 116, 118,
	119, 120, 121, 123, 124, 125, 126, 127, 128, 131, 133, 134,
	135, 136, 137, 138, 140, 141, 143, 145, 146, 147, 148, 149,
	150, 151, 153, 154, 157, 158, 168, 176, 178, 179, 180, 190,
	191, 192, 193, 194, 195, 196, 198, 199, 200, 208, 209, 210,
	211, 212, 213, 216, 217, 218, 219, 220, 221, 222, 223, 224,
	225, 226, 232, 268, 301, 302, 303, 304, 305, 306, 307, 308,
	309, 310, 311, 312, 313, 314, 315, 316, 317, 318, 319, 320,
	321, 322, 323, 324, 325, 327, 328, 329, 330, 331, 332, 333,
	334, 335, 336, 337, 338, 339, 340, 341, 342, 343, 344, 345,
	346, 347, 348, 349, 350, 351, 352, 353, 354, 355, 356, 357,
	358, 359, 360, 361, 362, 363, 364, 365, 1001, 1002, 1003, 1004,
	1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012, 1013, 1014, 1015, 1016,
	1017, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025, 1026, 1027, 1028,
	1029, 1030, 1031, 1032,
} do
	Line("number-" .. Number, function()
		return Show(BrickColor.new(Number))
	end)
end
-- "This is equivalent to BrickColor.Color.R" (and G, B)
Line("rgb-components", function()
	for _, Number in { 1, 2, 3, 5, 6, 9, 11, 12, 18, 21, 22, 23, 24, 25, 26, 27, 28, 29, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 47, 48, 49, 50, 100, 101, 102, 103, 104, 105, 106, 107, 108, 110, 111, 112, 113, 115, 116, 118, 119, 120, 121, 123, 124, 125, 126, 127, 128, 131, 133, 134, 135, 136, 137, 138, 140, 141, 143, 145, 146, 147, 148, 149, 150, 151, 153, 154, 157, 158, 168, 176, 178, 179, 180, 190, 191, 192, 193, 194, 195, 196, 198, 199, 200, 208, 209, 210, 211, 212, 213, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226, 232, 268, 301, 302, 303, 304, 305, 306, 307, 308, 309, 310, 311, 312, 313, 314, 315, 316, 317, 318, 319, 320, 321, 322, 323, 324, 325, 327, 328, 329, 330, 331, 332, 333, 334, 335, 336, 337, 338, 339, 340, 341, 342, 343, 344, 345, 346, 347, 348, 349, 350, 351, 352, 353, 354, 355, 356, 357, 358, 359, 360, 361, 362, 363, 364, 365, 1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012, 1013, 1014, 1015, 1016, 1017, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025, 1026, 1027, 1028, 1029, 1030, 1031, 1032 } do
		local Brick = BrickColor.new(Number)
		if Brick.r ~= Brick.Color.R or Brick.g ~= Brick.Color.G or Brick.b ~= Brick.Color.B then
			return "differs " .. Number
		end
	end
	return "equal"
end)
-- "Constructs a BrickColor from its name ... The name must match one of the entries in the color table exactly"
for _, Name in {
	"White", "Grey", "Light yellow", "Brick yellow", "Light green (Mint)", "Light reddish violet", "Pastel Blue", "Light orange brown", "Nougat", "Bright red", "Med. reddish violet", "Bright blue",
	"Bright yellow", "Earth orange", "Black", "Dark grey", "Dark green", "Medium green", "Lig. Yellowich orange", "Bright green", "Dark orange", "Light bluish violet", "Transparent", "Tr. Red",
	"Tr. Lg blue", "Tr. Blue", "Tr. Yellow", "Light blue", "Tr. Flu. Reddish orange", "Tr. Green", "Tr. Flu. Green", "Phosph. White", "Light red", "Medium red", "Medium blue", "Light grey",
	"Bright violet", "Br. yellowish orange", "Bright orange", "Bright bluish green", "Earth yellow", "Bright bluish violet", "Tr. Brown", "Medium bluish violet", "Tr. Medi. reddish violet", "Med. yellowish green", "Med. bluish green", "Light bluish green",
	"Br. yellowish green", "Lig. yellowish green", "Med. yellowish orange", "Br. reddish orange", "Bright reddish violet", "Light orange", "Tr. Bright bluish violet", "Dark nougat", "Silver", "Neon orange", "Neon green", "Sand blue",
	"Sand violet", "Medium orange", "Sand yellow", "Earth blue", "Earth green", "Tr. Flu. Blue", "Sand blue metallic", "Sand violet metallic", "Sand yellow metallic", "Dark grey metallic", "Black metallic", "Light grey metallic",
	"Sand green", "Sand red", "Dark red", "Tr. Flu. Yellow", "Tr. Flu. Red", "Gun metallic", "Red flip/flop", "Yellow flip/flop", "Silver flip/flop", "Curry", "Fire Yellow", "Flame yellowish orange",
	"Reddish brown", "Flame reddish orange", "Medium stone grey", "Royal blue", "Dark Royal blue", "Bright reddish lilac", "Dark stone grey", "Lemon metalic", "Light stone grey", "Dark Curry", "Faded green", "Turquoise",
	"Light Royal blue", "Medium Royal blue", "Brown", "Reddish lilac", "Light lilac", "Bright purple", "Light purple", "Light pink", "Light brick yellow", "Warm yellowish orange", "Cool yellow", "Dove blue",
	"Medium lilac", "Slime green", "Smoky grey", "Dark blue", "Parsley green", "Steel blue", "Storm blue", "Lapis", "Dark indigo", "Sea green", "Shamrock", "Fossil",
	"Mulberry", "Forest green", "Cadet blue", "Electric blue", "Eggplant", "Moss", "Artichoke", "Sage green", "Ghost grey", "Plum", "Olivine", "Laurel green",
	"Quill grey", "Crimson", "Mint", "Baby blue", "Carnation pink", "Persimmon", "Maroon", "Daisy orange", "Pearl", "Fog", "Salmon", "Terra Cotta",
	"Cocoa", "Wheat", "Buttermilk", "Mauve", "Sunrise", "Tawny", "Cashmere", "Khaki", "Lily white", "Seashell", "Burgundy", "Cork",
	"Burlap", "Beige", "Oyster", "Pine Cone", "Fawn brown", "Hurricane grey", "Cloudy grey", "Linen", "Copper", "Medium brown", "Bronze", "Flint",
	"Dark taupe", "Burnt Sienna", "Institutional white", "Mid gray", "Really black", "Really red", "Alder", "Dusty Rose", "Olive", "New Yeller", "Really blue", "Navy blue",
	"Deep blue", "Cyan", "CGA brown", "Magenta", "Pink", "Teal", "Toothpaste", "Lime green", "Camo", "Grime", "Lavender", "Pastel light blue",
	"Pastel orange", "Pastel violet", "Pastel blue-green", "Pastel green", "Pastel yellow", "Pastel brown", "Royal purple", "Hot pink",
} do
	Line("name-" .. Name, function()
		return P.num(BrickColor.new(Name).Number)
	end)
end
-- the closest match by total channel distance: a table color matches itself, as three numbers and as a Color3
for _, Number in {
	1, 2, 3, 5, 6, 9, 11, 12, 18, 21, 22, 23,
	24, 25, 26, 27, 28, 29, 36, 37, 38, 39, 40, 41,
	42, 43, 44, 45, 47, 48, 49, 50, 100, 101, 102, 103,
	104, 105, 106, 107, 108, 110, 111, 112, 113, 115, 116, 118,
	119, 120, 121, 123, 124, 125, 126, 127, 128, 131, 133, 134,
	135, 136, 137, 138, 140, 141, 143, 145, 146, 147, 148, 149,
	150, 151, 153, 154, 157, 158, 168, 176, 178, 179, 180, 190,
	191, 192, 193, 194, 195, 196, 198, 199, 200, 208, 209, 210,
	211, 212, 213, 216, 217, 218, 219, 220, 221, 222, 223, 224,
	225, 226, 232, 268, 301, 302, 303, 304, 305, 306, 307, 308,
	309, 310, 311, 312, 313, 314, 315, 316, 317, 318, 319, 320,
	321, 322, 323, 324, 325, 327, 328, 329, 330, 331, 332, 333,
	334, 335, 336, 337, 338, 339, 340, 341, 342, 343, 344, 345,
	346, 347, 348, 349, 350, 351, 352, 353, 354, 355, 356, 357,
	358, 359, 360, 361, 362, 363, 364, 365, 1001, 1002, 1003, 1004,
	1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012, 1013, 1014, 1015, 1016,
	1017, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025, 1026, 1027, 1028,
	1029, 1030, 1031, 1032,
} do
	Line("color-" .. Number, function()
		local Color = BrickColor.new(Number).Color
		local FromColor = BrickColor.new(Color).Number
		local FromRgb = BrickColor.new(Color.R, Color.G, Color.B).Number
		return P.nums(FromColor, FromRgb)
	end)
end
-- "Constructs a BrickColor from its zero-based 128-color palette index (Palette Index in color reference table)"
for Index = 0, 127 do
	Line("palette-" .. Index, function()
		return Show(BrickColor.palette(Index))
	end)
end
-- "If the provided number does not correspond to a valid BrickColor, the constructor returns the default "Medium stone grey""
Line("number-unknown", function()
	return BrickColor.new(4).Name .. " / " .. BrickColor.new(99999).Name .. " / " .. BrickColor.new(-1).Name
end)
-- "If the name does not match a known BrickColor, the constructor returns the default "Medium stone grey""
Line("name-unknown", function()
	return BrickColor.new("Not a color").Name .. " / " .. BrickColor.new("pastel blue").Name .. " / " .. BrickColor.new("").Name
end)
-- nearest by sum of absolute differences per channel
Line("closest-really-red", function()
	return BrickColor.new(0.99, 0.01, 0.01).Name .. " / " .. BrickColor.new(Color3.new(0.99, 0.01, 0.01)).Name
end)
Line("closest-really-blue", function()
	return BrickColor.new(0.01, 0.01, 0.98).Name .. " / " .. BrickColor.new(Color3.new(0.01, 0.01, 0.98)).Name
end)
Line("closest-lime-green", function()
	return BrickColor.new(0.02, 0.98, 0.01).Name
end)
-- "An error is thrown if the index is out of bounds"
Line("palette-128-throws", function()
	return tostring(not pcall(BrickColor.palette, 128))
end)
Line("palette-minus-1-throws", function()
	return tostring(not pcall(BrickColor.palette, -1))
end)
-- "a random BrickColor selected from the 128-color palette"
Line("random-in-palette", function()
	local Palette = {}
	for Index = 0, 127 do
		Palette[BrickColor.palette(Index).Number] = true
	end
	for _ = 1, 200 do
		local Brick = BrickColor.random()
		if typeof(Brick) ~= "BrickColor" or not Palette[Brick.Number] then
			return "false " .. tostring(Brick)
		end
	end
	return "true"
end)
-- the named constructors
Line("white", function()
	return Show(BrickColor.White())
end)
Line("gray", function()
	return Show(BrickColor.Gray())
end)
Line("dark-gray", function()
	return Show(BrickColor.DarkGray())
end)
Line("black", function()
	return Show(BrickColor.Black())
end)
Line("red", function()
	return Show(BrickColor.Red())
end)
Line("yellow", function()
	return Show(BrickColor.Yellow())
end)
Line("green", function()
	return Show(BrickColor.Green())
end)
Line("blue", function()
	return Show(BrickColor.Blue())
end)
Line("typeof", function()
	return typeof(BrickColor.new(1)) .. " " .. typeof(BrickColor.new(1).Color) .. " " .. type(BrickColor.new(1).Name) .. " " .. type(BrickColor.new(1).Number)
end)
