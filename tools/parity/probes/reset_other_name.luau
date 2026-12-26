-- parity: capture=hand
-- A property with a second name (ImageLabel's Image and ImageContent, a part's Color and BrickColor): IsPropertyModified and
-- ResetPropertyToDefault by either name, what the names read then, and the events.
local AssetService = game:GetService("AssetService")
local URI = "rbxasset://textures/face.png"
local function show(Value)
	if typeof(Value) == "Content" then
		return if Value.Object then "object" else tostring(Value.Uri)
	elseif typeof(Value) == "Color3" then
		return Value:ToHex()
	elseif typeof(Value) == "Font" then
		return `{Value.Family} {Value.Weight.Name}`
	elseif typeof(Value) == "CFrame" then
		return tostring(Value.Position)
	elseif typeof(Value) == "Vector3" then
		return tostring(Value + Vector3.zero)
	elseif type(Value) == "number" then
		return P.f32(Value)
	end
	return if Value == "" then "''" else tostring(Value)
end
local Turned = CFrame.fromMatrix(Vector3.new(1, 2, 3), -Vector3.zAxis, Vector3.yAxis, Vector3.xAxis)
local Cases = {}
for ClassName, Pairs in {
	Animation = { "AnimationId AnimationContent" },
	Beam = { "Texture TextureContent" },
	ClickDetector = { "CursorIcon CursorIconContent" },
	Decal = { "Texture TextureContent ColorMap ColorMapContent" },
	Texture = { "Texture TextureContent ColorMap ColorMapContent" },
	DragDetector = { "ActivatedCursorIcon ActivatedCursorIconContent", "CursorIcon CursorIconContent" },
	ImageButton = { "Image ImageContent", "HoverImage HoverImageContent", "PressedImage PressedImageContent" },
	ImageHandleAdornment = { "Image ImageContent" },
	ImageLabel = { "Image ImageContent" },
	MeshPart = { "TextureID TextureContent" },
	ParticleEmitter = { "Texture TextureContent" },
	ScrollingFrame = { "TopImage TopImageContent", "MidImage MidImageContent", "BottomImage BottomImageContent" },
	ShirtGraphic = { "Graphic TextureContent" },
	Sky = { "MoonTextureId MoonTextureContent", "SkyboxUp SkyboxUpContent", "SkyboxBk SkyboxBackContent", "SunTextureId SunTextureContent" },
	SpecialMesh = { "TextureId TextureContent", "MeshId MeshContent" },
	Tool = { "TextureId TextureContent" },
	Trail = { "Texture TextureContent" },
	UIDragDetector = { "ActivatedCursorIcon ActivatedCursorIconContent", "CursorIcon CursorIconContent" },
	VideoFrame = { "Video VideoContent" },
} do
	for _, Pair in Pairs do
		table.insert(Cases, { ClassName, string.split(Pair, " "), URI })
	end
end
table.sort(Cases, function(A, B)
	return A[1] .. A[2][1] < B[1] .. B[2][1]
end)
for _, Case in {
	{ "Part", { "Color", "BrickColor" }, Color3.new(1, 0, 0) },
	{ "TextLabel", { "TextColor3", "TextColor" }, Color3.new(1, 0, 0) },
	{ "Frame", { "BackgroundColor3", "BackgroundColor" }, Color3.new(1, 0, 0) },
	{ "Frame", { "BorderColor3", "BorderColor" }, Color3.new(1, 0, 0) },
	{ "Frame", { "BackgroundTransparency", "Transparency" }, 0.5 },
	{ "Frame", { "AutoLocalize", "Localize" }, false },
	{ "TextLabel", { "FontFace", "Font" }, Font.fromEnum(Enum.Font.Arial) },
	{ "TextLabel", { "TextSize", "FontSize" }, 30 },
	{ "TextLabel", { "TextWrapped", "TextWrap" }, true },
	{ "BodyColors", { "HeadColor3", "HeadColor" }, Color3.new(1, 0, 0) },
	{ "Sound", { "PlaybackSpeed", "Pitch" }, 2 },
	{ "Sparkles", { "SparkleColor", "Color" }, Color3.new(1, 0, 0) },
	{ "ScreenGui", { "ScreenInsets", "IgnoreGuiInset" }, Enum.ScreenInsets.None },
	{ "ScreenGui", { "ScreenInsets", "IgnoreGuiInset" }, Enum.ScreenInsets.TopbarSafeInsets },
	-- (written, though the second name reads as before)
	{ "Part", { "Color", "BrickColor" }, Color3.fromRGB(164, 162, 165) },
	{ "Frame", { "BackgroundColor3", "BackgroundColor" }, Color3.fromRGB(164, 162, 165) },
	{ "BodyColors", { "HeadColor3", "HeadColor" }, Color3.fromRGB(252, 234, 141) },
	{ "TextLabel", { "TextSize", "FontSize" }, 7 },
	{ "Model", { "WorldPivot" }, CFrame.new(1, 2, 3) },
	{ "TrussPart", { "Style" }, Enum.Style.NoSupports },
	-- (one value under several names, each a part of it)
	{ "Part", { "CFrame", "Position", "Orientation", "Rotation" }, Turned },
	{ "Attachment", { "CFrame", "Position", "Orientation", "Axis", "WorldCFrame", "WorldPosition", "WorldOrientation", "WorldAxis" }, Turned },
	{ "TextLabel", { "BackgroundTransparency", "Transparency", "TextTransparency" }, 0.5 },
	{ "TextLabel", { "TextTransparency", "Transparency", "BackgroundTransparency" }, 0.5 },
	{ "Tool", { "Grip", "GripPos", "GripForward", "GripRight", "GripUp" }, CFrame.new(1, 2, 3) },
	{ "Camera", { "FieldOfView", "DiagonalFieldOfView", "MaxAxisFieldOfView" }, 40 },
	{ "CharacterMesh", { "MeshId", "MeshContent" }, 123 },
	{ "CharacterMesh", { "BaseTextureId", "BaseTextureContent" }, 123 },
	{ "CharacterMesh", { "OverlayTextureId", "OverlayTextureContent" }, 123 },
} do
	table.insert(Cases, Case)
