-- What a content file that is not there logs, case by case: each instance is made, then preloaded alone (or only made), and what
-- MessageOut gets while it waits (5 seconds at most) and in the 2 seconds after is printed, the id in it as <id>. Each case names a
-- missing file of its own in Roblox's content folder.
-- members: ContentProvider:PreloadAsync, LogService.MessageOut
local ContentProvider = game:GetService("ContentProvider")
local LogService = game:GetService("LogService")
local Current, Phase, Lines = nil, nil, {}
LogService.MessageOut:Connect(function(Message, Kind)
	if Current and string.find(Message, Current, 1, true) then
		local Shown = string.gsub(Message, string.gsub(Current, "%p", "%%%0"), "<id>")
		table.insert(Lines, Phase .. " " .. Kind.Name .. " " .. Shown)
	end
end)
local CASES = {
	{ "sound", "Sound", "SoundId", "sounds/parity_logs_sound.ogg", true },
	{ "sound made only", "Sound", "SoundId", "sounds/parity_logs_sound_made.ogg", false },
	{ "video", "VideoFrame", "Video", "textures/parity_logs_video.png", true },
	{ "video made only", "VideoFrame", "Video", "textures/parity_logs_video_made.png", false },
	{ "mesh .mesh", "SpecialMesh", "MeshId", "fonts/parity_logs_mesh.mesh", true },
	{ "mesh .png", "SpecialMesh", "MeshId", "textures/parity_logs_mesh.png", true },
	{ "mesh made only", "SpecialMesh", "MeshId", "fonts/parity_logs_mesh_made.mesh", false },
	{ "image", "Decal", "Texture", "textures/parity_logs_decal.png", true },
	{ "image made only", "Decal", "Texture", "textures/parity_logs_decal_made.png", false },
	{ "animation", "Animation", "AnimationId", "parity_logs_animation", true },
	{ "audio player", "AudioPlayer", "Asset", "sounds/parity_logs_audio_player.ogg", true },
	{ "audio player made only", "AudioPlayer", "Asset", "sounds/parity_logs_audio_player_made.ogg", false },
	{ "character mesh", "CharacterMesh", "MeshContent", "fonts/parity_logs_character.mesh", true },
	{ "cage", "WrapTextureTransfer", "ReferenceCageMeshContent", "fonts/parity_logs_cage.mesh", true },
	{ "text sound", nil, nil, "sounds/parity_logs_text.ogg", true },
}
for _, Case in CASES do
	local Label, Class, Property, File, Preload = Case[1], Case[2], Case[3], Case[4], Case[5]
	local Id = "rbxasset://" .. File
	Current, Phase, Lines = Id, "made", {}
	local Item = Id
	if Class then
		Item = Instance.new(Class)
		if string.sub(Property, -7) == "Content" then
			Item[Property] = Content.fromUri(Id)
		else
			Item[Property] = Id
		end
	end
	local Outcome = "made"
	if Preload then
		Phase, Outcome = "waiting", "still waiting"
		local Thread = task.spawn(function()
			local Ok, Problem = pcall(ContentProvider.PreloadAsync, ContentProvider, { Item })
			Outcome = if Ok then "returned" else "error " .. P.err(Problem)
		end)
		local Started = os.clock()
		while Outcome == "still waiting" and os.clock() - Started < 5 do
			task.wait()
		end
		if Outcome == "still waiting" then
			task.cancel(Thread)
		end
	end
	Phase = "after"
	task.wait(2)
	print(Label, Outcome, ContentProvider:GetAssetFetchStatus(Id).Name, "[" .. table.concat(Lines, " | ") .. "]")
	Current = nil
end
