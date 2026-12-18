-- TextService:GetTextBoundsAsync, part 4 of 4 (text_bounds.luau): FredokaOne at sizes, widths that wrap and texts, RichText (markup
-- is read: tags, entities, <br/>; markup that does not parse raises), and the errors.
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
-- FredokaOne: sizes, widths that wrap, texts
local Fredoka = Font.fromEnum(Enum.Font.FredokaOne)
for _, Size in { 8, 10, 13, 15, 16, 24, 36, 48, 100 } do
	print("size", Size, Bounds(Params("Hello", Fredoka, Size)))
end
local Long = "The quick brown fox jumps over the lazy dog and keeps running"
for _, Width in { 0, 1, 10, 40, 100, 150, 220, 1000, -10, math.huge, 99.5 } do
	local Measured = Bounds(Params(Long, Fredoka, 14, Width))
	local Frame = if Width > 0 then Width else 1e6
	print("width", P.num(Width), Measured, if Measured == Show(TextService:GetTextSize(Long, 14, Enum.Font.FredokaOne, Vector2.new(Frame, 1e6))) then "as GetTextSize" else "not as GetTextSize")
end
local Texts = { "", "\n", "a\nb", "Hello\n", "\nHello", "a\n\nb", "  Hello  ", "Hello ", " ", "Hello world again and again" }
for _, Text in Texts do
	for _, Width in { 0, 30 } do
		print("text", `"{Text}"`, Width, Bounds(Params(Text, Fredoka, 20, Width)))
	end
end
for _, Text in { "a\tb", "h\195\169llo", "\230\151\165\230\156\172", "a\rb" } do
	for _, Width in { 0, 30 } do
		local Measured = Bounds(Params(Text, Fredoka, 20, Width))
		local Frame = if Width > 0 then Width else 1e6
		print("text", `"{Text}"`, Width, if Measured == Show(TextService:GetTextSize(Text, 20, Enum.Font.FredokaOne, Vector2.new(Frame, 1e6))) then "as GetTextSize" else "not as GetTextSize")
	end
end

-- RichText: markup is read (tags, entities, <br/>), and markup that does not parse raises
for _, Text in { "Hello", "<b>Hello</b>", "a &amp; b", "<font size=\"30\">Big</font> small", "x<br/>y", "<b>Hello", "a < b" } do
	print("rich", `"{Text}"`, Bounds(Params(Text, Fredoka, 20, 0, false)), "|", Bounds(Params(Text, Fredoka, 20, 0, true)))
end

-- Errors
print("nil:", P.try(function()
	return TextService:GetTextBoundsAsync(nil)
end))
print("no argument:", P.try(function()
	return TextService:GetTextBoundsAsync()
end))
print("a Part:", P.try(function()
	return TextService:GetTextBoundsAsync(Instance.new("Part"))
end))
print("a table:", P.try(function()
	return TextService:GetTextBoundsAsync({})
end))
print("a string:", P.try(function()
	return TextService:GetTextBoundsAsync("Hello")
end))
print("a number:", P.try(function()
	return TextService:GetTextBoundsAsync(5)
end))
print("a '.' call:", P.try(function()
	return TextService.GetTextBoundsAsync(Params("Hi"))
end))
print("a '.' call with the service:", P.try(function()
	return Show(TextService.GetTextBoundsAsync(TextService, Params("Hi")))
end))
print("an empty family:", Bounds(Params("Hi", Font.new(""))))
print("a family that is no file:", Bounds(Params("Hi", Font.new(Families .. "NoSuchFamily.json"))))
print("destroyed params:", P.try(function()
	local Made = Params("Hello", Fredoka, 20)
	Made:Destroy()
	return Show(TextService:GetTextBoundsAsync(Made))
end))
print("a Font assigned an Enum.Font:", P.try(function()
	Instance.new("GetTextBoundsParams").Font = Enum.Font.SourceSans
end))
