-- What reset_other_name.luau and reset_views.luau leave open about a property and the other names of its value:
-- 1. which events a plain write fires where another name of the value reads the same before and after it (a FontSize of a TextSize
--    of 7 and of 8), and what a second write of the same value fires;
-- 2. an Attachment's World names, in a turned part and in none: IsPropertyModified, and what a reset by each leaves;
-- 3. Lighting's ClockTime and an AlignOrientation's names for the parts of its CFrame;
-- 4. the Terrain, which keeps nothing of most writes: IsPropertyModified and a reset by each of those names.
-- members: Instance:ResetPropertyToDefault, Instance:IsPropertyModified
local function three(...)
	-- (no sign on a zero)
	return (string.gsub(string.format("%.3f %.3f %.3f", ...), "%-(0%.000)", "%1"))
end
local function show(Value)
	if typeof(Value) == "Color3" then
		return Value:ToHex()
	elseif typeof(Value) == "CFrame" then
		local Look = Value.LookVector
		return `at {three(Value.X, Value.Y, Value.Z)} looking {three(Look.X, Look.Y, Look.Z)}`
	elseif typeof(Value) == "Vector3" then
		return three(Value.X, Value.Y, Value.Z)
	elseif typeof(Value) == "Font" then
		return `{string.match(Value.Family, "([^/]*)$")}/{Value.Weight.Name}`
	elseif typeof(Value) == "Content" then
		return if Value.Uri then `asset {string.match(Value.Uri, "%d+$")}` else "no Content"
	elseif typeof(Value) == "number" then
		return P.num(Value)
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
local function hear(Object, Heard, Names)
	Object.Changed:Connect(function(Name) table.insert(Heard, Name) end)
	for _, Name in Names do
		pcall(function()
			Object:GetPropertyChangedSignal(Name):Connect(function() table.insert(Heard, `.{Name}`) end)
		end)
	end
end
local function said(Heard)
	local Line = if #Heard == 0 then "none" else table.concat(Heard, " ")
	table.clear(Heard)
	return Line
end

-- 1. plain writes: the name written, the value, another name of the value, and what is written to that first
local Grey, NearGrey = BrickColor.new("Medium stone grey"), Color3.fromRGB(164, 162, 165)
local Black, NearBlack = BrickColor.new("Black"), Color3.fromRGB(28, 42, 53)
local Red = Color3.new(1, 0, 0)
local Light = Font.new("rbxasset://fonts/families/Arial.json", Enum.FontWeight.Light)
-- (a Content of another asset number, taken from a second CharacterMesh)
local Donor = Instance.new("CharacterMesh")
Donor.MeshId = 124
local Writes = {
	{ "Frame", "BackgroundColor3", NearGrey, "BackgroundColor" },
	{ "Frame", "BackgroundColor3", Red, "BackgroundColor" },
	{ "Frame", "BackgroundColor", Grey, "BackgroundColor3", NearGrey },
	{ "TextButton", "BackgroundColor3", NearGrey, "BackgroundColor" },
	{ "Frame", "BorderColor3", NearBlack, "BorderColor" },
	{ "Frame", "BorderColor", Black, "BorderColor3", NearBlack },
	{ "TextLabel", "TextColor3", NearBlack, "TextColor" },
	{ "TextLabel", "TextColor", Black, "TextColor3", NearBlack },
	{ "TextLabel", "TextSize", 7, "FontSize" },
	{ "TextLabel", "TextSize", 8, "FontSize" },
	{ "TextLabel", "TextSize", 30, "FontSize" },
	{ "TextLabel", "FontSize", Enum.FontSize.Size8, "TextSize", 7 },
	{ "TextLabel", "FontFace", Light, "Font" },
	{ "TextLabel", "FontFace", Font.new("rbxasset://fonts/families/Arial.json", Enum.FontWeight.Medium), "Font" },
	{ "Part", "Color", NearGrey, "BrickColor" },
	{ "Part", "Color", Red, "BrickColor" },
	{ "Part", "BrickColor", Grey, "Color", NearGrey },
	{ "Sparkles", "SparkleColor", Red, "Color" },
	{ "ScreenGui", "ScreenInsets", Enum.ScreenInsets.TopbarSafeInsets, "IgnoreGuiInset" },
	{ "ScreenGui", "ScreenInsets", Enum.ScreenInsets.None, "IgnoreGuiInset" },
	{ "ScreenGui", "IgnoreGuiInset", false, "ScreenInsets", Enum.ScreenInsets.TopbarSafeInsets },
	{ "Model", "WorldPivot", CFrame.identity, "Name" },
	{ "Model", "WorldPivot", CFrame.new(1, 2, 3), "Name" },
	{ "TrussPart", "Style", Enum.Style.NoSupports, "Name" },
	{ "CharacterMesh", "MeshId", 123, "MeshContent" },
	{ "CharacterMesh", "MeshContent", Donor.MeshContent, "MeshId" },
	{ "CharacterMesh", "OverlayTextureId", 123, "OverlayTextureContent" },
	{ "Camera", "DiagonalFieldOfView", 40, "FieldOfView" },
} :: { any }
for _, Limb in { "Head", "LeftArm", "LeftLeg", "RightArm", "RightLeg", "Torso" } do
	table.insert(Writes, { "BodyColors", `{Limb}Color3`, Color3.fromRGB(252, 234, 141), `{Limb}Color` })
	table.insert(Writes, { "BodyColors", `{Limb}Color3`, Red, `{Limb}Color` })
