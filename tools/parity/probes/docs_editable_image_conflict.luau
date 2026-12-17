-- What Roblox's reference states of the canvas locks
-- (expected/docs_editable_image_conflict.txt names the page), kept apart from docs_editable_image.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: EditableImage:DrawRectangle
local AssetService = game:GetService("AssetService")

local function make(Width, Height)
	return AssetService:CreateEditableImage({ Size = Vector2.new(Width, Height) })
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
local OW = Enum.ImageCombineType.Overwrite
local Canvas = fill(make(4, 4), 0, 0, 0, 255)
-- LockCanvasAlpha: "The alpha values of the image will not be modified"; LockCanvasColor: "The color values of the image
-- will not be modified"
print("rect-lock-alpha-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(0, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasAlpha) end))))
print("rect-lock-color-call " .. tostring((pcall(function() Canvas:DrawRectangle(Vector2.new(1, 0), Vector2.new(1, 1), Red, 0, OW, Enum.ImageAlphaType.LockCanvasColor) end))))
