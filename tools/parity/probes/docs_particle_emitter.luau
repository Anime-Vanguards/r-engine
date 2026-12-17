-- ParticleEmitter as Roblox's reference states it (expected/docs_particle_emitter.txt names the page): what
-- Instance.new gives for LightInfluence (0) and Orientation (FacingCamera, the default), the type each property holds,
-- each enum property taking every item the page lists, values the page names written and read back (a negative Drag,
-- a fractional and a negative ZOffset, Rotation [0, 360], a SpreadAngle of 360 on both axes, a FlipbookFramerate up to
-- 30), assigning TextureContent updating Texture, and Emit and Clear returning nothing
-- members: ParticleEmitter.LightInfluence, ParticleEmitter.Orientation
-- members: ParticleEmitter.Texture, ParticleEmitter.TextureContent
-- not counted (only type, existence, no-error or a read-back): ParticleEmitter.Acceleration, ParticleEmitter.Brightness, ParticleEmitter.Color, ParticleEmitter.Drag, ParticleEmitter.EmissionDirection, ParticleEmitter.Enabled, ParticleEmitter.FlipbookBlendFrames, ParticleEmitter.FlipbookFramerate, ParticleEmitter.FlipbookIncompatible, ParticleEmitter.FlipbookLayout, ParticleEmitter.FlipbookMode, ParticleEmitter.FlipbookSizeX, ParticleEmitter.FlipbookSizeY, ParticleEmitter.FlipbookStartRandom, ParticleEmitter.Lifetime, ParticleEmitter.LightEmission, ParticleEmitter.LockedToPart, ParticleEmitter.Rate, ParticleEmitter.Rotation, ParticleEmitter.RotSpeed, ParticleEmitter.Shape, ParticleEmitter.ShapeInOut, ParticleEmitter.ShapePartial, ParticleEmitter.ShapeStyle, ParticleEmitter.Size, ParticleEmitter.Speed, ParticleEmitter.SpreadAngle, ParticleEmitter.Squash, ParticleEmitter.TimeScale, ParticleEmitter.Transparency, ParticleEmitter.VelocityInheritance, ParticleEmitter.WindAffectsDrag, ParticleEmitter.ZOffset, ParticleEmitter:Clear, ParticleEmitter:Emit
local E = Instance.new("ParticleEmitter") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function C(Color)
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end
local function Range(Value)
	return F(Value.Min) .. " " .. F(Value.Max)
end
local function NumSeq(Value)
	local Parts = {}
	for _, Key in Value.Keypoints do
		table.insert(Parts, F(Key.Time) .. ":" .. F(Key.Value) .. ":" .. F(Key.Envelope))
	end
	return table.concat(Parts, " ")
end
local function ColSeq(Value)
	local Parts = {}
	for _, Key in Value.Keypoints do
		table.insert(Parts, F(Key.Time) .. ":" .. string.gsub(C(Key.Value), " ", ","))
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

-- "By default, this value is 1 if inserted with Studio tools. If inserted using Instance.new(), it is 0"
Line("new-LightInfluence", function()
	return F(E.LightInfluence)
end)
-- Orientation's table: "FacingCamera — Standard camera-facing billboard quad; default behavior"
Line("new-Orientation", function()
	return E.Orientation.Name
end)

