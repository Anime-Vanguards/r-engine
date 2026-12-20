-- ContentProvider:PreloadAsync of files in Roblox's own content folder, as a text and through an instance that has one, and of instances
-- whose file that folder lacks. For each, whether the call returns within 10 seconds, what its callback gets, and what
-- GetAssetFetchStatus reads before and after. Every case has a file of its own, so none finds what another asked for. (Ids that name
-- nothing, as a text: studio_preload_no_asset.)
-- members: ContentProvider:PreloadAsync, ContentProvider:GetAssetFetchStatus
local ContentProvider = game:GetService("ContentProvider")
local function Preload(Label, Id, Item)
	local Before = ContentProvider:GetAssetFetchStatus(Id).Name
	local Seen, Outcome = {}, nil
	local Thread = task.spawn(function()
		local Ok, Result = pcall(function()
			ContentProvider:PreloadAsync({ Item }, function(Given, Status)
				table.insert(Seen, string.format("%s %s", if Given == Id then "the id" else string.format("%q", Given), Status.Name))
			end)
		end)
		Outcome = if Ok then "returned" else "error " .. P.err(Result)
	end)
	local Started = os.clock()
	while Outcome == nil and os.clock() - Started < 10 do
		task.wait()
	end
	if Outcome == nil then
		task.cancel(Thread)
		Outcome = "still waiting"
	end
	print(Label, "before", Before, Outcome, "callback [" .. table.concat(Seen, ", ") .. "]", "after", ContentProvider:GetAssetFetchStatus(Id).Name)
end
local function Through(Label, Class, Property, Id)
	local Item = Instance.new(Class)
	Item[Property] = Id
	Preload(Label, Id, Item)
	Item:Destroy()
end
Preload("image text", "rbxasset://textures/face.png", "rbxasset://textures/face.png")
Preload("sound text", "rbxasset://sounds/electronicpingshort.wav", "rbxasset://sounds/electronicpingshort.wav")
Preload("mesh text", "rbxasset://fonts/head.mesh", "rbxasset://fonts/head.mesh")
Through("Decal", "Decal", "Texture", "rbxasset://textures/particles/sparkles_main.dds")
Through("ImageLabel", "ImageLabel", "Image", "rbxasset://textures/ui/GuiImagePlaceholder.png")
Through("Sound", "Sound", "SoundId", "rbxasset://sounds/swordlunge.wav")
Through("SpecialMesh", "SpecialMesh", "MeshId", "rbxasset://fonts/sword.mesh")
Through("missing Decal", "Decal", "Texture", "rbxasset://textures/parity_missing_decal.png")
Through("missing ImageLabel", "ImageLabel", "Image", "rbxasset://textures/parity_missing_label.png")
Through("missing Sound", "Sound", "SoundId", "rbxasset://sounds/parity_missing.wav")
Through("missing SpecialMesh", "SpecialMesh", "MeshId", "rbxasset://fonts/parity_missing.mesh")
Through("missing Animation", "Animation", "AnimationId", "rbxasset://parity_missing_animation")
