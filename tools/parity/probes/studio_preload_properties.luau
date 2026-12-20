-- Which of an instance's content properties ContentProvider:PreloadAsync fetches, how each ends for a file that is not there, what the
-- callback gets for several at once (a sound beside an image, an instance with two images, two instances with one, a tree), and what a
-- failed fetch logs. Every such case names a missing file of its own in Roblox's content folder. Then images and meshes by asset id: ones
-- Roblox's own tutorials use (loading-screens.md, sound/objects.md, basic-particle-effects.md), a mesh of its R15 rig, and ids far past
-- any asset's. All are preloaded side by side, with 20 seconds to return.
-- members: ContentProvider:PreloadAsync, ContentProvider:GetAssetFetchStatus
local ContentProvider = game:GetService("ContentProvider")
local LogService = game:GetService("LogService")
local PROPERTIES = {
	"Animation.AnimationId", "Beam.Texture", "CharacterMesh.BaseTextureContent", "CharacterMesh.MeshContent", "CharacterMesh.OverlayTextureContent",
	"ClickDetector.CursorIcon", "Decal.ColorMap", "Decal.Texture", "Decal.TextureContent", "DragDetector.ActivatedCursorIcon",
	"FloorWire.Texture", "ImageButton.HoverImage", "ImageButton.Image", "ImageButton.PressedImage", "ImageLabel.Image", "ImageLabel.ImageContent",
	"MeshPart.TextureID", "Pants.PantsTemplate", "ParticleEmitter.Texture", "ScrollingFrame.BottomImage", "ScrollingFrame.MidImage",
	"ScrollingFrame.TopImage", "Shirt.ShirtTemplate", "ShirtGraphic.Graphic", "Sky.MoonTextureId", "Sky.SkyboxBk", "Sky.SkyboxUp",
	"Sky.SunTextureId", "Sound.AudioContent", "Sound.SoundId", "SpecialMesh.MeshId", "SpecialMesh.TextureId", "Texture.Texture", "Tool.TextureId",
	"Trail.Texture", "AudioPlayer.Asset", "UIDragDetector.CursorIcon", "VideoFrame.Video", "WrapTextureTransfer.ReferenceCageMeshContent",
}
local Logged = {}
LogService.MessageOut:Connect(function(Message, Kind)
	if string.find(Message, "parity_", 1, true) then
		Logged[Kind.Name .. " " .. string.gsub(string.gsub(Message, "rbxasset://[%w_/%.]+", "<id>"), "parity_[%w_%.]+", "<file>")] = true
	end
end)
local function File(Name)
	return "rbxasset://textures/parity_" .. string.lower(string.gsub(Name, "%.", "_")) .. ".png"
end
local function Made(Name, Id)
	local Class, Property = string.match(Name, "^(%w+)%.(%w+)$")
	local Item = Instance.new(Class)
	if string.sub(Property, -7) == "Content" then
		Item[Property] = Content.fromUri(Id)
	else
		Item[Property] = Id
	end
	return Item
end
local Cases, Open = {}, 0
local function Case(Label, Ids, Items)
	local Entry = { Label = Label, Ids = Ids, Seen = {}, Outcome = "still waiting" }
	table.insert(Cases, Entry)
	Open += 1
	Entry.Thread = task.spawn(function()
		local Ok, Result = pcall(function()
			ContentProvider:PreloadAsync(Items, function(Id, Status)
				table.insert(Entry.Seen, (table.find(Ids, Id) or Id) .. " " .. Status.Name)
			end)
		end)
		Entry.Outcome = if Ok then "returned" else "error " .. P.err(Result)
		Open -= 1
	end)
end
for _, Name in PROPERTIES do
	local Ok, Item = pcall(Made, Name, File(Name))
	if Ok then
		Case(Name, { File(Name) }, { Item })
	else
		print(Name, "error", P.err(Item))
	end
end
local function Several(Label, Names, Build)
	local Ids, Items = {}, {}
	for Index, Name in Names do
		Ids[Index] = File(Label .. Index)
		Items[Index] = Made(Name, Ids[Index])
	end
	Case(Label, Ids, if Build then Build(Items, Ids) else Items)
end
Several("sound_then_image", { "Sound.SoundId", "Decal.Texture" })
Several("image_then_sound", { "Decal.Texture", "Sound.SoundId" })
Several("mesh_then_mesh", { "SpecialMesh.MeshId", "SpecialMesh.MeshId" })
Several("tree", { "Animation.AnimationId", "SpecialMesh.MeshId", "Sound.SoundId" }, function(Items)
	local Folder = Instance.new("Folder")
	Items[1].Parent, Items[2].Parent, Items[3].Parent = Folder, Folder, Items[2]
	return { Folder }
end)
Several("one_id_twice", { "SpecialMesh.MeshId", "SpecialMesh.MeshId" }, function(Items, Ids)
	Items[2].MeshId = Ids[1]
	return Items
end)
Several("one_instance_listed_twice", { "SpecialMesh.MeshId" }, function(Items)
	return { Items[1], Items[1] }
end)
Several("two_ids_of_one", { "SpecialMesh.MeshId", "SpecialMesh.TextureId" }, function(Items, Ids)
	Items[1].TextureId = Ids[2]
	return { Items[1] }
end)
for _, Entry in {
	{ "Decal.Texture", "an asset", 1266170131 }, { "ImageLabel.Image", "an asset", 4965945816 },
	{ "SpecialMesh.MeshId", "an asset", 2903918852 }, { "SpecialMesh.MeshId", "a rig's asset", 7430070991 },
	{ "Decal.Texture", "no asset", 987654321012351 }, { "ImageLabel.Image", "no asset", 987654321012352 },
	{ "SpecialMesh.MeshId", "no asset", 987654321012353 },
} do
	local Id = string.format("rbxassetid://%d", Entry[3])
	Case(Entry[1] .. " of " .. Entry[2], { Id }, { Made(Entry[1], Id) })
end
local Started = os.clock()
while Open > 0 and os.clock() - Started < 20 do
	task.wait()
end
for _, Entry in Cases do
	table.sort(Entry.Seen)
	local After = {}
	for Index, Id in Entry.Ids do
		After[Index] = ContentProvider:GetAssetFetchStatus(Id).Name
	end
	print(Entry.Label, Entry.Outcome, "callback [" .. table.concat(Entry.Seen, ", ") .. "]", "after", table.concat(After, " "))
end
task.wait(1)
local Lines = {}
for Line in Logged do
	table.insert(Lines, Line)
end
table.sort(Lines)
for _, Line in Lines do
	print("logged", Line)
end