end
table.insert(Writes, { "BodyColors", "HeadColor", BrickColor.new("Cool yellow"), "HeadColor3", Color3.fromRGB(252, 234, 141) })
local Runs = {}
for _, Case in Writes do
	local Class, Name, Value, Other, First = table.unpack(Case, 1, 5)
	local Object = Instance.new(Class) :: any
	if First ~= nil then
		Object[Other] = First
	end
	table.insert(Runs, { Object = Object, Class = Class, Name = Name, Value = Value, Other = Other, First = First, Heard = {} } :: any)
end
task.wait()
task.wait()
for _, Run in Runs do
	Run.Before = read(Run.Object, Run.Other)
	hear(Run.Object, Run.Heard, { Run.Name, Run.Other })
	Run.Object[Run.Name] = Run.Value
	Run.After = read(Run.Object, Run.Other)
end
task.wait()
task.wait()
for _, Run in Runs do
	Run.Once = said(Run.Heard)
	Run.Object[Run.Name] = Run.Value
end
task.wait()
task.wait()
for _, Run in Runs do
	print(`{Run.Class}.{Run.Name} = {show(Run.Value)}{if Run.First ~= nil then ` after {Run.Other} = {show(Run.First)}` else ""}: `
		.. `{Run.Other} reads {Run.Before} then {Run.After}, events {Run.Once}, written again {said(Run.Heard)}`)
end

-- 2. an Attachment's names
local Names = { "CFrame", "Position", "Orientation", "Rotation", "Axis", "SecondaryAxis", "WorldCFrame", "WorldPosition", "WorldOrientation", "WorldRotation", "WorldAxis", "WorldSecondaryAxis" }
local Held = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0)
local Rows = {}
for _, Where in { "in a turned part", "in no part" } do
	for Index = 0, #Names do
		local Point, Part = Instance.new("Attachment"), nil
		if Where == "in a turned part" then
			-- (kept in Rows: a part nothing holds is collected, and its attachment is then in none)
			Part = Instance.new("Part")
			Part.CFrame = CFrame.new(10, 4, 0) * CFrame.Angles(0, math.rad(30), 0)
			Point.Parent = Part
		end
		if Index > 0 then
			Point.CFrame = Held
		end
		table.insert(Rows, { Point = Point, Part = Part, Where = Where, By = Names[Index], Heard = {} } :: any)
	end
end
task.wait()
task.wait()
local function marks(Point)
	local Line = {}
	for _, Name in Names do
		local Answer = modified(Point, Name)
		table.insert(Line, if Answer == "true" then "T" elseif Answer == "false" then "f" else "!")
	end
	return table.concat(Line)
