-- Beam as Roblox's reference states it (expected/docs_beam.txt names the page): the defaults it states (Brightness 1,
-- Segments 10, TextureSpeed 1), the type each property holds, Brightness across 0 to 10000, LightInfluence clamped between
-- 0 and 1, the page's own ColorSequence and NumberSequence examples, TextureMode's items, a negative TextureSpeed and
-- ZOffset, the attachments read back, TextureContent taking Content.none, and SetTextureOffset returning nothing for its
-- default, an offset in 0 to 1 and a greater one
-- members: Beam.Brightness
-- members: Beam.LightInfluence, Beam.Segments
-- members: Beam.TextureSpeed
-- not counted (only type, existence, no-error or a read-back): Beam.Attachment0, Beam.Attachment1, Beam.Color, Beam.CurveSize0, Beam.CurveSize1, Beam.Enabled, Beam.FaceCamera, Beam.LightEmission, Beam.Texture, Beam.TextureContent, Beam.TextureLength, Beam.TextureMode, Beam.Transparency, Beam.Width0, Beam.Width1, Beam.ZOffset, Beam:SetTextureOffset
local E = Instance.new("Beam") :: any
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

-- "This property is 1 by default"; "with a default value of 10"; "The default value is 1"
Line("default-Brightness", function()
	return F(E.Brightness)
end)
Line("default-Segments", function()
	return P.num(E.Segments)
end)
Line("default-TextureSpeed", function()
	return F(E.TextureSpeed)
end)

local Types = {
	Brightness = "number",
	Color = "ColorSequence",
	CurveSize0 = "number",
	CurveSize1 = "number",
	Enabled = "boolean",
	FaceCamera = "boolean",
	LightEmission = "number",
	LightInfluence = "number",
	Segments = "number",
	Texture = "string",
	TextureContent = "Content",
	TextureLength = "number",
	TextureMode = "EnumItem",
	TextureSpeed = "number",
	Transparency = "NumberSequence",
	Width0 = "number",
	Width1 = "number",
	ZOffset = "number",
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
-- the page's example: red at 0, cyan (0, 188, 203) at 0.5, purple (196, 0, 255) at 1
Set(
	"Color",
	nil,
	ColorSequence.new({
		ColorSequenceKeypoint.new(0, Color3.fromRGB(255, 0, 0)),
		ColorSequenceKeypoint.new(0.5, Color3.fromRGB(0, 188, 203)),
		ColorSequenceKeypoint.new(1, Color3.fromRGB(196, 0, 255)),
	}),
	ColSeq
)
Set("CurveSize0", nil, 2, F)
Set("CurveSize1", nil, -3, F)
for _, Name in { "Enabled", "FaceCamera" } do
	Set(Name, "false", false, tostring)
	Set(Name, "true", true, tostring)
end
-- "It should be set in the range of 0 to 1. A value of 0 uses normal blending modes and a value of 1 uses additive"
Set("LightEmission", "1", 1, F)
Set("LightEmission", "0", 0, F)
-- "clamped between 0 and 1"
for _, Value in { 0, 0.5, 1, 2, -1 } do
	Set("LightInfluence", P.num(Value), Value, F)
end
Set("Segments", nil, 20, P.num)
Set("Texture", nil, "rbxassetid://456", tostring)
Line("set-TextureContent uri", function()
	E.TextureContent = Content.fromUri("rbxassetid://123")
	return tostring(E.TextureContent.Uri)
end)
-- "If this property is set to Content.none, the beam displays as a solid line"
Line("set-TextureContent none", function()
	E.TextureContent = Content.none
	return tostring(E.TextureContent.SourceType == Enum.ContentSourceType.None)
end)
Set("TextureLength", nil, 2, F)
for _, Name in { "Wrap", "Static", "Stretch" } do
	Set("TextureMode", Name, (Enum.TextureMode :: any)[Name], function(Value)
		return Value.Name
	end)
end
-- the page's examples: -2, 0, 1, 2
for _, Value in { -2, 0, 2 } do
	Set("TextureSpeed", P.num(Value), Value, F)
end
-- the page's example: opaque at 0, transparent at 0.5, opaque at 1
Set(
	"Transparency",
	nil,
	NumberSequence.new({
		NumberSequenceKeypoint.new(0, 0),
		NumberSequenceKeypoint.new(0.5, 1),
		NumberSequenceKeypoint.new(1, 0),
	}),
	NumSeq
)
Set("Width0", nil, 1, F)
Set("Width1", nil, 3, F)
-- "ZOffset can be either positive or negative"
Set("ZOffset", "1", 1, F)
Set("ZOffset", "-1", -1, F)

-- SetTextureOffset: offset defaults to 0, "is expected to be a value between 0 and 1, but greater values can be used"
Line("set-texture-offset-default", function()
	return select("#", E:SetTextureOffset())
end)
Line("set-texture-offset 0.5", function()
	return select("#", E:SetTextureOffset(0.5))
end)
Line("set-texture-offset 2", function()
	return select("#", E:SetTextureOffset(2))
end)
