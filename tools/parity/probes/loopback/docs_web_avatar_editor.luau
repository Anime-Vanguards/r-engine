-- parity: loopback web
-- AvatarEditorService's prompts, and what a player's yes lets a script read, as Roblox's reference states them
-- (expected/loopback/docs_web_avatar_editor.txt names the page).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: AvatarEditorService:PromptAllowInventoryReadAccess, AvatarEditorService.PromptAllowInventoryReadAccessCompleted
-- members: AvatarEditorService:GetInventoryAsync, AvatarEditorService:GetOutfitsAsync, AvatarEditorService:GetFavoriteAsync
-- members: AvatarEditorService:GetHeadShapesAsync, AvatarEditorService:PromptSetFavorite, AvatarEditorService.PromptSetFavoriteCompleted
-- members: AvatarEditorService:PromptCreateOutfit, AvatarEditorService.PromptCreateOutfitCompleted
-- members: AvatarEditorService:PromptRenameOutfit, AvatarEditorService.PromptRenameOutfitCompleted
-- members: AvatarEditorService:PromptDeleteOutfit, AvatarEditorService.PromptDeleteOutfitCompleted
-- members: AvatarEditorService:PromptUpdateOutfit, AvatarEditorService.PromptUpdateOutfitCompleted
-- members: AvatarEditorService:PromptSaveAvatar, AvatarEditorService.PromptSaveAvatarCompleted
-- the next firing of an event: called after what makes it fire, it gives the arguments (nothing after 5 s)
local function Next(Event)
	local Got
	local Connection = Event:Connect(function(...)
		Got = Got or table.pack(...)
	end)
	return function()
		for _ = 1, 100 do
			if Got then
				break
			end
			task.wait(0.05)
		end
		Connection:Disconnect()
		if Got then
			return table.unpack(Got, 1, Got.n)
		end
		return nil
	end
end
--- client
local Editor = game:GetService("AvatarEditorService")
local Hat, Shirt = Enum.AvatarAssetType.Hat, Enum.AvatarAssetType.Shirt
local Asset, Bundle = Enum.AvatarItemType.Asset, Enum.AvatarItemType.Bundle
local function Names(Pages)
	local List = {}
	for _, Item in Pages:GetCurrentPage() do
		table.insert(List, Item.Name)
	end
	return `{#List}: {table.concat(List, ", ")}`
end
-- "The prompt needs to be confirmed by the user for the developer to use AvatarEditorService:GetInventoryAsync(),
-- AvatarEditorService:GetOutfitsAsync() and AvatarEditorService:GetFavoriteAsync()"; GetHeadShapesAsync "requires the user to have accepted
-- the AvatarEditorService:PromptAllowInventoryReadAccess() prompt"
print("before", (pcall(Editor.GetInventoryAsync, Editor, { Hat })), (pcall(Editor.GetOutfitsAsync, Editor)), (pcall(Editor.GetFavoriteAsync, Editor, 997000001, Asset)), (pcall(Editor.GetHeadShapesAsync, Editor)))
local Access = Next(Editor.PromptAllowInventoryReadAccessCompleted)
Editor:PromptAllowInventoryReadAccess()
print("access", Access())
-- "owned items in the users inventory with the given AvatarAssetType"
print("hats", Names(Editor:GetInventoryAsync({ Hat })))
print("hats and shirts", Names(Editor:GetInventoryAsync({ Hat, Shirt })))
-- "Return only outfits that the user created themselves (editable outfits).", "purchased (non-editable outfits)"; "Defaults to
-- OutfitSource.All", "Defaults to OutfitType.All"
print("outfits", Names(Editor:GetOutfitsAsync()))
print("created", Names(Editor:GetOutfitsAsync(Enum.OutfitSource.Created)))
print("purchased", Names(Editor:GetOutfitsAsync(Enum.OutfitSource.Purchased)))
print("shoes", Names(Editor:GetOutfitsAsync(Enum.OutfitSource.All, Enum.OutfitType.Shoes)))
-- "returns if the Players.LocalPlayer has favorited the given bundle or asset"
print("favorite", Editor:GetFavoriteAsync(997000001, Asset), Editor:GetFavoriteAsync(997000001, Bundle), Editor:GetFavoriteAsync(997000002, Asset))
print("head shapes", table.concat(Editor:GetHeadShapesAsync(), ", "))

-- "whether the prompt succeeded, failed or permission was not granted by the user"; "Whether to favorite (`true`) or unfavorite (`false`)
-- the item."
for _, Case in { { 997000002, true }, { 997000001, false }, { 997000003, true } } do
	local Wait = Next(Editor.PromptSetFavoriteCompleted)
	Editor:PromptSetFavorite(Case[1], Asset, Case[2])
	print("set favorite", Case[1], Case[2], Wait(), Editor:GetFavoriteAsync(Case[1], Asset))
end
-- failureType: "the reason the outfit creation failed, or `nil` on success."
local Description = Instance.new("HumanoidDescription")
Description.HeightScale = 1.02
local Created = Next(Editor.PromptCreateOutfitCompleted)
Editor:PromptCreateOutfit(Description, Enum.HumanoidRigType.R15)
local Made, Failure = Created()
print("create", Made, Failure)
print("outfits", Names(Editor:GetOutfitsAsync()))
-- "Prompts the Players.LocalPlayer to rename the given outfit."
for _, Id in { 995000001, 995000003 } do
	local Wait = Next(Editor.PromptRenameOutfitCompleted)
	Editor:PromptRenameOutfit(Id)
	print("rename", Id, Wait())
end
print("outfits", Names(Editor:GetOutfitsAsync()))
-- "Prompts the Players.LocalPlayer to update the given outfit with the given HumanoidDescription."
local Updated = Next(Editor.PromptUpdateOutfitCompleted)
Editor:PromptUpdateOutfit(995000001, Description, Enum.HumanoidRigType.R15)
print("update", Updated(), string.format("%.2f", Editor:GetOutfitDetailsAsync(995000001).Scale.Height))
-- "Prompts the Players.LocalPlayer to delete the given outfit."
for _, Id in { 995000002, 995000003 } do
	local Wait = Next(Editor.PromptDeleteOutfitCompleted)
	Editor:PromptDeleteOutfit(Id)
	print("delete", Id, Wait())
end
print("outfits", Names(Editor:GetOutfitsAsync()))
-- "The HumanoidDescription that was saved (or attempted to be saved) to the platform avatar."
local Saved = Next(Editor.PromptSaveAvatarCompleted)
Editor:PromptSaveAvatar(Description, Enum.HumanoidRigType.R15)
local Result, Avatar = Saved()
print("save", Result, Avatar.ClassName, string.format("%.2f", Avatar.HeightScale))