end
print(`modified (T), not (f) or refused (!), a letter for each of {table.concat(Names, " ")}`)
for _, Row in Rows do
	Row.Before = marks(Row.Point)
	if Row.By then
		hear(Row.Point, Row.Heard, {})
		local Ok, Message = pcall(function() Row.Point:ResetPropertyToDefault(Row.By) end)
		Row.Answer = if Ok then "ok" else "error " .. P.err(Message)
	end
end
task.wait()
task.wait()
for _, Row in Rows do
	if Row.By then
		print(`Attachment {Row.Where} by {Row.By}: {Row.Before} -> {Row.Answer} {marks(Row.Point)}, {show(Row.Point.CFrame)}, `
			.. `in the world {show(Row.Point.WorldCFrame)}, events {said(Row.Heard)}`)
	else
		print(`Attachment {Row.Where}, never written: {Row.Before}`)
	end
end

-- 3. other names of a part of a value that no other probe resets
for _, By in { "CFrame", "LookAtPosition", "PrimaryAxis", "SecondaryAxis" } do
	local Object, Heard = Instance.new("AlignOrientation") :: any, {}
	Object.CFrame = Held
	task.wait()
	hear(Object, Heard, {})
	local Before = `{modified(Object, "CFrame")} {modified(Object, By)}`
	local Ok, Message = pcall(function() Object:ResetPropertyToDefault(By) end)
	task.wait()
	print(`AlignOrientation by {By}: {Before} -> {if Ok then "ok" else "error " .. P.err(Message)} {modified(Object, "CFrame")} {modified(Object, By)}, `
		.. `{read(Object, "CFrame")}, {read(Object, By)}, events {said(Heard)}`)
end
local Lighting = game:GetService("Lighting")
local Was = Lighting.ClockTime
for _, By in { "ClockTime", "TimeOfDay" } do
	Lighting.ClockTime = 6
	task.wait()
	local Heard = {}
	local Listening = Lighting.Changed:Connect(function(Name) table.insert(Heard, Name) end)
	local Before = `{modified(Lighting, "ClockTime")} {modified(Lighting, "TimeOfDay")}`
	local Ok, Message = pcall(function() Lighting:ResetPropertyToDefault(By) end)
	task.wait()
	print(`Lighting by {By}: {Before} -> {if Ok then "ok" else "error " .. P.err(Message)} {modified(Lighting, "ClockTime")} {modified(Lighting, "TimeOfDay")}, `
		.. `{read(Lighting, "ClockTime")}, {read(Lighting, "TimeOfDay")}, events {said(Heard)}`)
	Listening:Disconnect()
end
Lighting.ClockTime = Was

-- 4. the Terrain
local Terrain = workspace.Terrain :: any
local Heard = {}
Terrain.Changed:Connect(function(Name) table.insert(Heard, Name) end)
for _, Case in {
	{ "Position", Vector3.new(1, 2, 3) }, { "Orientation", Vector3.new(0, 90, 0) }, { "Rotation", Vector3.new(0, 90, 0) }, { "CFrame", Held },
	{ "Color", Color3.new(0, 0, 1) }, { "BrickColor", BrickColor.new("Bright blue") }, { "Transparency", 0.5 }, { "Reflectance", 0.5 },
	{ "Material", Enum.Material.Neon }, { "CanCollide", false }, { "Anchored", false }, { "Locked", false }, { "Archivable", false },
	{ "Name", "Other" }, { "CanQuery", false }, { "CanTouch", false }, { "CastShadow", false }, { "Size", Vector3.new(1, 2, 3) },
} :: { any } do
	local Name, Value = Case[1], Case[2]
	local Line = `{read(Terrain, Name)} {modified(Terrain, Name)}`
	for _, By in if Name == "Color" then { "BrickColor", "Color" } else { Name } do
		Terrain[Name] = Value
		task.wait()
		Line ..= `; written {read(Terrain, Name)} {modified(Terrain, Name)}, events {said(Heard)}`
		local Ok, Message = pcall(function() Terrain:ResetPropertyToDefault(By) end)
		task.wait()
		Line ..= `; by {By} {if Ok then "ok" else "error " .. P.err(Message)} {read(Terrain, Name)} {modified(Terrain, Name)}, events {said(Heard)}`
	end
	print(`Terrain.{Name}: {Line}`)
end
