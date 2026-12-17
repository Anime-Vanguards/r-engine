-- EditableImage:DrawImageProjected and SampleImageProjected as Roblox's reference states them (expected/docs_editable_image_projected.txt
-- names the page): a decal projected onto a square through its UV map, what the projector's size, facing, fade and blend settings
-- leave of it, and the sample that reads it back, "the inverse of DrawImageProjected". Every pixel read is well inside a region of one
-- colour, as the page gives no rule for an edge
-- members: EditableImage:DrawImageProjected, EditableImage:SampleImageProjected
local AssetService = game:GetService("AssetService")
local function Image(Size, Color, Transparency)
	local New = AssetService:CreateEditableImage({ Size = Size })
	New:DrawRectangle(Vector2.zero, Size, Color, Transparency or 0, Enum.ImageCombineType.Overwrite)
	return New
end
local function Read(From, X, Y)
	local Pixel = From:ReadPixelsBuffer(Vector2.new(X, Y), Vector2.one)
	return string.format("%d,%d,%d,%d", buffer.readu8(Pixel, 0), buffer.readu8(Pixel, 1), buffer.readu8(Pixel, 2), buffer.readu8(Pixel, 3))
end
local Red, Green, Blue, Black = Color3.new(1, 0, 0), Color3.new(0, 1, 0), Color3.new(0, 0, 1), Color3.new(0, 0, 0)

-- a square of 4 by 4 studs facing +Z, its UVs running with X from 0 to 1
local function Square(Mesh, Z)
	local Ids = {}
	for At, Corner in { Vector2.new(0, 0), Vector2.new(1, 0), Vector2.new(1, 1), Vector2.new(0, 1) } do
		Ids[At] = {
			Mesh:AddVertex(Vector3.new(Corner.X * 4 - 2, Corner.Y * 4 - 2, Z)),
			Mesh:AddUV(Vector2.new(Corner.X, 1 - Corner.Y)),
		}
	end
	for _, Face in { { 1, 2, 3 }, { 1, 3, 4 } } do
		local Id = Mesh:AddTriangle(Ids[Face[1]][1], Ids[Face[2]][1], Ids[Face[3]][1])
		Mesh:SetFaceUVs(Id, { Ids[Face[1]][2], Ids[Face[2]][2], Ids[Face[3]][2] })
	end
end
local Mesh = AssetService:CreateEditableMesh()
Square(Mesh, 0)

-- the decal: its left half red, its right half blue
local Decal = Image(Vector2.new(16, 16), Red)
Decal:DrawRectangle(Vector2.new(8, 0), Vector2.new(8, 16), Blue, 0, Enum.ImageCombineType.Overwrite)
local function Projection(Changes)
	local Config = { Position = Vector3.new(0, 0, 1), Direction = Vector3.new(0, 0, -1), Up = Vector3.yAxis, Size = Vector3.new(4, 4, 4) }
	for Key, Value in Changes or {} do
		Config[Key] = Value
	end
	return Config
end
local function Draw(Changes, Brush)
	local Texture = Image(Vector2.new(32, 32), Black)
	local Config = { Decal = Decal, FadeAngle = 90, BlendIntensity = 1, ColorBlendType = Enum.ImageCombineType.Overwrite, AlphaBlendType = Enum.ImageAlphaType.Default }
	for Key, Value in Brush or {} do
		Config[Key] = Value
	end
	Texture:DrawImageProjected(Mesh, Projection(Changes), Config)
	return Texture
end

