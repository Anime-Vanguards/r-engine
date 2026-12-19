-- What a playing client and server answer for appearance members whose pages state no value a script can read, as a recording
-- of Roblox shows them (expected/world_appearance_reads.txt and expected/server/ name it): a new MeshPart's DoubleSided and a
-- write to it; UsePartColor on new unions and negations and on the unions UnionAsync, SubtractAsync and IntersectAsync make
-- from parts of one colour and of two ("When false, the parts in the union will maintain their original colors"); a Decal's
-- ColorMap and ColorMapContent written through each other, and Texture; Texture.OffsetStudsV's stored precision and
-- non-finite values; Lighting's ColorShift_Top and ColorShift_Bottom in a new place and a write outside 0-1; Beam:SetTextureOffset's
-- argument (its default "0", a number in text, text that is not one, a self of another class); Workspace.InsertPoint and
-- PGSIsEnabled; the Bypass of a new AudioEqualizer and AudioReverb; Trail:Clear's self ("This method immediately clears all
-- segments of the trail": nothing a script reads, so what it takes and refuses).
-- members: MeshPart.DoubleSided, PartOperation.UsePartColor, Decal.ColorMap, Decal.ColorMapContent, Texture.OffsetStudsV
-- members: Lighting.ColorShift_Bottom, Lighting.ColorShift_Top, Beam:SetTextureOffset, Workspace.InsertPoint, Workspace:PGSIsEnabled
-- members: AudioEqualizer.Bypass, AudioReverb.Bypass, Trail:Clear
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.num(Value)
	elseif Kind == "Color3" then
		return `Color3({P.num(Value.R)}, {P.num(Value.G)}, {P.num(Value.B)})`
	elseif Kind == "Vector3" then
		return `Vector3({P.num(Value.X)}, {P.num(Value.Y)}, {P.num(Value.Z)})`
	elseif Kind == "Content" then
		return `Content({Value.SourceType.Name}, {tostring(Value.Uri)})`
	end
	return tostring(Value)