-- the type of each property
local Types = {
	Acceleration = "Vector3",
	Brightness = "number",
	Color = "ColorSequence",
	Drag = "number",
	EmissionDirection = "EnumItem",
	Enabled = "boolean",
	FlipbookBlendFrames = "boolean",
	FlipbookFramerate = "NumberRange",
	FlipbookIncompatible = "string",
	FlipbookLayout = "EnumItem",
	FlipbookMode = "EnumItem",
	FlipbookSizeX = "number",
	FlipbookSizeY = "number",
	FlipbookStartRandom = "boolean",
	Lifetime = "NumberRange",
	LightEmission = "number",
	LightInfluence = "number",
	LockedToPart = "boolean",
	Orientation = "EnumItem",
	Rate = "number",
	Rotation = "NumberRange",
	RotSpeed = "NumberRange",
	Shape = "EnumItem",
	ShapeInOut = "EnumItem",
	ShapePartial = "number",
	ShapeStyle = "EnumItem",
	Size = "NumberSequence",
	Speed = "NumberRange",
	SpreadAngle = "Vector2",
	Squash = "NumberSequence",
	Texture = "string",
	TextureContent = "Content",
	TimeScale = "number",
	Transparency = "NumberSequence",
	VelocityInheritance = "number",
	WindAffectsDrag = "boolean",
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

-- each enum property takes every item the page (or its enum) lists
local Enums = {
	{ "EmissionDirection", Enum.NormalId, { "Top", "Bottom", "Left", "Right", "Front", "Back" } },
	{ "FlipbookLayout", Enum.ParticleFlipbookLayout, { "Grid2x2", "Grid4x4", "Grid8x8", "Custom", "None" } },
	{ "FlipbookMode", Enum.ParticleFlipbookMode, { "OneShot", "PingPong", "Random", "Loop" } },
	{
		"Orientation",
		Enum.ParticleOrientation,
		{ "FacingCameraWorldUp", "VelocityParallel", "VelocityPerpendicular", "FacingCamera" },
	},
	{ "Shape", Enum.ParticleEmitterShape, { "Sphere", "Cylinder", "Disc", "Box" } },
	{ "ShapeInOut", Enum.ParticleEmitterShapeInOut, { "Inward", "InAndOut", "Outward" } },
	{ "ShapeStyle", Enum.ParticleEmitterShapeStyle, { "Surface", "Volume" } },
}
for _, Case in Enums do
	Line("enum-" .. Case[1], function()
		return tostring(E[Case[1]].EnumType == Case[2])
	end)
	for _, Item in Case[3] do
		Set(Case[1], Item, (Case[2] :: any)[Item], function(Value)
			return Value.Name
		end)
	end
end

-- values written and read back
Set("Acceleration", nil, Vector3.new(0, -10, 2.5), function(Value)
	return F(Value.X) .. " " .. F(Value.Y) .. " " .. F(Value.Z)
end)
Set("Brightness", nil, 2, F)
Set(
	"Color",
	nil,
	ColorSequence.new({
		ColorSequenceKeypoint.new(0, Color3.fromRGB(255, 0, 0)),
		ColorSequenceKeypoint.new(0.5, Color3.fromRGB(0, 255, 0)),
		ColorSequenceKeypoint.new(1, Color3.fromRGB(0, 0, 255)),
	}),
	ColSeq
)
-- "the rate in seconds at which individual particles will lose half their speed"; "Setting this property to a negative
-- value will cause particles' velocities to grow exponentially"
Set("Drag", "2", 2, F)
Set("Drag", "-1", -1, F)
for _, Name in { "Enabled", "FlipbookBlendFrames", "FlipbookStartRandom", "LockedToPart", "WindAffectsDrag" } do
	Set(Name, "false", false, tostring)
	Set(Name, "true", true, tostring)
end
-- "with a maximum of 30 frames per second"
Set("FlipbookFramerate", nil, NumberRange.new(10, 30), Range)
Set("FlipbookSizeX", nil, 3, P.num)
Set("FlipbookSizeY", nil, 5, P.num)
-- "A lifetime of 0 will prevent particles from emitting at all"
Set("Lifetime", "1-2", NumberRange.new(1, 2), Range)
Set("Lifetime", "0", NumberRange.new(0), Range)
-- "A value of 0 uses normal blending mode while a value of 1 uses additive blending"
Set("LightEmission", "1", 1, F)
Set("LightEmission", "0", 0, F)
-- "It must be in the range of 0–1"
Set("LightInfluence", "1", 1, F)
Set("LightInfluence", "0.5", 0.5, F)
-- "a rate of 5 emits a particle every 0.2 seconds"
Set("Rate", nil, 5, F)
-- "This property is commonly set to [0, 360]"
Set("Rotation", nil, NumberRange.new(0, 360), Range)
Set("RotSpeed", nil, NumberRange.new(-90, 90), Range)
-- ShapePartial: for spheres "a value of 0.5 means particles emit from a half-dome"
for _, Value in { 0, 0.5, 1 } do
	Set("ShapePartial", P.num(Value), Value, F)
end
Set(
	"Size",
	nil,
	NumberSequence.new({ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(1, 2, 0.5) }),
	NumSeq
)
-- "Negative values cause particles to travel in reverse"
Set("Speed", "5-10", NumberRange.new(5, 10), Range)
Set("Speed", "-5", NumberRange.new(-5), Range)
-- "Setting both to 360 will cause particles to emit in all directions in a sphere"
Set("SpreadAngle", nil, Vector2.new(360, 360), function(Value)
	return F(Value.X) .. " " .. F(Value.Y)
end)
-- "Values greater than 0 ... values less than 0"
Set(
	"Squash",
	nil,
	NumberSequence.new({ NumberSequenceKeypoint.new(0, -1), NumberSequenceKeypoint.new(1, 1) }),
	NumSeq
)
Set("Texture", nil, "rbxassetid://456", tostring)
-- "Assigning TextureContent updates Texture"
Line("set-TextureContent uri", function()
	E.TextureContent = Content.fromUri("rbxassetid://123")
	return tostring(E.TextureContent.Uri)
end)
Line("set-TextureContent texture", function()
	return E.Texture
end)
-- "At 1, it runs at normal speed; at 0.5 it runs at half speed; at 0 it freezes in time"
for _, Value in { 0, 0.5, 1 } do
	Set("TimeScale", P.num(Value), Value, F)
end
-- "a value of 0 is completely visible (opaque) and a value of 1 is completely invisible"
Set(
	"Transparency",
	nil,
	NumberSequence.new({ NumberSequenceKeypoint.new(0, 0), NumberSequenceKeypoint.new(1, 1) }),
	NumSeq
)
-- "A value of 0 means that no velocity is inherited, while a value of 1 ..."
Set("VelocityInheritance", "1", 1, F)
Set("VelocityInheritance", "0", 0, F)
-- "this property accepts fractional values"; "Positive values move particles closer to the camera and negative values
-- move particles away"
Set("ZOffset", "0.25", 0.25, F)
Set("ZOffset", "-2", -2, F)

-- the methods return nothing; Emit's particleCount defaults to 16
Line("emit-results", function()
	return select("#", E:Emit(5))
end)
Line("emit-default-results", function()
	return select("#", E:Emit())
end)
Line("clear-results", function()
	return select("#", E:Clear())
end)
