-- EditableImage cases the reference leaves open, for a Studio recording: sizes past 1024 or below 1 and fractional ones, a
-- new image's pixels, DrawRectangle outside the canvas (the reference says it "cannot be"), buffers of the wrong length and
-- regions outside the image, a half transparency's alpha byte, AlphaBlend of a half-transparent source, which way a
-- 90-degree DrawImageTransformed turns, whether DrawLine's end points are drawn, the bilinear default sampling, and an image
-- used after Destroy
-- members: AssetService:CreateEditableImage, EditableImage.Size, EditableImage:ReadPixelsBuffer, EditableImage:WritePixelsBuffer
-- members: EditableImage:DrawRectangle, EditableImage:DrawImage, EditableImage:DrawImageTransformed, EditableImage:DrawLine
-- members: EditableImage:Destroy
local AssetService = game:GetService("AssetService")
local OW, AB, AT, AAOff = Enum.ImageCombineType.Overwrite, Enum.ImageCombineType.AlphaBlend, Enum.ImageAlphaType.Default, Enum.AntiAliasing.Disabled

local function check(Label, Call)
	local Results = table.pack(pcall(Call))
	if Results[1] then
		local Out = {}
		for Index = 2, Results.n do
			table.insert(Out, tostring(Results[Index]))
		end
		print(Label .. " ok " .. table.concat(Out, " "))
	else
		print(Label .. " error " .. P.err(Results[2]))
	end
end
local function make(Width, Height)
	return AssetService:CreateEditableImage({ Size = Vector2.new(Width, Height) })
end
local function pixels(Image)
	local Size = Image.Size
	local Bytes = Image:ReadPixelsBuffer(Vector2.zero, Size)
	local Out = {}
	for Index = 0, Size.X * Size.Y - 1 do
		table.insert(Out, string.format("%02x%02x%02x%02x", buffer.readu8(Bytes, Index * 4), buffer.readu8(Bytes, Index * 4 + 1), buffer.readu8(Bytes, Index * 4 + 2), buffer.readu8(Bytes, Index * 4 + 3)))
	end
	return table.concat(Out, " ")
end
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

-- sizes
for _, Size in { { 1025, 1025 }, { 1024, 1025 }, { 0, 0 }, { 1, 0 }, { -1, 4 }, { 2.5, 3.7 } } do
	check("create-size-" .. Size[1] .. "x" .. Size[2], function()
		local Image = make(Size[1], Size[2])
		if Image == nil then
			return "nil"
		end
		local Line = P.nums(Image.Size.X, Image.Size.Y)
		Image:Destroy()
		return Line
	end)
end
check("create-no-size-key", function()
	local Image = AssetService:CreateEditableImage({})
	local Line = P.nums(Image.Size.X, Image.Size.Y)
	Image:Destroy()
	return Line
end)
-- a new image's bytes
check("blank-pixels", function()
	local Image = make(2, 1)
	local Line = pixels(Image)
	Image:Destroy()
	return Line
end)
-- DrawRectangle "cannot be outside the canvas bounds"; a rectangle running past the edge
check("rect-outside", function()
	local Image = fill(make(2, 2), 0, 0, 0, 255)
	Image:DrawRectangle(Vector2.new(-1, 0), Vector2.new(2, 1), Color3.new(1, 0, 0), 0, OW, AT)
	return pixels(Image)
end)
check("rect-past-edge", function()
	local Image = fill(make(2, 2), 0, 0, 0, 255)
	Image:DrawRectangle(Vector2.new(1, 1), Vector2.new(5, 5), Color3.new(1, 0, 0), 0, OW, AT)
	return pixels(Image)
end)
-- buffers and regions
check("write-short-buffer", function()
	local Image = make(2, 2)
	Image:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), buffer.create(15))
	return pixels(Image)
end)
check("write-long-buffer", function()
	local Image = make(2, 2)
	Image:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), buffer.create(17))
	return pixels(Image)
end)
check("read-outside", function()
	return buffer.len(make(2, 2):ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 2)))
