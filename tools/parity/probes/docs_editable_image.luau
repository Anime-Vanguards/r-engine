-- EditableImage as Roblox's reference states it (expected/docs_editable_image.txt names the pages): CreateEditableImage's
-- 512x512 default and its Size option up to 1024x1024, Size refusing a write, ReadPixelsBuffer's RGBA buffer of
-- Size.X * Size.Y * 4 bytes, WritePixelsBuffer's bytes read back, DrawRectangle's colour and alpha (transparency 1 is alpha 0,
-- the alpha-lock modes), DrawImage's AlphaBlend and Overwrite and its partly-outside positions, DrawImageTransformed's
-- pivot, scale and 180-degree turn (nearest-neighbour sampling), DrawLine's one-pixel thickness and DrawCircle's coverage
-- with an off-canvas centre allowed, the draw methods' stated default arguments, and Destroy returning nothing
-- members: AssetService:CreateEditableImage, EditableImage.Size, EditableImage:ReadPixelsBuffer, EditableImage:WritePixelsBuffer
-- members: EditableImage:DrawRectangle, EditableImage:DrawImage, EditableImage:DrawImageTransformed, EditableImage:DrawLine
-- members: EditableImage:DrawCircle
-- not counted (only type, existence, no-error or a read-back): EditableImage:Destroy
local AssetService = game:GetService("AssetService")

local function make(Width, Height)
	return AssetService:CreateEditableImage({ Size = Vector2.new(Width, Height) })
end
-- one pixel's RGBA bytes as hex
local function px(Image, X, Y)
	local Bytes = Image:ReadPixelsBuffer(Vector2.new(X, Y), Vector2.one)
	return string.format("%02x%02x%02x%02x", buffer.readu8(Bytes, 0), buffer.readu8(Bytes, 1), buffer.readu8(Bytes, 2), buffer.readu8(Bytes, 3))
end
local function hex(Bytes)
	local Out = {}
	for Index = 0, buffer.len(Bytes) - 1 do
		table.insert(Out, string.format("%02x", buffer.readu8(Bytes, Index)))
	end
	return table.concat(Out)
end
-- every pixel set to one RGBA value
local function fill(Image, R, G, B, A)
	local Size = Image.Size
	local Bytes = buffer.create(Size.X * Size.Y * 4)
	for Index = 0, Size.X * Size.Y - 1 do
		buffer.writeu8(Bytes, Index * 4, R)
		buffer.writeu8(Bytes, Index * 4 + 1, G)
		buffer.writeu8(Bytes, Index * 4 + 2, B)
		buffer.writeu8(Bytes, Index * 4 + 3, A)
	end
	Image:WritePixelsBuffer(Vector2.zero, Size, Bytes)
	return Image
end
-- a 2x2 opaque source: red, green / blue, white
local function source()
	local Image = make(2, 2)
	local Bytes = buffer.create(16)
	for Index, Pixel in { { 255, 0, 0, 255 }, { 0, 255, 0, 255 }, { 0, 0, 255, 255 }, { 255, 255, 255, 255 } } do
		for Channel = 1, 4 do
			buffer.writeu8(Bytes, (Index - 1) * 4 + Channel - 1, Pixel[Channel])
		end
	end
	Image:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), Bytes)
	return Image
end
local Red = Color3.new(1, 0, 0)
-- a draw call that throws prints its error and the probe goes on (the pixel lines after it then show what it left)
local function try(Call)
	local Ok, Message = pcall(Call)
	if not Ok then
		print("draw-error " .. P.err(Message))
	end
end

