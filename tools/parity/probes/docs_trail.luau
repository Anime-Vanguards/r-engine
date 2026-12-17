-- Trail as Roblox's reference states it (expected/docs_trail.txt names the page): the defaults it states (Brightness 1,
-- Lifetime 2, MaxLength 0), the type each property holds, Brightness across 0 to 10000, Lifetime between 0.01 and 20,
-- LightInfluence clamped between 0 and 1, WidthScale's example of 0.5, TextureMode's items, assigning TextureContent
-- updating Texture, the attachments read back, and Clear returning nothing
-- members: Trail.Brightness, Trail.Lifetime
-- members: Trail.LightInfluence, Trail.MaxLength, Trail.Texture, Trail.TextureContent
-- not counted (only type, existence, no-error or a read-back): Trail.Attachment0, Trail.Attachment1, Trail.Color, Trail.Enabled, Trail.FaceCamera, Trail.LightEmission, Trail.MinLength, Trail.TextureLength, Trail.TextureMode, Trail.Transparency, Trail.WidthScale, Trail:Clear
local E = Instance.new("Trail") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function C(Color)
	return string.format("%d,%d,%d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end
local function NumSeq(Value)
	local Parts = {}
	for _, Key in Value.Keypoints do
		table.insert(Parts, F(Key.Time) .. ":" .. F(Key.Value))
	end
	return table.concat(Parts, " ")
end
local function ColSeq(Value)
	local Parts = {}
	for _, Key in Value.Keypoints do
		table.insert(Parts, F(Key.Time) .. ":" .. C(Key.Value))
	end
	return table.concat(Parts, " ")
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Set(Name, Label, Value, Show)
	Line("set-" .. Name .. (if Label then " " .. Label else ""), function()
		E[Name] = Value
		return Show(E[Name])
	end)
end

-- "This property is 1 by default"; "Defaults to 2 seconds"; "Its value defaults to 0"
Line("default-Brightness", function()
	return F(E.Brightness)
end)
Line("default-Lifetime", function()
	return F(E.Lifetime)
end)
Line("default-MaxLength", function()
	return F(E.MaxLength)
end)

local Types = {
	Brightness = "number",
	Color = "ColorSequence",
	Enabled = "boolean",
	FaceCamera = "boolean",
	Lifetime = "number",
	LightEmission = "number",
	LightInfluence = "number",
	MaxLength = "number",
	MinLength = "number",
	Texture = "string",
	TextureContent = "Content",
	TextureLength = "number",
	TextureMode = "EnumItem",
	Transparency = "NumberSequence",
	WidthScale = "NumberSequence",
}
local Names = {}
for Name in Types do
	table.insert(Names, Name)
end
table.sort(Names)
for _, Name in Names do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Line("enum-TextureMode", function()
	return tostring(E.TextureMode.EnumType == Enum.TextureMode)
end)

local Start = Instance.new("Attachment")
local Finish = Instance.new("Attachment")
Line("set-Attachment0", function()
	E.Attachment0 = Start
	return tostring(E.Attachment0 == Start)
end)
Line("set-Attachment1", function()
	E.Attachment1 = Finish
	return tostring(E.Attachment1 == Finish)
end)
-- "can set to any number within the range of 0 to 10000"
for _, Value in { 0, 2.5, 10000 } do
	Set("Brightness", P.num(Value), Value, F)
end
Set(
	"Color",
	nil,
	ColorSequence.new({
		ColorSequenceKeypoint.new(0, Color3.fromRGB(255, 0, 0)),
		ColorSequenceKeypoint.new(1, Color3.fromRGB(0, 0, 255)),
	}),
	ColSeq
)
for _, Name in { "Enabled", "FaceCamera" } do
	Set(Name, "false", false, tostring)
	Set(Name, "true", true, tostring)
end
-- "can be set anywhere between 0.01 and 20"
for _, Value in { 0.01, 5, 20 } do
	Set("Lifetime", P.num(Value), Value, F)
end
Set("LightEmission", "1", 1, F)
Set("LightEmission", "0", 0, F)
-- "clamped between 0 and 1"
for _, Value in { 0, 0.5, 1, 2, -1 } do
	Set("LightInfluence", P.num(Value), Value, F)
end
Set("MaxLength", nil, 10, F)
Set("MinLength", nil, 0.5, F)
Set("Texture", nil, "rbxassetid://456", tostring)
-- "Assigning TextureContent updates Texture"
Line("set-TextureContent uri", function()
	E.TextureContent = Content.fromUri("rbxassetid://123")
	return tostring(E.TextureContent.Uri)
end)
Line("set-TextureContent texture", function()
	return E.Texture
end)
Set("TextureLength", nil, 2, F)
for _, Name in { "Wrap", "Static", "Stretch" } do
	Set("TextureMode", Name, (Enum.TextureMode :: any)[Name], function(Value)
		return Value.Name
	end)
end
Set(
	"Transparency",
	nil,
	NumberSequence.new({ NumberSequenceKeypoint.new(0, 0), NumberSequenceKeypoint.new(1, 1) }),
	NumSeq
)
-- "if the trail's attachments are 2 stud's apart and the value of this property is 0.5"
Set("WidthScale", nil, NumberSequence.new(0.5), NumSeq)
Line("clear-results", function()
	return select("#", E:Clear())
end)