end)
check("read-negative", function()
	return buffer.len(make(2, 2):ReadPixelsBuffer(Vector2.new(-1, 0), Vector2.new(1, 1)))
end)
check("read-zero-size", function()
	return buffer.len(make(2, 2):ReadPixelsBuffer(Vector2.zero, Vector2.zero))
end)
-- transparency 0.5 over opaque black, Overwrite and AlphaBlend
check("rect-half-overwrite", function()
	local Image = fill(make(1, 1), 0, 0, 0, 255)
	Image:DrawRectangle(Vector2.zero, Vector2.one, Color3.new(1, 1, 1), 0.5, OW, AT)
	return pixels(Image)
end)
check("rect-half-alphablend", function()
	local Image = fill(make(1, 1), 0, 0, 0, 255)
	Image:DrawRectangle(Vector2.zero, Vector2.one, Color3.new(1, 1, 1), 0.5, AB, AT)
	return pixels(Image)
end)
check("draw-image-half-alphablend", function()
	local Image = fill(make(1, 1), 0, 0, 255, 255)
	Image:DrawImage(Vector2.zero, fill(make(1, 1), 255, 0, 0, 128), AB, AT)
	return pixels(Image)
end)
check("draw-image-half-over-transparent", function()
	local Image = fill(make(1, 1), 0, 0, 255, 0)
	Image:DrawImage(Vector2.zero, fill(make(1, 1), 255, 0, 0, 128), AB, AT)
	return pixels(Image)
end)
-- DrawImageTransformed: a 90-degree turn, and the default (bilinear) sampling of an unscaled copy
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
check("transformed-rot90", function()
	local Image = fill(make(2, 2), 0, 0, 0, 255)
	Image:DrawImageTransformed(Vector2.new(1, 1), Vector2.one, 90, source(), { SamplingMode = Enum.ResamplerMode.Pixelated })
	return pixels(Image)
end)
check("transformed-bilinear-identity", function()
	local Image = fill(make(2, 2), 0, 0, 0, 255)
	Image:DrawImageTransformed(Vector2.new(1, 1), Vector2.one, 0, source())
	return pixels(Image)
end)
check("transformed-mirror", function()
	local Image = fill(make(2, 2), 0, 0, 0, 255)
	Image:DrawImageTransformed(Vector2.new(1, 1), Vector2.new(-1, 1), 0, source(), { SamplingMode = Enum.ResamplerMode.Pixelated })
	return pixels(Image)
end)
-- DrawLine's end points, a one-pixel line, and anti-aliasing on
check("line-endpoints", function()
	local Image = fill(make(5, 1), 0, 0, 0, 255)
	Image:DrawLine(Vector2.new(1, 0), Vector2.new(3, 0), Color3.new(1, 0, 0), 0, OW, AAOff, AT)
	return pixels(Image)
end)
check("line-point", function()
	local Image = fill(make(3, 1), 0, 0, 0, 255)
	Image:DrawLine(Vector2.new(1, 0), Vector2.new(1, 0), Color3.new(1, 0, 0), 0, OW, AAOff, AT)
	return pixels(Image)
end)
check("line-diagonal-aa", function()
	local Image = fill(make(3, 3), 0, 0, 0, 255)
	Image:DrawLine(Vector2.new(0, 0), Vector2.new(2, 2), Color3.new(1, 1, 1), 0, OW, Enum.AntiAliasing.Enabled, AT)
	return pixels(Image)
end)
-- after Destroy
check("after-destroy-size", function()
	local Image = make(2, 2)
	Image:Destroy()
	return P.nums(Image.Size.X, Image.Size.Y)
end)
check("after-destroy-read", function()
	local Image = make(2, 2)
	Image:Destroy()
	return buffer.len(Image:ReadPixelsBuffer(Vector2.zero, Vector2.one))
end)
check("destroy-twice", function()
	local Image = make(2, 2)
	Image:Destroy()
	Image:Destroy()
	return "done"
end)