-- "By default, the resolution is set at 512x512, but you can specify a different size using the method's option table"
local Default = AssetService:CreateEditableImage()
print("create-default-size " .. P.nums(Default.Size.X, Default.Size.Y))
Default:Destroy()
local Small = make(4, 3)
print("create-size " .. P.nums(Small.Size.X, Small.Size.Y))
print("size-type " .. typeof(Small.Size))
-- "The maximum size is 1024x1024"
local Largest = make(1024, 1024)
print("create-max-size " .. P.nums(Largest.Size.X, Largest.Size.Y))
Largest:Destroy()
-- "An EditableImage cannot be resized; this property is read-only"
print("size-write-throws " .. tostring(not pcall(function()
	Small.Size = Vector2.new(2, 2)
end)))
print("size-after-write " .. P.nums(Small.Size.X, Small.Size.Y))

-- "The length of the buffer can be calculated as Size.X * Size.Y * 4 bytes"
print("read-type " .. typeof(Small:ReadPixelsBuffer(Vector2.zero, Small.Size)))
print("read-length-full " .. buffer.len(Small:ReadPixelsBuffer(Vector2.zero, Small.Size)))
print("read-length-2x2 " .. buffer.len(Small:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 2))))
print("read-length-1x1 " .. buffer.len(Small:ReadPixelsBuffer(Vector2.new(3, 2), Vector2.one)))

-- WritePixelsBuffer writes four bytes per pixel (red, green, blue, alpha) that ReadPixelsBuffer returns
local Pattern = buffer.create(48)
for Index = 0, 47 do
	buffer.writeu8(Pattern, Index, (Index * 7) % 256)
end
Small:WritePixelsBuffer(Vector2.zero, Vector2.new(4, 3), Pattern)
print("roundtrip-equal " .. tostring(buffer.tostring(Small:ReadPixelsBuffer(Vector2.zero, Small.Size)) == buffer.tostring(Pattern)))
print("roundtrip-pixel-1-0 " .. px(Small, 1, 0))
print("roundtrip-pixel-3-2 " .. px(Small, 3, 2))
-- a 2x1 region written at (1, 1): only those two pixels change
local Region = buffer.create(8)
for Index, Byte in { 255, 0, 0, 255, 0, 255, 0, 255 } do
	buffer.writeu8(Region, Index - 1, Byte)
end
Small:WritePixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 1), Region)
print("region-1-1 " .. px(Small, 1, 1))
print("region-2-1 " .. px(Small, 2, 1))
print("region-left-unchanged " .. px(Small, 0, 1))
print("region-right-unchanged " .. px(Small, 3, 1))
print("region-read " .. hex(Small:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 1))))
Small:Destroy()

-- the draw calls below pass every argument; the defaults the pages give are checked on their own, each on a 1x1 opaque
-- black canvas, as the pixel the call leaves (or its error)
local OW, AB, AT, AAOff = Enum.ImageCombineType.Overwrite, Enum.ImageCombineType.AlphaBlend, Enum.ImageAlphaType.Default, Enum.AntiAliasing.Disabled
local function defaults(Label, Call)
	local Canvas = fill(make(1, 1), 0, 0, 0, 255)
	local Ok, Message = pcall(Call, Canvas)
	print(Label .. " " .. (if Ok then px(Canvas, 0, 0) else "error " .. P.err(Message)))
	Canvas:Destroy()
end

