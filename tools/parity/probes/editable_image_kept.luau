-- parity: capture=hand
-- An EditableImage that only a Content, an ImageLabel or a Decal holds keeps its pixels once Luau has collected the script's own
-- references to it. A property put back to its default with ResetPropertyToDefault shows its image no more, and stays so when the
-- image is written next.
local AssetService = game:GetService("AssetService")
local function Make()
	local Image = AssetService:CreateEditableImage({ Size = Vector2.new(4, 4) })
	Image:DrawRectangle(Vector2.zero, Image.Size, Color3.new(1, 0, 0), 0, Enum.ImageCombineType.Overwrite)
	return Image
end
local function first(Image)
	return table.concat({ buffer.tostring(Image:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1))):byte(1, -1) }, " ")
end
local function content(Value)
	local Object = Value.Object
	return tostring(Value.SourceType) .. " uri=" .. tostring(Value.Uri) .. " object=" .. (if Object then Object.ClassName else "nil")
end

local Alive = setmetatable({}, { __mode = "v" })
local Kept = (function()
	local Image = Make()
	Alive.Image = Image
	return Content.fromObject(Image)
end)()
local Folder = Instance.new("Folder")
Folder.Parent = game:GetService("ReplicatedStorage")
;(function()
	local Label = Instance.new("ImageLabel")
	Label.Name, Label.ImageContent, Label.Parent = "Label", Content.fromObject(Make()), Folder
	local Decal = Instance.new("Decal")
	Decal.Name, Decal.TextureContent, Decal.Parent = "Decal", Content.fromObject(Make()), Folder
	Alive.Label, Alive.Decal = Label, Decal
end)()
-- (garbage makes the collector run: up to 10 s)
for _ = 1, 200 do
	for _ = 1, 5e4 do
		local _ = table.create(64, 0)
	end
	task.wait(0.05)
	if not next(Alive) then
		break
	end
end
print("references left", next(Alive) ~= nil)
print("Content", first(Kept.Object))
print("Label", first(Folder.Label.ImageContent.Object))
print("Decal", first(Folder.Decal.TextureContent.Object))
Folder:Destroy()

for _, Case in { { "ImageLabel", "Image", "ImageContent" }, { "Decal", "Texture", "TextureContent" }, { "MeshPart", "TextureID", "TextureContent" } } do
	local ClassName, Property, Shows = table.unpack(Case)
	local Image, Target = Make(), Instance.new(ClassName)
	Target[Shows] = Content.fromObject(Image)
	local Line = { `{ClassName} reset {Property}`, content(Target[Shows]) }
	Target:ResetPropertyToDefault(Property)
	table.insert(Line, "reset=" .. content(Target[Shows]))
	Image:DrawRectangle(Vector2.zero, Image.Size, Color3.new(0, 0, 1), 0, Enum.ImageCombineType.Overwrite)
	task.wait()
	table.insert(Line, "written=" .. content(Target[Shows]) .. " string=" .. Target[Property])
	print(table.concat(Line, " "))
end