end
-- a call's answer if it comes at once ("ok <values>" or "error <message>"), "waits" if it yields
local function Say(Label, Function, ...)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				table.insert(Parts, Show(Results[Index]))
			end
			Text = "ok " .. table.concat(Parts, " ")
		else
			Text = "error " .. P.err(Results[2])
		end
	end)
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {Text}`)
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace

local Mesh = Instance.new("MeshPart")
Say("meshpart-doublesided", function() return Mesh.DoubleSided end)
Say("meshpart-doublesided-write", function() Mesh.DoubleSided = true return Mesh.DoubleSided end)

Say("union-usepartcolor", function() return Instance.new("UnionOperation").UsePartColor end)
Say("negate-usepartcolor", function() return Instance.new("NegateOperation").UsePartColor end)
Say("union-usepartcolor-write", function()
	local Union = Instance.new("UnionOperation")
	Union.UsePartColor = true
	return Union.UsePartColor
end)
local function MakePart(Color, X)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Vector3.new(2, 2, 2)
	Part.Position = Vector3.new(X, 50, 0)
	Part.Color = Color
	Part.Parent = Folder
	return Part
end
local Red, Blue = Color3.new(1, 0, 0), Color3.new(0, 0, 1)
for _, Case in { { "union", "UnionAsync" }, { "subtract", "SubtractAsync" }, { "intersect", "IntersectAsync" } } do
	for Index, Colors in { { "one-color", Red }, { "two-colors", Blue } } do
		local Label, Second = Colors[1], Colors[2]
		local X = #Folder:GetChildren() * 10
		local A, B = MakePart(Red, X), MakePart(Second, X + 1)
		local Ok, Result = pcall(function()
			return (A :: any)[Case[2]](A, { B })
		end)
		if Ok then
			print(`{Case[1]}-{Label}: {Result.ClassName} usepartcolor {Result.UsePartColor} color {Show(Result.Color)}`)
		else
			print(`{Case[1]}-{Label}: error {P.err(Result)}`)
		end
	end
end

local Decal = Instance.new("Decal")
Say("decal-new", function() return Decal.ColorMap, Decal.ColorMapContent, Decal.Texture end)
Say("decal-colormap-write", function()
	Decal.ColorMap = "rbxassetid://123"
	return Decal.ColorMap, Decal.ColorMapContent, Decal.Texture
end)
Say("decal-colormapcontent-write", function()
	Decal.ColorMapContent = Content.fromUri("rbxassetid://456")
	return Decal.ColorMap, Decal.ColorMapContent, Decal.Texture
end)
Say("decal-colormapcontent-none", function()
	Decal.ColorMapContent = Content.none
	return Decal.ColorMap, Decal.ColorMapContent
end)
Say("decal-texture-write", function()
	Decal.Texture = "rbxassetid://789"
	return Decal.ColorMap, Decal.ColorMapContent, Decal.Texture
end)
Say("decal-colormap-number-text", function()
	Decal.ColorMap = "789"
	return Decal.ColorMap, Decal.ColorMapContent
end)
Say("decal-colormap-empty", function()
	Decal.ColorMap = ""
	return Decal.ColorMap, Decal.ColorMapContent
end)

local Texture = Instance.new("Texture")
Say("texture-offsetv-new", function() return Texture.OffsetStudsV end)
Say("texture-offsetv-tenth", function()
	Texture.OffsetStudsV = 0.1
	return string.format("%.17g", Texture.OffsetStudsV)
end)
Say("texture-offsetv-large", function()
	Texture.OffsetStudsV = -123456789
	return string.format("%.17g", Texture.OffsetStudsV)
end)
Say("texture-offsetv-nan", function()
	Texture.OffsetStudsV = 0 / 0
	return Texture.OffsetStudsV ~= Texture.OffsetStudsV
end)
Say("texture-offsetv-huge", function()
	Texture.OffsetStudsV = math.huge
	return Texture.OffsetStudsV == math.huge
end)
Say("texture-offsetv-string", function()
	(Texture :: any).OffsetStudsV = "2.5"
	return Texture.OffsetStudsV
end)

local Lighting = game:GetService("Lighting")
Say("lighting-colorshift", function() return Lighting.ColorShift_Top, Lighting.ColorShift_Bottom end)
Say("lighting-colorshift-out-of-range", function()
	local Top, Bottom = Lighting.ColorShift_Top, Lighting.ColorShift_Bottom
	Lighting.ColorShift_Top = Color3.new(2, -1, 0.5)
	Lighting.ColorShift_Bottom = Color3.new(-0.5, 3, 1)
	local A, B = Lighting.ColorShift_Top, Lighting.ColorShift_Bottom
	Lighting.ColorShift_Top, Lighting.ColorShift_Bottom = Top, Bottom
	return A, B
end)

local Beam = Instance.new("Beam")
Say("beam-settextureoffset-default", function() return Beam:SetTextureOffset() end)
Say("beam-settextureoffset-number-text", function() return Beam:SetTextureOffset("0.5") end)
Say("beam-settextureoffset-text", function() return Beam:SetTextureOffset("x") end)
Say("beam-settextureoffset-table", function() return Beam:SetTextureOffset({}) end)
Say("beam-settextureoffset-part", function() return Beam.SetTextureOffset(Instance.new("Part"), 0.5) end)

local Trail = Instance.new("Trail")
Say("trail-clear", function() return Trail:Clear() end)
Say("trail-clear-extra", function() return Trail:Clear(5) end)
Say("trail-clear-part", function() return Trail.Clear(Instance.new("Part")) end)
Say("trail-clear-none", function() return Trail.Clear() end)
Say("trail-clear-beam", function() return Trail.Clear(Instance.new("Beam")) end)

Say("insertpoint", function() return workspace.InsertPoint end)
Say("insertpoint-write", function()
	local Before = workspace.InsertPoint
	workspace.InsertPoint = Vector3.new(1, 2, 3)
	local After = workspace.InsertPoint
	workspace.InsertPoint = Before
	return After
end)
Say("pgs", function() return workspace:PGSIsEnabled() end)

Say("bypass", function() return Instance.new("AudioEqualizer").Bypass, Instance.new("AudioReverb").Bypass end)
Folder:Destroy()