-- DrawRectangle: size in pixels from the top-left position
local Canvas = fill(make(4, 4), 0, 0, 0, 255)
try(function() Canvas:DrawRectangle(Vector2.new(1, 1), Vector2.new(2, 2), Red, 0, OW, AT) end)
print("rect-inside-1-1 " .. px(Canvas, 1, 1))
print("rect-inside-2-2 " .. px(Canvas, 2, 2))
print("rect-outside-0-0 " .. px(Canvas, 0, 0))
print("rect-outside-3-1 " .. px(Canvas, 3, 1))
print("rect-outside-3-3 " .. px(Canvas, 3, 3))
try(function() Canvas:DrawRectangle(Vector2.new(0, 0), Vector2.new(1, 1), Color3.new(0, 1, 0), 0, OW, AT) end)
print("rect-green " .. px(Canvas, 0, 0))
try(function() Canvas:DrawRectangle(Vector2.new(3, 3), Vector2.new(1, 1), Color3.new(0, 0, 1), 0, OW, AT) end)
print("rect-blue " .. px(Canvas, 3, 3))
-- transparency 1 is "fully transparent": Overwrite leaves alpha 0
try(function() Canvas:DrawRectangle(Vector2.new(0, 3), Vector2.new(1, 1), Red, 1, OW, AT) end)
print("rect-transparent-alpha " .. string.sub(px(Canvas, 0, 3), 7, 8))
-- LockCanvasAlpha: "The alpha values of the image will not be modified"; LockCanvasColor: "The color values of the image will not be modified"
fill(Canvas, 0, 0, 0, 128)
print("rect-lock-alpha-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(0, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasAlpha) end))))
print("rect-lock-alpha-alpha " .. string.sub(px(Canvas, 0, 0), 7, 8))
print("rect-lock-color-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(1, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasColor) end))))
print("rect-lock-color-color " .. string.sub(px(Canvas, 1, 0), 1, 6))
Canvas:Destroy()
-- transparency "Default is 0", combineType Overwrite, alphaBlendType Default: an opaque red pixel
defaults("rect-defaults", function(Image)
	Image:DrawRectangle(Vector2.zero, Vector2.one, Red)
end)

-- DrawImage: AlphaBlend with an opaque source covers the destination
local Source = source()
local Target = fill(make(3, 3), 0, 0, 0, 255)
try(function() Target:DrawImage(Vector2.new(1, 1), Source, AB, AT) end)
print("draw-image-1-1 " .. px(Target, 1, 1))
print("draw-image-2-1 " .. px(Target, 2, 1))
print("draw-image-1-2 " .. px(Target, 1, 2))
print("draw-image-2-2 " .. px(Target, 2, 2))
print("draw-image-0-0 " .. px(Target, 0, 0))
-- "Positions outside the canvas bounds are allowed such that only part of the new image is drawn"
fill(Target, 0, 0, 0, 255)
print("draw-image-outside-ok " .. tostring(pcall(function()
	Target:DrawImage(Vector2.new(-1, -1), Source, AB, AT)
end)))
print("draw-image-outside-0-0 " .. px(Target, 0, 0))
print("draw-image-outside-1-0 " .. px(Target, 1, 0))
print("draw-image-outside-0-1 " .. px(Target, 0, 1))
-- Overwrite: "Overwrites all pixels in the destination image with pixels from the source image" (alpha included)
local Translucent = fill(make(1, 1), 255, 0, 0, 128)
fill(Target, 0, 0, 0, 255)
try(function() Target:DrawImage(Vector2.new(2, 2), Translucent, OW, AT) end)
print("draw-image-overwrite " .. px(Target, 2, 2))
-- AlphaBlend "based on the alpha of the source pixels": a source alpha of 0 leaves the destination
local Clear = fill(make(1, 1), 255, 0, 0, 0)
try(function() Target:DrawImage(Vector2.new(0, 0), Clear, AB, AT) end)
print("draw-image-clear-source " .. px(Target, 0, 0))
Target:Destroy()
-- combineType "Default is Enum.ImageCombineType.AlphaBlend": the fully transparent source leaves the black pixel (Overwrite
-- would leave ff000000)
defaults("draw-image-defaults", function(Image)
	Image:DrawImage(Vector2.zero, Clear)
end)

-- DrawImageTransformed: "position ... where the pivot point of the source image will be placed", PivotPoint defaulting to
-- "the center of the source image (i.e. Image.Size / 2)"; Pixelated is nearest-neighbour sampling
local Pixelated = { SamplingMode = Enum.ResamplerMode.Pixelated }
local Transformed = fill(make(4, 4), 0, 0, 0, 255)
try(function() Transformed:DrawImageTransformed(Vector2.new(2, 2), Vector2.one, 0, Source, Pixelated) end)
print("transformed-1-1 " .. px(Transformed, 1, 1))
print("transformed-2-1 " .. px(Transformed, 2, 1))
print("transformed-1-2 " .. px(Transformed, 1, 2))
print("transformed-2-2 " .. px(Transformed, 2, 2))
print("transformed-0-0 " .. px(Transformed, 0, 0))
print("transformed-3-3 " .. px(Transformed, 3, 3))
fill(Transformed, 0, 0, 0, 255)
try(function() Transformed:DrawImageTransformed(Vector2.zero, Vector2.one, 0, Source, { SamplingMode = Enum.ResamplerMode.Pixelated, PivotPoint = Vector2.zero }) end)
print("transformed-pivot0-0-0 " .. px(Transformed, 0, 0))
print("transformed-pivot0-1-1 " .. px(Transformed, 1, 1))
print("transformed-pivot0-2-2 " .. px(Transformed, 2, 2))
-- scale 2 about the centre: each source pixel covers 2x2 destination pixels
fill(Transformed, 0, 0, 0, 255)
try(function() Transformed:DrawImageTransformed(Vector2.new(2, 2), Vector2.new(2, 2), 0, Source, Pixelated) end)
print("transformed-scale2-0-0 " .. px(Transformed, 0, 0))
print("transformed-scale2-2-0 " .. px(Transformed, 2, 0))
print("transformed-scale2-0-2 " .. px(Transformed, 0, 2))
print("transformed-scale2-2-2 " .. px(Transformed, 2, 2))
-- 180 degrees about the centre swaps opposite corners
fill(Transformed, 0, 0, 0, 255)
try(function() Transformed:DrawImageTransformed(Vector2.new(2, 2), Vector2.one, 180, Source, Pixelated) end)
print("transformed-rot180-1-1 " .. px(Transformed, 1, 1))
print("transformed-rot180-2-1 " .. px(Transformed, 2, 1))
print("transformed-rot180-1-2 " .. px(Transformed, 1, 2))
print("transformed-rot180-2-2 " .. px(Transformed, 2, 2))
Transformed:Destroy()

-- DrawLine: "one pixel thick"; with anti-aliasing disabled its edges are hard, so a horizontal line colours exactly one pixel
-- of a column, away from the top and bottom rows
local Lines = fill(make(5, 5), 0, 0, 0, 255)
try(function() Lines:DrawLine(Vector2.new(0, 2), Vector2.new(4, 2), Red, 0, OW, AAOff, AT) end)
local Count = 0
for Y = 0, 4 do
	if px(Lines, 2, Y) == "ff0000ff" then
		Count += 1
	end
end
print("line-column-count " .. Count)
print("line-top-row " .. px(Lines, 2, 0))
print("line-bottom-row " .. px(Lines, 2, 4))
Lines:Destroy()

-- DrawCircle: a radius-2 circle covers its centre pixel and not the canvas corners
local Circles = fill(make(7, 7), 0, 0, 0, 255)
try(function() Circles:DrawCircle(Vector2.new(3, 3), 2, Red, 0, OW, AAOff, AT) end)
print("circle-centre " .. px(Circles, 3, 3))
print("circle-corner " .. px(Circles, 0, 0))
print("circle-far-corner " .. px(Circles, 6, 6))
-- "Positions outside the canvas bounds are allowed"
fill(Circles, 0, 0, 0, 255)
print("circle-offcanvas-ok " .. tostring(pcall(function()
	Circles:DrawCircle(Vector2.new(-10, -10), 2, Red, 0, OW, AAOff, AT)
end)))
print("circle-offcanvas-0-0 " .. px(Circles, 0, 0))
-- transparency 0 and Overwrite by default (anti-aliasing softens only the edges): the pixel at a radius-3 circle's centre
defaults("circle-defaults", function(Image)
	Image:DrawCircle(Vector2.zero, 3, Color3.new(0, 0, 1))
end)

-- Destroy returns nothing
print("destroy-results " .. select("#", Circles:Destroy()))
Source:Destroy()
Translucent:Destroy()
Clear:Destroy()