-- "Projects another EditableImage onto the surface ... and stores the result on this EditableImage using the source's UV mapping"
local Whole = Draw()
print("whole " .. Read(Whole, 8, 16) .. " " .. Read(Whole, 24, 16))
-- "Direction (Vector3) where the projector is facing": the square seen from behind shows the projector no face
print("behind-sampled " .. (function()
	local Into = Image(Vector2.new(16, 16), Green)
	Into:SampleImageProjected(Mesh, Whole, Projection({ Position = Vector3.new(0, 0, -1), Direction = Vector3.new(0, 0, 1) }), { ColorBlendType = Enum.ImageCombineType.Overwrite, AlphaBlendType = Enum.ImageAlphaType.Default, FadeAngle = 180 })
	return Read(Into, 4, 8) .. " " .. Read(Into, 12, 8)
end)())
-- "Size (Vector3) as the size of the projector", "Position ... in local space with respect to the mesh"
local Small = Draw({ Size = Vector3.new(2, 2, 4) })
print("small-outside " .. Read(Small, 3, 16) .. " " .. Read(Small, 28, 16) .. " " .. Read(Small, 16, 3))
print("small-inside " .. Read(Small, 12, 16) .. " " .. Read(Small, 20, 16))
local Moved = Draw({ Position = Vector3.new(1, 0, 1), Size = Vector3.new(2, 4, 4) })
print("moved " .. Read(Moved, 8, 16) .. " " .. Read(Moved, 19, 16) .. " " .. Read(Moved, 28, 16))
-- "Up (Vector3) as the up vector of the projector": turned half round, the decal's halves change sides
local Turned = Draw({ Up = -Vector3.yAxis })
print("turned " .. Read(Turned, 8, 16) .. " " .. Read(Turned, 24, 16))
-- "BlendIntensity (number) as the value between 0 and 1 which controls how much of the projection is blended into the resulting image"
print("intensity-0 " .. Read(Draw(nil, { BlendIntensity = 0, ColorBlendType = Enum.ImageCombineType.AlphaBlend }), 8, 16))
print("intensity-1 " .. Read(Draw(nil, { BlendIntensity = 1, ColorBlendType = Enum.ImageCombineType.AlphaBlend }), 8, 16))

-- "it reads from the mesh texture and writes the sampled pixels into this image in place"
local function Sample(Source, Texture, Changes)
	local Into = Image(Vector2.new(16, 16), Green)
	Into:SampleImageProjected(Source, Texture, Projection(Changes), { ColorBlendType = Enum.ImageCombineType.Overwrite, AlphaBlendType = Enum.ImageAlphaType.Default, FadeAngle = 180 })
	return Into
end
local Back = Sample(Mesh, Whole)
print("sampled " .. Read(Back, 4, 8) .. " " .. Read(Back, 12, 8))
-- "Only mesh surfaces facing the projector and within the projection volume are sampled"
local Deep = Sample(Mesh, Whole, { Position = Vector3.new(0, 0, 50) })
print("sampled-too-far " .. Read(Deep, 4, 8) .. " " .. Read(Deep, 12, 8))
-- "When multiple mesh surfaces project to the same destination pixel, the closest surface is used": a second square nearer the
-- projector, its UVs all in a green corner of the texture
local Two = AssetService:CreateEditableMesh()
Square(Two, 0)
local Near = { Vector3.new(-2, -2, 0.5), Vector3.new(2, -2, 0.5), Vector3.new(2, 2, 0.5), Vector3.new(-2, 2, 0.5) }
local Corner = {}
for At, Position in Near do
	Corner[At] = { Two:AddVertex(Position), Two:AddUV(Vector2.new(0.75, 0.75) + Vector2.new(Position.X, Position.Y) * 0.02) }
end
for _, Face in { { 1, 2, 3 }, { 1, 3, 4 } } do
	local Id = Two:AddTriangle(Corner[Face[1]][1], Corner[Face[2]][1], Corner[Face[3]][1])
	Two:SetFaceUVs(Id, { Corner[Face[1]][2], Corner[Face[2]][2], Corner[Face[3]][2] })
end
local Map = Image(Vector2.new(32, 32), Red)
Map:DrawRectangle(Vector2.new(16, 16), Vector2.new(16, 16), Blue, 0, Enum.ImageCombineType.Overwrite)
local Closest = Sample(Two, Map)
print("sampled-closest " .. Read(Closest, 4, 8) .. " " .. Read(Closest, 12, 8))
