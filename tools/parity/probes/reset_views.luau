-- ResetPropertyToDefault and IsPropertyModified on two properties that are one value under two names (Image and ImageContent,
-- Font and FontFace, BrickColor and Color): for each pair, one of the two is written and one is reset. A line says what
-- IsPropertyModified answers for both after the write, whether the reset raised, what both read then beside a new instance's
-- values, what IsPropertyModified answers then, and the events the reset fires. Then a clone made after the other name was written
-- and this one reset.
-- members: Instance:ResetPropertyToDefault, Instance:IsPropertyModified
local Asset = "rbxasset://textures/face.png"
local Uri = Content.fromUri(Asset)
local Red, Blue = Color3.new(1, 0, 0), BrickColor.new("Bright blue")
local Pairs = {
	{ "ImageLabel", "ImageContent", Uri, "Image", Asset },
	{ "ImageButton", "HoverImageContent", Uri, "HoverImage", Asset },
	{ "Decal", "TextureContent", Uri, "Texture", Asset },
	{ "Decal", "ColorMapContent", Uri, "ColorMap", Asset },
	{ "Decal", "ColorMap", Asset, "Texture", Asset },
	{ "Sound", "AudioContent", Uri, "SoundId", Asset },
	{ "Animation", "AnimationContent", Uri, "AnimationId", Asset },
	{ "SpecialMesh", "TextureContent", Uri, "TextureId", Asset },
	{ "Sky", "SkyboxBackContent", Uri, "SkyboxBk", Asset },
	{ "TextLabel", "Font", Enum.Font.Arcade, "FontFace", Font.fromEnum(Enum.Font.Arcade) },
	{ "TextLabel", "FontSize", Enum.FontSize.Size24, "TextSize", 24 },
	{ "TextLabel", "TextWrap", true, "TextWrapped", true },
	{ "TextLabel", "TextColor", Blue, "TextColor3", Red },
	{ "TextLabel", "Transparency", 0.5, "BackgroundTransparency", 0.5 },
	{ "TextLabel", "Transparency", 0.5, "TextTransparency", 0.5 },
	{ "Frame", "Transparency", 0.5, "BackgroundTransparency", 0.5 },
	{ "Frame", "BackgroundColor", Blue, "BackgroundColor3", Red },
	{ "Frame", "BorderColor", Blue, "BorderColor3", Red },
	{ "Frame", "Localize", false, "AutoLocalize", false },
	{ "ScreenGui", "IgnoreGuiInset", true, "ScreenInsets", Enum.ScreenInsets.None },
	{ "Part", "BrickColor", Blue, "Color", Red },
	{ "BodyColors", "HeadColor", Blue, "HeadColor3", Red },
	{ "Sound", "Pitch", 2, "PlaybackSpeed", 2 },
	{ "Sparkles", "Color", Red, "SparkleColor", Red },
	{ "TorsionSpringConstraint", "LimitEnabled", true, "LimitsEnabled", true },
	{ "Model", "WorldPivot", CFrame.new(1, 2, 3), "WorldPivot", CFrame.new(1, 2, 3) },
}
local function show(Value)
	if typeof(Value) == "Content" then
		return `{Value.SourceType.Name}({Value.Uri})`
	elseif typeof(Value) == "Font" then
		return `{string.match(Value.Family, "([^/]*)$")}/{Value.Weight.Name}`
	elseif typeof(Value) == "Color3" then
		return `{P.num(Value.R)},{P.num(Value.G)},{P.num(Value.B)}`
	elseif typeof(Value) == "CFrame" then
		return `at {P.num(Value.X)},{P.num(Value.Y)},{P.num(Value.Z)}`
	elseif typeof(Value) == "string" then
		return `"{Value}"`
	end
	return tostring(Value)
end
local function read(Object, Name)
	local Ok, Value = pcall(function() return (Object :: any)[Name] end)
	return if Ok then show(Value) else "error " .. P.err(Value)
end
local function modified(Object, Name)
	local Ok, Value = pcall(function() return Object:IsPropertyModified(Name) end)
	return if Ok then tostring(Value) else "error " .. P.err(Value)
end

-- every write first, then a wait that lets its events go, so that what is heard after it is the reset's
local Runs = {}
for _, Pair in Pairs do
	local Class, View, Seen, Source, Held = table.unpack(Pair)
	for _, Written in if View == Source then { View } else { View, Source } do
		for _, Reset in if View == Source then { View } else { View, Source } do
			local Object = Instance.new(Class)
			local Ok, Message = pcall(function() (Object :: any)[Written] = if Written == View then Seen else Held end)
			table.insert(Runs, { Object = Object, Class = Class, View = View, Source = Source, Written = Written, Reset = Reset,
				Refused = if Ok then nil else P.err(Message), Heard = {} })
		end
	end
end
task.wait()
task.wait()
for _, Run in Runs do
	local Object, Heard = Run.Object, Run.Heard
	Run.Before = `{modified(Object, Run.View)} {modified(Object, Run.Source)}`
	Object.Changed:Connect(function(Name) table.insert(Heard, `C:{Name}`) end)
	for _, Name in if Run.View == Run.Source then { Run.View } else { Run.View, Run.Source } do
		Object:GetPropertyChangedSignal(Name):Connect(function() table.insert(Heard, `S:{Name}`) end)
	end
	local Ok, Message = pcall(function() Object:ResetPropertyToDefault(Run.Reset) end)
	Run.Answer = if Ok then "ok" else "error " .. P.err(Message)
	Run.After = `{read(Object, Run.View)} {read(Object, Run.Source)}`
	Run.Then = `{modified(Object, Run.View)} {modified(Object, Run.Source)}`
	if Run.Reset == Run.View and Run.Written == Run.Source then
		local Clone = Object:Clone()
		Run.Clone = `{read(Clone, Run.View)} {read(Clone, Run.Source)}`
		Run.CloneModified = `{modified(Clone, Run.View)} {modified(Clone, Run.Source)}`
	end
end
task.wait()
task.wait()
for _, Run in Runs do
	local New = Instance.new(Run.Class)
	local Default = `{read(New, Run.View)} {read(New, Run.Source)}`
	print(`{Run.Class} {Run.View}/{Run.Source}, {Run.Written} written{if Run.Refused then ` (refused: {Run.Refused})` else ""}, {Run.Reset} reset: `
		.. `modified {Run.Before}, {Run.Answer}, reads {Run.After}{if Run.After == Default then " as new" else ` where new reads {Default}`}, `
		.. `modified {Run.Then}, events {if #Run.Heard == 0 then "none" else table.concat(Run.Heard, " ")}`)
	if Run.Clone then
		print(`{Run.Class} {Run.View}/{Run.Source}, a clone made after {Run.Written} written and {Run.Reset} reset: `
			.. `reads {Run.Clone}{if Run.Clone == Default then " as new" else ` where new reads {Default}`}, modified {Run.CloneModified}`)
	end
end
