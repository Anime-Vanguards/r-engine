-- What Roblox's reference states of the draw calls' defaults and the canvas locks
-- (expected/docs_editable_image_conflict.txt names the page), kept apart from docs_editable_image.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: EditableImage:DrawRectangle, EditableImage:DrawImage, EditableImage:DrawCircle
local AssetService = game:GetService("AssetService")

local function make(Width, Height)
	return AssetService:CreateEditableImage({ Size = Vector2.new(Width, Height) })
end
-- one pixel's RGBA bytes as hex
local function px(Image, X, Y)
	local Bytes = Image:ReadPixelsBuffer(Vector2.new(X, Y), Vector2.one)
	return string.format("%02x%02x%02x%02x", buffer.readu8(Bytes, 0), buffer.readu8(Bytes, 1), buffer.readu8(Bytes, 2), buffer.readu8(Bytes, 3))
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
local Red = Color3.new(1, 0, 0)
local OW, AB, AT, AAOff = Enum.ImageCombineType.Overwrite, Enum.ImageCombineType.AlphaBlend, Enum.ImageAlphaType.Default, Enum.AntiAliasing.Disabled
local function defaults(Label, Call)
	local Canvas = fill(make(1, 1), 0, 0, 0, 255)
	local Ok, Message = pcall(Call, Canvas)
	print(Label .. " " .. (if Ok then px(Canvas, 0, 0) else "error " .. P.err(Message)))
	Canvas:Destroy()
end
local Canvas = fill(make(4, 4), 0, 0, 0, 255)
local Clear = fill(make(1, 1), 255, 0, 0, 0)
-- LockCanvasAlpha: "The alpha values of the image will not be modified"; LockCanvasColor: "The color values of the image
-- will not be modified"
print("rect-lock-alpha-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(0, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasAlpha) end))))
print("rect-lock-color-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(1, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasColor) end))))
-- transparency "Default is 0", combineType Overwrite, alphaBlendType Default: an opaque red pixel
defaults("rect-defaults", function(Image)
	Image:DrawRectangle(Vector2.zero, Vector2.one, Red)
end)
-- combineType "Default is Enum.ImageCombineType.AlphaBlend": the fully transparent source leaves the black pixel (Overwrite
-- would leave ff000000)
defaults("draw-image-defaults", function(Image)
	Image:DrawImage(Vector2.zero, Clear)
end)
-- transparency 0 and Overwrite by default (anti-aliasing softens only the edges): the pixel at a radius-3 circle's centre
defaults("circle-defaults", function(Image)
	Image:DrawCircle(Vector2.zero, 3, Color3.new(0, 0, 1))
end)
