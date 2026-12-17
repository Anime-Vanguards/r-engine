-- Enum.Font.SourceSansItalic: which of GetTextSize and GetTextBoundsAsync (Font.fromEnum's face) measures upright. Each line
-- gives a measure and whether it equals SourceSansPro Regular Normal's and Regular Italic's (GetTextBoundsAsync of those faces).
local TextService = game:GetService("TextService")
local Families = "rbxasset://fonts/families/"
local function Show(Size)
	return `{Size.X} {Size.Y}`
end
local function Bounds(Text, Face, Size)
	local Params = Instance.new("GetTextBoundsParams")
	Params.Text = Text
	Params.Font = Face
	Params.Size = Size
	return Show(TextService:GetTextBoundsAsync(Params))
end
local Upright = Font.new(Families .. "SourceSansPro.json", Enum.FontWeight.Regular, Enum.FontStyle.Normal)
local Italic = Font.new(Families .. "SourceSansPro.json", Enum.FontWeight.Regular, Enum.FontStyle.Italic)
for _, Text in { "The quick brown fox jumps over the lazy dog", "Hamburgevons 0123, AW To.ji!" } do
	for _, Size in { 14, 20, 48 } do
		local Normal, Slanted = Bounds(Text, Upright, Size), Bounds(Text, Italic, Size)
		local Sized = Show(TextService:GetTextSize(Text, Size, Enum.Font.SourceSansItalic, Vector2.new(1e6, 1e6)))
		local FromEnum = Bounds(Text, Font.fromEnum(Enum.Font.SourceSansItalic), Size)
		print(`size {Size} "{Text}": upright {Normal} italic {Slanted}`)
		print(`  GetTextSize {Sized} upright {Sized == Normal} italic {Sized == Slanted}`)
		print(`  fromEnum {FromEnum} upright {FromEnum == Normal} italic {FromEnum == Slanted}`)
	end
end