end

local Lines = {}
for _, Case in Cases do
	local ClassName, Names, Value = table.unpack(Case)
	for _, By in Names do
		local Line = { `{ClassName} by {By}:` }
		table.insert(Lines, Line)
		local Ok, Why = pcall(function()
			local Target = Instance.new(ClassName);
			(Target :: any)[Names[1]] = Value
			local function look()
				local Now = {}
				for _, Name in Names do
					local Modified, Is = pcall(Target.IsPropertyModified, Target, Name)
					table.insert(Now, `{show((Target :: any)[Name])} {if Modified then Is else P.err(Is)}`)
				end
				return table.concat(Now, ", ")
			end
			table.insert(Line, look())
			local Events = {}
			Line.Events, Line.Look, Line.Target = Events, look, Target
			Target.Changed:Connect(function(Name)
				table.insert(Events, Name)
			end)
			for _, Name in Names do
				Target:GetPropertyChangedSignal(Name):Connect(function()
					table.insert(Events, "." .. Name)
				end)
			end
			Target:ResetPropertyToDefault(By)
			table.insert(Line, `-> {look()};`)
		end)
		if not Ok then
			table.insert(Line, "error " .. P.err(Why))
		end
	end
end
task.wait()
for _, Line in Lines do
	if Line.Events then
		local Count = #Line.Events
		Line.Target:ResetPropertyToDefault(string.match(Line[1], "by (%w+):") :: string)
		table.insert(Line, table.concat(Line.Events, " "))
		Line.Count = Count
	end
end
task.wait()
for _, Line in Lines do
	print(table.concat(Line, " "), if Line.Events and #Line.Events ~= Line.Count then "again: " .. #Line.Events - Line.Count else "")
end

-- a property that shows an EditableImage
for _, Case in { { "ImageLabel", "Image", "ImageContent" }, { "Decal", "Texture", "TextureContent" }, { "Decal", "Texture", "ColorMapContent" }, { "MeshPart", "TextureID", "TextureContent" }, { "Beam", "Texture", "TextureContent" } } do
	local ClassName, Name, Shows = table.unpack(Case)
	for _, By in { Shows, Name } do
		local Target, Image = Instance.new(ClassName) :: any, AssetService:CreateEditableImage({ Size = Vector2.new(4, 4) })
		Target[Shows] = Content.fromObject(Image)
		local Before = `{show(Target[Shows])} {Target:IsPropertyModified(Shows)}, {show(Target[Name])} {Target:IsPropertyModified(Name)}`
		task.wait()
		local Events = {}
		Target.Changed:Connect(function(Changed)
			table.insert(Events, Changed)
		end)
		Target:ResetPropertyToDefault(By)
		task.wait()
		print(`{ClassName}.{Shows} shows an image, by {By}: {Before} -> {show(Target[Shows])} {Target:IsPropertyModified(Shows)}, {show(Target[Name])} {Target:IsPropertyModified(Name)}; {table.concat(Events, " ")}`)
	end
end

-- a model that holds a part: its WorldPivot reads the part's centre while it was never set
for _, Pivot in { false, CFrame.new(1, 2, 3), CFrame.identity, CFrame.new(10, 4, 0) } do
	for _, Primary in { false, true } do
		local Model, Part = Instance.new("Model"), Instance.new("Part")
		Part.Position = Vector3.new(10, 4, 0)
		Part.Parent = Model
		if Primary then
			Model.PrimaryPart = Part
		end
		if Pivot then
			Model.WorldPivot = Pivot
		end
		local Before = `{show(Model.WorldPivot)} {Model:IsPropertyModified("WorldPivot")}`
		Model:ResetPropertyToDefault("WorldPivot")
		print(`Model with a {if Primary then "PrimaryPart" else "part"}, {if Pivot then "pivot " .. show(Pivot) else "no pivot"}: {Before} -> {show(Model.WorldPivot)} {Model:IsPropertyModified("WorldPivot")}, part at {show(Part.Position)}`)
	end
end
